# M31 Gate Matrix

**Status:** **OPEN/FAIL on final source `a5cb006`** — final remeasurement
(2026-12-26T12:06–12:23Z) measured 5 MiB helper general edit p95 **52.05 ms**
> 50 ms mandatory on a noisy host (load ~6.96, external `zg` 107% CPU), while
all other mandatory resources PASS and cancellation/recovery 5/5 PASS. The
prior 47.69 ms PASS remains historical checkpoint evidence, not current PASS;
stretch targets remain unmet as listed. See
[M32-FINAL-VERIFICATION-a5cb006.md](M32-FINAL-VERIFICATION-a5cb006.md).
Baseline `ed09510` (audited starting source `b36cb17`); scope
[M31-SCOPE.md](M31-SCOPE.md). Raw receipts: `.cache/m31/receipts/` (ignored);
current final batch receipts use `final-*`. PASS = current-source evidence on
the frozen workload/boundary; FAIL = measured below target; NOT MEASURED = no
current evidence. Shared-host single-run caveat applies; host snapshots and
input hashes are recorded alongside each final receipt. The 5 MiB probe's
first sample is a cold outlier (545.8 ms); its p95 is the 20-sample probe's
recorded p95 convention.

## Mandatory gates

| Gate | Target | Baseline (M30/audit) | Current (M31 checkpoint) | Evidence / notes |
|---|---:|---|---|---|
| 50k workspace HWM (helper) | ≤128 MiB | 140.66 MiB FAIL (M30); 119.96 MiB PASS (audit) | **122.63 MiB PASS** | `final-50k-helper.json` (125,568 KiB HWM; 50k indexed/0 rejected); application `WorkspaceIndex` alone 113.94 MiB (`final-50k-app.json`, 116,672 KiB). Parallel live-sync stages raise peak transiently by ~2.7 MiB over prior audit but remain inside mandatory bound. |
| 5 MiB general edit end-to-end p95 | ≤50 ms | 2,364.33 ms FAIL (audit) | **47.69 ms PASS** | `final-helper-5m.json`: 20 representative general edits, p50 37.12 ms, p95 47.69 ms, max 545.84 ms (first cold sample). Full synchronous intelligence path preserved: parse + runtime/core + structural delta + relationship + workspace index; scale checks for >2 MiB retain baseline skip with explicit `coverage_uncertain=true` (no deferred response, no omitted delta/computation). Core `final-core-5m.json` p95 19.74 ms; application `final-app-5m.json` p95 20.48 ms. Input hash unchanged (`11480ff0…8a29f`). |
| General edit p95 (10k, helper) | ≤10 ms | 0.844 ms PASS | **0.67 ms PASS** | `final-10k-edit.json`: p95 0.670 ms, p50 0.552 ms, max 1.575 ms, 220/220 changed, 10k indexed. Stretch ≤3 ms PASS. |
| Cross-file impact p95 (10k) | ≤20 ms | 10.22 ms PASS | **9.51 ms PASS** | `final-10k-cross.json`: p95 9.508 ms, p50 3.233 ms, max 10.639 ms, 220/220 changed, cross list bounded/truncated at 8. Stretch ≤5 ms unmet. |
| Idle memory | ≤16 MiB | 2.99 MiB PASS | **3.30 MiB PASS** | `final-idle-helper.json`: 3,384 KiB HWM. |
| 1k workspace memory | ≤32 MiB | 8.17 MiB PASS | **8.08 MiB PASS** | `final-1k-helper.json`: 8,272 KiB HWM, 1000/0 rejected. |
| 10k workspace memory | ≤64 MiB | 31.54 MiB PASS | **28.39 MiB PASS** | `final-10k-helper.json`: 29,072 KiB HWM, 10k/0 rejected. |
| 100k edit memory growth | ≤5% | 0% PASS | **0% PASS** | `final-1k-100k-stress.json`: warm/final and all 10 checkpoints through 100,000 edits 8,476 KiB RSS/HWM (0 B growth). Stretch ≤1% PASS. |
| Cooperative cancellation | verified API/tests | PASS | **PASS** | `CancelToken` tests unchanged: `tests/m31_cancellation.rs` 5/5 pass on current source; atomic committed-state preservation. |
| Budget recovery | verified API/tests | PASS | **PASS** | Budget failure preserves prior committed state; larger limits/retry recover at core/application/relationship/checks boundaries (`tests/m31_cancellation.rs`). |
| Correctness/freshness/regressions | PASS | PASS | **PASS** | `tools/check.sh` exit 0 on current source: rustfmt, architecture rules (5), clippy `-D warnings` matrix, default/analysis tests, application runtime/workspace/adapter/mixed/serde suites, grammar qualification (7), package hygiene. Full serial `cargo test --features application -- --test-threads=1` exit 0 (283 passed, 2 ignored). Helper 42 protocol + 3 process tests pass; incremental/fresh application tests pass. See `EVIDENCE.md`. |

