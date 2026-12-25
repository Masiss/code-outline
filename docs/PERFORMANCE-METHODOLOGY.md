# Performance and Measurement Methodology

> **Record only (non-normative).** Measurement protocol referenced by qualification; PRODUCT gates live in [../PRODUCT.md](../PRODUCT.md) and execution rules in [../AGENTS.md](../AGENTS.md).

Status: living normative protocol (renamed from `CORE-PERF-METHODOLOGY-20261217.md`
during post-M3 documentation consolidation). The numbered sections and dated
appendices below were predeclared before their respective measurements; they
are preserved so thresholds and methods are not rewritten after seeing results.
Current qualification evidence is indexed in [EVIDENCE.md](EVIDENCE.md), with
verification state in [QUALIFICATION.md](QUALIFICATION.md). Raw receipts live
in the ignored workspace cache (`.cache/code-parser-20261215/phase12-20261217/receipts/`),
not in Git. No private developer path is required to reproduce synthetic
workloads; host-specific checksums and limitations are recorded in receipts.

## 0. Operational rules for current measurements

These rules apply to new research/optimization work without changing the
predeclared gates below:

- Record host/process state immediately before and after every measurement:
  load, memory/swap/pressure, affinity/governor, and competing CPU consumers.
  Allocate one logical condition per fresh child process where practical.
- Prefer matched comparisons of the same probe/workload/source shape. When a
  shared host drifts with run order, use interleaved alternating processes and
  report every sample plus median and range; do not present unmatched absolute
  cross-window latencies as speedups.
- Mark single-run results as single-run uncertainty. Structural, work-counter,
  allocator-byte, and exact-equality checks are deterministic evidence separate
  from noisy timing medians.
- Report logical work (`steps`, reductions, nodes) separately from physical
  dispatch/fusion/tail-cache counters. Optimizations must preserve observable
  status, diagnostics, tree/schema/lossless contracts, budgets, and accounting
  unless an explicit contract change is approved.
- Preserve raw stdout/stderr, host snapshots, commands, toolchain, and source
  manifests/checkpoints under the ignored receipt directory; cite them in
  [EVIDENCE.md](EVIDENCE.md). Do not commit raw receipts, tarballs, build
  outputs, or logs.
- Exploratory or mismatched probes are not definitive conclusions. F2/F3 formal
  stable-host gates remain subject to their predeclared rules; historical
  shared-host results do not waive them.

Results and raw receipts are recorded separately in
`.cache/code-parser-20261215/phase12-20261217/` and summarized in the frozen
historical record [archive/CORE-IMPLEMENTATION-20261216.md](archive/CORE-IMPLEMENTATION-20261216.md).

## 1. Measurement environment and protocol (Q9/Q10)

- Pin toolchain: Rust 1.98.1 (`rustc --version` recorded in receipts), release
  profiling build (`CARGO_PROFILE_RELEASE_DEBUG=true` / symbols retained where
  available; no code-size-only `lto`/`panic=abort` changes unless recorded).
- Host/process capture: the orchestrator records, immediately before and after
  each child measurement: UTC timestamp, `/proc/loadavg`, `/proc/meminfo`,
  `/proc/pressure/memory`, CPU affinity and scaling governor, top CPU/memory
  processes, plus `/usr/bin/time -v` CPU user/system/wall/exit/max RSS and the
  child's own `/proc/self/smaps_rollup` PSS/RSS and `/proc/self/status` VmHWM
  where applicable. All receipts and stderr are preserved raw.
- Execution protocol: one logical condition per fresh child process; child is
  pinned with `taskset -c 19` when available. Each condition runs one warmup
  plus the declared timed repeats (default 3; repeats recorded individually).
  We report every sample and median/min/max, never only a best pass. A condition
  run once is explicitly flagged as single-run uncertainty. No threshold is
  evaluated across differing host load/governor states without noting it.
- Correctness precedes performance: a measurement is rejected if the expected
  lossless/schema/status/deterministic/fresh-parse-equivalence checks fail.
- Profiling fallback: `perf` is not installed and
  `/proc/sys/kernel/perf_event_paranoid=2`; profiling evidence therefore uses
  explicit phase timings (tokenize vs parse; grammar/table/codegen; LR vs
  procedural), work counters, and a process-local counting allocator in the
  measurement binary (never in the library). This limitation is reported.

