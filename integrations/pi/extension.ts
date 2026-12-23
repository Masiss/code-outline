import { execFileSync } from "node:child_process";
import path from "node:path";
import type { ExtensionAPI, ExtensionContext, ToolResultEvent } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import { HelperClient, HelperError } from "./client.ts";
export { HelperClient, HelperError } from "./client.ts";

const SUPPORTED_GLOBS = ["*.c", "*.cc", "*.cpp", "*.cxx", "*.cs", "*.go", "*.java", "*.js", "*.jsx", "*.mjs", "*.cjs", "*.py", "*.rs", "*.ts", "*.tsx", "*.mts", "*.cts", "*.vue", "*.svelte"];
const SUPPORTED_EXTENSIONS = new Set([".c", ".cc", ".cpp", ".cxx", ".cs", ".go", ".java", ".js", ".jsx", ".mjs", ".cjs", ".py", ".rs", ".ts", ".tsx", ".mts", ".cts", ".vue", ".svelte"]);
const SEARCH_TEXT_LIMIT = 12_000;
const OUTLINE_TEXT_LIMIT = 14_000;
const SIGNATURE_RENDER_BYTES = 120;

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

function oneLine(value: unknown, maxBytes = SIGNATURE_RENDER_BYTES): string {
  const text = String(value ?? "").replace(/\s+/g, " ").trim();
  const bytes = Buffer.byteLength(text, "utf8");
  if (bytes <= maxBytes) return text;
  let end = text.length;
  while (end > 0 && Buffer.byteLength(text.slice(0, end), "utf8") > maxBytes) end--;
  return `${text.slice(0, end)}…`;
}

function byteRange(range: any): string {
  return `[${range?.start ?? "?"},${range?.end ?? "?"})`;
}

function lineRange(range: any): string {
  if (!range) return "lines ?";
  return range.start === range.end ? `line ${range.start}` : `lines ${range.start}-${range.end}`;
}

function statusText(status: any): string {
  if (typeof status?.status === "string") {
    const extras = Object.entries(status).filter(([key]) => key !== "status");
    return extras.length ? `${status.status} (${extras.map(([k, v]) => `${k}=${typeof v === "string" ? v : JSON.stringify(v)}`).join(", ")})` : status.status;
  }
  return JSON.stringify(status ?? null);
}

function diagnosticSummary(result: any): string {
  const items: any[] = Array.isArray(result.diagnostics) ? result.diagnostics : [];
  if (items.length === 0) return "none observed";
  const counts = new Map<string, number>();
  for (const item of items) counts.set(String(item.kind), (counts.get(String(item.kind)) ?? 0) + 1);
  const kinds = [...counts].map(([kind, count]) => `${kind}=${count}`).join(", ");
  const samples = items
    .slice(0, 6)
    .map((item) => `${item.kind}@${byteRange(item.range)}`)
    .join("; ");
  const suffix = result.diagnostics_truncated || items.length > 6 ? ` (${items.length}${result.diagnostics_truncated ? "+" : ""} total; first shown)` : "";
  return `${kinds} [${samples}]${suffix}`;
}

function opaqueSummary(result: any): string {
  const regions: any[] = Array.isArray(result.opaque_regions) ? result.opaque_regions : [];
  if (regions.length === 0) return "opaque_regions: none";
  const samples = regions
    .slice(0, 4)
    .map((region) => `${oneLine(region.reason, 40)}@${byteRange(region.range)}`)
    .join("; ");
  const suffix = result.opaque_regions_truncated || regions.length > 4 ? ` (${regions.length}${result.opaque_regions_truncated ? "+" : ""} total)` : "";
  return `opaque_regions: ${samples}${suffix}`;
}

function evidenceLine(): string {
  return "evidence: candidate syntax/outline only; not resolved types, names, or compiler correctness.";
}

export function formatContextResult(result: any): string {
  const lines: string[] = [];
  lines.push(`code-outline context: ${result.path} (revision ${result.revision}, language ${result.language_id}, backend ${result.backend}, ${result.source_bytes} source bytes)`);
  lines.push(`status: ${statusText(result.status)}; diagnostics: ${diagnosticSummary(result)}; ${opaqueSummary(result)}`);
  lines.push(`declarations in file: ${result.declaration_count} (focused retrieval returns at most one declaration; use code_outline_outline for the full list)`);
  if (result.focus) {
    const focus = result.focus;
    const label = result.focus_selection === "first" ? "first declaration" : "focused declaration";
    lines.push(`${label}: ${focus.kind} ${focus.name} ${byteRange(focus.range)}; ${lineRange(focus.line_range)}; evidence ${focus.evidence}`);
    if (focus.signature_excerpt) {
      lines.push(`signature: ${oneLine(focus.signature_excerpt)}${focus.signature_truncated ? " [signature truncated]" : ""}`);
    }
  } else {
    lines.push(result.focus_selection === "none" ? "focus: no declaration encloses the requested offset" : "focus: none");
  }
  if (result.source) {
    const source = result.source;
    lines.push(`source ${byteRange(source.range)} ${lineRange(source.line_range)}:`);
    lines.push(String(source.text ?? ""));
    if (source.truncated) {
      lines.push(`[source truncated at byte ${source.range.end}; continue with source_start=${source.next_offset} or use native read]`);
    }
  } else {
    lines.push("source: none");
  }
  lines.push(evidenceLine());
  return lines.join("\n");
}

