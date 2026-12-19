# Consolidated Milestone Benchmark & Comparison — 2026-12-19

**Purpose:** pause implementation work, checkpoint the current tree, and
compare three milestones on common-subset and expanded-coverage workloads:
Phase 12 baseline before semantic-representation research (M0), frozen
consolidated baseline before runtime-representation/generalization (M1), and
current tree after interned runtime tables, tiered grammars and generated
Python capabilities (M2).

> **Post-checkpoint follow-up (later 2026-12-19):** This file remains the
> historical M2 checkpoint record. The expanded projection/session gaps noted
> in §5 were subsequently fixed, and follow-up efficiency/representation
> results are recorded in `docs/CONSOLIDATED-FOLLOWUP-20261219.md` with receipt
> `.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-followup-20261219/`.

No production default, public contract, or source implementation was optimized
during this benchmark window. Changes are limited to new manual benchmark
probes, receipts, source checkpoints and docs. Historical baselines were left
intact.

## 1. Source identity, checkpoints, and comparability limits

### Current source checkpoint

- Receipt directory:
  `.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-milestones-20261219/`
- Pre-benchmark source archive:
  `checkpoint/current-source-pre-benchmark.tar.gz`
  (`sha256` in `.sha256` file); full per-file manifest
  `checkpoint/source-manifest-pre-benchmark.sha256`.
- Source archive including the reproducible benchmark probes:
  `checkpoint/current-source-with-harness.tar.gz`; per-file manifest
  `checkpoint/source-manifest-with-harness.sha256`.
- Base git HEAD: `b4ce57932f62f00f770159a184792d6149294253` (dirty; current
  engine/grammar/tests/docs are largely untracked working-tree files).
- Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`, `cargo 1.98.1 (797e8a9bc
  2026-08-05)`, Linux `masus 7.3.7-arch1-1`, x86_64.
- Benchmark probes (included in checkpoint):
  - `tests/consolidated_milestones_probe.rs` — artifact/build, common subset,
    expanded coverage, recovery, incremental, memory lifecycle; release,
    single-threaded test harness with counting allocator.
  - `tests/consolidated_concurrency_probe.rs` — concurrency throughput probe
    without counting allocator.
  - `tests/consolidated_contract_gap_probe.rs` — reproducible diagnostic for
    expanded projection/session gaps observed during benchmarking (no fix).
- Raw current receipts:
  - `current_consolidated_benchmark.log` (run 2, finalized harness) and
    `current_consolidated_benchmark_run1.log` (same implementation, harness label
    fix only; used to show shared-host run variance).
  - `current_concurrency_benchmark.log`
  - `current_f3_scaling.log` — existing F3 harness rerun on current tree at all
    sizes, directly matching the frozen baseline's F3 harness/workload.
  - `observed_contract_gaps.log`
  - `host_before.txt`, `pressure_before.txt`, `host_*_main_run2.txt`,
    `host_*_concurrency.txt`, `host_*_f3_scaling.txt`,
    `host_after_main.txt`.
  - `verify_check_sh.log`, `verify_all_grammar_tests.log`,
    `verify_clippy_{default,analysis,grammar}.log`,
    `verify_no_default_check.log`,
    `verify_deslop_{default,grammar}.log`.

### Historical source availability

Historical **source** snapshots for M0/M1 were not found in the working tree,
git object database/reflog, `.cache`, or temporary workspace search. M0 and M1
exist only as frozen raw logs and reports. Therefore:

- Historical rows below are **reference values copied from existing receipts**,
  not reruns of historical source.
- The F3 scaling probe (`core_grammar_f3_integrated_measurement`) is the same
  probe/workload recorded in the frozen M1 log, so current F3 rows are useful
  matched-harness comparisons; host windows still differ and are shared/unpinned.
- M0 `baseline_probe.log` uses the identical 24,320 B JS source
  (`BASE_SOURCE * 256`) but its probe code/loop shape is not available as a
  source snapshot; comparisons are contextual only.
- No cumulative speedup is formed by multiplying or adding experiment ratios.
  Ratios from different probe shapes (F3 64-run loop, attribution probe,
  consolidated interleaved probe) are never combined into a single multiplier.

Historical references and hashes are recorded in
`historical_reference/README.md` and `historical_reference/SHA256SUMS`.

### Measurement protocol and noise

Normal OS scheduling, shared/unpinned host, release + `grammar-dev`, no CPU
pinning or hardware gate. Main runs used interleaved A/B sample order with
per-metric median/p10/p90/min/max and sample lists in raw logs. Host load was
elevated and variable (roughly 5.2/4.2/4.0 before/after main run 2; ~5.2 during
concurrency), with ~1–2 GiB free RAM and active swap. Run 1 vs run 2 absolute
latencies differed materially (e.g. common JS full generated median
5.515 ms vs 3.767 ms) while ratios were stable (generated/procedural 1.688 vs
1.674). Treat absolute cross-window times as diagnostic; prefer matched ratios
and repeated-run ranges. No hardware gate is introduced.

## 2. What changed between milestones

- **M0 → M1 (semantic-representation research):** whole-document fast path,
  zero-copy prepared input, speculative reusable prefix/recovery, sequence
  flattening/inline/boxing reductions, allocation/peak/tree construction work.
  Source unavailable; raw M0/M1 numbers in receipts.
- **M1 → M2 (runtime representation/generalization/coverage):**
  - interned-cell fused runtime tables (u16 directory → unique u64 dictionary,
    sparse fused chain pool, exact transposed GOTO, exact accounting);
  - unambiguous precedence-tier grammars for `js_subset` and `python_subset`
    (expanded syntax coverage; canonical LR suffix-FIRST precompute/hash lookup);
  - generated Python frontend (layout normalization/incremental resume,
    Surface/Outline projection, expanded coverage, projected session hook);
  - procedural Python comparator extended for `not in` / `is not` corpus parity.
  These layers are not separable into historical-source A/B runs because old
  source snapshots are absent; current work shows their combined state and
  per-component signatures described below.

## 3. Artifact footprint and table/grammar build

### Runtime footprint — JS/Python subset (LALR)

| Artifact | M1 frozen JS | M2 current JS | M1 frozen Python (where recorded) | M2 current Python |
|---|---:|---:|---:|---:|
| States / terminals / nonterminals / productions | 145 / 45 / 27 / 80 | 255 / 67 / 52 / 138 | 135 / 45 / 27 / 73 (M0 raw table) | 274 / 79 / 64 / 165 |
| Dense bytes | 42,240 | 122,208 | 39,318 (M0 raw) | 157,718 |
| Compact bytes | 15,856 | 33,040 | 13,856 (M0 raw) | 32,264 |
| Compact / dense | 0.3754 | 0.2704 | 0.3524 (M0) | 0.2046 |
| Fused storage bytes | 162,304 | **64,760** | n/a in M1 frozen JS probe | **84,776** |
| Semantic storage bytes | 162,624 | **65,312** | n/a | **85,436** |
| Fused / dense | 3.842× | **0.530×** | n/a | **0.537×** |
| Fused cells / coverage | 664 / 10.18% | 1,244 / 7.28% | n/a | 1,542 / 7.12% |
| Unique cells | n/a (pre-interned) | 428 (2.51% of 17,085 grid cells) | n/a | 713 (3.29% of 21,646) |

- JS absolute fused storage fell **60.1%** (162,304 → 64,760 B) and semantic
  metadata **59.8%** despite the grammar growing from 145 to 255 states and
  80 to 138 productions. Relative density changed from 3.84× dense to 0.53×
  dense.
- Interned representation accounting asserts `storage_bytes == cell_bytes`
  (exact directory + dictionary + GOTO) with no `unsafe`/padding.

### Cross-language stress grammar footprint (same stress grammars for M1/M2)

| Grammar | M1 dense / compact | M1 fused / semantic | M2 dense / compact | M2 fused / semantic | Fused reduction |
|---|---:|---:|---:|---:|---:|
| `rust_stress` | 190,402 / 29,772 | 766,976 / 767,724 | 190,402 / 29,772 | **99,780 / 100,528** | **−87.0%** |
| `c_stress` | 168,012 / 37,628 | 676,864 / 677,576 | 168,012 / 37,628 | **89,690 / 90,402** | **−86.7%** |
| `cpp_stress` | 249,978 / 49,388 | 841,728 / 842,620 | 249,978 / 49,388 | **133,394 / 134,286** | **−84.2%** |
| `csharp_stress` | 301,856 / 58,086 | 922,624 / 923,568 | 301,856 / 58,086 | **158,482 / 159,426** | **−82.8%** |

Stress compact/dense footprints are identical to frozen M1 (stress grammars
unchanged), isolating runtime representation: fused moves from ~3.7–4.1× dense
to ~0.52–0.54× dense.

### Current grammar/table/build timing and allocator footprint

Run 2 release p50 (run 1 in parentheses where materially different):

- Grammar parse: JS 0.349 ms (0.36), Python 0.383 ms (0.37), stress 0.39–0.83 ms.
- LALR table build: JS **0.759 s** (run 1 0.759 s; another early pass 0.540 s),
  Python **0.697 s** (0.582 s); canonical: JS 0.857 s, Python 0.647 s.
  Shared-host variance is large; values are distributions in raw log.
- Stress LALR table build p50: rust 1.477 s, c 0.847 s, cpp 1.019 s, csharp
  0.719 s — comparable to frozen M1's reported ~0.58–1.30 s/table range; no
  defensible regression/improvement claim without matched-source reruns.
- Fused/semantic table construction p50: JS 1.01/1.00 ms, Python 1.30/1.28 ms,
  stress 1.4–2.5 ms.
- Table-build allocator footprint (one profile): JS LALR 154.9 MB allocated /
  10.0 MB peak extra; Python 121.4 MB / 7.5 MB; codegen string bytes JS 51,264,
  Python 53,343.
- Canonical vs LALR current subset tables: JS canonical 1,833 states,
  873,336 B dense, 457,920 B fused; Python canonical 1,245 states,
  713,130 B dense, 368,656 B fused — a large canonical-table storage cost,
  though runtime uses LALR.

## 4. Common-subset workloads

### JS 24,320 B (`BASE_SOURCE * 256`, 768 top-level items)

Interleaved consolidated probe (run 2 median / run 1 median):

| Metric | M0 pre-semantic raw | M1 frozen raw (F3) | M2 consolidated (run 2 / run 1) | M2 F3 matched harness |
|---|---:|---:|---:|---:|
| Full generated p50 ns | 6,891,003 (different probe) | 3,186,644 | 3,767,268 / 5,515,369 | 4,291,498 |
| Full procedural p50 ns | 2,359,236 | 2,232,503 | 2,250,426 / 3,268,036 | 2,567,659 |
| Generated / procedural | 2.921× | 1.427× | **1.674× / 1.688×** | **1.671×** |
| Full retained tree B (gen/proc) | 417,832 / 462,888 | 417,832 / 462,888 | 417,832 / 462,888 | 417,832 / 462,888 |
| Full allocation B (gen/proc) | 5,274,446 / 1,448,710 | 1,310,914 / 1,448,710 | 1,262,537 / 1,400,326 (single-call profile) | 1,310,921 / 1,448,710 |
| Full peak extra B (gen/proc) | 1,190,088 / 1,311,520 | 1,254,976 / 1,311,520 | 763,384 / 758,488 | 1,254,976 / 1,311,520 |
| Generated steps / nodes | n/a | 17,923 / 4,609 | 27,651 / 4,609 | 27,651 / 4,609 |

Attribution:

- M2 final tree retained bytes and materialized node count are unchanged from
  M1 while parser steps increased **+54.3%** (17,923 → 27,651) and reductions
  **+88.3%** (11,010 → 20,738), matching the tiered/expanded grammar's extra
  transparent productions. That explains the generated/procedural fairness
  regression 1.427× → ~1.67× at identical source and final tree shape.
- Allocation: M2's single-call profile is 1,262,537 B and F3 matched harness
  1,310,921 B vs M1 1,310,914 B (effectively unchanged in F3) and M0 5,274,446
  B (4.18× reduction cumulatively across semantic-research + current);
  isolated peak 763,384 B is unchanged from M1's isolated probe; M0 was
  1,190,088 B.
- M0→M2 absolute full latency is 6.891 → 3.767 ms (~45% lower, contextual), but
  M2 is ~18% slower than M1 in F3 absolute rows (4.291 vs 3.187 ms) with
  procedural also varying 2.568 vs 2.233 ms (+15%), so only the supported
  conclusion is the ratio/work-count change, not a host-independent speedup.

### Stage attribution on common JS (run 2 / run 1 medians)

| Stage | M1 frozen | M2 run 2 | M2 run 1 |
|---|---:|---:|---:|
| Tokenize ns | 311,021 | 295,265 | 386,243 |
| Map tokens ns | 178,554 | 188,698 | 242,361 |
| Recognition reference ns | 162,294 | 247,598 (F3) / 248,635 | 339,720 |
| Recognition fused ns | 79,068 | 216,191 (F3) / 216,922 | 296,145 |
| Recognition fused/reference | **0.487× (2.05× faster)** | **0.873× (~1.15× faster)** | **0.872×** |
| Recognition alloc/peak (ref/fused) | 712/584 B, 864/736 B | 826/698 B, 1,034/906 B | same |
| Semantic reference ns | 2,944,269 | 3,255,157 (F3) / 3,120,053 | 4,442,280 |
| Semantic fused ns | 2,842,190 | 3,469,713 (F3) / 3,315,324 | 4,702,474 |
| Semantic fused/reference | **0.965× (near parity/faster)** | **1.066× (6.6% slower)** | **1.058× (5.8% slower)** |
| Semantic alloc ref/fused B | 995,444 / 994,676 | 946,292 / 1,110,264 (consolidated profile) | 946,292 / 1,110,264 |
| Semantic logical actions / reductions | 17,923 / 11,010 | **27,651 / 20,738** | same |
| Semantic physical dispatches / batches | 12,802 / 3,585 | 23,298 / 4,353 | same |
| Semantic ns/reduction ref/fused (F3) | 267 / 258 | **156 / 167** | — |
| Semantic ns/node ref/fused (F3) | 638 / 616 | **706 / 752** | — |

Attribution:

- Per-reduction cost in the F3 harness dropped ~42% (267 → 156 ns ref; 258 → 167
  fused) but action/reduction count rose 54% / 88% from grammar tiering, so
  absolute semantic stage time is higher than M1. Per-materialized-node is
  slightly worse (638 → 706 ns ref; 616 → 752 fused).
- The interned-cell directory's extra dependent load has a clear execution
  trade-off: fused recognition advantage fell from 2.05× to ~1.15× (constant
  across both runs and F3), and semantic fused now pays ~6% over reference
  instead of near-parity/small win. Storage fell ~60% / ~83–87% on stress;
  this is the central runtime-representation trade-off to resolve next.
- Tokenize/map show only shared-host noise; tokenization/mapping logic did not
  regress materially.

### Python common subset (4,096 B simple assignments) and expanded coverage

Run 2 interleaved medians:

| Workload | Generated p50 | Procedural p50 | Ratio | Generated alloc / peak / retained | Procedural alloc / peak / retained |
|---|---:|---:|---:|---:|---:|
| Common Python FullSyntax (4,096 B) | 1,798,853 ns | 937,468 ns | **1.919×** | 406,260 / 274,008 / 167,976 B | 492,545 / 271,265 / 180,264 B |
| Common Python Outline | 2,773,479 ns | 944,937 ns | **2.935×** | 1,120,960 / 251,048 / 167,976 B | 492,545 / 271,265 / 180,264 B |
| Expanded JS FullSyntax 653 B | 170,399 ns | 84,226 ns | **2.023×** | 48,867 / 30,242 / 16,624 B | 51,510 / 28,150 / 16,376 B |
| Expanded JS FullSyntax 20,896 B | 5,464,853 ns | 2,750,890 ns | **1.987×** | — | — |
| Expanded Python FullSyntax 731 B | 189,962 ns | 89,402 ns | **2.125×** | 44,492 / 29,176 / 16,056 B | 48,377 / 26,697 / 15,072 B |
| Expanded Python FullSyntax 11,696 B | 2,927,001 ns | 1,386,149 ns | **2.112×** | 647,732 / 439,096 / 256,296 B | 704,897 / 393,264 / 240,552 B |

Run 1 (same workload) ratios: common JS 1.688×, common Python 1.921×,
expanded JS 653 B 2.014× / 20,896 B 2.079×, expanded Python 731 B 2.148× /
11,696 B 2.586× (run 1 had a slower Python generated window; run 2 is 2.112×).
Generated FullSyntax allocates fewer total bytes than procedural on every
measured expanded/common case, but retains slightly more tree bytes on expanded
JS/Python and carries more parser steps (e.g expanded Python 11.7 KB generated
19,987 steps vs procedural 3,856; expanded JS 20.9 KB generated 39,907 vs
procedural steps not exposed as full-frontend procedural work). Generated
frontends remain ~1.9–2.1× slower than procedural FullSyntax.

### Scaling (F3 harness, same probe as frozen M1, JS common workload)

| Source B | M1 generated / procedural ns | M1 ratio | M2 generated / procedural ns | M2 ratio |
|---:|---:|---:|---:|---:|
| 0 | 659 / 636 | 1.036× | 645 / 608 | 1.061× |
| 95 | 21,171 / 13,794 | 1.535× | 18,744 / 10,767 | 1.741× |
| 380 | 71,366 / 53,577 | 1.332× | 68,440 / 40,218 | 1.702× |
| 1,520 | 250,689 / 171,707 | 1.460× | 270,429 / 158,890 | 1.702× |
| 6,080 | 922,937 / 634,034 | 1.456× | 1,051,764 / 629,023 | 1.672× |
| 24,320 | 3,186,644 / 2,232,503 | 1.427× | 4,291,498 / 2,567,659 | 1.671× |

M2 procedural times differ across windows (e.g 6 KB comparable, 24 KB +15%),
so absolute generated growth is partly environmental; the generated/procedural
ratio is consistently ~1.67–1.74 at 380–24,320 B vs M1 ~1.33–1.54, a genuine
grammar/execution coverage trade-off. Recognition/semantic scaling rows in
`current_f3_scaling.log`: fused recognition stays ~1.14× faster at 380–24 KB
(M1 ~1.5–2.05×), semantic fused is ~3–7% slower at 380–24 KB (M1 near parity).

## 5. Surface / Outline projection

Run 2 common workloads and F3-free consolidated probe:

| Case | Full generated p50 / alloc / retained | Outline generated p50 / alloc / retained | Procedural Outline p50 |
|---|---:|---:|---:|
| Common JS 24,320 B | 3,767,268 ns / 1,262,537 B / 417,832 B | **4,934,246 ns / 3,194,405 B / 368,680 B** (1.31× full, 2.53× alloc) | 2,082,072 ns |
| Common JS Surface | — | 5,114,951 ns / 3,194,405 B / 368,680 B | 2,125,261 ns |
| Common Python 4,096 B | 1,798,853 ns / 406,260 B / 167,976 B | **2,773,479 ns / 1,120,960 B / 167,976 B** (1.54× full, 2.76× alloc) | 944,937 ns |

The projection cuts reduce retained tree bytes modestly (JS 417,832 →
368,680, 256 opaque regions; Python simple assignment source has 0 opaque
regions and no cut reduction), but the generated projection path is slower
and allocates more than the generated FullSyntax fast path. Procedural
Outline is near FullSyntax for JS/Python. This points at the projection/item
driver not sharing the document fast path, and is a concrete frontend
bottleneck rather than a parser-core floor.

### Expanded projection/session contract gaps (observed, not fixed here)

`observed_contract_gaps.log` (reproducible via
`tests/consolidated_contract_gap_probe.rs`):

- Expanded JS (653 B) generated Outline and Surface: `Recovered`, 4 diagnostics,
  1 opaque region, lossless; procedural Outline/Surface `Complete`, 0
  diagnostics.
- Expanded Python (731 B) generated Outline and Surface: `Recovered`,
  13 diagnostics, 2 opaque regions, lossless; procedural `Complete`, 0
  diagnostics.
- Expanded JS and Python FullSyntax incremental sessions: initial session tree
  differs from fresh parse; after a same-length valid edit session returns
  `Recovered` with 4/13 diagnostics while fresh parse returns `Complete`;
  `fallback=None`, bytes_lexed small (3–4 B).
- Small projection fixture tests (`tests/generated_frontend_coverage.rs`)
  still pass Complete; this is specifically a broad-corpus/session-path
  contract gap, not silent corruption (lossless validation passes).

## 6. Recovery, incremental execution, memory lifecycle, concurrency

### Recovery (current, normalized source cases)

| Case | Source B | Status / diag | p50 latency | Alloc / peak extra / retained | Work tokens / steps / nodes / reparsed tokens / reparsed bytes |
|---|---:|---|---:|---:|---|
| Common JS near-EOF `let x = 1 +` | 24,238 | Recovered / 1 | 3,744,111 ns | 1,248,813 / 736,988 / 416,416 B | 11,996 / 27,566 / 4,593 / 11,230 / 24,238 |
| Common JS middle invalid brace | 12,258 | Recovered / 1 | 1,908,191 ns | 635,533 / 370,192 / 210,640 B | 6,065 / 13,945 / 2,326 / 5,677 / 12,258 |
| Expanded JS missing semicolon | 1,318 | Recovered / 1 | 333,916 ns | 95,309 / 59,116 / 33,504 B | 919 / 2,519 / 378 / 867 / 1,318 |
| Expanded Python missing expr | 1,467 | Recovered / 1 | 358,245 ns | 85,798 / 56,930 / 32,320 B | 844 / 2,524 / 376 / 843 / 1,467 |
| Expanded Python Outline malformed | 128 | Recovered / 1 | 27,483 ns | 20,988 / 5,968 / 1,936 B | 47 / 111 / 19 / 69 / 128 |

All cases preserve lossless source and do not silently complete. Frozen M1
recorded different recovery probe cases/ratios (e.g fast/canonical ~0.80–0.97);
they are not directly comparable and no speedup is inferred.

### Incremental lexing/parsing (current, run 2)

| Case | Source B | Incremental p50 | Fresh p50 | Ratio | Reuse evidence |
|---|---:|---:|---:|---:|---|
| JS FullSyntax session (common) | 24,320 | **414,833 ns** | 3,263,102 ns | **0.127×** (~7.9× faster) | bytes_lexed 3 (0.012%), reused_nodes 767, reparsed_tokens 14, initial/fresh tree equal, fallback none |
| Python FullSyntax session (projection source) | 121 | **6,807 ns** | 23,738 ns | **0.287×** (~3.5× faster) | bytes_lexed 3 (2.48%), reused_nodes 2, reparsed_tokens 6, fallback none |
| Python Outline session (projection source) | 121 | **19,935 ns** | 21,331 ns | **0.935×** (6.5% faster) | bytes_lexed 3, reused_nodes 0, reparsed_tokens 64, fallback none |
| Incremental lex JS | 24,320 | **166,558 ns** | 468,017 ns | **0.356×** (~2.8× faster) | bytes_scanned 3, reused_tail_tokens 12,019, reused_segments 2 |
| Incremental lex Python expanded | 2,924 | **25,261 ns** | 128,506 ns | **0.197×** (~5.1× faster) | bytes_scanned 3 (0.103%), reused_tail_tokens 1,610, reused_segments 2 |

Run 1 JS full incremental ratio was 0.129 (531,880 / 4,122,580 ns), consistent.
The projected Python session shows weak incremental benefit (0.935×) because
projection parsing/recomputation dominates and no nodes are reused; expanded
session sources currently hit the contract gap above. Incremental lexing is
strong and stable; parsing reuse is strong on common JS/Python full sessions.

### Memory lifecycle

Single-call profile and 8-cycle parse/drop lifecycle (run 2):

| Workload | Retained tree B | Peak extra B | Max live-after-drop delta (8 cycles) |
|---|---:|---:|---:|
| JS generated common 24,320 B | 417,832 | 763,384 | 192 B (max) |
| JS generated expanded 653 B | 16,624 | 30,242 | 192 B |
| Python generated expanded 731 B | 16,056 | 29,176 | 192 B |
| Python generated Outline 121 B | 1,688 | 5,200 | 192 B |

Live allocations return to baseline after each cycle (only allocator/counting
probe residual 32–192 B); no retained-tree leak observed. Table build memory
is the larger transient footprint (JS ~155 MB allocated / 10 MB peak; Python
~121 MB / 7.5 MB per build), relevant to repeated runtime table construction.

### Concurrency (separate probe without counting allocator, run 1)

Shared host, 1/2/4 threads, 4 parses/thread, 5 rounds, median wall-scale:

| Workload | 1 thread | 2 threads | 4 threads | 4-thread throughput vs 1 |
|---|---:|---:|---:|---:|
| JS generated common 24,320 B | 249.1 ops/s | 454.7 | **815.4** | 3.27× |
| JS procedural common | 439.0 | 752.5 | **1,482.5** | 3.38× |
| Python generated expanded 1,604 B | 1,713.9 | 3,454.5 | **6,526.9** | 3.81× |
| Python procedural expanded | 3,910.8 | 6,864.3 | **12,828.4** | 3.28× |
| JS generated expanded 2,208 B | 1,286.5 | 2,518.6 | **4,971.9** | 3.87× |
| Mixed generated (2 JS + 2 Python at 4 threads) | 209.2 | 406.6 | **803.9** | 3.84× |

No shared-table corruption or crash; generated throughput scales at least as
well as procedural on this probe. Small Python/JS expanded workloads include
thread start/join overhead; treat as a coarse sanity check under shared-host
scheduling, not a hardware scalability gate. These numbers are not comparable
to counting-allocator latency rows.

## 7. Attribution summary and next research direction

1. **Runtime representation footprint:** decisive win. On unchanged stress
   grammars fused storage is −82.8% to −87.0% and semantic metadata similarly;
   JS subset fused storage is −60.1% despite a much larger grammar. Interned
   cell directory is now lower than dense storage.
2. **Runtime table execution trade-off:** the main regression. Fused
   recognition speedup fell from 2.05× (M1) to ~1.15× (M2, stable across runs
   and F3 sizes); fused semantic is ~6% slower than reference (M1 near parity
   or slightly faster). The directory-dependent load and decode path are the
   likely causes; this is the strongest candidate for a runtime-table
   representation follow-up (e.g. hot/cold or tagged/dense hybrid, 2-level
   fused decode, bit-packed IDs, or caching directory in layout) evaluated
   jointly on storage, lookup, and end-to-end.
3. **Grammar coverage/tiering trade-off:** expanded grammar adds 54% parser
   steps and 88% reductions on unchanged common JS source with unchanged final
   tree, driving the generated/procedural ratio from 1.43× to ~1.67× and
   semantic total time above M1 even though per-reduction core cost improved.
   Next step: reduce transparent-tier reduction overhead (grammar lowering /
   nullable/unit-production elimination or parser execution specialization)
   while retaining unambiguous precedence and coverage; validate with action
   counts and per-reduction cost, not just latency.
4. **Frontend fast-path coverage:** generated FullSyntax gets large allocation
   and incremental benefits, but generated Outline/Surface and expanded
   incremental sessions do not share the complete document fast path: clean
   common Outline is slower than FullSyntax, expanded projection returns
   Recovered on broad valid corpora, and expanded sessions return Recovered
   after edits. Fixing path parity/support is higher-value than further
   micro-optimizing the common full path; Python generated remains ~1.9–2.1×
   slower than procedural.
5. **Common full-tree progress:** retained tree shape/bytes and isolated peak
   are unchanged across the milestone (417,832 B, 763,384 B), while M0→M2
   allocation dropped ~4.2× and common JS full latency is ~45% lower than M0
   contextually; M1→M2 is a mixed trade-off. Keep storage win, recover fused
   execution and action-count efficiency, and close projection/session
   contract gaps before adding more grammar features.

## 8. Verification and artifact map

- `tools/check.sh`: PASS — `verify_check_sh.log` (format, architecture rules,
  clippy default/analysis/grammar-dev `-D warnings`, default+analysis tests,
  grammar-dev qualification, package hygiene).
- Full `cargo test --features grammar-dev -- --test-threads=1`: **273 passed,
  0 failed, 21 ignored** (18 prior manual/oracle + 3 new manual benchmark probes)
  — `verify_all_grammar_tests.log`.
- `cargo clippy --all-targets` default/analysis/grammar-dev `-D warnings`: PASS
  — `verify_clippy_*.log`.
- `cargo check --no-default-features`: PASS — `verify_no_default_check.log`.
- `deslop-please` default + grammar-dev: both `ok`; default still reports one
  pre-existing stale `.deslop-allow` entry (allowlist untouched) —
  `verify_deslop_*.log`.
- Historical baseline files were not modified; reference paths/hashes in
  `historical_reference/`.
- Main comparison report: this document. Raw receipts and source checkpoints:
  `.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-milestones-20261219/`.
