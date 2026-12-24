import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { accessSync, constants } from "node:fs";
import path from "node:path";

const MAX_HELPER_LINE_BYTES = 1024 * 1024;
const MAX_PENDING = 8;
const REQUEST_TIMEOUT_MS = 10_000;

export class HelperError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.code = code;
  }
}

type Pending = {
  resolve: (value: any) => void;
  reject: (error: Error) => void;
  timer: NodeJS.Timeout;
  signal?: AbortSignal;
  abort?: () => void;
};

/** One bounded JSONL child, started lazily and shut down with the Pi session. */
export class HelperClient {
  private child?: ChildProcessWithoutNullStreams;
  private startPromise?: Promise<void>;
  private ready = false;
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private stdout = Buffer.alloc(0);
  private stderrTail = "";
  private exitPromise?: Promise<void>;

  readonly root: string;
  private readonly binary: string | undefined;
  private readonly requestTimeoutMs: number;

  constructor(root: string, binary = helperBinary(root), requestTimeoutMs = REQUEST_TIMEOUT_MS) {
    this.root = root;
    this.binary = binary;
    this.requestTimeoutMs = requestTimeoutMs;
  }

  async request(op: string, fields: Record<string, unknown> = {}, signal?: AbortSignal): Promise<any> {
    await this.ensureStarted();
    const result = await this.send(op, fields, signal);
    return result;
  }

  async close(): Promise<void> {
    const child = this.child;
    if (!child) return;
    try {
      if (this.ready && child.exitCode === null) await this.send("shutdown", {});
    } catch {}
    child.stdin.end();
    if (this.exitPromise) {
      await new Promise<void>((resolve) => {
        const timer = setTimeout(resolve, 1000);
        void this.exitPromise?.then(() => {
          clearTimeout(timer);
          resolve();
        });
      });
    }
    if (child.exitCode === null) child.kill("SIGTERM");
    this.failAll(new HelperError("helper_closed", "code-outline helper closed"));
    if (this.child === child) this.child = undefined;
    this.ready = false;
  }

  private async ensureStarted(): Promise<void> {
    if (this.ready && this.child?.exitCode === null) return;
    if (!this.startPromise) {
      this.startPromise = this.launch();
    }
    try {
      await this.startPromise;
    } finally {
      this.startPromise = undefined;
    }
  }

  private async launch(): Promise<void> {
    if (!this.binary) throw new HelperError("helper_missing", "Build integrations/pi-helper before using code-outline tools.");
    let child: ChildProcessWithoutNullStreams;
    try {
      child = spawn(this.binary, ["--root", this.root, "--scale"], {
        cwd: this.root,
        env: { PATH: process.env.PATH ?? "", LANG: process.env.LANG ?? "C.UTF-8" },
        stdio: ["pipe", "pipe", "pipe"],
      });
    } catch {
      throw new HelperError("helper_start_failed", "Could not start the code-outline helper.");
    }
    this.child = child;
    this.stdout = Buffer.alloc(0);
    this.stderrTail = "";
    this.exitPromise = new Promise<void>((resolve) => {
      child.once("exit", () => resolve());
    });
    child.stdout.on("data", (chunk: Buffer) => this.onStdout(child, chunk));
    child.stderr.on("data", (chunk: Buffer) => {
      this.stderrTail = (this.stderrTail + chunk.toString("utf8")).slice(-4096);
    });
    child.once("error", () => this.failChild(child, "helper_start_failed", "Helper process failed."));
    child.once("exit", (code, signal) => {
      if (this.child !== child) return;
      this.ready = false;
      this.child = undefined;
      this.failAll(new HelperError("helper_exited", `Helper exited (${code ?? signal ?? "unknown"}).`));
    });
    const hello = await this.send("hello", {});
    if (hello?.protocol !== 1) {
      child.kill("SIGTERM");
      throw new HelperError("protocol_mismatch", "Helper handshake protocol did not match.");
    }
    this.ready = true;
  }

