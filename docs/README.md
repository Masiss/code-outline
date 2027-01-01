# Documentation map

This file is navigation only. Follow the owning document for requirements,
contracts, current progress, decisions or qualification evidence.

## Protected foundations

| Document | Owns |
|---|---|
| [PRODUCT.md](../PRODUCT.md) | Product goals, scope, capabilities and product gates |
| [DESIGN.md](../DESIGN.md) | Product-facing behavior, interfaces and interaction |
| [ARCHITECTURE.md](../ARCHITECTURE.md) | Architecture, module ownership and technical contracts |
| [AGENTS.md](../AGENTS.md) | Execution rules and documentation change authority |

## Current development

| Document | Owns |
|---|---|
| [ROADMAP.md](../ROADMAP.md) | Development horizons and active plan links |
| [HANDOFF.md](../HANDOFF.md) | Single current checkpoint and resume context |
| [plans/](plans/README.md) | Detailed implementation state and completion evidence |

## Research and audit records

[`research/`](research/) contains dated investigations, independent reviews,
experiment records and checkpoint logs. Records preserve their original source
identity and claims. The [2026-12-26 architecture audit](ARCHITECTURE-AUDIT-20261226.md)
is a research record, not a contract or current progress summary.

## Decisions

[`adr/`](adr/README.md) defines the current ADR location and indexes the accepted
historical [decision collection](DECISIONS.md). Decision-request packets are not
accepted decisions. Existing decision files remain at their original paths to
preserve citations and provenance.

## Qualification and history

[`qualification/`](qualification/README.md) routes to qualification contracts,
status records and evidence registers. Existing `QUALIFICATION.md`,
`EVIDENCE.md`, frozen milestone scopes/reports and dated research contracts stay
at their current paths; their original verdicts are not rewritten to follow
current source.

[`archive/`](archive/README.md) contains preserved reports, reviews, handoffs
and experiments. The pre-stabilization memory pointer is preserved as
[`archive/MEMORY-LEGACY-20261231.md`](archive/MEMORY-LEGACY-20261231.md); root
`MEMORY.md` only points to the current `HANDOFF.md`. `docs/ROADMAP.md` is the
historical milestone backlog and is not the current roadmap.
`PRODUCT-0.1-GAP-MATRIX.md` is a dated M30/M31 audit, not the current readiness
view. Current implementation state is summarized in the plans.

The [Wave 8 frozen qualification contract](research/WAVE8-QUALIFICATION-CONTRACT-20261228.md)
has a direct tooling dependency on its current path. Its bytes and path are
preserved; the qualification index links to it instead of moving it.

## Record types at their existing paths

| Record | Purpose |
|---|---|
| [QUALIFICATION.md](QUALIFICATION.md) | Historical verification ledger |
| [EVIDENCE.md](EVIDENCE.md) | Source, report, manifest and receipt register |
| [EXPERIMENTS.md](EXPERIMENTS.md) | Rejected, superseded, inconclusive and deferred trials |
| [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md) | Measurement protocol and historical method context |
| [CHANGELOG.md](CHANGELOG.md) | Historical change log |
| `M*-SCOPE.md`, `M*-REPORT.md`, gate matrices | Frozen scopes and dated results |

## Navigation rules

- Add detailed work state to its owning plan; link instead of copying it.
- Record an accepted decision in `docs/adr/`; keep research alternatives in
  `docs/research/`.
- Preserve historical content and qualification provenance. Add new evidence
  under a new dated/checkpoint record with immutable receipt path and hash.
- Surface conflicts between a protected contract and source; do not resolve
  them by silently changing the contract, gate or historical verdict.
