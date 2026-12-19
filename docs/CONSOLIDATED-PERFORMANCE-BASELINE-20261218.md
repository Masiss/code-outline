# Consolidated Performance Baseline — Semantic Representation Iteration Closeout

**Date:** 2026-12-18  
**Tree:** continuing working tree at `b4ce57932f62f00f770159a184792d6149294253`
(dirty; all semantic-representation changes are uncommitted).  
**Purpose:** close the current research iteration with one coherent current-state
baseline. Earlier experiment logs measure different steps, harnesses, and host
windows; **their speedups are not composable** (for example, recognition fusion
and whole-document fast execution overlap different work, and F3/research probes
use different repetition patterns). Future runtime-table and cross-language work
must compare against this snapshot or a fresh matched run, not multiply old
ratios together.

## Measurement context

- Rust 1.98.1, Cargo 1.98.1, release build, `grammar-dev` feature.
- Linux `masus` 7.3.7-arch1-1, x86_64, shared/unpinned host.
- Before: load ~3.41 / 6.04 / 5.85; memory 8.2 GiB free-ish; CPU pressure some
  avg300 ~2.15%. During/after: load ~3.14 / 5.81 / 5.78; CPU pressure slightly
  lower. Background desktop/runtime processes active; individual timings are
  diagnostic, not dedicated-host migrations.
- Compiler/test logs and host snapshots:
  `.cache/code-parser-20261215/phase12-20261217/receipts/iteration-close-baseline-20261218/`
  (`host_session_before.txt`, `host_session_after.txt`, raw logs, this README).
- No production default changed. All parity/resource assertions in probes passed.

## 1. Main workload: 24.32 KB / 768 top-level items

From `f3_integrated.log` (64 runs per row, all sizes also recorded):

### Full syntax tree, generated LALR vs procedural frontend

| Metric | Generated | Procedural | Ratio |
|---|---:|---:|---:|
| ns / parse | 3,186,644 | 2,232,503 | 1.427× |
| retained tree bytes | 417,832 | 462,888 | 0.903× |
| allocated bytes / parse | 1,310,914 | 1,448,710 | 0.905× |
| peak extra bytes / parse | 1,254,976 | 1,311,520 | 0.957× |
| top-level items | 768 | 768 | — |

### Recognition and semantic stages

| Stage / metric | Reference controlled | Fused | Ratio (fused/ref) |
|---|---:|---:|---:|
| Frontend tokenize ns/parse | — | 311,021 | — |
| Frontend map tokens ns/parse | — | 178,554 | — |
| Recognition ns/parse | 162,294 | 79,068 | 0.487× (2.05× faster) |
| Recognition allocated bytes/parse | 712 | 584 | 0.820× |
| Recognition peak extra bytes/parse | 864 | 736 | 0.852× |
| Semantic ns/parse (F3 harness) | 2,944,269 | 2,842,190 | 0.965× |
| Semantic allocated bytes/parse | 995,444 | 994,676 | 0.999× |
| Semantic peak extra bytes/parse | 769,336 | 1,261,232 | harness-retained outlier* |
| Semantic retained bytes | 417,832 | 417,832 | 1.000× |
| Semantic ns / reduction | 267 | 258 | 0.966× |
| Semantic ns / node | 638 | 616 | 0.966× |

\* The F3 fused peak includes retained result material across repeated calls in the
probe; the isolated research probe reports generated peak 763,384 B vs procedural
758,488 B, retained 491,592 B for generated and baseline item (procedural
553,032 B). Steps/reductions are identical
(17,923 / 11,010; 4,609 materialized nodes, 2,048 inline + 2,561 boxed, 16,640
child entries). Fused dispatches 12,802 vs 17,923 logical actions; fused batches
3,585; fused actions 8,706.

### Separate research-probe window (current code, same tree)

- Full non-interleaved: generated 4,404,050 ns vs procedural 3,031,396 ns;
  allocation 1,310,914 vs 1,448,710 B; retained 417,832 vs 462,888 B.
- Full interleaved: generated 4,286,276 ns vs procedural 3,047,480 ns
  (1.4065×); same generated allocation/peak as F3.
- Semantic non-interleaved: ref 3,361,920 ns vs fused 3,378,127 ns (1.0048×);
  interleaved ref 3,078,452 vs fused 3,161,658 (1.0270×); profiled ref
  3,348,213 vs fused 3,023,969 (0.9032×). This confirms semantic fusion is
  near parity and noisy across windows, not a stable speedup; do not quote one
  window as a fixed gain.

## 2. Runtime artifact footprint (current representations)

Fresh `runtime_artifacts.log` (generated JS subset `js_subset`):

| Quantity | Value |
|---|---:|
| Terminals / nonterminals / productions / states / conflicts | 45 / 27 / 80 / 145 / 0 |
| Total table cells (`states × terminals`) | 6,525 |
| Action codes bytes | 26,100 |
| GOTO bytes | 15,660 |
| Production RHS-length + LHS bytes | 80 + 160 |
| Dense table bytes | 42,240 |
| Compact table bytes | 15,856 (0.3754× dense) |
| Fused recognition storage bytes | 162,304 |
| Fused recognition cells / coverage | 664 / 10.18% of all cells |
| Fused semantic storage bytes | 162,624 |
| Fused vs dense / vs compact | 3.842× / 10.239× (semantic 3.849× / 10.256×) |