## 2. Workloads (frozen generators/digests recorded by each probe)

All synthetic sources are ASCII and generated deterministically by the probes;
each run prints source bytes, unit count, and FNV-1a digest.

1. **Full-syntax scaling workloads** (`examples/core_perf_probe`): generated JS
   and Python sources with top-level functions, classes, methods, conditionals,
   loops, arrays, calls and comments. Sizes: 64, 256, 512 units for baseline;
   larger sizes for hardware-ceiling probing.
2. **Selective plans**: `FullSyntax` and `Outline` on the same source; Surface
   may be measured when relevant.
3. **Incremental edit traces** (7 classes, selected on deterministic JS/Python
   sources):
   - T1 `inplace`: repeated same-length token replacements in one statement.
   - T2 `alternating_ends`: alternate edits near source beginning and end.
   - T3 `boundary_insert_delete`: insert/delete lines at top-level item/chunk
     boundaries (exercises widening/fallback).
   - T4 `delete_most`: replace most of a large document while retaining one
     old subtree/snapshot.
   - T5 `undo_redo`: thousands of alternating edit/inverse-edit revisions.
   - T6 `retain_snapshots`: retain every Nth snapshot, then release all.
   - T7 `retain_one_old`: retain one early snapshot across many edits, then
     release it.
   Each trace records end-to-end edit latency (including snapshot creation when
   performed), summed `WorkCounters`, fallback causes, allocation traffic/peak,
   live tree retained bytes, current/peak RSS/PSS, and post-release live
   allocations/RSS. Final and sampled structural equality against fresh parse
   is mandatory.
4. **E1 Gate 2 corpora** (`examples/e1_gate2_probe`): existing checked-in
   `js_subset` and `python_subset` model grammars and `valid_corpus(units)` /
   `malformed_corpus` generators plus pathological fixtures. Conditions:
   table build/codegen for all 6 grammars (canonical LR(1) and LALR(1));
   parse throughput for JS/Python canonical, LALR, and procedural recognizer on
   matched token streams; malformed recovery status comparisons; GLR ambiguity
   and branch-cap checks; compact/dense table and generated-source sizes.

## 3. Predeclared Gate 2 decision rules (E1)

A generated LR/GLR backend can become the default recognition backend only if
**all** functional rules pass and the efficiency rules below hold:

- **F1 functional**: all model/pathological grammars parse/build as designed;
  zero unresolved conflicts except explicitly declared GLR fixtures; valid
  corpora are `Complete` under canonical LR(1), LALR(1), and procedural
  recognizer with zero diagnostics/skips; canonical and LALR acceptance agrees;
  malformed corpora are never silently `Complete`; coverage checks reach all
  reachable productions/scanner terminals; generated tables are deterministic
  and fresh.
- **F2 efficiency (predeclared)**: LALR(1) compact table <= 64 KiB per model
  language; compact <= 0.5 dense bytes; single LALR table build <= 2.0 s;
  LALR parse median throughput >= 0.5x procedural on the same token stream at
  256 corpus units; generated table source codegen deterministic.
- **F3 integration**: generated runtime must expose/plan integration required
  for lossless syntax output/events, projection cuts, validated incremental
  reuse, bounded recovery/GLR and resource accounting. If interfaces are
  absent, the decision is **retain procedural as default, keep generated
  backend as opt-in grammar-dev research**, even if F1/F2 pass. Contract
  freeze may allow both backends behind `Frontend`; no unverified switch.
- Measured values and any failed rule are reported as gate-open, not waived.


### F3 workload output contracts (integration qualification)

Keep these three timings and output contracts separate; they are attribution
layers, not three new performance gates:

1. **Recognition-only:** input is an already prepared token stream and a fixed
   table/runtime representation. Output is the complete LR outcome contract
   (status, diagnostics, logical work/resource counters, recovery/GLR accounting
   and used productions). Report lexing/token conversion/table construction
   separately; do not call this frontend latency.
2. **Recognition + semantic construction:** same grammar/token/source revision
   and limits, with semantic values and constructed semantic trees as the output.
   Compare the full semantic result (accepted branches/ambiguity, node kinds,
   spans/fields/trivia, diagnostics, recovery and resource status), not just
   acceptance. Report semantic construction/allocation costs explicitly.
