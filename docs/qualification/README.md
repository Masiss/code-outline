# Qualification index

This index routes qualification work and preserves its scope boundaries. It
does not create a new verdict. PRODUCT owns product gates and capability
lifecycle; each frozen qualification contract owns the method for its scope.

## Current readiness view

See [Core 0.1 readiness](../plans/core-0.1.md) for the concise current status.
Use the applicable frozen scope and dated records below for any gate claim.
This index does not synthesize or replace per-gate verdicts; use the result
record for the exact scope and source identity.

## Contract and status records

| Record | Purpose |
|---|---|
| [Wave 8 frozen contract](../research/WAVE8-QUALIFICATION-CONTRACT-20261228.md) | Owner-approved B/C/D/E/F/G measurement contract |
| [M32 scope](../M32-SCOPE.md) | Frozen M32 scope and gate boundaries |
| [M32 gate matrix](../M32-GATE-MATRIX.md) | M32 status by gate, including non-claims |
| [M32 Gate F audit](../M32-GATE-F-AUDIT.md) | Consolidation ownership audit |
| [M32 Gate D pilot](../M32-GATE-D-PILOT.md) | Partial L5a pilot record |
| [QUALIFICATION.md](../QUALIFICATION.md) | Historical qualification ledger |
| [EVIDENCE.md](../EVIDENCE.md) | Source identity, reports, manifests and receipt register |
| [PERFORMANCE-METHODOLOGY.md](../PERFORMANCE-METHODOLOGY.md) | Measurement method and historical context |
| [`tools/qualification/`](../../tools/qualification/README.md) | Materializers, evaluators, probes and self-tests |

The Wave 8 contract stays at `docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md` because qualification tools read and hash that exact path. Its recorded SHA-256 is
`ff378a0201e1768dcaa9e71ca3fe79d0ec6a5ffd0467d025442ca6fb7c8853ad`.
Do not edit or move the file as part of documentation organization.

## Formal-run readiness

The frozen contract remains authoritative for formal use. The verified
development-tooling reconciliation gaps and reserve preconditions are tracked
in [Core 0.1 readiness](../plans/core-0.1.md). Do not revise the contract to
fit an evaluator or consume the formal reserve before reconciliation and
preflight are complete. Keep formal, development and historical results
distinct.

## Receipt provenance

Do not overwrite a receipt cited by a historical record. New receipts use an
immutable path of the form
`.cache/qualification/<scope>/<source-or-run-id>/<artifact>` and records cite
both path and SHA-256. If an old artifact is unavailable, preserve its recorded
digest and mark it unavailable; do not regenerate an output and treat it as the
original receipt. For example, the dated Core 0.1 strategy cites the same
`.cache/review-gate-e-compare-b-final.json` path with eight different digests;
preserve those citations as historical identities.
