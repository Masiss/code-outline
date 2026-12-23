import { execFileSync } from "node:child_process";
import path from "node:path";
import type { ExtensionAPI, ExtensionContext, ToolResultEvent } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import { HelperClient, HelperError } from "./client.ts";
export { HelperClient, HelperError } from "./client.ts";

const SUPPORTED_GLOBS = ["*.c", "*.cc", "*.cpp", "*.cxx", "*.cs", "*.go", "*.java", "*.js", "*.jsx", "*.mjs", "*.cjs", "*.py", "*.rs", "*.ts", "*.tsx", "*.mts", "*.cts", "*.vue", "*.svelte"];
const SUPPORTED_EXTENSIONS = new Set([".c", ".cc", ".cpp", ".cxx", ".cs", ".go", ".java", ".js", ".jsx", ".mjs", ".cjs", ".py", ".rs", ".ts", ".tsx", ".mts", ".cts", ".vue", ".svelte"]);

function repositoryRoot(cwd: string): string {
  try {
    return execFileSync("git", ["rev-parse", "--show-toplevel"], {
      cwd,
      encoding: "utf8",
      timeout: 1000,
      maxBuffer: 8192,
      windowsHide: true,
    }).trim();
  } catch {
    throw new HelperError("workspace_unavailable", "The current directory is not inside a Git workspace.");
  }
}

function relativePath(root: string, candidate: string): string {
  const absolute = path.resolve(root, candidate);
  const relative = path.relative(root, absolute);
  if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new HelperError("invalid_path", "Path must identify a file inside the current workspace.");
  }
  const normalized = relative.split(path.sep).join("/");
  if (!SUPPORTED_EXTENSIONS.has(path.extname(normalized).toLowerCase())) {
    throw new HelperError("unsupported_language", "The file extension is outside the supported source set.");
  }
  return normalized;
}

function nativeToolPath(root: string, cwd: string, candidate: string): string {
  const absolute = path.isAbsolute(candidate) ? path.resolve(candidate) : path.resolve(cwd, candidate);
  const relative = path.relative(root, absolute);
  if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new HelperError("invalid_path", "Native edit path is outside the current workspace.");
  }
  const normalized = relative.split(path.sep).join("/");
  if (!SUPPORTED_EXTENSIONS.has(path.extname(normalized).toLowerCase())) {
    throw new HelperError("unsupported_language", "Native edit path is outside the supported source set.");
  }
  return normalized;
}

function gitSourceFiles(root: string): string[] {
  const output = execFileSync("git", ["ls-files", "-c", "-o", "--exclude-standard", "-z", "--", ...SUPPORTED_GLOBS], {
    cwd: root,
    encoding: "utf8",
    timeout: 2000,
    maxBuffer: 2 * 1024 * 1024,
    windowsHide: true,
  });
  return [...new Set(output.split("\0").filter(Boolean))].sort();
}

/** Parse porcelain-v1 -z records; rename/copy records carry a second old-path token. */
export function parseGitStatus(output: string): { changed: string[]; deleted: string[] } {
  const tokens = output.split("\0");
  const changed = new Set<string>();
  const deleted = new Set<string>();
  for (let index = 0; index < tokens.length; index++) {
    const record = tokens[index];
    if (!record || record.length < 4) continue;
    const status = record.slice(0, 2);
    const currentPath = record.slice(3);
    if (status.includes("D")) deleted.add(currentPath);
    else changed.add(currentPath);
    if (status.includes("R") || status.includes("C")) {
      const oldPath = tokens[++index];
      if (oldPath) deleted.add(oldPath);
    }
  }
  return { changed: [...changed].sort(), deleted: [...deleted].sort() };
}

function currentGitChanges(root: string): { changed: string[]; deleted: string[] } {
  const output = execFileSync("git", ["status", "--porcelain=v1", "-z", "--untracked-files=normal"], {
    cwd: root,
    encoding: "utf8",
    timeout: 2000,
    maxBuffer: 2 * 1024 * 1024,
    windowsHide: true,
  });
  const result = parseGitStatus(output);
  const supported = (value: string) => SUPPORTED_EXTENSIONS.has(path.extname(value).toLowerCase());
  return {
    changed: result.changed.filter(supported).slice(0, 1024),
    deleted: result.deleted.filter(supported).slice(0, 1024),
  };
}

