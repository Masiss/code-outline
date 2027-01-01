# Architecture decision records

This directory owns new accepted ADRs. An ADR records one accepted decision,
its context, options, rationale, consequences, owner/authority and date. A
decision-request packet or an experiment is not an accepted ADR.

The existing [DECISIONS.md](../DECISIONS.md) remains the historical accepted
decision collection at its original path. It is preserved for citations and
provenance; new decisions should use `ADR-YYYYMMDD-short-title.md` here and
link related research rather than copying it.

No new decision is made by this index. Changes to PRODUCT gates, protected
contracts or owner-only decisions require explicit owner authorization.

## Accepted decisions

- [ADR-20261231 — Protected architecture boundary and source-integrity blocking](ADR-20261231-protected-contract-and-source-integrity.md)
- [ADR-20270101 — Package artifact lifetime follows registry ownership](ADR-20270101-package-artifact-lifetime.md)
- [ADR-20270101 — Own language specs and generated package metadata](ADR-20270101-owned-language-spec-metadata.md)
- [ADR-20270101 — Preserve C/C++ declaration facts in alternate preprocessor branches](ADR-20270101-c-conditional-branch-declarations.md)
- [ADR-20270101 — Model conditional C++ function headers sharing one body](ADR-20270101-cpp-conditional-function-bodies.md)
- [ADR-20270101 — Localized recovered reconstruction owns region diagnostics](ADR-20270101-recovered-region-diagnostic-ownership.md)
