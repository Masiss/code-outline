import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { HelperClient, parseGitStatus, postEditFeedback, registerCodeOutline, shouldActivateStructuralLookup } from "./extension.ts";

const root = path.resolve(new URL("../..", import.meta.url).pathname);
const helper = path.join(root, "target", "debug", "code-outline-pi-helper");

test("porcelain status parser keeps changed, deleted and rename paths distinct", () => {
  const status = " M src/one.rs\0 D src/old.rs\0?? src/new.rs\0R  src/new-name.rs\0src/old-name.rs\0";
  assert.deepEqual(parseGitStatus(status), {
    changed: ["src/new-name.rs", "src/new.rs", "src/one.rs"],
    deleted: ["src/old-name.rs", "src/old.rs"],
  });
});

test("Pi helper client handshakes and closes its real stdio child", async () => {
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-test-"));
  const client = new HelperClient(workspace, helper);
  try {
    const hello = await client.request("hello");
    assert.equal(hello.protocol, 1);
    assert.ok(hello.capabilities.includes("context"));
    assert.ok(hello.capabilities.includes("outline"));
  } finally {
    await client.close();
    await rm(workspace, { recursive: true, force: true });
  }
});

test("Pi helper client cancellation and timeout kill the child, settle requests, and restart cleanly", async () => {
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-cancel-"));
  const fake = path.join(workspace, "fake-helper.js");
  const pidFile = path.join(workspace, "pids");
  const source = `#!/usr/bin/env node\nconst fs=require('node:fs');\nconst root=process.argv[3];\nfs.appendFileSync(root+'/pids',String(process.pid)+'\\n');\nlet pending='';\nprocess.stdin.setEncoding('utf8');\nprocess.stdin.on('data',chunk=>{pending+=chunk; for(;;){const at=pending.indexOf('\\n'); if(at<0) break; const line=pending.slice(0,at); pending=pending.slice(at+1); let req; try{req=JSON.parse(line)}catch{continue} if(req.op==='crash') process.exit(23); const answer=()=>process.stdout.write(JSON.stringify({protocol:1,id:req.id,ok:true,result:{protocol:1,pid:process.pid,op:req.op}})+'\\n'); if(req.op==='delay') setTimeout(answer,500); else answer(); }});\n`;
  const { chmod, readFile, writeFile } = await import("node:fs/promises");
  await writeFile(fake, source, "utf8");
  await chmod(fake, 0o755);
  const client = new HelperClient(workspace, fake, 300);
  try {
    const ready = await client.request("ready");
    assert.equal(ready.op, "ready");
    const controller = new AbortController();
    const cancelled = client.request("delay", {}, controller.signal);
    setTimeout(() => controller.abort(), 5);
    await assert.rejects(cancelled, (error: any) => error.code === "request_cancelled");

    await assert.rejects(client.request("delay"), (error: any) => error.code === "helper_timeout");
    const restarted = await client.request("ping");
    assert.equal(restarted.op, "ping");
    assert.equal(typeof restarted.pid, "number");
  } finally {
    await client.close();
    const pids = (await readFile(pidFile, "utf8")).trim().split(/\s+/).map(Number);
    for (const pid of pids) {
      assert.throws(() => process.kill(pid, 0), (error: any) => error.code === "ESRCH");
    }
    await rm(workspace, { recursive: true, force: true });
  }
});

test("Pi helper client recovers from an unexpected child exit and correlates concurrent calls", async () => {
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-restart-"));
  const fake = path.join(workspace, "fake-helper.js");
  const pidFile = path.join(workspace, "pids");
  const source = `#!/usr/bin/env node\nconst fs=require('node:fs');\nconst root=process.argv[3];\nfs.appendFileSync(root+'/pids',String(process.pid)+'\\n');\nlet pending='';\nprocess.stdin.setEncoding('utf8');\nprocess.stdin.on('data',chunk=>{pending+=chunk; for(;;){const at=pending.indexOf('\\n'); if(at<0) break; const line=pending.slice(0,at); pending=pending.slice(at+1); let req; try{req=JSON.parse(line)}catch{continue} if(req.op==='crash') process.exit(24); process.stdout.write(JSON.stringify({protocol:1,id:req.id,ok:true,result:{protocol:1,op:req.op}})+'\\n'); }});\n`;
  const { chmod, readFile, writeFile } = await import("node:fs/promises");
  await writeFile(fake, source, "utf8");
  await chmod(fake, 0o755);
  const client = new HelperClient(workspace, fake, 200);
  try {
    await assert.rejects(client.request("crash"), (error: any) => error.code === "helper_exited");
    const results = await Promise.all(Array.from({ length: 8 }, () => client.request("ping")));
    assert.equal(results.length, 8);
    assert.ok(results.every((result) => result.op === "ping"));
  } finally {
    await client.close();
    const pids = (await readFile(pidFile, "utf8")).trim().split(/\s+/).map(Number);
    for (const pid of pids) {
      assert.throws(() => process.kill(pid, 0), (error: any) => error.code === "ESRCH");
    }
    await rm(workspace, { recursive: true, force: true });
  }
});

