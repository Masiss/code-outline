# Historical Archive

This directory contains frozen reports, handoffs, reviews, design checkpoints,
qualification logs, and research results from the pre-campaign baseline through
M3 stabilization plus later dated M4 and post-M4 hardening reports. Historical
files are not rewritten to match current source; post-M3 additions are listed in
the index below and frozen once recorded. Use the canonical documents in
[../README.md](../README.md) for current state.

Inside these reports, phrases such as "current working tree", "open gate",
"uncommitted", commit-era file paths, and snapshot test counts describe the
report's original date. Paths written with the old `docs/<name>.md` layout map
to this directory by filename. The frozen report hashes recorded in
[../EVIDENCE.md](../EVIDENCE.md) remain valid for the archived file contents.

## Baseline design, architecture, and handoffs

- `MEMORY-LEGACY-20261231.md` — preserved pre-stabilization agent pointer and
  checkpoint notes; the root `MEMORY.md` is now only a compatibility pointer to
  the single current `HANDOFF.md`.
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

## Post-M3 M4 working-tree report (dated 2026-12-20)

- `M4-LANGUAGE-PACKAGE-AND-GO-20261220.md` — language-package manifests,
  shared generated artifact/token plumbing, Go third-language subset,
  independent `go/parser` oracle, and verification record.
- `M4-STATEFUL-AND-ARTIFACT-20261220.md` — checkpoint continuation across
  three languages, allocation-free generated artifact metadata, constant-GOTO
  and projection allocation measurements, trade-offs, and final verification.
- `M4-RETAINED-ALLOCATION-20261220.md` — retained checkpoint node accounting
  deduplication, exact projection token capacity, incremental-lex headroom
  attribution, rejected chunked sequence snapshots, and verification.
- `M4-CLOSEOUT-20261220.md` — final M4 architecture/evidence audit against
  original objectives, matched M3→M4 comparison, oracles, final tree
  verification, deferred research dispositions, F2/F3 status, and closeout
  readiness.
- `CORE-HARDENING-20261220.md` — post-M4 core hardening and autonomous extension
  readiness audit: technical extension surfaces, metadata/provenance/budget/
  recovery validation, verification-infrastructure assessment, concrete fixes,
  and remaining risks; no enforcement/sandbox/default change.

## M5 capability increment (dated 2026-12-20)

- `M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md` — baseline capability matrix
  against the pinned Tree-sitter reference, confirmed gaps, frozen P0/P1/P2
  scope, acceptance oracles, and finite research budget/stop rule.
- `M5-QUALIFICATION-REPORT-20261220.md` — implemented shared textual query
  capability, representative JS/Python/Go depth, boundary fix, frozen
  conformance/real-world qualification results, rejected Go closure experiment,
  Gate A–D status, and open Gate C stable-host qualification blocker.
- `M5-GATE-C-QUALIFICATION-20261222.md` — formal stable-host Gate C batch
  (predeclared workload/harness, 300 samples/condition, host guard pass):
  full-parse/outline/query/advantage results, failed per-frontend Go incremental
  and generated-JS peak-memory thresholds, raw receipt hashes, and OPEN/NOT PASS
  disposition.

- `M5-GATE-C-REMEDIATION-20261222.md` — final bounded post-remediation Gate C
  batch, remaining Go incremental and JS/Go memory failures, complete gate table,
  finite-budget disposition and verification evidence.
