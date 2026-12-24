# Application integration and Pi adapter direction

Status: living application-integration contract and evidence note. M14's
opt-in runtime/workspace layer and M15's separate Pi adapter are complete in
their frozen scopes; M16 remains partial. See `M15-M16-SCOPE.md` for exact
dispositions and `PI-INTEGRATION.md` for the shipped adapter. Subsequent M13
readiness sections are historical audits and pre-M14 design notes, superseded
where they conflict with implementation.


## Current M14 application layer (2026-12-23)

M14 delivers an opt-in Rust application boundary, not a Pi extension or LSP.
The public API is `code_outline::application`, enabled with `application`
(which implies `outline`); `application-serde` independently enables
serialization, and neither feature changes defaults. `ApplicationRuntime`
owns application document IDs/revisions and bounded active sessions, forwards
incremental edits/replacements to the existing core or explicitly labeled
legacy-outline fallback, and returns compact DTOs carrying the current application revision,
structural-query captures and diagnostic/structural deltas. Under `analysis`,
`RevisionedAnalysis` passes the existing JS/TS analyzer through without
reinterpreting or duplicating its facts.

`WorkspaceIndex` explicitly registers normalized relative paths and source.
It indexes bounded declaration candidates for all 11 languages and does not
retain source, trees or incremental sessions. It does not discover files, watch
the filesystem, resolve imports or cross-file bindings, or claim a candidate is
resolved. A successful coverage flag applies only to explicitly registered
inputs, never to the entire filesystem workspace. Source mismatch protection
uses a fast 64-bit FNV-1a fingerprint plus byte length, not a cryptographic
identity; callers needing adversarial collision resistance must verify source
externally. Context retrieval revalidates the complete candidate DTO against
the current canonical index record, so caller-mutated public fields cannot
upgrade evidence or change the reported declaration. The caller owns file
discovery, symlink and actual root-boundary policy.

Mixed Vue/Svelte diagnostic and query mapping reuses `engine::mixed` source
maps behind `application,grammar-dev`; opaque template/style regions remain
coverage limitations, not syntax-error claims. This helper is a one-shot
mapping path, not an incremental embedded-session manager. The M14 library API contains no Pi-specific logic, background service,
persistent database, LSP protocol, semantic resolver, type inference, or
compiler fallback implementation. The opt-in M15 Pi adapter lives outside the
library under `integrations/pi`; it consumes these application APIs without
changing the library's feature defaults.

Default runtime caps are eight active documents, 4 MiB total live document
source, 1 MiB per source, and the explicit core parse budget (5M steps, 250K
tokens, 250K nodes, 128 diagnostics, depth 128, 4 MiB inspected bytes, 10K
recovery attempts, 8 GLR branches). Workspace caps are 256 registered files,
256-byte normalized paths, 1 MiB per file, 50,000 declarations, 512-byte
names, 16 MiB estimated retained logical bytes, 32 lookup candidates, 256-byte
source excerpts, and 32 scope frames. The workspace retained-byte counter is
logical accounting, not allocator accounting or physical RSS. The corrected
final release probe indexed 148 files / 2,374,855 source bytes / 5,629
declarations; cold index took 91.640 ms, lookup p95 was 1.711 µs, and 1 KiB
edit p95 was 8.669 µs. Its 32-candidate serialized response was 9,278 bytes.
Five `/proc` samples recorded max RSS/`VmHWM` 6,996 KiB and max sampled PSS
5,112 KiB, with 0 swap; no allocator-byte instrumentation was present. These
are bounded local measurements, not an LSP comparison or a claim of lower
physical memory. Two earlier process runs on superseded binaries are preserved
and excluded; exactly one post-correction run qualifies the final source. The
full gate results and limitations are in [`M14-SCOPE.md`](M14-SCOPE.md) and
[`QUALIFICATION.md`](QUALIFICATION.md).

## M15 Pi adapter boundary