test("Pi hooks block stale native edits, ignore failed writes, and append conservative post-edit feedback", async () => {
  const { copyFile, mkdir, mkdtemp, rm, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-hooks-"));
  const helperDirectory = path.join(workspace, "integrations", "pi-helper", "target", "debug");
  await mkdir(helperDirectory, { recursive: true });
  await copyFile(helper, path.join(helperDirectory, "code-outline-pi-helper"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  const file = path.join(workspace, "src", "edit.js");
  await writeFile(file, "export const stable = () => 1;\n", "utf8");

  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  const fakePi = {
    registerTool(tool: any) { tools.set(tool.name, tool); },
    on(name: string, handler: (event: any, context: any) => any) { handlers.set(name, handler); return () => {}; },
  };
  registerCodeOutline(fakePi as any);
  const context = { cwd: workspace };
  const tool = tools.get("code_outline");
  assert.ok(tool);
  assert.deepEqual([...tools.keys()], ["code_outline"]);

  try {
    const first = await tool.execute("context-1", { path: "src/edit.js" }, undefined, () => {}, context);
    assert.equal(first.isError, undefined);
    await writeFile(file, "export const stable = () => 9;\n", "utf8");
    await writeFile(file, "export const stable = () => 1;\n", "utf8");
    const reverted = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-reverted", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(reverted, undefined);
    await writeFile(file, "export const stable = () => ;\n", "utf8");
    const staleBlock = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-1", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(staleBlock.block, true);

    const failedWrite = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "edit-1", toolName: "edit", input: { path: "src/edit.js" }, content: [{ type: "text", text: "write failed" }], isError: true }, context);
    assert.equal(failedWrite, undefined);
    const stillStale = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-2", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(stillStale.block, true);

    const refreshed = await tool.execute("context-2", { path: "src/edit.js" }, undefined, () => {}, context);
    assert.equal(refreshed.isError, undefined);
    const currentBlock = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-3", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(currentBlock, undefined);

    await writeFile(file, "export const stable = () => 2;\nexport function extra() {}\n", "utf8");
    const postEdit = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "edit-3", toolName: "edit", input: { path: "src/edit.js" }, content: [{ type: "text", text: "edited" }], isError: false }, context);
    const note = postEdit.content.at(-1).text;
    assert.match(note, /post-edit \(syntax\/outline \+ live checks\)/);
    assert.match(note, /structural changes: added:extra/);
    const updatedBlock = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-4", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(updatedBlock, undefined);

    const renamedFile = path.join(workspace, "src", "renamed.js");
    await (await import("node:fs/promises")).rename(file, renamedFile);
    const shellNotice = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "shell-1", toolName: "bash", input: { command: "mv src/edit.js src/renamed.js" }, content: [{ type: "text", text: "renamed" }], isError: false }, context);
    assert.equal(shellNotice, undefined);
    assert.equal(await (await import("node:fs/promises")).readFile(renamedFile, "utf8"), "export const stable = () => 2;\nexport function extra() {}\n");
    const oldPathBlock = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-5", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(oldPathBlock.block, true);
    const renamedContext = await tool.execute("context-3", { path: "src/renamed.js" }, undefined, () => {}, context);
    assert.equal(renamedContext.isError, undefined);
    const oldPathUntracked = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-6", toolName: "edit", input: { path: "src/edit.js" } }, context);
    assert.equal(oldPathUntracked, undefined);
    const noChangePostEdit = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "edit-same", toolName: "edit", input: { path: "src/renamed.js" }, content: [{ type: "text", text: "edited" }], isError: false }, context);
    assert.equal(noChangePostEdit, undefined);
    const search = await tool.execute("search-1", { symbol: "extra" }, undefined, () => {}, context);
    assert.equal(search.isError, undefined);
    assert.match(search.content[0].text, /src\/renamed\.js/);
    const nativeRead = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "read-1", toolName: "read", input: { path: "src/renamed.js" }, content: [{ type: "text", text: "native read result" }], isError: false }, context);
    assert.equal(nativeRead, undefined);
    await handlers.get("session_before_switch")!({ type: "session_before_switch" }, context);
    handlers.get("session_start")!({ type: "session_start" }, context);
    const nextSessionContext = await tool.execute("context-next-session", { path: "src/renamed.js" }, undefined, () => {}, context);
    assert.equal(nextSessionContext.isError, undefined);
  } finally {
    await handlers.get("session_shutdown")!({ type: "session_shutdown" }, context);
    await rm(workspace, { recursive: true, force: true });
  }
});