Fresh cross-language stress grammar lifetimes (`cross_language_stress.log`,
three table builds per grammar):

| Grammar | Terminals | States | Conflicts | Dense B | Compact B | Fused B | Semantic B | Fused cells / total | Coverage |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| rust_stress | 67 | 338 | 252 | 190,402 | 29,772 | 766,976 | 767,724 | 646 / 22,646 | 2.85% |
| c_stress | 72 | 296 | 1 | 168,012 | 37,628 | 676,864 | 677,576 | 1,337 / 21,312 | 6.27% |
| cpp_stress | 86 | 370 | 1 | 249,978 | 49,388 | 841,728 | 842,620 | 2,079 / 31,820 | 6.53% |
| csharp_stress | 96 | 406 | 1 | 301,856 | 58,086 | 922,624 | 923,568 | 2,088 / 38,976 | 5.36% |

- Fused storage is ~3.8–4.1× dense and ~16–26× compact on these grammars;
  semantic is within ~0.1% of recognition fused size.
- Stress table build costs (3 runs): ~0.58–1.30 s/table; fused construction
  ~0.69–1.08 ms; semantic construction ~0.67–1.02 ms; lifecycle allocations
  ~437–604 MB over 3 build cycles and live-after ~44–46 KB.
- Stress fused execution (multiplier 32) remains faster than reference on these
  small inputs: rust 18.0→9.1 µs/parse (35.9→91.3 Mtok/s), c 4.55→1.79 µs
  (21.4→48.2 Mtok/s), cpp 3.33→2.07 µs (28.8→46.4 Mtok/s), csharp 3.58→1.41 µs
  (35.7→90.9 Mtok/s). These are baseline data, not a license to preserve current
  footprint; any table change must re-measure throughput and parity.
- Accounting caution: `storage_bytes()` reports `Vec` *capacity* × element size
  for fused cells and GOTO columns. The observed `js_subset` fused cells vector
  has logical length 9,344 but capacity 18,560 (45% spare) because a synthetic
  fallback row is pushed after exact `state_count × stride` reservation; this
  is one concrete opportunity to separate logical size, allocation capacity, and
  representation layout before choosing a new design.

## 3. Recovery / fallback current end-to-end behavior

From `current_workloads_probe.log` (matched current tree):

- Clean 24.32 KB fast path vs canonical item driver: **0.799×** (fast 4.65 ms
  vs 5.82 ms), allocation 1.263 MB vs 2.697 MB, retained/peak 763,758 vs
  697,760 B, work tokens 12,041 both, steps 17,936 vs 20,240.
- Malformed/recovered near-EOF, start, middle-suffix and
  recovered-then-unrecoverable: **0.802–0.810×**; middle invalid-brace prefix
  salvage **0.965×**. Allocation roughly halved on full recovered cases
  (1.25–2.14 MB vs 2.70–4.27 MB); peak extra +6–9.5%; steps/nodes reflect
  actual reuse. Every case reports exact parity tree/status/diagnostics/tokens/
  reparsed accounting.
- Zero-copy input A/B (6,080 B, 64 interleaved runs, current window): borrowed
  vs owned latency **1.038×** (785,248 vs 815,016 ns; prior windows 1.027–1.040×),
  allocation **-32.9%** (192,820 vs 287,348 B), peak extra **-40.9%**
  (142,456 vs 241,144 B), identical work tokens/steps/nodes.

## Post-baseline follow-up

The open runtime-representation iteration has its own post-change measurements
and receipts in `docs/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md`.
This document remains the frozen closeout baseline for comparisons; those
post-change numbers do not retroactively alter it.

## How to use this baseline

1. For runtime-representation changes, use JS subset + all four stress grammar
   artifact table and throughput metrics, plus build/lifecycle memory. Record
   logical bytes, capacity bytes, peak/retained, and parser work counters; never
   compare only a benchmark ratio from a different harness.
2. For cross-language generality, compare full-tree generated/procedural cost,
   recovery/fallback parity, and table footprint on a second grammar/front-end,
   not only generated JavaScript.
3. Treat time deltas below ~5–10% on this shared host as provisional unless a
   matched interleaved run or a dedicated measurement window confirms them.
4. Historical improvement figures live in earlier iteration receipts and the
   research report; they are context, not additive multipliers for this baseline.

## Receipt map

`receipts/iteration-close-baseline-20261218/`:
- `runtime_artifacts.log` — JS subset artifact footprint probe.
- `current_workloads_probe.log` — fallback costs, semantic attribution,
  zero-copy A/B.
- `f3_integrated.log` — F3 size matrix including empty/24 KB boundary.
- `cross_language_stress.log` — stress table lifecycle + throughput.
- `host_session_before.txt`, `host_session_after.txt`.
