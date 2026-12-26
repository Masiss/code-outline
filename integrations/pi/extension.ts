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
const MAX_BATCH_SYMBOLS = 8;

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
    timeout: 5000,
    maxBuffer: 16 * 1024 * 1024,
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
  const output = execFileSync("git", ["status", "--porcelain=v1", "-z", "--untracked-files=all"], {
    cwd: root,
    encoding: "utf8",
    timeout: 5000,
    maxBuffer: 16 * 1024 * 1024,
    windowsHide: true,
  });
  const result = parseGitStatus(output);
  const supported = (value: string) => SUPPORTED_EXTENSIONS.has(path.extname(value).toLowerCase());
  return {
    changed: result.changed.filter(supported),
    deleted: result.deleted.filter(supported),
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

function checkItems(checks: any): any[] {
  return Array.isArray(checks?.items) ? checks.items : [];
}

function checkSummary(checks: any, primaryPath: string | undefined, maxSamples = 3): string {
  const items = checkItems(checks);
  if (items.length === 0) return "";
  const counts = new Map<string, number>();
  for (const item of items) {
    const label = `${item.kind}${item.uncertain ? "?" : ""}`;
    counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  const groups = new Map<string, any[]>();
  for (const item of items) {
    const key = [item.kind, item.name, item.suggestion ?? "", item.related_path ?? "", item.range?.start ?? "", item.range?.end ?? "", item.uncertain ? 1 : 0].join("|");
    const list = groups.get(key) ?? [];
    list.push(item);
    groups.set(key, list);
  }
  const samples = [...groups.values()]
    .slice(0, maxSamples)
    .map((group) => {
      const item = group[0];
      const paths = [...new Set(group.map((entry: any) => entry.path).filter((path: any) => typeof path === "string" && path.length > 0))];
      const externalPaths = paths.filter((path: string) => path !== primaryPath);
      const pathPart = externalPaths.length ? `@${externalPaths.slice(0, 3).map((path: string) => oneLine(path, 22)).join(",")}` : "";
      const rangePart = pathPart ? "" : (item.range ? `@${byteRange(item.range)}` : "");
      const suggestion = item.suggestion && item.suggestion !== item.name ? `->${oneLine(item.suggestion, 24)}` : "";
      const fix = item.fix && typeof item.fix.replacement === "string" ? `=>${oneLine(item.fix.replacement, 24)}` : "";
      const related = item.related_path ? `->${oneLine(item.related_path, 22)}` : "";
      return `${item.kind}${item.uncertain ? "?" : ""}:${oneLine(item.name, 24)}${suggestion}${fix}${pathPart || rangePart}${related}`;
    })
    .join("; ");
  const suffix = checks?.truncated || groups.size > maxSamples ? " (truncated)" : "";
  return `checks: ${[...counts].map(([kind, count]) => `${kind}=${count}`).join(", ")} [${samples}]${suffix}`;
}

function formatContextResult(result: any, options: { showFileCount?: boolean } = {}): string {
  const lines: string[] = [];
  lines.push(`code-outline context: ${result.path} (revision ${result.revision}, language ${result.language_id}, backend ${result.backend}, ${result.source_bytes} source bytes)`);
  lines.push(`status: ${statusText(result.status)}; diagnostics: ${diagnosticSummary(result)}; ${opaqueSummary(result)}`);
  const contextChecks = checkSummary(result.checks, result.path);
  if (contextChecks) lines.push(contextChecks);
  if (options.showFileCount !== false) {
    lines.push(`declarations in file: ${result.declaration_count} (focused retrieval returns at most one declaration; use code_outline with outline=true for the full list)`);
  }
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

function formatOutlineResult(result: any): string {
  const header: string[] = [];
  header.push(`code-outline file outline: ${result.path} (revision ${result.revision}, language ${result.language_id}, backend ${result.backend}, ${result.source_bytes} source bytes)`);
  header.push(`status: ${statusText(result.status)}; diagnostics: ${diagnosticSummary(result)}; ${opaqueSummary(result)}`);
  const outlineChecks = checkSummary(result.checks, result.path);
  if (outlineChecks) header.push(outlineChecks);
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
    lines.push(`[outline truncated: ${shown} of ${result.declaration_count} declarations shown; use native read or code_outline with symbol for the rest]`);
  }
  lines.push(evidenceLine());
  return lines.join("\n");
}

function qualifiedLabel(candidate: any): string {
  if (candidate.qualified_match === "exact") return "; qualified=exact";
  if (candidate.qualified_match === "suffix") return "; qualified=suffix_candidate (outer scope omitted/truncated)";
  if (candidate.qualified_match === "bare_fallback") return "; qualified=bare_fallback (qualifier not matched or unsupported)";
  return "";
}

function candidateLine(candidate: any): string {
  const scope = Array.isArray(candidate.enclosing_scopes) && candidate.enclosing_scopes.length
    ? `; in ${candidate.enclosing_scopes.map((item: any) => item.name).join(" > ")}${candidate.scope_path_truncated ? "…" : ""}`
    : "";
  const signature = candidate.signature_excerpt ? `; sig: ${oneLine(candidate.signature_excerpt)}${candidate.signature_truncated ? "…" : ""}` : "";
  return `- ${candidate.kind} ${candidate.name} — ${candidate.path} ${byteRange(candidate.range)} ${lineRange(candidate.line_range)}; evidence ${candidate.evidence}${scope}${qualifiedLabel(candidate)}${signature}`;
}

function formatSearchResult(result: any, options: { symbol?: string; pathFilter?: string; includeSourceRequested?: boolean } = {}): string {
  const candidates: any[] = Array.isArray(result.candidates) ? result.candidates : [];
  const coverage = result.coverage ?? {};
  const query = options.symbol ?? result.query;
  const header: string[] = [];
  header.push(`code-outline symbol lookup: "${query}"${options.pathFilter ? ` in ${options.pathFilter}` : ""} — ${candidates.length} candidate(s)${result.truncated ? " (truncated)" : ""}; evidence: unresolved declaration candidates, not resolved symbols`);
  header.push(`coverage: registered_files=${coverage.registered_files ?? "?"}, rejected_files=${coverage.rejected_files ?? "?"}, complete_for_registered_inputs=${Boolean(coverage.complete_for_registered_inputs)}${result.registration_truncated ? ", registration_truncated=true" : ""}`);
  if (result.qualified?.requested) {
    const issue = result.qualified.syntax_issue ? `; syntax_issue=${result.qualified.syntax_issue}` : "";
    header.push(`qualified lookup: exact=${result.qualified.exact_candidates ?? 0}, suffix=${result.qualified.suffix_candidates ?? 0}, bare_fallback=${result.qualified.bare_fallback_candidates ?? 0}${issue}; declaration-chain candidates only, not resolved symbols`);
  }
  if (result.truncated) header.push("search results truncated; narrow the exact declaration name or use native grep for text search");
  const lines = [...header];
  let used = header.join("\n").length;
  let shown = 0;
  for (const candidate of candidates) {
    const line = candidateLine(candidate);
    if (used + line.length + 1 > SEARCH_TEXT_LIMIT) break;
    lines.push(line);
    used += line.length + 1;
    shown++;
  }
  if (candidates.length === 0) {
    if (result.qualified?.syntax_issue) {
      lines.push("- qualified syntax was not understood; use `Container::name` for Rust/C++ or `Container.name` for Python/JS/TS/Java/C#, or use native grep for text search");
    } else {
      lines.push("- none found in the registered workspace index; check the exact declaration name or use native grep for text/partial-name search");
    }
  } else if (shown < candidates.length) {
    lines.push(`[search results truncated for display: ${shown} of ${candidates.length} candidates shown; narrow the name or use native grep]`);
  } else if (candidates.length === 1 && candidates[0].qualified_match && candidates[0].qualified_match !== "exact") {
    lines.push("qualified candidate is suffix/fallback, not an exact container match; use path or the bare declaration name before relying on it or requesting source.");
  } else if (candidates.length === 1 && !options.includeSourceRequested) {
    lines.push(`next: call code_outline with symbol="${query}" and include_source=true to retrieve this declaration's bounded source in one call, or use native read with path/line range.`);
  } else if (candidates.length > 1) {
    lines.push("ambiguous: multiple candidates; specify path to disambiguate, or use native read/grep for targeted source inspection.");
  }
  return lines.join("\n");
}

function formatSymbolSourceResult(symbol: string, candidate: any, context: any): string {
  const scope = Array.isArray(candidate.enclosing_scopes) && candidate.enclosing_scopes.length
    ? `; in ${candidate.enclosing_scopes.map((item: any) => item.name).join(" > ")}${candidate.scope_path_truncated ? "…" : ""}`
    : "";
  const qualifier = candidate.qualified_match ? `; qualified=${candidate.qualified_match}` : "";
  const prefix = `code-outline symbol "${symbol}" — 1 unique candidate (unresolved declaration candidate)${scope}${qualifier}`;
  return `${prefix}\n${formatContextResult(context, { showFileCount: false })}`;
}

function formatBatchSearch(entries: Array<{ name: string; result?: any; error?: string }>): string {
  const header = `code-outline batch symbol lookup: ${entries.length} name(s); evidence: unresolved declaration candidates, not resolved symbols; metadata/signatures only (no source bodies)`;
  const lines: string[] = [header];
  let used = header.length;
  let shown = 0;
  for (const entry of entries) {
    const block: string[] = [];
    if (entry.error) {
      block.push(`- "${entry.name}": unavailable (${entry.error})`);
    } else {
      const candidates: any[] = Array.isArray(entry.result?.candidates) ? entry.result.candidates : [];
      const truncated = entry.result?.truncated ? " (truncated)" : "";
      if (entry.result?.qualified?.syntax_issue) {
        block.push(`- "${entry.name}": invalid qualified syntax (${entry.result.qualified.syntax_issue})`);
      } else if (candidates.length === 0) {
        block.push(`- "${entry.name}": not found in registered workspace${truncated}`);
      } else if (candidates.length === 1) {
        block.push(`- "${entry.name}": 1 candidate: ${candidateLine(candidates[0]).slice(2)}`);
      } else {
        block.push(`- "${entry.name}": ambiguous — ${candidates.length} candidate(s)${truncated}; specify path or use native grep:`);
        for (const candidate of candidates.slice(0, 4)) block.push(`  ${candidateLine(candidate)}`);
        if (candidates.length > 4) block.push(`  … ${candidates.length - 4} more candidate(s); use path to disambiguate`);
      }
    }
    const text = block.join("\n");
    if (used + text.length + 1 > SEARCH_TEXT_LIMIT) {
      lines.push(`[batch display truncated: ${shown} of ${entries.length} names shown; request fewer symbols or use native grep]`);
      break;
    }
    lines.push(text);
    used += text.length + 1;
    shown++;
  }
  return lines.join("\n");
}

export function postEditFeedback(result: any): string | undefined {
  const feedback = result?.edit_feedback ?? {};
  const diagnosticItems: any[] = Array.isArray(feedback.diagnostic_delta?.items) ? feedback.diagnostic_delta.items : [];
  const actionableDiagnostics = diagnosticItems.filter((item) => item.kind !== "existing" || item.uncertain === true);
  const structuralChanges: any[] = Array.isArray(feedback.structural_delta?.changes) ? feedback.structural_delta.changes : [];
  const relationship = feedback.relationship_delta ?? {};
  const checkReport = feedback.checks ?? {};
  const checkFindings = checkItems(checkReport);
  const relationshipChanges: any[] = Array.isArray(relationship.changes) ? relationship.changes : [];
  const affectedUsages: any[] = Array.isArray(relationship.affected_usages) ? relationship.affected_usages : [];
  const crossFileUsages: any[] = Array.isArray(relationship.cross_file_affected) ? relationship.cross_file_affected : [];
  const relationshipRelevant = affectedUsages.length > 0
    || crossFileUsages.length > 0
    || relationshipChanges.some((item: any) => item.kind === "renamed"
      || item.kind === "ambiguous"
      || item.kind === "import_changed"
      || item.kind === "export_changed");
  const coverageUncertain = Boolean(
    feedback.diagnostic_delta?.coverage_uncertain ||
    feedback.structural_delta?.coverage_uncertain ||
    relationship.coverage_uncertain,
  );
  const status = statusText(result?.snapshot?.status);
  const statusNeedsAttention = !["complete", "outline_only"].includes(String(result?.snapshot?.status?.status));
  if (actionableDiagnostics.length === 0 && structuralChanges.length === 0 && !coverageUncertain && !statusNeedsAttention && !relationshipRelevant && checkFindings.length === 0) {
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
  const distinctCrossFiles = crossFileUsages.filter(
    (item: any, index: number, all: any[]) => all.findIndex((other: any) => other.path === item.path) === index,
  );
  const shownCrossFiles = distinctCrossFiles.slice(0, 2);
  const evidenceTag = (item: any) => item.evidence === "imported_candidate" ? "[imported_candidate]" : "";
  const crossEntry = (item: any) => `${oneLine(item.name, 24)}@${item.range?.start ?? "?"}${evidenceTag(item)}`;
  const crossFileSummary = crossFileUsages.length
    ? `; cross_file_candidates=${crossFileUsages.length}${` [${shownCrossFiles.map((item: any) => {
      const alias = crossFileUsages.find((other: any) => other.path === item.path && other.name !== item.name);
      return `${oneLine(item.path, 28)}:${crossEntry(item)}${alias ? `+${crossEntry(alias)}` : ""}`;
    }).join("; ")}]`}${relationship.cross_file_truncated || distinctCrossFiles.length > shownCrossFiles.length ? " (truncated)" : ""}`
    : "";
  const relationshipSummary = relationshipRelevant
    ? `; relationship: ${relationshipChanges.slice(0, 2).map((item: any) => `${item.kind}:${oneLine(item.name, 32)}${item.new_name ? `->${oneLine(item.new_name, 32)}` : ""}`).join(", ") || "none"}; affected_usage_candidates=${affectedUsages.length}${affectedUsages.length ? ` [${affectedUsages.slice(0, 2).map((item: any) => `${oneLine(item.name, 28)}@${item.range?.start ?? "?"}${evidenceTag(item)}`).join("; ")}]` : ""}${relationship.affected_truncated ? " (truncated)" : ""}${crossFileSummary} (lexical)` : "";
  const checksSummary = checkFindings.length ? `; ${checkSummary(checkReport, typeof result?.path === "string" ? result.path : undefined)}` : "";
  const action = coverageUncertain || statusNeedsAttention ? " Refresh context before relying on this file." : "";
  return `code-outline post-edit (syntax/outline + live checks): revision ${result?.snapshot?.revision}; status=${status}; diagnostic changes: ${diagnosticSummary}${samples ? ` [${samples}]` : ""}; structural changes: ${structural}${feedback.structural_delta?.truncated ? " (truncated)" : ""}${checksSummary}; coverage_uncertain=${coverageUncertain}.${relationshipSummary}${action} Use compiler/tests for full semantics.`.slice(0, 400);
}

/**
 * Deterministic, transparent request-level gate for structural lookup.
 *
 * The tool is registered inactive. It is activated for the current session when
 * the user's prompt asks for code structure, a declaration/signature, or an
 * exact source span. Native-only tasks keep the native tool set and pay no
 * code_outline schema or prompt overhead. Activation is sticky within the
 * session so multi-turn structural work keeps the capability; native tools
 * remain available and are the fallback when this gate does not fire.
 */
export function shouldActivateStructuralLookup(prompt: string): boolean {
  const text = prompt.replace(/\s+/g, " ").trim();
  if (!text) return false;
  const structuralNoun = /\b(?:declarations?|symbols?|signatures?|outlines?|syntax tree|\bast\b|enclosing (?:declaration|scope|block)|scope path)\b/i;
  const spanRequest = /\b(?:byte|line|source)\s+(?:range|ranges|span|spans|offset|offsets)\b|\b(?:start|end)\s+(?:line|byte)\b/i;
  const locationRequest = /\b(?:locate|find|show|list|identify|report|where(?:'s| is| are)?|defined|declared|definition|declaration|implementation)\b/i;
  const codeEntity = /\b(?:function|method|fn|struct|enum|trait|class|interface|module|type|constant|const)\b/i;
  // `::` paths and CamelCase/Type.member selectors are code symbols; plain
  // lowercase `file.ext` tokens are not treated as qualified symbols.
  const qualifiedSymbol = /\b[A-Za-z_][A-Za-z0-9_]*::[A-Za-z_][A-Za-z0-9_]*\b|\b[A-Z][A-Za-z0-9_]*\.[A-Za-z_][A-Za-z0-9_]*\b/;
  const navVerb = /\b(?:locate|find|show|list|identify|report|where(?:'s| is| are)?|defined|declared|explain)\b/i;
  if (structuralNoun.test(text)) return true;
  if (spanRequest.test(text) && (locationRequest.test(text) || codeEntity.test(text) || qualifiedSymbol.test(text))) return true;
  if (qualifiedSymbol.test(text) && navVerb.test(text) && /\b(?:range|line|byte|offset|implementation|declaration|definition|signature)\b/i.test(text)) return true;
  if (locationRequest.test(text) && codeEntity.test(text) && /\b(?:range|line|byte|offset|signature|declaration|definition)\b/i.test(text)) return true;
  return false;
}

const CodeOutlineParams = Type.Object({
  symbol: Type.Optional(Type.String({ minLength: 1, description: "Exact declaration name." })),
  symbols: Type.Optional(Type.Array(Type.String({ minLength: 1 }), { minItems: 1, maxItems: MAX_BATCH_SYMBOLS, description: "Up to 8 exact names (metadata only)." })),
  path: Type.Optional(Type.String({ description: "File path (filter or target)." })),
  offset: Type.Optional(Type.Integer({ minimum: 0, description: "Byte offset; selects enclosing declaration and source." })),
  source_start: Type.Optional(Type.Integer({ minimum: 0, description: "Explicit source range start byte." })),
  include_source: Type.Optional(Type.Boolean({ description: "Single symbol: include bounded source (default false)." })),
  outline: Type.Optional(Type.Boolean({ description: "With path: declaration list only (default false)." })),
  max_bytes: Type.Optional(Type.Integer({ minimum: 1, maximum: 4096, description: "Source byte cap (default 3072, max 4096)." })),
});

export function registerCodeOutline(pi: ExtensionAPI): void {
  let client: HelperClient | undefined;
  let activeRoot: string | undefined;
  let workspaceIndexed = false;
  let workspaceDirty = false;
  const revisions = new Map<string, number>();
  const indexRevisions = new Map<string, number>();
  let policyActivated = false;
  let structuralLeaseRemaining = 0;

  async function getClient(cwd: string): Promise<{ client: HelperClient; root: string }> {
    const root = repositoryRoot(cwd);
    if (client && activeRoot !== root) {
      await client.close();
      client = undefined;
      workspaceIndexed = false;
      revisions.clear();
      indexRevisions.clear();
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

  async function registerPathRange(helper: HelperClient, paths: string[], start: number, end: number): Promise<void> {
    if (start >= end) return;
    const size = Math.min(512, end - start);
    const batch = paths.slice(start, start + size);
    const result = await helper.request("register_paths", { paths: batch });
    if (result?.registration_truncated) {
      if (size === 1) {
        throw new HelperError(
          "workspace_index_incomplete",
          "A workspace source file exceeded the scale index limit or file cap.",
        );
      }
      const mid = start + Math.floor(size / 2);
      await registerPathRange(helper, paths, start, mid);
      await registerPathRange(helper, paths, mid, start + size);
      return;
    }
    if (
      Number.isInteger(result?.processed) &&
      Number.isInteger(result?.indexed) &&
      result.indexed < result.processed
    ) {
      throw new HelperError(
        "workspace_index_incomplete",
        "A workspace source file was rejected by the scale index; coverage is incomplete.",
      );
    }
    if (size < end - start) await registerPathRange(helper, paths, start + size, end);
  }

  async function syncChangeRange(
    helper: HelperClient,
    changed: string[],
    deleted: string[],
    start: number,
    end: number,
  ): Promise<void> {
    if (start >= end) return;
    const size = Math.min(512, end - start);
    const result = await helper.request("sync_paths", {
      changed: changed.slice(start, start + size),
      deleted: deleted.slice(start, start + size),
    });
    if (result?.refresh?.truncated) {
      if (size === 1) {
        throw new HelperError("workspace_refresh_incomplete", "A changed source file exceeded the scale refresh batch.");
      }
      const mid = start + Math.floor(size / 2);
      await syncChangeRange(helper, changed, deleted, start, mid);
      await syncChangeRange(helper, changed, deleted, mid, start + size);
      return;
    }
    if (size < end - start) await syncChangeRange(helper, changed, deleted, start + size, end);
  }

  async function ensureWorkspace(helper: HelperClient, root: string): Promise<void> {
    await invalidateDirtyWorkspace(helper);
    if (!workspaceIndexed) {
      const paths = gitSourceFiles(root);
      await registerPathRange(helper, paths, 0, paths.length);
      workspaceIndexed = true;
    }
    const changes = currentGitChanges(root);
    const count = Math.max(changes.changed.length, changes.deleted.length);
    if (count > 0) await syncChangeRange(helper, changes.changed, changes.deleted, 0, count);
  }

  function trackDocumentEvidence(sourcePath: string, result: any): void {
    if (Number.isInteger(result?.revision)) revisions.set(sourcePath, result.revision);
    if (Number.isInteger(result?.index_file_revision)) indexRevisions.set(sourcePath, result.index_file_revision);
    else if (Number.isInteger(result?.revision)) indexRevisions.delete(sourcePath);
  }

  function trackSearchCandidates(result: any): void {
    for (const candidate of result?.candidates ?? []) {
      if (typeof candidate?.path === "string" && Number.isInteger(candidate.file_revision)) {
        indexRevisions.set(candidate.path, candidate.file_revision);
      }
    }
  }

  pi.registerTool({
    name: "code_outline",
    label: "Code outline structured lookup",
    defaultActive: false,
    description: "Structural lookup: exact declarations (symbol/symbols; unresolved candidates; include_source=true adds one unambiguous match's bounded source), focused source (path+offset/source_start), or explicit file outline (path+outline=true). Returns exact byte and 1-based line ranges, signature, status/diagnostics, bounded live checks (missing imports/exports, possible typos, duplicate declarations), revision and source. Use native grep for text, native read for large files, compiler/LSP/tests for semantics.",
    promptSnippet: "Use code_outline for exact declarations/ranges and bounded source; native grep/read suit text and large files.",
    parameters: CodeOutlineParams,
    executionMode: "sequential",
    async execute(_id, params, signal, _update, ctx) {
      try {
        const { client: helper, root } = await getClient(ctx.cwd);
        const hasSymbol = params.symbol !== undefined;
        const hasSymbols = params.symbols !== undefined;
        if (hasSymbol && hasSymbols) throw new HelperError("invalid_request", "provide symbol or symbols, not both");
        if (hasSymbols) {
          if (params.outline || params.include_source || params.offset !== undefined || params.source_start !== undefined) {
            throw new HelperError("invalid_request", "symbols batch supports only optional path filtering; use symbol once for include_source");
          }
          if (params.symbols.length > MAX_BATCH_SYMBOLS) {
            throw new HelperError("invalid_request", `symbols batch is limited to ${MAX_BATCH_SYMBOLS} names`);
          }
          await ensureWorkspace(helper, root);
          const pathFilter = params.path ? relativePath(root, params.path) : undefined;
          const entries: Array<{ name: string; result?: any; error?: string }> = [];
          for (const name of params.symbols) {
            try {
              const searchRequest: Record<string, unknown> = { name };
              if (pathFilter) searchRequest.path = pathFilter;
              const result = await helper.request("search", searchRequest, signal);
              trackSearchCandidates(result);
              entries.push({ name, result });
            } catch (error) {
              entries.push({ name, error: safeError(error) });
            }
          }
          return { content: [{ type: "text", text: formatBatchSearch(entries) }], details: { count: entries.length } };
        }
        if (hasSymbol) {
          if (params.outline || params.offset !== undefined || params.source_start !== undefined) {
            throw new HelperError("invalid_request", "symbol lookup cannot be combined with outline, offset, or source_start");
          }
          await ensureWorkspace(helper, root);
          const pathFilter = params.path ? relativePath(root, params.path) : undefined;
          const searchRequest: Record<string, unknown> = { name: params.symbol };
          if (pathFilter) searchRequest.path = pathFilter;
          const searchResult = await helper.request("search", searchRequest, signal);
          trackSearchCandidates(searchResult);
          const candidates = searchResult.candidates ?? [];
          const exactForSource = !searchResult.qualified?.requested || candidates[0]?.qualified_match === "exact";
          if (params.include_source && candidates.length === 1 && exactForSource) {
            const candidate = candidates[0];
            const request: Record<string, unknown> = { path: candidate.path, offset: candidate.range.start };
            if (params.max_bytes !== undefined) request.max_bytes = params.max_bytes;
            const context = await helper.request("context", request, signal);
            trackDocumentEvidence(candidate.path, context);
            if (
              context.focus?.name !== candidate.name ||
              context.focus?.range?.start !== candidate.range.start ||
              context.focus?.range?.end !== candidate.range.end
            ) {
              throw new HelperError("stale_candidate", "Source changed between symbol lookup and retrieval; retry code_outline.");
            }
            return {
              content: [{ type: "text", text: formatSymbolSourceResult(params.symbol, candidate, context) }],
              details: { symbol: params.symbol, path: candidate.path, revision: context.revision },
            };
          }
          return {
            content: [{ type: "text", text: formatSearchResult(searchResult, { symbol: params.symbol, pathFilter, includeSourceRequested: Boolean(params.include_source) }) }],
            details: { symbol: params.symbol, count: candidates.length },
          };
        }
        if (!params.path) throw new HelperError("invalid_request", "provide symbol, symbols, or path");
        const sourcePath = relativePath(root, params.path);
        await ensureWorkspace(helper, root);
        if (params.outline) {
          if (params.include_source || params.offset !== undefined || params.source_start !== undefined) {
            throw new HelperError("invalid_request", "outline cannot be combined with source parameters");
          }
          const result = await helper.request("outline", { path: sourcePath }, signal);
          trackDocumentEvidence(sourcePath, result);
          return {
            content: [{ type: "text", text: formatOutlineResult(result) }],
            details: { path: sourcePath, revision: result.revision, count: result.declaration_count },
          };
        }
        const request: Record<string, unknown> = { path: sourcePath };
        for (const key of ["offset", "source_start", "max_bytes"] as const) {
          if (params[key] !== undefined) request[key] = params[key];
        }
        const result = await helper.request("context", request, signal);
        trackDocumentEvidence(sourcePath, result);
        return {
          content: [{ type: "text", text: formatContextResult(result) }],
          details: { path: sourcePath, revision: result.revision },
        };
      } catch (error) {
        return { content: [{ type: "text", text: `code-outline unavailable: ${safeError(error)}` }], isError: true };
      }
    },
  });

  pi.on("before_agent_start", (event) => {
    // Only user-run boundaries advance the activation lease. Assistant/tool
    // continuation turns and extension-injected custom messages do not.
    if (event?.messageType === "custom") return;
    const active = typeof pi.getActiveTools === "function" ? pi.getActiveTools() : [];
    if (shouldActivateStructuralLookup(String(event?.prompt ?? ""))) {
      structuralLeaseRemaining = 1;
      if (!active.includes("code_outline") && typeof pi.setActiveTools === "function") {
        pi.setActiveTools([...active, "code_outline"]);
        policyActivated = true;
      }
      return;
    }
    // Explicit user opt-in is never removed: only tools added by this policy
    // are eligible for lease expiration.
    if (!policyActivated) return;
    if (structuralLeaseRemaining > 0) {
      structuralLeaseRemaining--;
      return;
    }
    if (active.includes("code_outline") && typeof pi.setActiveTools === "function") {
      pi.setActiveTools(active.filter((name) => name !== "code_outline"));
    }
    policyActivated = false;
  });
  pi.on("session_start", () => {
    policyActivated = false;
    structuralLeaseRemaining = 0;
    revisions.clear();
    indexRevisions.clear();
    workspaceIndexed = false;
    workspaceDirty = false;
  });
  pi.on("session_before_switch", async () => {
    policyActivated = false;
    structuralLeaseRemaining = 0;
    await client?.close();
    client = undefined;
    activeRoot = undefined;
    workspaceIndexed = false;
    workspaceDirty = false;
    revisions.clear();
    indexRevisions.clear();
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
    }
    let sourcePath: string;
    try {
      sourcePath = nativeToolPath(root, ctx.cwd, inputPath);
    } catch {
      return;
    }
    const revision = revisions.get(sourcePath);
    const fileRevision = indexRevisions.get(sourcePath);
    if (revision === undefined && fileRevision === undefined) {
      // Live M17 feedback: capture the pre-edit source lazily on the first
      // native edit so the helper can compare before/after relationship facts.
      // Native read/grep still never starts the helper; failure to capture
      // must never block an untracked edit.
      try {
        const { client: helper, root: helperRoot } = await getClient(ctx.cwd);
        await ensureWorkspace(helper, helperRoot);
        const before = await helper.request("context", { path: sourcePath });
        trackDocumentEvidence(sourcePath, before);
      } catch {}
      return;
    }
    try {
      const { client: helper } = await getClient(ctx.cwd);
      if (revision !== undefined) await helper.request("verify", { path: sourcePath, revision });
      if (fileRevision !== undefined) await helper.request("verify_index", { path: sourcePath, revision: fileRevision });
    } catch (error) {
      const code = error instanceof HelperError ? error.code : "";
      if (code === "stale_revision" || code === "stale_candidate" || code === "not_found") {
        return {
          block: true,
          reason: `code-outline blocked this edit because tracked source evidence no longer matches disk (${safeError(error)}). Refresh code_outline for this path before retrying.`,
        };
      }
      // Helper absence/unavailability is not evidence that source changed.
      return;
    }
  });
  pi.on("tool_result", async (event: ToolResultEvent, _ctx: ExtensionContext) => {
    if (event.toolName === "bash" || event.toolName === "powershell") {
      if (!event.isError) workspaceDirty = true;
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
    policyActivated = false;
    structuralLeaseRemaining = 0;
    await client?.close();
    client = undefined;
    activeRoot = undefined;
    revisions.clear();
    indexRevisions.clear();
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