export function formatOutlineResult(result: any): string {
  const header: string[] = [];
  header.push(`code-outline outline: ${result.path} (revision ${result.revision}, language ${result.language_id}, backend ${result.backend}, ${result.source_bytes} source bytes)`);
  header.push(`status: ${statusText(result.status)}; diagnostics: ${diagnosticSummary(result)}; ${opaqueSummary(result)}`);
  header.push(`declarations: ${result.declarations?.length ?? 0} shown of ${result.declaration_count}${result.declarations_truncated ? " (truncated)" : ""}; evidence: candidate`);
  const lines = [...header];
  let used = header.join("\n").length;
  const declarations: any[] = Array.isArray(result.declarations) ? result.declarations : [];
  let shown = 0;
  for (const declaration of declarations) {
    const signature = declaration.signature_excerpt ? `; sig: ${oneLine(declaration.signature_excerpt)}${declaration.signature_truncated ? "…" : ""}` : "";
    const line = `- ${declaration.kind} ${declaration.name} ${byteRange(declaration.range)} ${lineRange(declaration.line_range)}${signature}`;
    if (used + line.length + 1 > OUTLINE_TEXT_LIMIT) break;
    lines.push(line);
    used += line.length + 1;
    shown++;
  }
  if (shown < declarations.length || result.declarations_truncated) {
    lines.push(`[outline truncated: ${shown} of ${result.declaration_count} declarations shown; use native read or code_outline_symbol_search for the rest]`);
  }
  lines.push(evidenceLine());
  return lines.join("\n");
}

export function formatSearchResult(result: any): string {
  const candidates: any[] = Array.isArray(result.candidates) ? result.candidates : [];
  const coverage = result.coverage ?? {};
  const header: string[] = [];
  header.push(`code-outline symbol search: "${result.query}" — ${candidates.length} candidate(s)${result.truncated ? " (truncated)" : ""}; evidence: unresolved declaration candidates, not resolved symbols`);
  header.push(`coverage: registered_files=${coverage.registered_files ?? "?"}, rejected_files=${coverage.rejected_files ?? "?"}, complete_for_registered_inputs=${Boolean(coverage.complete_for_registered_inputs)}${result.registration_truncated ? ", registration_truncated=true" : ""}`);
  if (result.truncated) header.push("search results truncated; narrow the exact declaration name or use native grep for text search");
  const lines = [...header];
  let used = header.join("\n").length;
  let shown = 0;
  for (const candidate of candidates) {
    const scope = Array.isArray(candidate.enclosing_scopes) && candidate.enclosing_scopes.length
      ? `; in ${candidate.enclosing_scopes.map((item: any) => item.name).join(" > ")}${candidate.scope_path_truncated ? "…" : ""}`
      : "";
    const signature = candidate.signature_excerpt ? `; sig: ${oneLine(candidate.signature_excerpt)}${candidate.signature_truncated ? "…" : ""}` : "";
    const line = `- ${candidate.kind} ${candidate.name} — ${candidate.path} ${byteRange(candidate.range)} ${lineRange(candidate.line_range)}; evidence ${candidate.evidence}${scope}${signature}`;
    if (used + line.length + 1 > SEARCH_TEXT_LIMIT) break;
    lines.push(line);
    used += line.length + 1;
    shown++;
  }
  if (candidates.length === 0) lines.push("- none found in the registered workspace index");
  else if (shown < candidates.length) {
    lines.push(`[search results truncated for display: ${shown} of ${candidates.length} candidates shown; narrow the name or use native grep]`);
  }
  return lines.join("\n");
}

export function formatVerifyResult(result: any): string {
  return `code-outline revision current: ${result.path} revision ${result.revision}`;
}