3. **Production lossless tree:** output is the existing frontend's validated
   source-associated tree plus status/diagnostics, with schema validation and
   exact lossless source reconstruction. Projection/included-range/session
   cases are separate matched workloads with their own declared output
   contracts. The end-to-end timing includes lexing, token mapping, cut
   discovery/materialization, semantic construction/tree reuse and session
   bookkeeping; component timings may attribute these costs but must not replace
   the end-to-end result.

Every optimized/reference comparison holds source, tokens where applicable,
limits, schema and observable output contract constant. A recognition result
cannot substitute for semantic/tree parity, and a tree-construction timing
cannot be inferred from LR action counts.

## 4. Predeclared performance/memory/incremental thresholds (future migration gates)

These are provisional thresholds for the new core foundation; legacy migration
thresholds remain per the dated qualification records and require a paired baseline (see [QUALIFICATION.md](QUALIFICATION.md)).
A failed threshold is reported and investigated; it is not hidden or waived.

- **P1 throughput (single-core release, synthetic baseline)**: median
  `FullSyntax` parse throughput >= 10 MiB/s for both JS and Python at 512
  units, with lossless/schema/complete checks passing.
- **P2 memory scaling**: peak live allocated bytes during parse <= 128x source
  bytes (counting allocator), and peak RSS <= 1 GiB for the 512-unit baseline;
  allocation bytes/input and wall time scaling from 64→256→512 units must stay
  within 0.8–1.25 exponent around linear; no unbounded growth across repeated
  parse/drop cycles.
- **P3 incremental selectivity**: for supported in-place/alternating traces on
  the 512-unit source, median incremental edit latency <= 25% of median fresh
  full-parse latency; median `bytes_lexed` and `bytes_reparsed` <= 25% source
  length; zero fallbacks on T1 in-place replacement; fallback rate <= 5% on T2;
  reused nodes/bytes must be non-zero when the edit is local.
- **P4 long-history memory reclamation**: after releasing retained snapshots in
  T4/T6/T7, counting-allocator live bytes return to <= 1.5x the current live
  session working set (or <= 1.25x initial open allocation when no old snapshot
  is intentionally held), old snapshots remain valid before release, and
  repeated retain/release cycles show no monotonic live-byte growth. Current
  tree retained bytes must equal the declared live tree; process RSS/PSS is
  reported even when allocator arenas retain memory.
- **P5 hardware ceiling**: determine the largest tested synthetic workload that
  completes under a 2 GiB address-space cap (`ulimit -v`) with correct status,
  bounded linear memory/time, and no crash; report observed source bytes,
  peak RSS/PSS, allocation ratio, and extrapolated ceiling. Adversarial budget
  limits must return explicit `ResourceExceeded`/partial statuses rather than
  panic/OOM.

## 5. Reporting

Raw receipts live under
`.cache/code-parser-20261215/phase12-20261217/receipts/<run-id>/` with a
`SHA256SUMS` manifest. Each report states host caveats (shared desktop/load,
powersave governor, single-run vs repeats), exact commands, pinned revisions
(`rustc 1.98.1`; Tree-sitter study at
`e1cd46a8f2b029821a8bbd049b56d436bf37ce37`), and separates verified facts from
inferences. No blanket Tree-sitter competitiveness claim is made.

## Phase 12 continuation 2 — hardware-counter profiling protocol (2026-12-17)

- `perf`/`valgrind` binaries are absent; `tools/perf_exec.c` is a small wrapper
  using `perf_event_open` for cycles, instructions, branch misses, cache
  references and cache misses, reporting raw/enabled/running/scaled counts.
- `--two-stage` is required for parse-loop attribution: the child stops before
  exec, the parent opens events disabled, then waits for a second SIGSTOP raised
  by `e1_profile_probe` **after table/corpus setup and warmup**. Events are
  enabled only for the timed parse loop. `E1_PROFILE_WAIT_STOP=1` enables the
  second stop.
- All measurements used `taskset -c 0`, verified host load/memory/governor
  before and after, and kept raw outputs under
  `.cache/code-parser-20261215/phase12-20261217/receipts/e1-canonical-f3-opt-20261217/`.
