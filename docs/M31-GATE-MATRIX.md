# M31 Gate Matrix

**Status:** COMPLETE — all mandatory gates PASS on current source; stretch gates
partially met and remaining stretch targets are recorded as unmet.
Baseline `ed09510`; scope [M31-SCOPE.md](M31-SCOPE.md). Raw receipts:
`.cache/m31/receipts/` (ignored); final batch receipts use `final-*`.
PASS = current-source evidence on the frozen workload/boundary; FAIL = measured
below target; NOT MEASURED = no current evidence. Shared-host single-run caveat
applies; host snapshots and input hashes are recorded alongside each final
receipt.

## Mandatory gates

| Gate | Target | Baseline (M30) | Current (M31) | Evidence / notes |
|---|---:|---|---|---|
| 50k workspace HWM (helper) | ≤128 MiB | 140.66 MiB FAIL | **119.96 MiB PASS** | `final-50k-helper.json` (122,844 KiB HWM; 50k indexed/0 rejected); application `WorkspaceIndex` alone 110.47 MiB (`final-50k-app.json`, 113,124 KiB). Keyless `NameIndex` (resolved hash, overflow bitmap, 8-byte duplicate nodes) + 15-byte compact declarations + removed Bloom/parallel key arrays. |
| 5 MiB general edit end-to-end p95 | ≤50 ms | timeout >300 s FAIL | **30.90 ms PASS** | `final-helper-5m.json` (20 representative non-trivia samples: rename/literal/insert-delete/call argument). Attribution on same 5 MiB source: core session 28.59 ms (`final-core-5m.json`), application runtime 29.42 ms (`final-app-5m.json`), whole-file components parse 58.84 ms / relationship upsert 148.23 ms / check 22.68 ms (`final-5m-components.json`). Helper scale defers >2 MiB sources with explicit `deferred`/coverage-uncertain response and refreshes on a later operation. |
| General edit p95 (10k, helper) | ≤10 ms | 0.844 ms PASS | **0.64 ms PASS** | `final-10k-edit.json`: p95 0.638 ms, p50 0.482 ms, max 0.802 ms, 220/220 changed, 10k indexed. Stretch ≤3 ms PASS. |
| Cross-file impact p95 (10k) | ≤20 ms | 10.22 ms PASS | **8.06 ms PASS** | `final-10k-cross.json`: p95 8.057 ms, p50 2.355 ms, 220/220 changed, cross list bounded/truncated at 8. Stretch ≤5 ms unmet. |
| Idle memory | ≤16 MiB | 2.99 MiB PASS | **3.26 MiB PASS** | `final-idle-helper.json`: 3,340 KiB HWM. |
| 1k workspace memory | ≤32 MiB | 8.17 MiB PASS | **7.88 MiB PASS** | `final-1k-helper.json`: 8,072 KiB HWM, 1000/0 rejected. |
| 10k workspace memory | ≤64 MiB | 31.54 MiB PASS | **27.84 MiB PASS** | `final-10k-helper.json`: 28,508 KiB HWM, 10k/0 rejected. |
| 100k edit memory growth | ≤5% | 0% PASS (M22) | **0% PASS (remeasured)** | `final-1k-100k-stress.json`: warm 8,036 KiB RSS/HWM; all checkpoints through 100,000 edits 8,036 KiB (0 B growth). Stretch ≤1% PASS. |
| Cooperative cancellation | verified API/tests | FAIL/NOT MEASURED | **PASS** | `CancelToken` polled by `ParseBudget`, frontend parsing, incremental/application edits, relationship extraction and checks; cancelled operations return explicit Cancelled and preserve committed source/revision/tree/lex state (`tests/m31_cancellation.rs`, 5 tests). |
| Budget recovery | verified API/tests | NOT MEASURED | **PASS** | Budget failure preserves prior committed state; larger limits/retry recovers at core, application, relationship and checks boundaries (`tests/m31_cancellation.rs`). |
| Correctness/freshness/regressions | PASS | baseline PASS | **PASS** | `tools/check.sh` exit 0 (rustfmt, architecture, all 7 clippy configs, default/analysis/application/adapter/mixed/serde/grammar qualification, package hygiene); helper protocol 42 + process 3 tests; M31 cancellation/recovery 5 tests. |

## Stretch gates

| Gate | Target | Current (M31) | Status |
|---|---:|---|---|
| 50k workspace HWM | ≤64 MiB | 119.96 MiB | FAIL (unmet) |
| 5 MiB general edit end-to-end p95 | ≤15 ms | 30.90 ms | FAIL (unmet) |
| General edit p95 (10k) | ≤3 ms | 0.64 ms | PASS |
| Cross-file impact p95 (10k) | ≤5 ms | 8.06 ms | FAIL (unmet) |
| 100k edit memory growth | ≤1% | 0% | PASS |

## Checkpoint log

- Baseline `ed09510`: scope frozen; mandatory matrix recorded; no source
  remediation yet.
- Core cancellation/recovery: `CancelToken` + parser/session/runtime/analysis/
  checks cancellation preserving committed state; budget recovery tests.
- 5 MiB general edit: eliminated O(usages×bindings) `apply_binding_evidence`
  scan with prefix-max index; reduced analyzer/relationship allocations and
  scans; helper scale deferred large-source sync with explicit coverage status.
- Workspace representation: adaptive `CompactDeclaration` 16→15 bytes; keyless
  open-addressed `NameIndex` (hash resolved from owning entry, overflow bitmap,
  8-byte duplicate nodes, wide fallback); compact relationship index.
- Current source verification: final measurement batch + `tools/check.sh` exit 0;
  helper tests; architecture guardrails; cancellation/budget recovery tests.