export function postEditFeedback(result: any): string | undefined {
  const feedback = result?.edit_feedback ?? {};
  const diagnosticItems: any[] = Array.isArray(feedback.diagnostic_delta?.items) ? feedback.diagnostic_delta.items : [];
  const actionableDiagnostics = diagnosticItems.filter((item) => item.kind !== "existing" || item.uncertain === true);
  const structuralChanges: any[] = Array.isArray(feedback.structural_delta?.changes) ? feedback.structural_delta.changes : [];
  const coverageUncertain = Boolean(feedback.diagnostic_delta?.coverage_uncertain || feedback.structural_delta?.coverage_uncertain);
  const status = statusText(result?.snapshot?.status);
  const statusNeedsAttention = !["complete", "outline_only"].includes(String(result?.snapshot?.status?.status));
  if (actionableDiagnostics.length === 0 && structuralChanges.length === 0 && !coverageUncertain && !statusNeedsAttention) {
    return undefined;
  }
  const counts = new Map<string, number>();
  for (const item of actionableDiagnostics) {
    const label = `${item.kind}${item.uncertain && item.kind !== "uncertain" ? "_uncertain" : ""}`;
    counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  const diagnosticSummary = [...counts].map(([kind, count]) => `${kind}=${count}`).join(", ") || "none";
  const samples = actionableDiagnostics
    .slice(0, 3)
    .map((item) => {
      const range = item.after?.range ?? item.before?.range;
      return `${item.kind}${item.uncertain ? "?" : ""}${range ? `@${byteRange(range)}` : ""}`;
    })
    .join("; ");
  const structural = structuralChanges
    .slice(0, 3)
    .map((item) => `${item.kind}:${oneLine(item.name, 40)}`)
    .join("; ") || "none";
  const action = coverageUncertain || statusNeedsAttention ? " Refresh context before relying on this file." : "";
  return `code-outline post-edit (syntax/outline only): revision ${result?.snapshot?.revision}; status=${status}; diagnostic changes: ${diagnosticSummary}${samples ? ` [${samples}]` : ""}; structural changes: ${structural}${feedback.structural_delta?.truncated ? " (truncated)" : ""}; coverage_uncertain=${coverageUncertain}.${action} Use compiler/tests for semantic verification.`.slice(0, 400);
}

const ContextParams = Type.Object({
  path: Type.String({ description: "Workspace-relative or absolute file path inside the current Git root." }),
  offset: Type.Optional(Type.Integer({ minimum: 0, description: "Optional UTF-8 byte offset; selects the smallest enclosing declaration and focuses its source." })),
  source_start: Type.Optional(Type.Integer({ minimum: 0, description: "Optional byte offset to request an explicit bounded source range instead of the focused declaration range." })),
  source_end: Type.Optional(Type.Integer({ minimum: 0, description: "Optional exclusive byte end for source_start; default is bounded by max_bytes." })),
  max_bytes: Type.Optional(Type.Integer({ minimum: 1, maximum: 4096, description: "Maximum source bytes returned (default 3072, max 4096). Use source_start to continue or native read for larger bodies." })),
});
const OutlineParams = Type.Object({
  path: Type.String({ description: "Workspace-relative or absolute file path inside the current Git root." }),
});
const SearchParams = Type.Object({ name: Type.String({ minLength: 1, maxLength: 512, description: "Exact declaration name to search." }) });
const VerifyParams = Type.Object({
  path: Type.String({ description: "Workspace-relative or absolute path previously inspected with code-outline." }),
  revision: Type.Optional(Type.Integer({ minimum: 1, description: "Revision returned by code_outline_context or code_outline_outline; defaults to the last revision seen in this Pi session." })),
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
    const changes = currentGitChanges(root);
    if (changes.changed.length + changes.deleted.length >= 1024) {
      throw new HelperError("workspace_refresh_incomplete", "Too many changed paths for a bounded refresh.");
    }
    if (changes.changed.length + changes.deleted.length > 0) await helper.request("sync_paths", changes);
  }

  function trackEvidence(sourcePath: string, result: any): void {
    if (Number.isInteger(result?.revision)) revisions.set(sourcePath, result.revision);
    if (Number.isInteger(result?.index_file_revision)) indexRevisions.set(sourcePath, result.index_file_revision);
    else if (Number.isInteger(result?.revision)) indexRevisions.delete(sourcePath);
    stalePaths.delete(sourcePath);
  }

  pi.registerTool({
    name: "code_outline_context",
    label: "Code outline focused context",
    description: "Focused syntax/outline context for one declaration or bounded source range in a file. Returns status, diagnostics, declaration byte and 1-based line range, signature, and at most 4096 bytes of source (default 3072). It does not list unrelated declarations; use code_outline_outline for the full declaration list, native read for large source bodies, and code_outline_symbol_search to discover names. Syntax only, not types/compiler correctness.",
    promptSnippet: "Use code_outline_context for exact byte/line range and bounded source of one declaration; use native read for larger source or grep for text search.",
    parameters: ContextParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        const sourcePath = relativePath(root, params.path);
        await ensureWorkspace(helper, root);
        const request: Record<string, unknown> = { path: sourcePath };
        for (const key of ["offset", "source_start", "source_end", "max_bytes"] as const) {
          if (params[key] !== undefined) request[key] = params[key];
        }
        const result = await helper.request("context", request, signal);
        trackEvidence(sourcePath, result);
        return { content: [{ type: "text", text: formatContextResult(result) }], details: { path: sourcePath, revision: result.revision } };
      } catch (error) {
        return { content: [{ type: "text", text: `code-outline context unavailable: ${safeError(error)}` }], isError: true };
      }
    },
  });

  pi.registerTool({
    name: "code_outline_outline",
    label: "Code outline file declarations",
    description: "Explicit file outline: lists declarations (name, kind, byte range, 1-based line range, signature) for one file, bounded to 32 items with explicit truncation. Use only when you need the file's declaration structure; it returns no source bodies. Use code_outline_context for focused source or native read/grep for source/text.",
    promptSnippet: "Use code_outline_outline only when you explicitly need a file's declaration list; use code_outline_context for focused source.",
    parameters: OutlineParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        const sourcePath = relativePath(root, params.path);
        await ensureWorkspace(helper, root);
        const result = await helper.request("outline", { path: sourcePath }, signal);
        trackEvidence(sourcePath, result);
        return { content: [{ type: "text", text: formatOutlineResult(result) }], details: { path: sourcePath, revision: result.revision, count: result.declaration_count } };
      } catch (error) {
        return { content: [{ type: "text", text: `code-outline outline unavailable: ${safeError(error)}` }], isError: true };
      }
    },
  });

  pi.registerTool({
    name: "code_outline_symbol_search",
    label: "Code outline symbol search",
    description: "Find exact declaration-name candidates in the registered workspace index. Returns name, kind, path, byte/line range, evidence, signature and enclosing scope, with coverage/truncation/ambiguity. Candidates are unresolved declarations, not resolved symbols. Use native grep for text or partial-name search; use code_outline_context on a candidate path for source.",
    promptSnippet: "Use code_outline_symbol_search for exact declaration names; use native grep for text search and code_outline_context for source.",
    parameters: SearchParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        await ensureWorkspace(helper, root);
        const result = await helper.request("search", { name: params.name }, signal);
        for (const candidate of result.candidates ?? []) {
          if (typeof candidate?.path === "string" && Number.isInteger(candidate.file_revision)) {
            indexRevisions.set(candidate.path, candidate.file_revision);
            stalePaths.delete(candidate.path);
          }
        }
        return { content: [{ type: "text", text: formatSearchResult(result) }], details: { name: params.name, count: result.candidates?.length ?? 0 } };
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
          return { content: [{ type: "text", text: formatVerifyResult(result) }], details: { path: sourcePath, revision } };
        }
        const fileRevision = indexRevisions.get(sourcePath);
        if (!fileRevision) throw new HelperError("stale_revision", "No current code-outline revision is known for this path.");
        const result = await helper.request("verify_index", { path: sourcePath, revision: fileRevision }, signal);
        return { content: [{ type: "text", text: formatVerifyResult(result) }], details: { path: sourcePath, revision } };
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
  pi.on("tool_result", async (event: ToolResultEvent, _ctx: ExtensionContext) => {
    if (event.toolName === "bash" || event.toolName === "powershell") {
      if (!event.isError) {
        for (const sourcePath of [...revisions.keys(), ...indexRevisions.keys()]) stalePaths.add(sourcePath);
        workspaceDirty = true;
      }
      return;
    }
    if ((event.toolName !== "edit" && event.toolName !== "write") || event.isError) return;
    const inputPath = event.input.path;
    if (typeof inputPath !== "string") return;
    try {
      const { client: helper, root } = await getClient(_ctx.cwd);
      const sourcePath = nativeToolPath(root, _ctx.cwd, inputPath);
      const result = await helper.request("sync", { path: sourcePath });
      revisions.set(sourcePath, result.snapshot.revision);
      stalePaths.delete(sourcePath);
      if (Number.isInteger(result.index_file_revision)) indexRevisions.set(sourcePath, result.index_file_revision);
      else indexRevisions.delete(sourcePath);
      const note = postEditFeedback(result);
      if (!note) return;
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
