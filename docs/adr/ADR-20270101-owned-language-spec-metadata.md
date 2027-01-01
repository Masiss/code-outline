# ADR-20270101 — Own language specs and generated package metadata

**Status:** Accepted as an implementation decision under delegated technical
autonomy on 2027-01-01.

## Context

[ADR-20270101 — Package artifact lifetime follows registry ownership](ADR-20270101-package-artifact-lifetime.md)
made package frontends, parse tables and `PackageData` payloads owned by the
registry, but left `LanguageSpec`, automatic-semicolon slices and temporary
resolution metadata process-static because `Frontend::spec()` required
`&'static LanguageSpec`. That prevented complete reclamation of a dropped
package registry and required `Box::leak` during package resolution and schema
construction.

## Decision

- Schema metadata types (`LanguageSpec`, `NodeKindSpec`, `FieldSpec`,
  `TokenKindSpec`, `ProjectionCutSpec`, `TerminalSpec` and
  `AutomaticSemicolonSpec`) use `Cow<'static, ...>` for dynamic text and
  slices. Built-in schemas and generated tables keep `Cow::Borrowed` static
  data with no per-package allocation; runtime-loaded packages use
  `Cow::Owned` values reclaimed with the package registry.
- `Frontend::spec(&self)` and `GeneratedEntryAdapter::spec(&self)` borrow
  `&LanguageSpec` from the frontend/adapter instead of promising `'static`.
  Built-in frontends and static generated artifacts still return static
  references naturally.
- Generated artifacts own their `LanguageSpec`. `PackageEntry` owns the
  discovered schema used for query validation and returns a borrow to it;
  `PackageFrontend` returns the spec owned by its compiled artifact.
- Package resolution and compilation no longer leak extra node/token names,
  temporary terminal specs or automatic-semicolon boundary arrays. `resolve_package`
  validates borrowed terminal views directly; the runtime package view owns
  its payload; generated emission writes `Cow::Borrowed` values and
  `grammar_codegen` regenerates the checked-in tables.
- Result and evidence types that carry a language identifier no longer require
  a `'static` id: `CoreParseResult.language_id`, `GrammarSchemaBinding.language_id`,
  checkpoint `PrefixEvidence.language_id`, `ReuseDescriptor.language_id` and
  `ReuseDescriptor.accepted_node_kind` are owned-or-borrowed `Cow` values.
- `Box::leak` is absent from engine production source.

## Consequences

- Built-in language behavior and static data layout remain zero-copy and
  unchanged; runtime package metadata allocations are released when the
  owning `PackageRegistry` is dropped.
- Public callers that relied on `Frontend::spec()` returning `&'static` must
  treat the borrow as tied to the frontend, and code constructing or matching
  language result/evidence metadata handles `Cow` instead of `&'static str`.
- Dynamic package metadata can be loaded and discarded without growing
  process-lifetime memory. Built-in registry data remains intentionally static
  for the process lifetime.
- This completes the metadata-lifetime boundary deferred by the package
  artifact-lifetime ADR while preserving package format, lazy compilation and
  qualification contracts.

## References

- [ADR-20270101 — Package artifact lifetime follows registry ownership](ADR-20270101-package-artifact-lifetime.md)
- [ARCHITECTURE.md](../../ARCHITECTURE.md) §§4, C10, T7, T9, T10
- [Core 0.1 consolidation plan](../plans/consolidation-and-extensibility.md)