The Pi extension and its Rust JSONL helper are a separate, explicit integration,
not part of `ApplicationRuntime` or `WorkspaceIndex`. The default application
route remains JS/TS/Python Core with Rust and the other languages using the
legacy outline backend. Under `grammar-dev` only, the runtime also routes Rust
to the generated Rust Core frontend; other fallback routes are unchanged. See
[PI-INTEGRATION.md](PI-INTEGRATION.md) for installation and capabilities, and
[M15-M16-SCOPE.md](M15-M16-SCOPE.md) for qualification state and limitations.

## Available engine path

Applications should use the stabilized engine API under `src/engine/` for
incremental code intelligence:

1. Resolve a language frontend through `registry::find(id)` or
   `registry::frontend_for_language(Language)` (all 11 languages are mapped
   when `grammar-dev` is enabled; the default build maps JavaScript, Python and
   TypeScript).
2. Choose a `ParsePlan` (`FullSyntax`, `Surface`, `Outline`) and explicit
   `ParseLimits`; treat resource errors as caller-visible failures.
3. For mixed-language components (Vue/Svelte), use
   `engine::mixed::parse_mixed` to obtain document structure, embedded regions,
   per-region `CoreParseResult` + `SourceMap`, and unsupported descriptors.
4. Route structural questions:
   - `MixedDocument::query_document` queries document-level structure
     (`<template>`, `<script>`, `<style>` nodes).
   - `MixedDocument::query_embedded` runs an embedded language query and maps
     captures back to original source spans via `original_span`.
   - `map_selected_span` translates a selected embedded span to the original
     document span before editing or slicing source.
5. For live buffers, use `IncrementalSession` and apply `Edit` values; compare
   structural dumps with fresh parsing when testing adapter behavior.

## Boundaries for a first Pi adapter

- Keep the adapter thin: snapshot/selection extraction, plan/limits selection,
  query composition and result formatting; syntax/recovery semantics stay in
  the engine.
- Prefer bounded queries and explicit parse limits; do not start a system-wide
  always-on language server or daemon. A separately authorized M15 may test a
  supervised helper whose lifetime is limited to the active Pi session.
- Surface `ParseStatus` and diagnostics honestly; do not present subset
  frontends or opaque template/style regions as fully parsed languages.
- Treat `mcp`/tool integration as transport outside this crate; the engine has
  no dependency on Pi or MCP.

## Recommended first Pi adapter slice (M15; not authorized by M14)

Start with a Pi-session-scoped supervised helper over private stdio, not a
system-wide service or an LSP protocol. The Pi extension owns file discovery
and sends explicit open/change/close and workspace upsert/remove messages to
one bounded runtime/index per project session. Carry document/file revisions
on every request; serialize messages and reject stale replies. Return compact
snapshots, diagnostics/deltas, bounded declaration candidates/context, explicit
coverage and truncation, and Unsupported/OutlineOnly status without promoting
syntax candidates to semantic resolution. Scope an initial vertical slice to
lifecycle plus edit/query/context; leave full workspace crawling, persistence,
background watchers, compiler semantics and network listeners out. Measure
startup, request latency, process memory, shutdown and stale-event behavior on
real Pi workloads before considering a Node native binding or another packaging
model. This is a recommendation only; M15 requires separate authorization.

## M13-A application readiness audit (2026-12-23; M13-A COMPLETE in bounded Core Improvement scope)

Scope: assessment only; no Pi-specific logic, workspace database, full resolver
or semantic analyzer was added. Classification reflects public engine APIs and
frozen evidence as of `f406298` + accepted M13 H1 (closeout tag `m13-core-evolution-qualified`).

