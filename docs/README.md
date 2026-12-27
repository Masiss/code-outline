# Documentation Map

The repository has exactly **four living guidance sources** at the repository
root. Everything else is a record or an entry map; records do not override the
four sources and must not become parallel guidance.

## Canonical guidance (single source per concern)

| Document | Owns |
|---|---|
| [PRODUCT.md](../PRODUCT.md) | Goals, users, scope, capabilities, product gates, pending/decision boundaries |
| [DESIGN.md](../DESIGN.md) | Behavior, input/output, interfaces, interaction and UX |
| [ARCHITECTURE.md](../ARCHITECTURE.md) | Actual architecture, owner-approved technical directions/vision, modules, ownership, data flow, dependency boundaries, technical contracts/invariants |
| [AGENTS.md](../AGENTS.md) | Execution rules, research process, build/test commands, qualification process, navigation |

Entry maps: [../README.md](../README.md) (project entry) and `MEMORY.md`
(short agent pointer). Neither is a separate source of product/architecture
claims.

## Research records

- [research/ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md](research/ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md)
  — saved independent architecture review; research input, non-normative.
- [research/LUNA-CODE-OUTLINE-AUDIT-EVIDENCE.md](research/LUNA-CODE-OUTLINE-AUDIT-EVIDENCE.md)
  — owner-supplied consolidated Luna audit evidence handoff; non-normative,
  provenance/limits preserved.
- [research/LUNA-FINDINGS-REVERIFICATION-20261227.md](research/LUNA-FINDINGS-REVERIFICATION-20261227.md)
  — current-source re-verification of Luna findings, non-normative.
- [research/SYSTEM-WIDE-CORE-LOG.md](research/SYSTEM-WIDE-CORE-LOG.md) — live
  research log/checkpoints for branch `research/system-wide-core`.

## Audit record

- [ARCHITECTURE-AUDIT-20261226.md](ARCHITECTURE-AUDIT-20261226.md) — dated
  vision reconciliation, global source audit (implementation facts, measured
  evidence, limitations, hypotheses) and system-wide research directions;
  non-normative, M32 remains OPEN.
- [PRODUCT-0.1-GAP-MATRIX.md](PRODUCT-0.1-GAP-MATRIX.md) — updated PRODUCT
  0.1 gap audit with M30/M31 evidence, PASS/FAIL/NOT MEASURED statuses,
  conflicts and owner decisions. Non-normative record; PRODUCT remains the gate
  authority.
- [M30-SCOPE.md](M30-SCOPE.md) — frozen M30 measurement contracts, effective
  configurations, corpora/oracles/denominators and execution order.
- [M30-REPORT.md](M30-REPORT.md) — M30 baseline qualification report: L1–L4,
  L5a ON/OFF, parser comparative, resource boundary attribution, adaptive/Pi
  baseline, root causes and ranked remediation proposals.
- [M31-SCOPE.md](M31-SCOPE.md) — frozen M31 scalability measurement contracts,
  effective configurations and mandatory/stretch gates.
- [M31-GATE-MATRIX.md](M31-GATE-MATRIX.md) — living M31 gate matrix and current
  source evidence (mandatory gates PASS/COMPLETE at 2026-12-26 checkpoint;
  stretch disposition and historical audit preserved).
- [M32-SCOPE.md](M32-SCOPE.md) — frozen M32 core completeness, intelligence
  qualification and consolidation contracts (Gate B–G).
- [M32-GATE-MATRIX.md](M32-GATE-MATRIX.md) — living M32 gate matrix
  (IN PROGRESS / NOT MEASURED; independent corpora/oracles not yet frozen).

## Historical records and evidence (non-normative)

| Record | Purpose |
|---|---|
| [QUALIFICATION.md](QUALIFICATION.md) | Historical verification ledger through M31; gate dispositions and non-claims |
| [EVIDENCE.md](EVIDENCE.md) | Source checkpoints, report/receipt hashes, manifests and evidence register (through M31) |
| [DECISIONS.md](DECISIONS.md) | Accepted ADR rationales (why choices were made) |
| [EXPERIMENTS.md](EXPERIMENTS.md) | Rejected/superseded/inconclusive/deferred experiment ledger |
| [ROADMAP.md](ROADMAP.md) | Backlog, entry conditions and milestone history |
| [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md) | Measurement protocol and caveats (used by qualification; not a product gate source) |
| [CHANGELOG.md](CHANGELOG.md) | Historical change log |
| `M*-SCOPE.md`, `M*-REPORT.md`, milestone notes | Frozen or append-only milestone scopes/results/evidence |
| [archive/](archive/README.md) | Frozen dated reports, reviews, handoffs and research results; never rewritten to match current source |

## Rules

- Put new durable guidance in the owning root document; do not append a new
  parallel guide. Link records instead of repeating their claims.
- Preserve frozen scopes, archived reports and historical receipts. Record new
  verification/evidence by adding to the owning record and linking it.
- If documents conflict, surface the conflict to the owner; do not lower a gate,
  rewrite history, or pick the convenient source.
- Superseded paths (`docs/ARCHITECTURE.md`, `docs/CORE-CONTRACTS.md`,
  `docs/APPLICATION-INTEGRATION.md`, `docs/PI-INTEGRATION.md`,
  `docs/DEVELOPER-GUIDE.md`) are redirects only; their content lives in the
  four root documents and git history.
