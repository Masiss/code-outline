# Research Log — `research/system-wide-core`

**Branch:** `research/system-wide-core`, created from `7afb426` (2026-12-26).
**Status:** active long-lived research; do not merge main until deliberate
consolidation/owner approval. No new milestone; product gates and historical
qualification verdicts unchanged; M32 remains OPEN.
**Method:** problem-driven system-wide investigation, falsifiable hypotheses,
verified counterexamples as regression evidence, minimal machinery/maximal
useful capability, preserve T1–T10, one heavy Rust build/test/benchmark at a
time. Record discoveries, experiments, evidence, rejected alternatives and open
questions; remove/fold experiments deliberately.

## Inputs

- Owner decisions ARCH-02 (shared machinery, empirical parser competition, no
  declarative-first default, language packages own language knowledge/observable
  behavior), ARCH-13 (observed source revision separate from successful analysis
  revision; source integrity independent of parser cache; transactional rollback
  retained where needed; never publish stale intelligence as current), ARCH-04
  (file-level summaries + semantic differences as research baseline; finer
  dependency tracking only with benefit evidence).
- Astra independent architecture review (2026-12-26):
  [ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md](ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md).
- Canonical docs: PRODUCT.md, DESIGN.md, ARCHITECTURE.md, AGENTS.md.

## Research tracks (live; not a prescribed R1–R8 checklist)

1. Correctness/publication of computation (fresh equivalence, resource exhaustion,
   eviction/source integrity, query limits/facts accuracy).
2. Language knowledge ownership and boundary between frontend, intelligence,
   application and runtime.
3. Computation/data representation and actual cost accounting (source copy,
   materialization, tree/table layouts, workspace storage/recompute).
4. Semantic summaries/differences and dependency-aware reuse/invalidation
   (negative dependencies, workspace query planning/freshness).
5. Parser/grammar strategy experiment space (procedural/generated/hybrid/LR/GLR/
   alternative algorithms) with cross-family correctness oracles.
6. Multi-client views/shared runtime/provider semantics (research inputs; no
   speculative daemon/ABI infrastructure).

## Checkpoint 1 — vision/docs sync and counterexample verification (in progress)

- Saved Astra review and synced ARCH-02/ARCH-13/ARCH-04 into canonical docs;
  removed conflicting Goal+Gate+Detail wording; corrected stale M31 current-PASS
  wording with M32 final-verification caveat.
- Next: independently reproduce Astra counterexamples with tests/probes, identify
  shared root causes, fix architecture-boundary defects and add regression
  evidence before pursuing broader experiments.
