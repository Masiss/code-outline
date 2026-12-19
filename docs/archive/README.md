# Historical Archive

This directory contains frozen reports, handoffs, reviews, design checkpoints,
qualification logs, and research results from the pre-campaign baseline through
M3 stabilization. Files here are retained byte-for-byte from the M3 Git history
(except that their directory moved during the post-M3 documentation
consolidation). Do not edit them to match current source; use the canonical
documents in [../README.md](../README.md) for current state.

Inside these reports, phrases such as "current working tree", "open gate",
"uncommitted", commit-era file paths, and snapshot test counts describe the
report's original date. Paths written with the old `docs/<name>.md` layout map
to this directory by filename. The frozen report hashes recorded in
[../EVIDENCE.md](../EVIDENCE.md) remain valid for the archived file contents.

## Baseline design, architecture, and handoffs

- `CORE-DESIGN.md` — Phase 12 core engine foundation design and alternatives.
- `CORE-PLAN.md` — Phase 12 implementation plan and work breakdown.
- `CORE-IMPLEMENTATION-20261216.md` — implementation checkpoint report.
- `CORE-REVIEW-20261216.md`, `CORE-INDEPENDENT-REVIEW-20261216.md` — design
  reviews and requested changes.
- `PILOT-UNIFY-JS-20261216.md` — unified JS/TS pilot.
- `HANDOFF-20261216.md`, `HANDOFF-20261217.md` — dated handoffs.
- `PHASE12-ARCHITECTURE-AUDIT-20261217.md`,
  `ARCHITECTURE-DEBT-AUDIT-20261217.md` — architecture/debt audits.
- `CORE-ROADMAP-20261217.md` — chronological Phase 12 roadmap.
- `TREE-SITTER-STUDY-20261217.md` — Tree-sitter reference study and
  non-comparability limits.

## Baseline qualified core

- `CORE-QUALIFICATION.md` — early qualified core report.
- `CORE-QUALIFICATION-20261217.md` — consolidated Phase 12 qualification
  record (includes historical F2/F3/direct-codegen results).
- `CORETREE-JS-FEASIBILITY-20261217.md` — CoreTree JS feasibility prototype.
- `CORETREE-JS-STAGE45-20261217.md` — JS CoreTree stages 4–5.
- `CORETREE-JS-STAGE6-20261217.md` — JS CoreTree stage 6 and checkpoint work.

## Research campaign reports (chronological by workstream)

- `SEMANTIC-REPRESENTATION-RESEARCH-20261218.md` — semantic execution and
  representation research; zero-copy/input/recovery trade-offs.
- `RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md` — runtime table footprint,
  execution trade-off, and generality directions.
- `RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md` — matched results
  after interned runtime tables, second-language fixture, and F3 evidence.
- `RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md` — density/Python generated
  frontend continuation.
- `CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md` — consolidated closeout
  baseline for the next iteration.
- `CONSOLIDATED-MILESTONES-COMPARISON-20261219.md` — M0/M1/M2 benchmark and
  structural comparison.
- `CONSOLIDATED-FOLLOWUP-20261219.md` — expanded projection/session contract
  closure and execution follow-up.
- `CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md` — transparent-tail
  cache and initial Python/JS real-world coverage.
- `CONSOLIDATED-REAL-WORLD-JS-20261219.md` — modern JS subset expansion and
  contextual grammar/table cleanup.
- `CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md` — contextual
  terminals as shared framework capability and Python modern coverage.
- `CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md` — shared
  structural scanning and nested JS template/Python f-string interpolation.
- `ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md` — post-research
  architecture review and S0–S4 stabilization proposal.
- `STABILIZATION-20261219.md` — M3 stabilization implementation, verification,
  matched benchmarks, trade-offs, and residual backlog.
