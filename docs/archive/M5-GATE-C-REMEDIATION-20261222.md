# M5 bounded Gate C remediation — final requalification (2026-12-22)

Status: **Gate C OPEN / NOT PASS**. M5 remains **IMPLEMENTATION READY**, not COMPLETE. This report records the single authorized final requalification after the finite remediation experiments; it does not change the frozen thresholds or replace the earlier baseline report.

## Scope and evidence integrity

- Baseline: `cd2365158b7c5217f67e6684b850eee78368a1a8`; final candidate was the source working tree described by `.cache/m5-remediation-20261222/candidate-working-tree.patch` (not committed).
- Frozen plan: `.cache/m5-gate-c/PRE-DECLARATION.md`, SHA-256 `6986bfd4c872f808e2038a8b6de13cc8464d1de07d39231e1515acfa2d33e328`.
- Frozen workloads: `.cache/m5-gate-c/workloads/SHA256SUMS`, SHA-256 `4a3449671addc3ae6b79cdfdacfbaac617012195a884ae0b580abad3f5cf0755`.
- One batch only; all 77 child conditions exited 0, with 300 timed samples per latency condition and three fresh baseline/full children per memory configuration. Receipts are under `.cache/m5-remediation-20261222/final_receipts/`; runner and derived results are `run_final_batch.py` and `final_summary.json`. The full artifact list is `final_manifest.txt` (manifest SHA-256 `2dc888be7f25dc7c549585c9e5bfadb6eeb2706875421518825c6d2197f2238b`).
- Host guard passed: load1 maximum 2.31 (limit 4); CPU PSI max avg10/60/300 = 0.00/0.00/0.02; memory PSI = 0.08/0.02/0.00; I/O PSI = 1.26/0.77/0.28 (limits 10). CPU 19 pinned, powersave governor. No unrelated sustained >50% CPU process was observed. No result was cherry-picked.
- Correctness preflight and each harness condition completed successfully; timed parser outputs were checked by the frozen harness. Query captures matched (JS 160, Python 112, Go 400).

## Final mandatory metrics

Ratios are final-candidate / Tree-sitter; timings are medians unless identified as p95.

| Metric | Final candidate | Tree-sitter | Ratio | Gate (<=1.10) |
|---|---:|---:|---:|---|
| Go-generated incremental median | 156.71 us | 80.10 us | **1.956x** | FAIL |
| Go-generated incremental p95 | 177.26 us | 110.64 us | **1.602x** | FAIL |
| JavaScript-generated peak-memory delta | 2068 KB | 1324 KB | **1.562x** | FAIL |
| Go-generated peak-memory delta | 2372 KB | 2136 KB | **1.1105x** | FAIL (slightly above threshold) |

All other per-frontend full-parse median/p95, incremental median/p95, and peak-memory-delta ratios passed. The complete result table is in `final_summary.json`. Both predeclared competitive advantages still passed: outline-projection geometric mean **0.2351x** (threshold <=0.80) and incremental-median geometric mean **0.4483x** (<=0.80); these do not waive per-frontend failures.

## Bounded experiment outcome

- The Go investigation found that the edit already resumed with only 21 LR actions, reused 257 nodes and 6148 tokens, lexed 6 bytes, reparsed 18 bytes, and did not fall back. Cost attribution instead showed full-tail lex/checkpoint/state copying and validation plus an unnecessary whole-tree opaque-region walk. Two implementation experiments improved some components but did not approach the mandatory 1.10x median threshold; the final matched result remains 1.956x. The Go optimization workstream is **blocked/deferred**; no further M5 tuning is authorized by this package.
- The JavaScript investigation attributed a large retained cost to generated dense/fused artifacts and token capacity. Two bounded implementation experiments did not reduce measured RSS delta: final 2068 KB is worse than the baseline batch's 1940 KB and remains 1.562x the final matched Tree-sitter delta. This experiment is **rejected for Gate C**; no further M5 memory tuning is authorized by this package.
- The final run also puts Go-generated memory just outside threshold at 1.1105x; this is reported, not waived. No threshold or measurement method changed.

## Verification and disposition

- `tools/check.sh`: PASS, exit 0; rustfmt, architecture rules, all three Clippy configurations, default/analysis tests, grammar qualification 7/7, package hygiene. Receipt: `.cache/m5-remediation-20261222/check.log`.
- `cargo test --features grammar-dev -- --test-threads=1`: PASS, 310 passed / 0 failed / 25 ignored. Receipt: `full_grammar_dev.log`.
- `cargo check --no-default-features`: PASS. `go_oracle_qualification --ignored`: 1 passed. `python_oracle_qualification --ignored`: 2 passed, including the 5796-file / 147564-declaration stdlib check.
- Generated-artifact freshness/round-trip was covered by the grammar qualification suite. Deslop default and grammar-dev checks both returned 0 diagnostics.
- The bounded M5 Gate C remediation is **exhausted**. No M5 COMPLETE claim, completion tag, commit, push, or production-default change follows. The implementation candidate remains a verified but uncommitted working-tree change; original untracked `docs/archive/HANDOFF-20261220.md` is preserved.
- Reopen Gate C only under a separately authorized package with materially new evidence. Independent M6 work may proceed without claiming M5 completion.