  private send(op: string, fields: Record<string, unknown>, signal?: AbortSignal): Promise<any> {
    const child = this.child;
    if (!child || child.exitCode !== null) return Promise.reject(new HelperError("helper_unavailable", "Helper process is unavailable."));
    if (signal?.aborted) return Promise.reject(new HelperError("request_cancelled", "Pi cancelled the helper request."));
    if (this.pending.size >= MAX_PENDING) return Promise.reject(new HelperError("helper_busy", "Too many helper requests are in flight."));
    const id = this.nextId++;
    const line = JSON.stringify({ protocol: 1, id, op, ...fields }) + "\n";
    if (Buffer.byteLength(line) > 512 * 1024) return Promise.reject(new HelperError("request_too_large", "Request exceeds the helper protocol limit."));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        const pending = this.pending.get(id);
        if (!pending) return;
        this.pending.delete(id);
        this.cleanupPending(pending);
        pending.reject(new HelperError("helper_timeout", "Helper request timed out; process was restarted."));
        this.failChild(child, "helper_timeout", "Helper request timed out; process was restarted.");
      }, this.requestTimeoutMs);
      timer.unref();
      const pending: Pending = { resolve, reject, timer, signal };
      if (signal) {
        pending.abort = () => {
          if (!this.pending.delete(id)) return;
          this.cleanupPending(pending);
          pending.reject(new HelperError("request_cancelled", "Pi cancelled the helper request; process was restarted."));
          this.failChild(child, "request_cancelled", "Pi cancelled the helper request; process was restarted.");
        };
        signal.addEventListener("abort", pending.abort, { once: true });
      }
      this.pending.set(id, pending);
      child.stdin.write(line, (error) => {
        if (error) this.failChild(child, "helper_write_failed", "Could not write to helper process.");
      });
    });
  }

  private onStdout(child: ChildProcessWithoutNullStreams, chunk: Buffer): void {
    if (child !== this.child) return;
    this.stdout = Buffer.concat([this.stdout, chunk]);
    if (this.stdout.length > MAX_HELPER_LINE_BYTES && !this.stdout.includes(0x0a)) {
      this.failChild(child, "protocol_error", "Helper response exceeded the line bound.");
      return;
    }
    while (true) {
      const newline = this.stdout.indexOf(0x0a);
      if (newline < 0) break;
      if (newline > MAX_HELPER_LINE_BYTES) {
        this.failChild(child, "protocol_error", "Helper response exceeded the line bound.");
        return;
      }
      const line = this.stdout.subarray(0, newline).toString("utf8");
      this.stdout = this.stdout.subarray(newline + 1);
      let response: any;
      try {
        response = JSON.parse(line);
      } catch {
        this.failChild(child, "protocol_error", "Helper returned invalid JSON.");
        return;
      }
      if (response.protocol !== 1 || !Number.isSafeInteger(response.id)) {
        this.failChild(child, "protocol_error", "Helper returned an invalid protocol envelope.");
        return;
      }
      const pending = this.pending.get(response.id);
      if (!pending) continue;
      this.pending.delete(response.id);
      this.cleanupPending(pending);
      if (response.ok) pending.resolve(response.result);
      else pending.reject(new HelperError(String(response.error?.code ?? "helper_error"), String(response.error?.message ?? "Helper request failed.")));
    }
    if (this.stdout.length > MAX_HELPER_LINE_BYTES) {
      this.failChild(child, "protocol_error", "Helper response exceeded the line bound.");
    }
  }

  private failChild(child: ChildProcessWithoutNullStreams, code: string, message: string): void {
    if (child !== this.child) return;
    child.kill("SIGTERM");
    this.ready = false;
    this.failAll(new HelperError(code, message));
  }

  private cleanupPending(pending: Pending): void {
    clearTimeout(pending.timer);
    if (pending.signal && pending.abort) pending.signal.removeEventListener("abort", pending.abort);
  }

  private failAll(error: Error): void {
    for (const pending of this.pending.values()) {
      this.cleanupPending(pending);
      pending.reject(error);
    }
    this.pending.clear();
  }
}

function helperBinary(root: string): string | undefined {
  const suffix = process.platform === "win32" ? ".exe" : "";
  for (const target of [path.join(root, "target"), path.join(root, "integrations", "pi-helper", "target")]) {
    for (const profile of ["debug", "release"]) {
      const candidate = path.join(target, profile, `code-outline-pi-helper${suffix}`);
      try {
        accessSync(candidate, constants.X_OK);
        return candidate;
      } catch {}
    }
  }
  return undefined;
}
