# M31 Gate Matrix

**Status:** IN PROGRESS — M31 is **not complete**. The 5 MiB general-edit
mandatory gate is **FAIL** under the original frozen boundary/effective M30
capability coverage after the qualification audit (M31 was incorrectly marked
COMPLETE at `331097d`). Baseline `ed09510`; scope
[M31-SCOPE.md](M31-SCOPE.md). Raw receipts:
`.cache/m31/receipts/` (ignored); final batch receipts use `final-*`.
PASS = current-source evidence on the frozen workload/boundary; FAIL = measured
below target; NOT MEASURED = no current evidence. Shared-host single-run caveat
applies; host snapshots and input hashes are recorded alongside each final
receipt.

## Mandatory gates

| Gate | Target | Baseline (M30) | Current (M31) | Evidence / notes |
|---|---:|---|---|---|
| 50k workspace HWM (helper) | ≤128 MiB | 140.66 MiB FAIL | **119.96 MiB PASS** | `final-50k-helper.json` (122,844 KiB HWM; 50k indexed/0 rejected); application `WorkspaceIndex` alone 110.47 MiB (`final-50k-app.json`, 113,124 KiB). Keyless `NameIndex` (resolved hash, overflow bitmap, 8-byte duplicate nodes) + 15-byte compact declarations + removed Bloom/parallel key arrays. |
| 5 MiB general edit end-to-end p95 | ≤50 ms | timeout >300 s FAIL | **2,364.33 ms FAIL** | Audit restored baseline synchronous behavior (parse + structural + relationship + workspace index; no deferred response). `full-helper-5m.json` (20 samples p95 2,364.33 ms, p50 2,063.79 ms, max 2,802.27 ms). Stage p95 (`full-stage-attribution.json`): parse 116.77 ms, structural_delta 216.56 ms, relationship upsert 1,859.13 ms, workspace upsert 255.53 ms; core 28.59 ms/app 29.42 ms from `final-core-5m`/`final-app-5m`. Scale helper baseline skips semantic checks for >2 MiB (`checks`: 0 findings, coverage_uncertain=true, truncated=false; `full-5m-coverage-probe.json`); direct `check_file` on 5 MiB is 31.2–49.3 s (`full-5m-check.json`). Intelligence-ready time equals full sync time; the earlier 30.90 ms PASS measured deferred response only and is withdrawn. |
| General edit p95 (10k, helper) | ≤10 ms | 0.844 ms PASS | **0.64 ms PASS** | `final-10k-edit.json`: p95 0.638 ms, p50 0.482 ms, max 0.802 ms, 220/220 changed, 10k indexed. Stretch ≤3 ms PASS. |
| Cross-file impact p95 (10k) | ≤20 ms | 10.22 ms PASS | **8.06 ms PASS** | `final-10k-cross.json`: p95 8.057 ms, p50 2.355 ms, 220/220 changed, cross list bounded/truncated at 8. Stretch ≤5 ms unmet. |
| Idle memory | ≤16 MiB | 2.99 MiB PASS | **3.26 MiB PASS** | `final-idle-helper.json`: 3,340 KiB HWM. |
| 1k workspace memory | ≤32 MiB | 8.17 MiB PASS | **7.88 MiB PASS** | `final-1k-helper.json`: 8,072 KiB HWM, 1000/0 rejected. |
| 10k workspace memory | ≤64 MiB | 31.54 MiB PASS | **27.84 MiB PASS** | `final-10k-helper.json`: 28,508 KiB HWM, 10k/0 rejected. |
| 100k edit memory growth | ≤5% | 0% PASS (M22) | **0% PASS (remeasured)** | `final-1k-100k-stress.json`: warm 8,036 KiB RSS/HWM; all checkpoints through 100,000 edits 8,036 KiB (0 B growth). Stretch ≤1% PASS. |
| Cooperative cancellation | verified API/tests | FAIL/NOT MEASURED | **PASS** | `CancelToken` polled by `ParseBudget`, frontend parsing, incremental/application edits, relationship extraction and checks; cancelled operations return explicit Cancelled and preserve committed source/revision/tree/lex state (`tests/m31_cancellation.rs`, 5 tests). |
| Budget recovery | verified API/tests | NOT MEASURED | **PASS** | Budget failure preserves prior committed state; larger limits/retry recovers at core, application, relationship and checks boundaries (`tests/m31_cancellation.rs`). |
| Correctness/freshness/regressions | PASS | baseline PASS | **PASS (regression)** | `tools/check.sh` exit 0 at `331097d` (root source unchanged in audit: rustfmt, architecture, all 7 clippy configs, default/analysis/application/adapter/mixed/serde/grammar qualification, package hygiene); audited helper protocol 42 + process 3 tests; extension 17; full serial `cargo test --features grammar-dev -- --test-threads=1` exit 0 (66 suites, 347 passed, 0 failed, 25 ignored); full serial `cargo test --features application -- --test-threads=1` exit 0 (64 suites, 283 passed, 0 failed, 2 ignored); M31 cancellation/recovery 5 tests. This does not override the 5 MiB mandatory FAIL. |

## Stretch gates

| Gate | Target | Current (M31) | Status |
|---|---:|---|---|
| 50k workspace HWM | ≤64 MiB | 119.96 MiB | FAIL (unmet) |
| 5 MiB general edit end-to-end p95 | ≤15 ms | 2,364.33 ms | FAIL (unmet) |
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
- **Audit correction (2026-12-25, after `331097d`):** the prior 5 MiB PASS was
  measured on a deferred response with reduced computation and is withdrawn.
  At `331097d` deferred `sync` response p95 was 32.02 ms (`deferred-refresh-probe.json`);
  a following `context` refresh cost p95 473.73 ms and still did not compute
  the edit's structural/relationship delta. Deferred helper paths were removed
  and baseline full sync restored; the gate is FAIL and M31 remains open for
  remediation of incremental parse/structural/relationship/workspace updates.
  Stretch gates remain as recorded (unmet except general edit ≤3 ms and 100k
  growth ≤1%).

## Qualification audit and remediation frontier (2026-12-25)

- Frozen 5 MiB boundary requires helper `sync` to provide capability coverage
  equivalent to baseline M30: fresh runtime, outline/structural delta,
  relationship update, workspace index, and baseline scale check semantics
  (>2 MiB check computation skipped with explicit `coverage_uncertain=true`).
- At `331097d` the gate was marked PASS using a deferred response that omitted
  fresh structural/relationship/index computation. Audit measurements:
  deferred response p95 32.02 ms; following `context` refresh p95 473.73 ms
  (still no edit structural/relationship delta). This is not equivalent
  capability and is withdrawn.
- Current audited source restores full synchronous behavior: helper sync p95
  **2,364.33 ms FAIL** (parse 116.77 ms, structural 216.56 ms, relationship
  1,859.13 ms, workspace 255.53 ms p95). Direct semantic `check_file` on 5 MiB
  is 31.2–49.3 s; baseline scale skip avoids it but remains uncertain.
- Next remediation must make synchronous parse, structural update, relationship
  extraction/delta and workspace index incremental or otherwise bounded under
  the 50 ms p95 boundary while preserving baseline capability and passing the
  full regression suites. M31 remains open; stretch targets stay unmet except
  general edit ≤3 ms and 100k growth ≤1%.