| Capability | Status | Evidence / concrete gap |
|---|---|---|
| Open document | Existing and usable | `Engine::parse`/`open_session`, `IncrementalSession::open`, `engine::mixed::parse_mixed` for Vue/Svelte. |
| Incremental document update | Existing and usable (single language) | `IncrementalSession::apply_edit` validates edits, preserves old snapshots, returns new `CoreParseResult`, revision increments. H1 improves small-edit latency 20–32% on generated JS/Python/Go. |
| Mixed-language incremental update | Missing / requires layer | `parse_mixed` is one-shot over a `&str`; `IncrementalSession` has no embedded-region session wrapper, so live Vue/Svelte edits require re-running document + embedded parse and cannot reuse embedded script sessions. M14 candidate. |
| Close / release document | Existing and usable (manual) | Dropping `IncrementalSession`/`DocumentSnapshot` releases trees, lexer checkpoints and parser state; M13 13-session lifecycle probe returns to artifact baseline with 0 leak bytes. `reset_incremental_state()` drops parser checkpoints only; no API to drop lexer checkpoints while keeping a live session (close/reopen is the current path). |
| Diagnostics | Existing and usable | Public `CoreDiagnostic { kind, span }`, `ParseStatus`, `diagnostics()`; spans are source/selected-document coordinates and must be mapped through `source_map` for embedded/selected ranges. No message text or richer diagnostic payload. |
| Structural outline | Existing and usable (tree/query), no unified DTO | `ParsePlan::Outline` + typed/text queries or `SyntaxFact`; legacy `parse_outline` is range-only and not unified across all 11 engine frontends. Application must format its own compact outline. |
| Structural queries | Existing and usable | Typed `SyntaxQuery` and compiled `CompiledQuery` with `QueryLimits` + optional range; query allocates `Capture` names/spans per match. |
| Embedded-region queries | Existing and usable (one-shot) | `MixedDocument::query_embedded` returns `RoutedCapture` with original spans; `query_document` queries component structure; unsupported regions are explicit. No incremental mixed query cache. |
| Source-range translation | Existing and usable | `SourceMap`/`SourceSegment`, `map_selected_span`, `RoutedCapture.original_span`; application must call it explicitly for embedded diagnostics/selections (diagnostics are not auto-routed). |
| Explicit unsupported syntax | Existing and usable | `ParseStatus::Partial(reason)`, `OpaqueRegion` descriptors, `EmbeddedParse.unsupported`, `ParsePlan::FullSyntax` opaque-token downgrade. Cannot be mistaken for Complete; do not infer semantics from unsupported regions. |
| Resource budgets | Existing and usable | `ParseLimits` on parse/session/mixed; `WorkCounters`, `ParseStatus::ResourceExceeded`, explicit `SourceTooLarge`/edit validation errors; limit checks are per parse/session and propagated to embedded region parses. |
| Compact result serialization | Missing | Engine result/diagnostic/query types intentionally do not derive Serde in the default build (Serde is optional under `analysis`); application adapter must own a versioned DTO/JSON conversion. M14 candidate for adapter-facing schema. |
| Stale document detection | Existing (immutable snapshot semantics) / no workspace layer | `DocumentSnapshot` carries `revision`, `source` Arc and matching tree; old snapshots remain valid for their source by design. No workspace file watch/version or stale path cache; application must track file identity/edits. |
| Semantic analysis / LSP replacement | Missing by design | Syntax-only engine: no resolver/type/CFG/rename; requires compiler/LSP fallback or M14+ semantic layer. |
| Deep frontend completeness | Requires frontend depth | Subset frontends and Vue/Svelte template/style opaque regions are explicit; do not use current results as full-language/semantic truth. |

### M14 preparation priorities (recommended, not authorized here)

1. Application DTO/serialization contract (outline, diagnostics, captures,
   unsupported regions, source maps) without pulling Serde into the default
   parser core.
2. Mixed-language incremental session (embedded-region invalidation/reuse)
   and automatic diagnostic span mapping.
3. Optional session resource trimming API (drop lex checkpoints while keeping
   tree/source) for long-lived agent documents, guided by M13 retained-byte
   evidence.
4. Compact outline/facts query recipes and Pi adapter lifecycle benchmarks on
   the existing API before adding any workspace/semantic layer.


## M13-B application-facing delta (technically qualified; owner-approved scope exception)

