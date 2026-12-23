# Application integration note (Pi extension adapter direction)

Status: API design note for the lightweight code-intelligence direction
(2026-12-22). This is not an application implementation.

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
- Prefer bounded queries and explicit parse limits; do not start always-on
  language servers or background daemons.
- Surface `ParseStatus` and diagnostics honestly; do not present subset
  frontends or opaque template/style regions as fully parsed languages.
- Treat `mcp`/tool integration as transport outside this crate; the engine has
  no dependency on Pi or MCP.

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