- `e1_profile_probe` reports logical trace counters (action/goto lookups, stack
  pushes/pops, state-stack read/write bytes, peak depth, single-symbol reduction
  groups) alongside measured wall/cycles/instructions.
- Decisions from this profile: keep VecReserved32 (inline64 within ±2% wall but
  +8.4% instructions and overflow branches), reject branchless dispatch for now
  (branch misses ~116 JS / ~34 Python per parse vs ~9.5M/9.3M instructions),
  integrate macro reduction fusion + in-place single-symbol reduction + deferred
  outcome finalization, and do not freeze representation while F2/F3 are open.
- Host caveat: absolute timings and procedural baseline vary with CPU frequency/
  governor and load; only within-run ratios and same-host A/B binaries are used
  for decisions.

### Counter validation and caveats (added 2026-12-17)

- Current wrapper: `tools/perf_exec.c` records `cycles`, `instructions`,
  `branch_instructions`, `branch_misses`, `cache_references`, `cache_misses`,
  with `exclude_kernel=1`, `exclude_hv=1`, `inherit=0`, per-task child scope,
  and enabled/running scaling metadata. Always check `running == enabled`
  before trusting a counter as unmultiplexed; if not, use `.scaled` and report
  the ratio.
- Calibration evidence is stored in `receipt/calibration/`:
  - branch predictable: ~263 misses on ~45.5M branch instructions;
  - branch random: ~10.0M misses on ~40.1M branch instructions (event responds);
  - pointer chase 16 KiB vs 32 MiB: cache-references ~2.3k vs ~5.0M,
    cache-misses ~0.77k vs ~4.7M (generic cache events respond to working-set
    misses; they are not L1D hit counts).
- Parser instruction counts are stable (~9.5M JS / ~9.3M Python per parse), but
  generic cache-reference and branch-miss events show run-to-run variance on the
  same deterministic run. Do not publish precision claims from a single sample;
  use instruction/work counts and A/B timing for decisions, and profile larger
  grammar/table working sets separately before extrapolating.
- Timing scope is verified by comparing wrapper `enabled` time with probe
  `elapsed_ns` (~0.1% window overhead for the 100-iteration run).

## Direct/closure/stress experiment methodology addendum (2026-12-17 continuation)

- Direct-coded codegen must be qualified on both elapsed samples and hardware
  counters with CPU pinning on each available core class. On this host CPU 6
  (high-frequency class) produced running == enabled PMU counters, while CPU
  14/19 (lower-frequency class) produced running == 0; timing-only results for
  those cores show a core-class sensitivity (direct code F2 ratio 0.79x/0.57x
  on CPU 6 vs 0.45x/0.36x on CPU 14) that a single-core result hides. Record
  the selected CPU/core class, governor/frequency, host load and any noisy
  background processes; prefer cycles/instructions/work ratios when powersave
  frequency state is unstable.
- Generated-code qualification includes code size, generation time, release
  compile time and peak compiler RSS, not only parser runtime. Naive direct
  codegen was rejected for cross-language stress after four stress modules
  (2.1 MB Rust source) ran >5 min release compilation without finishing; the
  synthetic K=120 module generated 3.99 MB source and was size-only.
- Closure qualification counts lookup/applied/closed reductions and scalar
  actions with `parse_with_closure_tracked`, asserts exact `LrOutcome` equality
  on valid, malformed and limit cases, reports table bytes (lookup + compact
  entries + pair arrays + recipes) and build time, and distinguishes mask
  accounting (≤128 productions) from recipe-replay accounting (>128).
- Stress grammars are synthetic grammar-dev models with explicit token classes;
  their token streams exercise grammar structure and recovery, not production
  language lexers. Comparing JS/Python procedural speedups against cross-
  language runtime/closure timing is not an apples-to-apples F2 gate substitute
  for other languages; it is a scaling/robustness check.


## Recognition kernel H counter addendum (2026-12-17)

`e1_profile_probe --engine kernel` runs kernel H (predecode + constant_goto +
cached_top) through the same two-stage `tools/perf_exec.c` scope as the runtime
receipts. On CPU6 / powersave / 256 units / 100 iterations, same-host runtime vs
kernel H: JS wall 0.722 -> 0.583 ms, cycles 3.32M -> 2.55M, instructions 9.20M ->
9.14M, cache misses 129.5 -> 202.4 per parse; Python wall 0.698 -> 0.530 ms,
cycles 3.22M -> 2.36M, instructions 8.96M -> 8.70M, cache misses 100.7 -> 150.3
per parse. Branch misses stay ~30 per parse (~1.8-2.0M branches). Receipt:
`.cache/code-parser-20261215/phase12-20261217/receipts/kernel-hw-counters-20261217/`.