H3 changes the pre-1.0 lexical checkpoint surface: direct
`LexCheckpoint.byte_offset` access is replaced by the checked
`LexDocument::checkpoint_byte_offset(index)` accessor. An adapter should use
that accessor and keep offsets coupled to the matching lossless token stream;
it should not persist a parallel offset vector. H4 adds one Go syntax capability
without changing the 11-language registry or defaults. H5 adds source rule
context to unresolved grammar diagnostics. These candidate changes do not close
the previously recorded adapter gaps: no versioned result DTO, mixed-language
incremental session, or automatic embedded-diagnostic mapping was added. No
workspace database, Pi dependency, or always-on service was introduced. M13-B
is technically qualified with the explicit H4 scope exception; it does not
close these application-adapter gaps or claim unqualified campaign compliance.


## M17 standalone live relationship API (application feature)

`code_outline::application::{relationship_snapshot, relationship_delta,
RelationshipWorkspace}` provides shared, Pi-independent relationship facts and
change-impact candidates over existing outline declarations/scopes and a
conservative lexical scan. It retains no source text or trees, is bounded by
`RelationshipLimits`, supports per-document recomputation with fingerprint-
aware reuse and cached cross-file impact, and labels every usage as a lexical
candidate (with exact/suffix/qualified/ambiguous/unresolved/unsupported states)
rather than semantic resolution. Pi's helper/extension consumes it only for
compact automatic edit feedback; native tools and Code Guard remain
independent. Details, supported languages/forms, limitations and evidence are
in [M17 live relationship intelligence](M17-LIVE-RELATIONSHIP-INTELLIGENCE.md).


## M18 cross-file live integration (application feature)

`RelationshipWorkspace` now exposes passive `index_snapshot` (background index
refresh without impact work), active `upsert`/`upsert_parsed`, bounded
added-file impact, and local-target-aware cross-file candidates. The Pi helper
owns one bounded workspace (matching its 256-file registration cap), refreshes
it on `register_paths`/`search changed`/`sync_paths`, removes snapshots on
deletion, clears it on invalidation, and returns bounded
`cross_file_affected`/`cross_file_truncated` evidence in automatic edit
feedback. Cross-file links remain lexical candidates and never claim semantic
binding. See [M18 cross-file live intelligence](M18-CROSS-FILE-LIVE-INTELLIGENCE.md).


## M21 live engine refinements

`ApplicationRuntime::declarations` caches the parsed outline per open Core
document revision and invalidates the cache on edit/replace; stale revisions
remain rejected. Relationship evidence adds explicit `local_binding` for
`let`/`const`/`var` bindings inside an enclosing declaration; such usages are
excluded from same-document affected usages and cross-file candidates.
Cross-file candidates also exclude qualified/member usages (explicit
limitation: module-path qualified targets are not cross-file candidates).
See [M21 scope and results](M21-SCOPE.md).


## M22 scale profile and compact indexes

`WorkspaceIndex` retains compact arena/index storage and exact declaration
metadata fast paths with unchanged default 256-file/1 MiB behavior.
`RelationshipIndex` (application feature) is the compact lazy cross-file
index used by the helper's explicit `--scale` profile: it retains only
distinct cross-file names per file plus source fingerprints, lazily recovers
candidate positions with explicit stale/truncation reporting, and keeps
lexical evidence as candidates. Scale profile exposes 50,000 files, 5 MiB
sources, 40 MiB live-document limits, 8 LRU documents and 4,096 paths/request
while default helper limits remain unchanged. Rejected workspace outcomes and
changed-source rejections are explicit incomplete coverage, and trivia-tail
comment edits reuse parsed/relationship facts only when code prefix and
declarations are provably unchanged. See
[M22 scale evolution and results](M22-SCALE.md).


## M23 large-document scale refinements

The explicit helper `--scale` profile now permits 4M Core tokens/nodes and
50M steps so the frozen 5 MiB workload reaches Complete incremental state
(default limits are unchanged). Helper document state shares source and
parsed outlines through `Arc`, avoiding per-sync full legacy ParseResult/source
clones. Internal source identities for helper refreshes, workspace metadata
and compact relationship caches use a deterministic fast 64-bit word hash;
public relationship snapshot fingerprints remain FNV-1a. Sync skips redundant
passive relationship indexing after active update and skips structural-delta
work when the parsed Arc is unchanged. See
[M23 scale continuation](M23-SCALE-CONTINUATION.md).