function contentText(value: unknown, maxChars = 24_000): string {
  let text: string;
  try {
    text = JSON.stringify(value, null, 2);
  } catch {
    text = String(value);
  }
  if (text.length <= maxChars) return text;
  return `${text.slice(0, maxChars)}\n… output truncated; request a narrower path or symbol.`;
}

const ContextParams = Type.Object({
  path: Type.String({ description: "Workspace-relative or absolute file path inside the current Git root." }),
  offset: Type.Optional(Type.Integer({ minimum: 0, description: "Optional UTF-8 byte offset to select the smallest enclosing declaration." })),
});
const SearchParams = Type.Object({ name: Type.String({ minLength: 1, maxLength: 512, description: "Exact declaration name to search." }) });
const VerifyParams = Type.Object({
  path: Type.String({ description: "Workspace-relative or absolute path previously inspected with code-outline." }),
  revision: Type.Optional(Type.Integer({ minimum: 1, description: "Revision returned by code_outline_context; defaults to the last revision seen in this Pi session." })),
});

export function registerCodeOutline(pi: ExtensionAPI): void {
  let client: HelperClient | undefined;
  let activeRoot: string | undefined;
  let workspaceIndexed = false;
  let workspaceDirty = false;
  const revisions = new Map<string, number>();
  const indexRevisions = new Map<string, number>();
  const stalePaths = new Set<string>();

  async function getClient(cwd: string): Promise<{ client: HelperClient; root: string }> {
    const root = repositoryRoot(cwd);
    if (client && activeRoot !== root) {
      await client.close();
      client = undefined;
      workspaceIndexed = false;
      revisions.clear();
      indexRevisions.clear();
      stalePaths.clear();
      workspaceDirty = false;
    }
    if (!client) {
      activeRoot = root;
      client = new HelperClient(root);
    }
    return { client, root };
  }

  async function invalidateDirtyWorkspace(helper: HelperClient): Promise<void> {
    if (!workspaceDirty) return;
    await helper.request("invalidate_workspace", {});
    workspaceIndexed = false;
    workspaceDirty = false;
    revisions.clear();
    indexRevisions.clear();
  }

  async function ensureWorkspace(helper: HelperClient, root: string): Promise<void> {
    await invalidateDirtyWorkspace(helper);
    if (!workspaceIndexed) {
      const paths = gitSourceFiles(root);
      await helper.request("register_paths", { paths: paths.slice(0, 1024) });
      workspaceIndexed = true;
    }
    // Reconcile Git-visible external edits before each workspace lookup; no source trees are retained here.
    const changes = currentGitChanges(root);
    if (changes.changed.length + changes.deleted.length >= 1024) {
      throw new HelperError("workspace_refresh_incomplete", "Too many changed paths for a bounded refresh.");
    }
    if (changes.changed.length + changes.deleted.length > 0) await helper.request("sync_paths", changes);
  }

  pi.registerTool({
    name: "code_outline_context",
    label: "Code outline context",
    description: "Inspect one source file through code-outline. Returns exact byte ranges, declaration candidates, parser diagnostics/status, backend and explicit coverage. This is syntax/outline evidence only, not type or compiler-semantic resolution.",
    promptSnippet: "Use code_outline_context for exact declaration, range and syntax context in a source file.",
    parameters: ContextParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        const sourcePath = relativePath(root, params.path);
        await invalidateDirtyWorkspace(helper);
        const result = await helper.request("context", { path: sourcePath, offset: params.offset }, signal);
        revisions.set(sourcePath, result.snapshot.revision);
        stalePaths.delete(sourcePath);
        if (Number.isInteger(result.index_file_revision)) indexRevisions.set(sourcePath, result.index_file_revision);
        else indexRevisions.delete(sourcePath);
        return { content: [{ type: "text", text: contentText(result) }], details: { path: sourcePath, revision: result.snapshot.revision } };
      } catch (error) {
        return { content: [{ type: "text", text: `code-outline context unavailable: ${safeError(error)}` }], isError: true };
      }
    },
  });

  pi.registerTool({
    name: "code_outline_symbol_search",
    label: "Code outline symbol search",
    description: "Find exact declaration candidates by name in the bounded registered workspace. Results carry source path, revision, byte ranges, evidence, signature context and coverage. Candidates are not resolved symbols; inspect ambiguity and incomplete coverage.",
    promptSnippet: "Use code_outline_symbol_search to find declaration candidates across the workspace; check coverage and ambiguity.",
    parameters: SearchParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        await ensureWorkspace(helper, root);
        const result = await helper.request("search", { name: params.name }, signal);
        for (const context of result.contexts ?? []) {
          const candidate = context?.candidate;
          if (typeof candidate?.path === "string" && Number.isInteger(candidate.file_revision)) {
            indexRevisions.set(candidate.path, candidate.file_revision);
            stalePaths.delete(candidate.path);
          }
        }
        return { content: [{ type: "text", text: contentText(result, 20_000) }], details: { name: params.name, count: result.contexts?.length ?? 0 } };
      } catch (error) {
        return { content: [{ type: "text", text: `code-outline search unavailable: ${safeError(error)}` }], isError: true };
      }
    },
  });

  pi.registerTool({
    name: "code_outline_verify",
    label: "Verify code outline revision",
    description: "Check whether a previously inspected file still has the exact source and revision seen by code-outline. Stale or unavailable evidence must be refreshed before relying on it.",
    promptSnippet: "Use code_outline_verify before applying an edit based on earlier code-outline context.",
    parameters: VerifyParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        const sourcePath = relativePath(root, params.path);
        if (workspaceDirty || stalePaths.has(sourcePath)) throw new HelperError("stale_revision", "Workspace mutation made prior evidence stale; refresh this path first.");
        const revision = params.revision ?? revisions.get(sourcePath);
        if (revision) {
          const result = await helper.request("verify", { path: sourcePath, revision }, signal);
          return { content: [{ type: "text", text: contentText(result) }], details: { path: sourcePath, revision } };
        }
        const fileRevision = indexRevisions.get(sourcePath);
        if (!fileRevision) throw new HelperError("stale_revision", "No current code-outline revision is known for this path.");
        const result = await helper.request("verify_index", { path: sourcePath, revision: fileRevision }, signal);
        return { content: [{ type: "text", text: contentText(result) }], details: { path: sourcePath, revision } };
      } catch (error) {
        return { content: [{ type: "text", text: `code-outline revision is not current: ${safeError(error)}` }], isError: true };
      }
    },
  });

  pi.on("session_start", () => {
    revisions.clear();
    indexRevisions.clear();
    stalePaths.clear();
    workspaceIndexed = false;
    workspaceDirty = false;
  });
  pi.on("session_before_switch", async () => {
    await client?.close();
    client = undefined;
    activeRoot = undefined;
    workspaceIndexed = false;
    workspaceDirty = false;
    revisions.clear();
    indexRevisions.clear();
    stalePaths.clear();
  });
  pi.on("tool_call", async (event, ctx) => {
    if (event.toolName === "bash" || event.toolName === "powershell") return;
    if (event.toolName !== "edit" && event.toolName !== "write") return;
    const inputPath = (event.input as { path?: unknown }).path;
    if (typeof inputPath !== "string") return;
    let root: string;
    try {
      root = repositoryRoot(ctx.cwd);
    } catch {
      return;
    }
    if (activeRoot && activeRoot !== root) {
      await client?.close();
      client = undefined;
      activeRoot = undefined;
      workspaceIndexed = false;
      workspaceDirty = false;
      revisions.clear();
      indexRevisions.clear();
      stalePaths.clear();
    }
    let sourcePath: string;
    try {
      sourcePath = nativeToolPath(root, ctx.cwd, inputPath);
    } catch {
      // Outside-root and unsupported files have no code-outline identity to verify.
      return;
    }
    if (stalePaths.has(sourcePath)) {
      return { block: true, reason: "code-outline blocked this edit because a shell-side workspace mutation invalidated its prior evidence. Refresh code_outline_context for this path before retrying." };
    }
    const revision = revisions.get(sourcePath);
    const fileRevision = indexRevisions.get(sourcePath);
    if (revision === undefined && fileRevision === undefined) return;
    try {
      const { client: helper } = await getClient(ctx.cwd);
      if (revision !== undefined) await helper.request("verify", { path: sourcePath, revision });
      if (fileRevision !== undefined) await helper.request("verify_index", { path: sourcePath, revision: fileRevision });
    } catch (error) {
      return {
        block: true,
        reason: `code-outline could not verify tracked source evidence (${safeError(error)}). Refresh code_outline_context or disable the extension before retrying deliberately.`,
      };
    }
  });
  pi.on("tool_result", async (event: ToolResultEvent, ctx: ExtensionContext) => {
    if (event.toolName === "bash" || event.toolName === "powershell") {
      if (!event.isError) {
        for (const sourcePath of [...revisions.keys(), ...indexRevisions.keys()]) stalePaths.add(sourcePath);
        workspaceDirty = true;
        return {
          content: [...event.content, { type: "text", text: "code-outline invalidated workspace evidence because shell-side source effects are unknown; refresh structural context before editing from prior results." }],
        };
      }
      return;
    }
    if ((event.toolName !== "edit" && event.toolName !== "write") || event.isError) return;
    const inputPath = event.input.path;
    if (typeof inputPath !== "string") return;
    try {
      const { client: helper, root } = await getClient(ctx.cwd);
      const sourcePath = nativeToolPath(root, ctx.cwd, inputPath);
      const result = await helper.request("sync", { path: sourcePath });
      revisions.set(sourcePath, result.snapshot.revision);
      stalePaths.delete(sourcePath);
      if (Number.isInteger(result.index_file_revision)) indexRevisions.set(sourcePath, result.index_file_revision);
      else indexRevisions.delete(sourcePath);
      const feedback = result.edit_feedback;
      const diagnosticItems = feedback?.diagnostic_delta?.items ?? [];
      const diagnosticCounts = new Map<string, number>();
      for (const item of diagnosticItems) {
        const label = item.uncertain ? `${item.kind}_uncertain` : item.kind;
        diagnosticCounts.set(label, (diagnosticCounts.get(label) ?? 0) + 1);
      }
      const diagnosticSummary = [...diagnosticCounts]
        .map(([kind, count]) => `${kind}=${count}`)
        .join(", ") || "none observed";
      const diagnosticSamples = diagnosticItems
        .slice(0, 3)
        .map((item: any) => {
          const range = item.after?.range ?? item.before?.range;
          const span = range ? `@${range.start}..${range.end}` : "";
          return `${item.kind}${item.uncertain ? "?" : ""}${span}`;
        })
        .join("; ");
      const structuralChanges = feedback?.structural_delta?.changes ?? [];
      const structuralSummary = structuralChanges
        .slice(0, 3)
        .map((item: any) => `${item.kind}:${String(item.name).replace(/[\r\n\t]/g, " ").slice(0, 60)}`)
        .join("; ") || "none observed";
      const uncertain = Boolean(feedback?.diagnostic_delta?.coverage_uncertain || feedback?.structural_delta?.coverage_uncertain);
      const note = `code-outline post-edit (syntax/outline only): status=${JSON.stringify(result.snapshot.status)}; revision=${result.snapshot.revision}; diagnostic deltas: ${diagnosticSummary}${diagnosticSamples ? ` [${diagnosticSamples}]` : ""}; structural changes: ${structuralSummary}${feedback?.structural_delta?.truncated ? " (truncated)" : ""}; coverage_uncertain=${uncertain}; opaque_regions=${result.snapshot.opaque_regions?.length ?? 0}. These are parser observations, not confirmation of type, name-resolution, borrow, macro, build, or compiler correctness.`;
      return { content: [...event.content, { type: "text", text: note }] };
    } catch (error) {
      return { content: [...event.content, { type: "text", text: `code-outline post-edit feedback unavailable: ${safeError(error)}; compiler/type correctness was not checked.` }] };
    }
  });
  pi.on("session_shutdown", async () => {
    await client?.close();
    client = undefined;
    activeRoot = undefined;
    revisions.clear();
    indexRevisions.clear();
    stalePaths.clear();
    workspaceIndexed = false;
    workspaceDirty = false;
  });
}

function safeError(error: unknown): string {
  if (error instanceof HelperError) return `${error.code}: ${error.message}`;
  if (error instanceof Error) return error.message.slice(0, 240);
  return "unknown failure";
}

export default registerCodeOutline;
