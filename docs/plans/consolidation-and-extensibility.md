# Consolidation and extensibility plan

## Objective

Meet PRODUCT consolidation/extensibility outcomes while preserving the
ARCHITECTURE ownership boundaries, default feature profile and bounded failure
behavior.

## Current state

**Partial; Gate F remains OPEN.** The source contains an explicit, bounded,
versioned data-package loader under `grammar-dev` with per-package validation
and error isolation; `PackageRegistry::discover` and package-loader tests are
present. This is not a public native-code plugin ABI or evidence that the full
11-language architecture has been consolidated. The M32 audit records residual
legacy/generated JS/TS and Python parity boundaries, explicit unsupported style
regions and remaining integrated regression work.

Evidence: [M32 Gate F](../M32-GATE-MATRIX.md), [Gate F audit](../M32-GATE-F-AUDIT.md),
[`package_loader.rs`](../../src/engine/package_loader.rs) and
[`tests/package_loader.rs`](../../tests/package_loader.rs).

## Remaining work

| Work item | State | Evidence / completion condition |
|---|---|---|
| Frontend ownership and duplicate paths | Partial | `parse_mixed` shares document/prior-region work limits, skips later regions after exhaustion, and reuses owned embedded region parses within one declaration-facts request keyed by source identity, span, language and plan. `DeclarationLowering` receives a caller `ParseBudget`; component lowering parses embedded JS/TS with the remaining limits and merges nested work, while `IncrementalSession::declaration_facts` seeds the fact-stage budget with current parse work. `DeclarationFacts` now returns cumulative fact-stage work counters across tree, session, diagnostic and recovered-tree APIs. Canonical `SourceIdentity` lives in `engine::source` and is re-exported by the application layer. M11 and application regressions cover the multi-script boundary and Vue edit path. Reuse remains request-scoped with no cross-request cache; broader resource-gate claims remain open. |
| Generated/legacy parity boundaries | Partial | Keep exposed differences and unsupported regions explicit; qualify each supported capability independently. |
| Package loader lifetime and reclamation | Complete for runtime-loaded packages; built-in schemas remain static | Discovery retains at most `max_packages` candidate directories and emits one overflow error. `OnceLock::get_or_init` shares one compilation across concurrent requests. Package entries own their schema, metadata, compiled frontends and parse tables; incremental and diagnostic sessions borrow frontend lifetimes, so dropping the registry releases those artifacts. Runtime construction no longer leaks a dense-table copy and then reconstructs a second `ParseTable`. Lazy package compilation builds grammar metadata from the owned validated grammar for the artifact-build call, and generated artifacts own terminal lookup name keys. Runtime-loaded packages own their `PackageData` payloads, schema (`LanguageSpec` with owned `Cow` entries), terminal metadata, production tables, fallback/recovery arrays and automatic-semicolon policy arrays. `Frontend::spec()` now borrows from the frontend, so no package metadata is process-static or leaked; built-in registry schemas remain static by design. `Box::leak` is absent from engine production source. No resource-gate PASS is claimed. See [ADR-20270101](../adr/ADR-20270101-package-artifact-lifetime.md) and [owned language spec metadata](../adr/ADR-20270101-owned-language-spec-metadata.md). |
| Architecture enforcement coverage | Improved; broader textual limits remain | `tests/architecture_rules.rs::engine_does_not_depend_on_legacy_or_frontends` now scans for `crate::application`; the full `architecture_rules` target passes. This remains a textual marker check, not proof against aliases or generated indirection. |
| Canonical regression target coverage | Targets added and directly verified; full gate pending | `tools/check.sh` selects `review_20261228_regressions` and `review_vertical_consistency` under `application,grammar-dev`; current direct execution passed 48 and 10 tests respectively. The current combined grammar-dev selection passed 149 tests with one manual timing test ignored; architecture rules passed 5/5 and package loader 2/2. The production application/core selection passed 41 tests. All-target check and Clippy pass; full `tools/check.sh` remains unverified after prior ENOSPC failures. Current source and exposed Gate C development receipts are linked from the parser plan. |
| Pi source-integrity blocking | Resolved for accepted D2; Pi product gate remains separate | Helper keeps bounded revision-to-source-identity history for documents and indexed files. On revision mismatch, `verify` and `verify_index` revalidate disk source identity and succeed when it matches the tracked revision identity; only confirmed source change (`stale_revision`/`stale_candidate`) or deletion (`not_found`) returns a blocking error. The extension's existing block list is therefore limited to confirmed source conflicts. Helper protocol tests cover reverted-source revalidation, genuine change and deletion; extension hook test covers a reverted external edit followed by a real stale block. Evidence: 51 helper tests, 17 extension tests, helper Clippy `-D warnings`; receipts in handoff. |
| Pi integration product gate | Not established; Pi 0.2 only | Existing implementation and integration tests do not meet the independent PRODUCT task/model/workspace gate by themselves. This gate is not a Core 0.1 or M32 blocker. |

## Dependencies

Consolidation follows evidence from parser, intelligence and performance plans.
Package/API expansion requires the existing owner-approved bounded package
decision; this plan does not open a plugin ABI or promote capability.

## Completion evidence

Close Gate F only with the approved ownership/consolidation contract and
per-frontend evidence. Verify the actual architecture checks and canonical gate
coverage without implying they prove unselected suites or formal qualification.
Pi qualification is separately owned by PRODUCT and its qualification scope.
