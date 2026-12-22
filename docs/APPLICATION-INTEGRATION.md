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
