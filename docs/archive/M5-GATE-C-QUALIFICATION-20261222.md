# M5 Gate C stable-host qualification — NOT PASS (2026-12-22)

Status: **Gate C OPEN / NOT PASS**; M5 remains **IMPLEMENTATION READY**, not COMPLETE.
No threshold, workload, or implementation was changed after the predeclared batch.

## 1. Frozen setup and validity

- Implementation under test: `cd2365158b7c5217f67e6684b850eee78368a1a8` (M5 closeout commit); no source changes during WP8.
- Predeclared plan: `.cache/m5-gate-c/PRE-DECLARATION.md` SHA-256 `6986bfd4c872f808e2038a8b6de13cc8464d1de07d39231e1515acfa2d33e328`.
- Host: 20 logical CPUs (Intel i7-12700H); CPU 19 pinned with `taskset`; `powersave` governor; load1 max 1.50 (guard <=4); CPU PSI max avg10/60/300 = 0.00/0.00/0.00; memory PSI = 0.00/0.00/0.91; I/O PSI = 2.44/2.38/1.92 (all <=10). Host guard passed; per-child snapshots are in receipts.
- Toolchain: rustc 1.98.1, cargo 1.98.1 (`CARGO_PROFILE_RELEASE_DEBUG=true --release --features grammar-dev`), gcc 16.2.1; Tree-sitter grammar crates `tree-sitter-javascript/python/go 0.25.0`, runtime `libtree-sitter.so.0.26`; Tree-sitter reference commit `e1cd46a8f2b029821a8bbd049b56d436bf37ce37`.
- Workload manifest: `.cache/m5-gate-c/workloads/SHA256SUMS` (full JS 61,560 B, Python 65,008 B, Go 46,224 B; incremental JS 16,221 B, Python 13,142 B, Go 11,843 B).
- All measured code-outline samples were `Complete`, zero diagnostics, lossless, schema-valid, and exact-yield; all Tree-sitter samples parsed without errors. Query captures matched exactly (JS 160, Python 112, Go 400).
- Batch window: 2026-12-22T02:14:07Z – 2026-12-22T02:14:32Z; 77 child conditions, all exit 0; 300 predeclared timed samples per full/outline/incremental/query condition.

## 2. Predeclared Gate C decision

Required for PASS: every matched frontend/language must be <=1.10x Tree-sitter for full-parse median, incremental median, full-parse p95, incremental p95, and peak-memory delta; plus two independent advantages >=20% (<=0.80 ratio).

| Rule | Result |
|---|---|
| Full parse median (all 5 frontends) | PASS — ratios 0.247–0.525 |
| Full parse p95 (all 5 frontends) | PASS — ratios 0.244–0.524 |
| Incremental median (JS/Py frontends) | PASS — ratios 0.100–0.980 |
| Incremental median — `go-generated` | **FAIL — 1.994x** (159.08 µs vs 79.76 µs) |
| Incremental p95 — `go-generated` | **FAIL — 2.184x** (180.50 µs vs 82.66 µs) |
| Peak memory delta — `javascript-generated` | **FAIL — 1.431x** (1,940 KB vs 1,356 KB) |
| Peak memory delta (other 4 frontends) | PASS — ratios 0.698–1.096 |
| Advantage A: Outline projection geometric mean vs TS full parse | PASS — 0.235x (<=0.80; per-language 0.198/0.230/0.285; projection category, not a full-parse speedup claim) |
| Advantage B: Incremental median geometric mean across 5 frontends | PASS — 0.452x (<=0.80); does not waive the per-frontend Go failure |
| Correctness | PASS — Complete/0 diagnostics/lossless/schema/exact yield; TS no errors; query capture parity |

**Gate C decision: NOT PASS.** No threshold was relaxed and the failed batch was not repeated or optimized around.

## 3. Full results (medians in µs; ratios code-outline / Tree-sitter)

| Frontend | Full med µs (ratio) | Full p95 ratio | Inc med µs (ratio) | Inc p95 ratio | Outline med µs (ratio vs TS full) | Query med µs (ratio; captures) | Peak mem delta KB (ratio) |
|---|---|---|---|---|---|---|---|
| `javascript` | 1238.13 (0.247) | 0.244 | 238.17 (0.945) | 0.551 | 846.12 (0.169) | 808.27 (0.439; 160) | 1292 (0.953) |
| `javascript-generated` | 1914.10 (0.382) | 0.382 | 246.90 (0.980) | 0.560 | 990.51 (0.198) | 775.76 (0.421; 160) | 1940 (1.431) |
| `python` | 2806.22 (0.312) | 0.309 | 232.05 (0.100) | 0.144 | 1425.64 (0.159) | 1750.30 (0.451; 112) | 2104 (0.698) |
| `python-generated` | 4618.85 (0.514) | 0.509 | 234.72 (0.101) | 0.113 | 2069.74 (0.230) | 1779.64 (0.459; 112) | 3020 (1.001) |
| `go-generated` | 2874.74 (0.525) | 0.524 | 159.08 (1.994) | 2.184 | 1558.60 (0.285) | 1547.35 (0.508; 400) | 2324 (1.096) |

Tree-sitter baselines (median µs unless noted):

| Language | Full median | Full p95 | Incremental median | Incremental p95 | Query median | Peak mem delta KB |
|---|---|---|---|---|---|---|
| javascript | 5008.87 | 5129.28 | 251.90 | 473.10 | 1842.14 | 1356 |
| python | 8984.95 | 9335.30 | 2316.26 | 2351.93 | 3878.70 | 3016 |
| go | 5472.09 | 5624.66 | 79.76 | 82.66 | 3046.86 | 2120 |

Supplemental observations:

- Full-parse and outline projection were faster than Tree-sitter on all five frontends; Python incremental was ~10x faster; JS incremental was ~0.95–0.98x median and faster at p95.
- Structural query execution was ~0.42–0.51x of Tree-sitter with exact capture parity; it was not one of the two predeclared advantages.
- Per predeclared method, `go-generated` incremental median/p95 and `javascript-generated` peak memory delta fail the non-regression rule. The generated Go incremental path is ~2x slower than Tree-sitter incremental on the frozen workload; generated JS peak delta is ~1.43x.
- Out-of-gate preflight observation (not used for the gate): kind-only query parity held for all frontends; named-field query `name:` returned zero captures on generated frontends during preflight. No scope expansion or fix was attempted.

## 4. Evidence and reproducibility

- Raw receipts: `.cache/m5-gate-c/receipts/` (77 conditions; per-condition command, stdout with all 300 samples, stderr, exit, `/usr/bin/time -v`, host before/after).
- Manifest: `.cache/m5-gate-c/receipts/manifest.tsv`; parsed summary: `.cache/m5-gate-c/summary.json` SHA-256 `a176abfe97b7b77e9ccfd2203db398619b0150554dff51b526022400353f4659`.
- Receipt tree manifest: `.cache/m5-gate-c/SHA256SUMS.txt` SHA-256 `10b9a6330e0ece3b858f368a84c62f38337c5cb06165819440b0249342e245ad`.
- Harness sources and binaries: `.cache/m5-gate-c/harness/` (`gate_c_probe.rs`, `ts_gate_c.c`, compiled binaries); runner `.cache/m5-gate-c/run_batch.py`; analyzer `.cache/m5-gate-c/analyze.py`; prep `.cache/m5-gate-c/workloads.py`.
- Reproduce on an eligible stable host only with the same predeclared conditions and one batch; do not repeat to select a favorable window or relax thresholds. The next action requires explicit scope/authorization; no M6, optimization campaign, tag, or default change follows from this NOT PASS result.