test("unified code_outline handles focused, outline, symbol, batch, and stale reconcile modes", async () => {
  const { copyFile, mkdir, mkdtemp, rm, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-economy-"));
  const helperDirectory = path.join(workspace, "integrations", "pi-helper", "target", "debug");
  await mkdir(helperDirectory, { recursive: true });
  await copyFile(helper, path.join(helperDirectory, "code-outline-pi-helper"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  execFileSync("git", ["config", "user.email", "test@example.invalid"], { cwd: workspace });
  execFileSync("git", ["config", "user.name", "Test"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  let source = "// header\n";
  for (let index = 0; index < 40; index++) source += `pub fn item_${index}() -> u32 { ${index} }\n`;
  source += `pub fn huge() {\n  let text = "${"é".repeat(2000)}";\n  let end = 1;\n}\n`;
  const file = path.join(workspace, "src", "lib.rs");
  await writeFile(file, source, "utf8");
  await writeFile(path.join(workspace, "src", "stable.rs"), "pub fn stable() -> u32 { 1 }\n", "utf8");
  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  registerCodeOutline({ registerTool(tool: any) { tools.set(tool.name, tool); }, on(name: string, handler: any) { handlers.set(name, handler); return () => {}; } } as any);
  const context = { cwd: workspace };
  const tool = tools.get("code_outline");
  try {
    assert.deepEqual([...tools.keys()], ["code_outline"]);
    const targetOffset = source.indexOf("pub fn item_39");
    const focused = await tool.execute("ctx-1", { path: "src/lib.rs", offset: targetOffset }, undefined, () => {}, context);
    assert.equal(focused.isError, undefined);
    const focusedText = focused.content[0].text;
    assert.match(focusedText, /focused declaration: function item_39/);
    assert.match(focusedText, /line 41/);
    assert.match(focusedText, /status: outline_only/);
    assert.doesNotMatch(focusedText, /item_0/);
    assert.doesNotMatch(focusedText, /"document_id"|"declarations":|"edit_feedback"/);
    assert.ok(focusedText.length < 6000);

    const hugeOffset = source.indexOf("pub fn huge");
    const huge = await tool.execute("ctx-2", { path: "src/lib.rs", offset: hugeOffset }, undefined, () => {}, context);
    const hugeText = huge.content[0].text;
    assert.match(hugeText, /source truncated at byte/);
    assert.match(hugeText, /source_start=/);
    assert.ok(Buffer.byteLength(hugeText, "utf8") <= 6000);

    const outlined = await tool.execute("outline-1", { path: "src/lib.rs", outline: true }, undefined, () => {}, context);
    const outlineText = outlined.content[0].text;
    assert.match(outlineText, /declarations: 32 shown of 41 \(truncated\)/);
    assert.match(outlineText, /item_31/);
    assert.doesNotMatch(outlineText, /item_32/);
    assert.match(outlineText, /outline truncated: 32 of 41/);
    assert.ok(outlineText.length <= 14000);

    const symbolMeta = await tool.execute("sym-meta", { symbol: "item_39" }, undefined, () => {}, context);
    const symbolMetaText = symbolMeta.content[0].text;
    assert.match(symbolMetaText, /code-outline symbol lookup: "item_39" — 1 candidate/);
    assert.match(symbolMetaText, /line 41/);
    assert.match(symbolMetaText, /include_source=true/);
    assert.doesNotMatch(symbolMetaText, /source \[/);
    assert.ok(symbolMetaText.length <= 1200);

    const symbolImpl = await tool.execute("sym-impl", { symbol: "item_39", include_source: true }, undefined, () => {}, context);
    const symbolImplText = symbolImpl.content[0].text;
    assert.match(symbolImplText, /code-outline symbol "item_39" — 1 unique candidate/);
    assert.match(symbolImplText, /source \[/);
    assert.match(symbolImplText, /pub fn item_39\(\) -> u32 \{ 39 \}/);
    assert.match(symbolImplText, /line 41/);
    assert.ok(symbolImplText.length <= 6000);

    await writeFile(path.join(workspace, "src", "other.rs"), "pub fn item_39() -> u32 { 0 }\n", "utf8");
    const ambiguous = await tool.execute("sym-amb", { symbol: "item_39", include_source: true }, undefined, () => {}, context);
    const ambiguousText = ambiguous.content[0].text;
    assert.match(ambiguousText, /ambiguous: multiple candidates/);
    assert.doesNotMatch(ambiguousText, /source \[/);
    const filtered = await tool.execute("sym-filter", { symbol: "item_39", path: "src/lib.rs", include_source: true }, undefined, () => {}, context);
    assert.match(filtered.content[0].text, /pub fn item_39\(\) -> u32 \{ 39 \}/);

    const batch = await tool.execute("batch-1", { symbols: ["item_39", "missing_name"] }, undefined, () => {}, context);
    const batchText = batch.content[0].text;
    assert.match(batchText, /code-outline batch symbol lookup: 2 name\(s\)/);
    assert.match(batchText, /"missing_name": not found/);
    assert.match(batchText, /"item_39": ambiguous/);
    assert.ok(batchText.length <= 12000);

    const stableContext = await tool.execute("stable-ctx", { path: "src/stable.rs" }, undefined, () => {}, context);
    assert.equal(stableContext.isError, undefined);
    const shellResult = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "bash-ok", toolName: "bash", input: { command: "true" }, content: [{ type: "text", text: "ok" }], isError: false }, context);
    assert.equal(shellResult, undefined);
    const unchangedEdit = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-ok", toolName: "edit", input: { path: "src/stable.rs" } }, context);
    assert.equal(unchangedEdit, undefined);
    await writeFile(path.join(workspace, "src", "stable.rs"), "pub fn stable() -> u32 { 2 }\n", "utf8");
    const changedEdit = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-changed", toolName: "edit", input: { path: "src/stable.rs" } }, context);
    assert.equal(changedEdit.block, true);
    assert.match(changedEdit.reason, /Refresh code_outline/);

    const missing = await tool.execute("bad-1", { path: "src/missing.rs" }, undefined, () => {}, context);
    assert.equal(missing.isError, true);
    assert.match(missing.content[0].text, /^code-outline unavailable: not_found:/);
  } finally {
    await handlers.get("session_shutdown")?.({ type: "session_shutdown" }, context);
    await rm(workspace, { recursive: true, force: true });
  }
});

test("native edits without tracked source identity proceed when the helper is unavailable", async () => {
  const { mkdtemp, rm, mkdir, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-no-helper-"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  await writeFile(path.join(workspace, "src", "new.js"), "export const fresh = 1;\n");
  const handlers = new Map<string, (event: any, context: any) => any>();
  const fakePi = {
    registerTool() {},
    on(name: string, handler: (event: any, context: any) => any) { handlers.set(name, handler); return () => {}; },
  };
  registerCodeOutline(fakePi as any);
  try {
    const result = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-no-helper", toolName: "edit", input: { path: "src/new.js" } }, { cwd: workspace });
    assert.equal(result, undefined);
    const outside = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "edit-outside", toolName: "edit", input: { path: "../outside.js" } }, { cwd: workspace });
    assert.equal(outside, undefined);
  } finally {
    await rm(workspace, { recursive: true, force: true });
  }
});

test("structural lookup activation policy is request-scoped, transparent, and native-safe", () => {
  const structural = [
    "Locate the exact implementation and report its half-open byte range and line range.",
    "Identify every declaration inside the module and give each line range.",
    "Find the struct definition and its signature in src/lib.rs.",
    "Show the enclosing scope for ApplicationRuntime::open_backend with offsets.",
    "List declarations in src/application/runtime.rs.",
    "Locate Parser.parse and report its line range.",
  ];
  const native = [
    "Fix the implementation in src/lib.rs so all tests pass and run cargo test.",
    "Find every line containing the exact string SourceByteLimit and report path:line.",
    "Summarize the README and list the files in this directory.",
    "Run the formatter and explain any failure.",
    "Replace the string literal in config.toml with the new value.",
    "Use grep to find SourceByteLimit in src/application/runtime.rs and reply with line number 120.",
  ];
  for (const prompt of structural) assert.equal(shouldActivateStructuralLookup(prompt), true, prompt);
  for (const prompt of native) assert.equal(shouldActivateStructuralLookup(prompt), false, prompt);

  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  let active = ["grep", "read"];
  const fakePi = {
    registerTool(tool: any) { tools.set(tool.name, tool); },
    on(name: string, handler: (event: any, context: any) => any) { handlers.set(name, handler); return () => {}; },
    getActiveTools() { return [...active]; },
    setActiveTools(names: string[]) { active = [...names]; },
  };
  registerCodeOutline(fakePi as any);
  assert.equal(tools.get("code_outline").defaultActive, false);
  const before = handlers.get("before_agent_start")!;
  before({ type: "before_agent_start", prompt: "Run cargo test and fix the implementation." }, {});
  assert.deepEqual(active, ["grep", "read"]);
  before({ type: "before_agent_start", prompt: "Locate the declaration and report its line range." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  // One-request grace lease keeps a keyword-free follow-up usable.
  before({ type: "before_agent_start", prompt: "Now explain the fallback." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  // The next native-only user run deactivates before its model request.
  before({ type: "before_agent_start", prompt: "Summarize the README." }, {});
  assert.deepEqual(active, ["grep", "read"]);
  // Custom/extension messages do not consume the lease.
  before({ type: "before_agent_start", messageType: "custom", prompt: "List declarations." }, {});
  assert.deepEqual(active, ["grep", "read"]);
  before({ type: "before_agent_start", prompt: "Find the struct definition and its line range." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  before({ type: "before_agent_start", messageType: "custom", prompt: "Summarize the README." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  handlers.get("session_start")!({ type: "session_start" }, {});
  // session_start resets policy state; explicit active opt-in is not removed.
  active = ["grep", "read", "code_outline"];
  before({ type: "before_agent_start", prompt: "Summarize the README." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  active = ["grep", "read"];
  before({ type: "before_agent_start", prompt: "List declarations." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  before({ type: "before_agent_start", prompt: "Run the formatter." }, {});
  assert.deepEqual(active, ["grep", "read", "code_outline"]);
  before({ type: "before_agent_start", prompt: "Run the formatter." }, {});
  assert.deepEqual(active, ["grep", "read"]);
});

test("qualified symbol lookup returns one exact implementation and flags fallback", async () => {
  const { copyFile, mkdtemp, rm, mkdir, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-qualified-"));
  const helperDirectory = path.join(workspace, "integrations", "pi-helper", "target", "debug");
  await mkdir(helperDirectory, { recursive: true });
  await copyFile(helper, path.join(helperDirectory, "code-outline-pi-helper"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  await writeFile(
    path.join(workspace, "src", "lib.rs"),
    "pub struct ApplicationRuntime {}\nimpl ApplicationRuntime {\n    pub fn open_backend(&self) -> u32 { 7 }\n}\nimpl ApplicationRuntime {\n    pub fn open_backend(&self) -> u32 { 8 }\n}\npub struct Solo {}\nimpl Solo {\n    pub fn run(&self) -> u32 { 9 }\n}\n",
  );
  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  const fakePi = {
    registerTool(tool: any) { tools.set(tool.name, tool); },
    on(name: string, handler: (event: any, context: any) => any) { handlers.set(name, handler); return () => {}; },
    getActiveTools() { return ["grep", "read"]; },
    setActiveTools() {},
  };
  registerCodeOutline(fakePi as any);
  const context = { cwd: workspace };
  try {
    const ambiguous = await tools.get("code_outline").execute(
      "q-amb",
      { symbol: "ApplicationRuntime::open_backend", include_source: true },
      undefined,
      () => {},
      context,
    );
    const ambiguousText = ambiguous.content[0].text;
    assert.match(ambiguousText, /qualified lookup: exact=2, suffix=0, bare_fallback=0/);
    assert.match(ambiguousText, /qualified=exact/);
    assert.doesNotMatch(ambiguousText, /source \[/);

    const exactSource = await tools.get("code_outline").execute(
      "q-exact",
      { symbol: "Solo::run", include_source: true },
      undefined,
      () => {},
      context,
    );
    const exactSourceText = exactSource.content[0].text;
    assert.match(exactSourceText, /code-outline symbol "Solo::run" — 1 unique candidate/);
    assert.match(exactSourceText, /qualified=exact/);
    assert.match(exactSourceText, /pub fn run/);

    const wrong = await tools.get("code_outline").execute(
      "q-wrong",
      { symbol: "Missing::open_backend", include_source: true },
      undefined,
      () => {},
      context,
    );
    const wrongText = wrong.content[0].text;
    assert.match(wrongText, /bare_fallback=2/);
    assert.match(wrongText, /qualified=bare_fallback/);
    assert.doesNotMatch(wrongText, /source \[/);

    const malformed = await tools.get("code_outline").execute(
      "q-bad",
      { symbol: "ApplicationRuntime.open_backend" },
      undefined,
      () => {},
      context,
    );
    assert.match(malformed.content[0].text, /qualified=bare_fallback|bare_fallback=/);
  } finally {
    await handlers.get("session_shutdown")?.({ type: "session_shutdown" }, context);
    await rm(workspace, { recursive: true, force: true });
  }
});

test("live relationship feedback reports affected usage candidates and stays silent on unrelated edits", async () => {
  const { copyFile, mkdir, mkdtemp, rm, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-relationship-"));
  const helperDirectory = path.join(workspace, "integrations", "pi-helper", "target", "debug");
  await mkdir(helperDirectory, { recursive: true });
  await copyFile(helper, path.join(helperDirectory, "code-outline-pi-helper"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  const file = path.join(workspace, "src", "rel.js");
  await writeFile(file, "function helper() {}\nfunction caller() { helper(); }\n", "utf8");
  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  registerCodeOutline({ registerTool(tool: any) { tools.set(tool.name, tool); }, on(name: string, handler: any) { handlers.set(name, handler); return () => {}; } } as any);
  const context = { cwd: workspace };
  const postEdit = async (id: string) => handlers.get("tool_result")!({ type: "tool_result", toolCallId: id, toolName: "edit", input: { path: "src/rel.js" }, content: [{ type: "text", text: "edited" }], isError: false }, context);
  try {
    const beforeEdit = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "rel-before", toolName: "edit", input: { path: "src/rel.js" } }, context);
    assert.equal(beforeEdit, undefined);
    await writeFile(file, "function assist() {}\nfunction caller() { helper(); }\n", "utf8");
    const renamed = await postEdit("rel-rename");
    const note = renamed.content.at(-1).text;
    assert.match(note, /post-edit \(syntax\/outline \+ live checks\)/);
    assert.match(note, /relationship: renamed:helper->assist/);
    assert.match(note, /affected_usage_candidates=1/);
    assert.match(note, /helper@\d+/);
    assert.ok(note.length <= 400);

    await writeFile(file, "function assist() {}\nfunction caller() { helper(); }\n// unrelated note\n", "utf8");
    const unrelated = await postEdit("rel-unrelated");
    assert.equal(unrelated, undefined);
  } finally {
    await handlers.get("session_shutdown")?.({ type: "session_shutdown" }, context);
    await rm(workspace, { recursive: true, force: true });
  }
});

test("automatic cross-file feedback works with retrieval tool inactive on first native edit", async () => {
  const { copyFile, mkdir, mkdtemp, rm, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-crossfile-"));
  const helperDirectory = path.join(workspace, "integrations", "pi-helper", "target", "debug");
  await mkdir(helperDirectory, { recursive: true });
  await copyFile(helper, path.join(helperDirectory, "code-outline-pi-helper"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  const a = path.join(workspace, "src", "a.js");
  const b = path.join(workspace, "src", "b.js");
  await writeFile(a, "export function helper() { return 1; }\n", "utf8");
  await writeFile(b, "import { helper } from './a.js';\nexport function caller() { return helper(); }\n", "utf8");
  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  registerCodeOutline({ registerTool(tool: any) { tools.set(tool.name, tool); }, on(name: string, handler: any) { handlers.set(name, handler); return () => {}; } } as any);
  const context = { cwd: workspace };
  try {
    const beforeEdit = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "cross-before", toolName: "edit", input: { path: "src/a.js" } }, context);
    assert.equal(beforeEdit, undefined);
    await writeFile(a, "export function assist() { return 1; }\n", "utf8");
    const result = await handlers.get("tool_result")!({ type: "tool_result", toolCallId: "cross-edit", toolName: "edit", input: { path: "src/a.js" }, content: [{ type: "text", text: "edited" }], isError: false }, context);
    const note = result.content.at(-1).text;
    assert.match(note, /cross_file_candidates=2/);
    assert.match(note, /src\/b\.js:helper@/);
    assert.ok(note.length <= 400);

    // Automatic stale Code Guard remains active without any retrieval tool call.
    await writeFile(a, "export function external() { return 2; }\n", "utf8");
    const stale = await handlers.get("tool_call")!({ type: "tool_call", toolCallId: "cross-stale", toolName: "edit", input: { path: "src/a.js" } }, context);
    assert.equal(stale.block, true);
    assert.match(stale.reason, /blocked this edit because tracked source evidence no longer matches disk/);
  } finally {
    await handlers.get("session_shutdown")?.({ type: "session_shutdown" }, context);
    await rm(workspace, { recursive: true, force: true });
  }
});

test("post-edit feedback de-duplicates cross-file display by path to expose hidden files", () => {
  const note = postEditFeedback({
    snapshot: { revision: 3, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], coverage_uncertain: false },
      relationship_delta: {
        changes: [],
        affected_usages: [],
        cross_file_affected: [
          { path: "src/b.js", name: "helper", range: { start: 9, end: 15 }, form: "identifier", evidence: "unresolved", change_kind: "renamed" },
          { path: "src/b.js", name: "helper", range: { start: 67, end: 73 }, form: "call", evidence: "unresolved", change_kind: "renamed" },
          { path: "src/c.js", name: "helper", range: { start: 63, end: 69 }, form: "call", evidence: "unresolved", change_kind: "renamed" },
          { path: "src/d.js", name: "helper", range: { start: 20, end: 26 }, form: "call", evidence: "unresolved", change_kind: "renamed" },
        ],
        cross_file_truncated: false,
      },
    },
  });
  assert.ok(note);
  assert.match(note, /cross_file_candidates=4/);
  assert.match(note, /src\/b\.js:helper@9/);
  assert.match(note, /src\/c\.js:helper@63/);
  assert.doesNotMatch(note, /src\/d\.js/);
  assert.match(note, /\(truncated\)/);
  assert.ok(note!.length <= 400);
});

test("post-edit feedback surfaces imported alias and import site evidence compactly", () => {
  const note = postEditFeedback({
    snapshot: { revision: 3, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], coverage_uncertain: false },
      relationship_delta: {
        changes: [],
        affected_usages: [],
        cross_file_affected: [
          { path: "src/b.js", name: "helper", range: { start: 9, end: 15 }, form: "identifier", evidence: "imported_candidate", change_kind: "renamed" },
          { path: "src/b.js", name: "h", range: { start: 67, end: 68 }, form: "call", evidence: "imported_candidate", change_kind: "renamed" },
        ],
        cross_file_truncated: false,
      },
    },
  });
  assert.ok(note);
  assert.match(note, /cross_file_candidates=2/);
  assert.match(note, /src\/b\.js:helper@9\[imported_candidate\]\+h@67\[imported_candidate\]/);
  assert.ok(note!.length <= 400);
});

test("post-edit feedback renders compact cross-file candidates when present", () => {
  const note = postEditFeedback({
    snapshot: { revision: 3, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], coverage_uncertain: false },
      relationship_delta: {
        changes: [],
        affected_usages: [],
        cross_file_affected: [
          { path: "src/caller.rs", name: "helper", range: { start: 12, end: 18 }, form: "call", evidence: "lexical_candidate", change_kind: "renamed" },
        ],
        cross_file_truncated: false,
      },
    },
  });
  assert.ok(note);
  assert.match(note, /cross_file_candidates=1/);
  assert.match(note, /src\/caller\.rs:helper@12/);
  assert.ok(note!.length <= 400);

  const silent = postEditFeedback({
    snapshot: { revision: 4, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], coverage_uncertain: false },
      relationship_delta: {
        changes: [],
        affected_usages: [],
        cross_file_affected: [],
        cross_file_truncated: false,
      },
    },
  });
  assert.equal(silent, undefined);
});


test("scale workspace registration batches beyond the legacy 512-path range", async () => {
  const { copyFile, mkdir, mkdtemp, rm, writeFile } = await import("node:fs/promises");
  const { execFileSync } = await import("node:child_process");
  const workspace = await mkdtemp(path.join(os.tmpdir(), "code-outline-pi-batch-"));
  const helperDirectory = path.join(workspace, "integrations", "pi-helper", "target", "debug");
  await mkdir(helperDirectory, { recursive: true });
  await copyFile(helper, path.join(helperDirectory, "code-outline-pi-helper"));
  execFileSync("git", ["init", "-q"], { cwd: workspace });
  await mkdir(path.join(workspace, "src"), { recursive: true });
  for (let index = 0; index < 520; index++) {
    await writeFile(
      path.join(workspace, "src", `batch_${String(index).padStart(3, "0")}.js`),
      `export function batch_target_${index}() { return ${index}; }\n`,
      "utf8",
    );
  }
  const tools = new Map<string, any>();
  const handlers = new Map<string, (event: any, context: any) => any>();
  registerCodeOutline({
    registerTool(tool: any) { tools.set(tool.name, tool); },
    on(name: string, handler: (event: any, context: any) => any) { handlers.set(name, handler); return () => {}; },
  } as any);
  const tool = tools.get("code_outline");
  const context = { cwd: workspace };
  try {
    const result = await tool.execute("batch-search", { symbol: "batch_target_519" }, undefined, () => {}, context);
    assert.equal(result.isError, undefined);
    assert.match(result.content[0].text, /batch_519\.js/);
  } finally {
    await handlers.get("session_shutdown")?.({ type: "session_shutdown" }, context);
    await rm(workspace, { recursive: true, force: true });
  }
});


test("post-edit feedback renders bounded live checks and stays silent when checks are empty", () => {
  const note = postEditFeedback({
    snapshot: { revision: 4, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], truncated: false, coverage_uncertain: false },
      relationship_delta: { changes: [], affected_usages: [], cross_file_affected: [], coverage_uncertain: false },
      checks: {
        items: [
          {
            path: "src/b.js",
            kind: "missing_export",
            name: "helper",
            range: { start: 9, end: 15 },
            related_path: "src/a.js",
            related_range: null,
            suggestion: "helper",
            evidence: "import_fact",
            uncertain: false,
          },
          {
            path: "src/b.js",
            kind: "possible_typo",
            name: "helpr",
            range: { start: 64, end: 69 },
            related_path: null,
            related_range: { start: 35, end: 41 },
            suggestion: "helper",
            fix: { range: { start: 64, end: 69 }, replacement: "helper" },
            evidence: "lexical_candidate",
            uncertain: false,
          },
          {
            path: "src/b.js",
            kind: "wrong_arity",
            name: "helper",
            range: { start: 70, end: 76 },
            related_path: "src/a.js",
            related_range: { start: 16, end: 22 },
            suggestion: "2 args",
            evidence: "signature_fact",
            uncertain: false,
          },
        ],
        truncated: false,
        coverage_uncertain: false,
      },
    },
  });
  assert.ok(note);
  assert.match(note!, /post-edit \(syntax\/outline \+ live checks\)/);
  assert.match(note!, /checks: missing_export=1, possible_typo=1, wrong_arity=1/);
  assert.match(note!, /missing_export:helper@src\/b\.js->src\/a\.js/);
  assert.match(note!, /possible_typo:helpr->helper=>helper@src\/b\.js/);
  assert.match(note!, /wrong_arity:helper->2 args@src\/b\.js->src\/a\.js/);
  assert.ok(note!.length <= 400);

  const silent = postEditFeedback({
    snapshot: { revision: 4, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], truncated: false, coverage_uncertain: false },
      relationship_delta: { changes: [], affected_usages: [], cross_file_affected: [], coverage_uncertain: false },
      checks: { items: [], truncated: false, coverage_uncertain: false },
    },
  });
  assert.equal(silent, undefined);
});

test("post-edit feedback renders semantic type and return contract findings", () => {
  const note = postEditFeedback({
    snapshot: { revision: 5, status: { status: "complete" } },
    edit_feedback: {
      diagnostic_delta: { items: [], coverage_uncertain: false },
      structural_delta: { changes: [], truncated: false, coverage_uncertain: false },
      relationship_delta: { changes: [], affected_usages: [], cross_file_affected: [], coverage_uncertain: false },
      checks: {
        items: [
          {
            path: "src/a.ts",
            kind: "wrong_argument_type",
            name: "helper",
            range: { start: 10, end: 16 },
            related_path: "src/b.ts",
            related_range: { start: 4, end: 10 },
            suggestion: "argument 1 expects number",
            evidence: "type_fact",
            uncertain: false,
          },
          {
            path: "src/a.ts",
            kind: "missing_return",
            name: "run",
            range: { start: 20, end: 23 },
            related_path: "src/a.ts",
            related_range: null,
            suggestion: "return number",
            evidence: "return_fact",
            uncertain: false,
          },
        ],
        truncated: false,
        coverage_uncertain: false,
      },
    },
  });
  assert.ok(note);
  assert.match(note!, /wrong_argument_type=1, missing_return=1/);
  assert.match(note!, /wrong_argument_type:helper->argument 1 expects numbe/);
  assert.match(note!, /@src\/a\.ts->src\/b\.ts/);
  assert.match(note!, /missing_return:run->return number@src\/a\.ts/);
  assert.ok(note!.length <= 400);
});
