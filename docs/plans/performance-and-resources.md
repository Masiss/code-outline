# Performance and resources plan

## Objective

Meet PRODUCT parser competitiveness and resource targets with measurements that
follow the applicable frozen contract and expose both performance and memory
costs.

## Current state

**Development measurements exist; formal Gate E is NOT MEASURED.** The Wave 8
Gate E measurement contract is approved; the current source-specific tooling
and formal measurement are not yet ready to establish a verdict. The latest
tracked exposed-workload preflight reports incremental p95 ratios above 1.0 for
C#, Go, Java and JavaScript (respectively 1.17, 1.30, 1.29 and 5.71); all
reported incremental p50 ratios are at or below 1.0. These are development
measurements only; no formal Gate E verdict is established. Identifier-query exact
equivalence remains only 0–6/120 files per language in that report, so query
latency comparison does not meet the frozen capture-equivalence prerequisite.
The report also records retained-tree peak-delta memory ratios below 1 for its
exposed workload; this does not establish formal resource qualification.

Source: [M32 Gate E](../M32-GATE-MATRIX.md), latest dated checkpoint in the
[Core 0.1 development strategy](../research/CORE-0.1-DEVELOPMENT-STRATEGY-20261229.md),
and [measurement methodology](../PERFORMANCE-METHODOLOGY.md). Wave 7 Gate G's
PASS is historical; Wave 8 requires remeasurement on final integrated source,
so current Gate G is OPEN/NOT MEASURED.

The current development work adds zero-reparse reuse for verified same-shape
literal edits in procedural JS/Python and generated token edits, with parser
checkpoint state updated before publication. Focused tests verify zero
`bytes_reparsed` and fresh-tree parity. No comparative latency or memory
measurement has been run for this change.

A development preflight re-run on the exposed B holdout manifests at source
`b6408b1` records **0 `recovered_state_conservative` fallbacks and 0
`max_glr_branches` rollbacks across all 11 languages**, down from exposed
baseline fallbacks of 109 JavaScript, 123 TypeScript, 106 Python, 108 Svelte,
120 Vue and smaller C/C++ residuals. Receipt:
[`.cache/review-gate-e-core-b-r26.json`](../../.cache/review-gate-e-core-b-r26.json),
SHA-256 `ba91ac00b1712d41e7a0a607172394e8b47e4afa85c21a52ffa91f675a5645d3`.
This is development fallback/work evidence only, not a formal Gate E latency or
comparative verdict; no reserve artifact was consumed.

## Remaining work

| Work item | State | Evidence / completion condition |
|---|---|---|
| Full and incremental comparative latency | Open | Measure the frozen workloads and report every language; reduce the current p95 gaps without relaxing the target. |
| Query equivalence and latency | Open | Establish exact capture equivalence under the contract before comparing query speed. |
| Memory and resource boundaries | Partial | Reconcile workload, accounting and physical measurement definitions; report HWM, retained bytes and scaling under the frozen scope. |
| Edit churn and reclamation | Open | Verify physical reclamation and growth under repeated edit/session/workspace churn, not only logical accounting. |
| Final integrated Gate G | Open / NOT MEASURED | Run after integrated source and qualification tooling are contract-ready; historical Wave 7 evidence does not close it. |

## Dependencies

Gate E's equality evaluator and measurement scope must match the frozen Wave 8
contract. Run one heavy Rust build/link/test/benchmark workload at a time.
Optimization choices remain implementation work and must preserve T1–T7 and
C6/C8/C11/C18.

## Completion evidence

Each result must identify source, build profile, workload/corpus, comparator,
sample count, method, environment, exception handling, raw receipt path and
SHA-256. Keep formal and development measurements separate.