## Follow-up qualification protocol (predeclared after 2026-12-18 receipt)

This is a measurement protocol, not a new roadmap or a change to any gate. It
is to be executed only in a stable measurement window; the 2026-12-18
`integrated-qualification-20261218` timing attempt is diagnostic and does not
qualify against this follow-up.

### F2 distribution and confidence

- Keep the formal threshold at median procedural/fused throughput ratio
  `>= 0.50x`. Treat `0.55–0.60x` only as an engineering margin target.
- For each of JS/Python LALR at 256 units on CPU 6 (P-core) and CPU 14 (E-core),
  collect 12 independent fresh-process batches with 11 timed samples per arm.
  Run both arms against the same table/token stream within each process; use a
  recorded deterministic shuffle of the four condition order per batch.
- Preserve every within-batch sample and p50, then report the 12 paired
  procedural/fused ratios, median, MAD, range, batch-to-batch CV and a
  deterministic 95% bootstrap interval over batch ratios. The CI describes
  uncertainty; it is not a new qualification threshold. Include frequency,
  affinity and host snapshots for each batch. Do not pool samples across
  different host states without stratifying them.

### Production-like large grammars

Reuse the existing checked-in `grammars/stress/rust_stress.gr`, `grammars/stress/c_stress.gr`,
`grammars/stress/cpp_stress.gr`, `grammars/stress/csharp_stress.gr`
and `javascript_context.gr` and their valid token sequences in
`tests/core_grammar_cross_language.rs` / `tests/core_grammar_coretree_stress.rs`.
Retain the 160/300-rule chains only as synthetic controls. On each fresh table,
record build/derive/drop time, dense/compact/fused/semantic retained capacity,
peak allocation and post-drop live allocation; report state/production counts
and fused cells as coverage diagnostics. Parse valid corpus lengths at 1x/8x/32x
repetition with reference and fused executors, verify outcome parity once per
condition, and report tokens/s plus ns/token. Include malformed/limit cases
only if existing fixtures already provide them; do not expand correctness
investigation absent a regression. Interpret fusion coverage alongside
throughput and footprint, never as an optimization objective by itself.

### Incremental locality, scale and reclamation

Use the same deterministic valid JS-subset source for procedural and
`javascript-generated` frontends (`js-subset-procedural` /
`js-subset-generated` aliases), at 64/512/2048 units. Run T1 and T2 at all three
sizes; T3 at 64/512; T4, T5, T6 and T7 at 512 units with their existing edit
counts/retention semantics. Report paired p50/p95 edit latency against fresh
parse, bytes lexed/reparsed, reused bytes/nodes, fallbacks, current/peak retained
session/tree allocations and process RSS/PSS. Validate retained snapshots
before release and report live allocation after release; retain prior T4/T6/T7
10k-edit evidence rather than repeating it without a need.

### F3 attribution scaling

Extend the existing valid generated JS subset workload to 95 B, 380 B, 1.52 KB,
6.08 KB and 24.32 KB, preserving source digest and outcome parity. Keep
recognition-only, semantic CoreTree and source-associated full-tree output
contracts separate. Record lex/token-map, recognition, semantic reduction and
full tree timings, allocations, retained tree and peak memory. Report total and
per-token/per-reduction/per-node costs; fit a fixed-intercept plus linear-work
summary only as descriptive attribution (not a new gate). Compare fused and
reference in randomized or paired order. No change to production default follows
from a timing result unless the stable-window evidence identifies a repeatable
qualification failure or bottleneck.

### Measurement-window guard

Before starting, inspect competing processes, free/available RAM, swap-in/out,
CPU affinity/frequency/governor and CPU/memory/I/O PSI. Do not launch the batch
when test cores are materially contended, I/O PSI is persistently elevated, or
frequency/memory pressure is unstable. This is an operational validity guard,
not a qualification gate; if unsuitable, record the snapshot and defer timing.
