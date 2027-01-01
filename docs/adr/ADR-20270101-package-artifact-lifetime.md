# ADR-20270101 — Package artifact lifetime follows registry ownership

**Status:** Accepted as an implementation decision under delegated technical
autonomy on 2027-01-01.

## Context

The bounded package loader lazily builds parser tables, fused runtime tables and
a frontend. Its prior `Frontend` and session APIs required process-static
frontends, so each package compilation used `Box::leak` for the whole artifact
graph. Rediscovery and concurrent first use could retain duplicate compiled
artifacts.

## Decision

- `PackageEntry` owns its lazily compiled frontend and parser artifacts. The
  entry returns a borrowed frontend, and incremental/diagnostic sessions retain
  that borrow for their lifetime.
- Built-in engine entry points continue to expose `'static` sessions because
  the built-in registry is process-static.
- Runtime-loaded package metadata owns its `PackageData` payloads (id/name,
  unsupported strings, terminal specs, production tables, fallback and recovery
  arrays) through a `PackageView` compilation view; built-in generated packages
  still expose their static `PackageData`. The follow-up
  [owned language spec metadata ADR](ADR-20270101-owned-language-spec-metadata.md)
  removes the remaining process-static schema and automatic-semicolon boundary:
  runtime packages own their `LanguageSpec` and policy arrays, and
  `Frontend::spec()` borrows from the frontend.
- Lazy compilation constructs `GrammarMetadata` from the owned validated
  `Grammar` only for the artifact-build call; grammar metadata and terminal
  names are no longer leaked into process-static storage. `TerminalMap` literal
  keys and generated artifact terminal-id maps own their strings.
- Package discovery keeps at most the configured number of candidate package
  directories and reports overflow once. Concurrent compilation uses the
  `OnceLock` initializer so one entry produces one frontend.

## Consequences

- Dropping the owning registry releases compiled package parse tables and
  frontend runtime artifacts, and Rust prevents sessions from outliving them.
- Package metadata reclamation is complete for runtime-loaded packages: their
  schema (`LanguageSpec`), terminal metadata, production tables, automatic
  semicolon policy, frontend and parser artifacts are released when the owning
  registry is dropped. Built-in registry schemas remain intentionally
  process-static. See
  [ADR-20270101 — Own language specs and generated package metadata](ADR-20270101-owned-language-spec-metadata.md).
- The change preserves the package format, lazy compilation behavior, default
  built-in frontend lifetime and all qualification gates.

## References

- [ARCHITECTURE.md](../../ARCHITECTURE.md) §§4, C10, T7, T9, T10
- [ADR-20270101 — Own language specs and generated package metadata](ADR-20270101-owned-language-spec-metadata.md)
- [Core 0.1 consolidation plan](../plans/consolidation-and-extensibility.md)