## Stretch gates

| Gate | Target | Current (M31) | Status |
|---|---:|---|---|
| 50k workspace HWM | ≤64 MiB | 122.63 MiB | FAIL (unmet) |
| 5 MiB general edit end-to-end p95 | ≤15 ms | 47.69 ms | FAIL (unmet) |
| General edit p95 (10k) | ≤3 ms | 0.67 ms | PASS |
| Cross-file impact p95 (10k) | ≤5 ms | 9.51 ms | FAIL (unmet) |
| 100k edit memory growth | ≤1% | 0% | PASS |

## Historical checkpoint log (pre-remediation, preserved)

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


## Remediation closure (2026-12-26 checkpoint)

- **Incremental core lex/session:** lex splice avoids full checkpoint capacity scans and resumes by binary search on token positions; localized session path combines tree-overlap/prefix/suffix scans into one pass with summarized reused-side validation and unchanged/verified boundary checks. Fresh/incremental tree, schema, lossless and work accounting remain unchanged (application/runtime/grammar tests pass).
- **Incremental application intelligence:** outline parsing has a cached incremental update path (`incremental_outline_parse`); relationship workspace and compact scale index patch snapshots in place for insert/delete/rename/numeric edits with rollback/fallback when validation fails; workspace `NameIndex` supports O(1)-class shift for insert/delete plus in-place rename/path metadata update; `minimal_edit` validates directly without reconstructing the full source string; structural delta has shifted/rename fast paths with explicit fallback for scope/container and ambiguity cases.
- **Scale helper sync:** runtime edit, structural delta and relationship update execute concurrently on disjoint state; runtime failure restores the previous relationship state. Workspace index update remains ordered and synchronous; no deferred response, omitted delta or reduced intelligence coverage. All observations retain candidate evidence and conservative coverage flags.
- **Measured outcome:** the previously FAIL edge-to-edge 5 MiB gate is **47.69 ms p95 PASS**, with all other mandatory gates passing and correctness gate exit 0. Stretch targets remain unmet: 50k workspace memory 122.63 MiB (>64), 5 MiB p95 47.69 ms (>15), cross-file p95 9.51 ms (>5). No gate lowering, deferred path, corpus swap or best-run selection was used.
- **Remaining architectural limits:** core tree commit/root rebuild and per-edit lex/tree merges remain O(changed tail) on huge single files; workspace `NameIndex` shift scans dense buckets; relationship/attachment snapshots own compact declarations; 50k storage is dominated by per-file adaptive declarations + name index. These are next M31 stretch frontier, not mandatory blockers.
- **M32 status:** untouched by this M31 checkpoint; see [M32-GATE-MATRIX.md](M32-GATE-MATRIX.md). M31 and M32 stay separate; campaign overall remains open for M32 gates.

## Final-source remeasurement on `a5cb006` (2026-12-26)

Probes were rebuilt at `a5cb006`; single noisy-host batch receipts are under
`.cache/m32/receipts/gate-g-resource/` (prior receipts preserved in
`gate-g-resource-prior/`): helper 5 MiB p95 **52.05 ms FAIL**, core 22.58 ms,
application 23.79 ms; 50k helper HWM **122.42 MiB PASS**, 50k application HWM
114.03 MiB PASS; 10k edit p95 0.90 ms PASS; 10k cross-file p95 10.77 ms PASS
(stretch >5 unmet); idle 3.34 MiB, 1k 8.06 MiB, 10k 28.41 MiB PASS; 100k edit
growth 0 B PASS; cancellation/recovery **5/5 PASS** on final source
(`final-m31-cancellation.log`). Mandatory 5 MiB gate is therefore current FAIL
and M31 remains OPEN; no gate lowered and no prior evidence deleted.
