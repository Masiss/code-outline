# Failed, Rejected, Superseded, Inconclusive, and Deferred Experiments

This ledger consolidates negative and uncertain research outcomes from the
Phase 12/M2/M3 history. It distinguishes **Failed**, **Rejected**,
**Superseded**, **Inconclusive**, and **Deferred** outcomes and records each
experiment's hypothesis, approach, workload, observed result, decision,
rationale, evidence, and reconsideration condition. Historical measurements
are reported with their original caveats; they are not rewritten or promoted
into definitive conclusions. Accepted architecture choices are in
[DECISIONS.md](DECISIONS.md); current backlog in [ROADMAP.md](ROADMAP.md).

## E-01 — Per-grammar direct-coded LR (E1 F2 candidate)

- **Status:** Rejected (historical F2 FAIL; superseded by compact fused tables).
- **Hypothesis:** Generated Rust LR code removing table lookup/decode can meet
  the E1 Gate 2 throughput ratio on generated JS/Python workloads.
- **Approach:** Per-grammar generated direct-code LR prototypes and
  cross-language stress evaluation; compared against procedural/generated
  runtimes and reference tables.
- **Workload:** Generated JS/Python model grammars, four stress grammars, and a
  synthetic large-table grammar; historical F2 qualification probes.
- **Observed:** Direct code could approach/exceed the target on P-cores for the
  model LALR grammars, but failed on the tested slower core class, did not
  scale with naive codegen to medium/large tables (very large generated code),
  and lacked F3 production integration. Generic runtime/closure prototypes did
  not meet the 0.5× F2 criterion. These were historical shared/unpinned
  qualification runs, not a closed stable-host gate.
- **Decision/rationale:** Do not adopt direct codegen as a production/public
  runtime. Compact fused table execution reaches table-driven behavior without
  per-grammar generated Rust; it is the adopted direction.
- **Evidence:** `experiments/e1_direct_codegen/README.md` (preserved rejected
  prototype); [CORE-QUALIFICATION-20261217](archive/CORE-QUALIFICATION-20261217.md)
  §2.2.3; receipts `e1-direct-closure-stress-20261217`,
  `e1-direct-codegen` source. F2/F3 formal gates remain open per
  [QUALIFICATION.md](QUALIFICATION.md).
- **Reconsider if:** Per-grammar code-size/compile-time limits and heterogeneous
  core behavior are solved, a third language still needs it, and matched
  stable-host F2/F3 qualification is predeclared and met.

## E-02 — Compiled transition-closure prototype

- **Status:** Failed for F2 efficiency; retained only as historical evidence.
- **Hypothesis:** Precompiling valid action/closure chains into compact
  recipes/bitmasks removes enough per-action dispatch to reach F2.
- **Approach:** Build transition closures/recipes over LR tables, verify exact
  valid/malformed/low-limit outcomes, and measure runtime versus closure and
  procedural baselines.
- **Workload:** JS/Python model grammars and five cross-language/synthetic
  stress grammars; `--units 8 --iters 50 --synthetic-k 120` probe shapes.
- **Observed:** Closure outcomes matched runtime exactly, but throughput was
  far below the 0.5× F2 threshold versus procedural on JS/Python (about
  0.319×/0.248× procedural/closure in the recorded run) and mixed on stress
  grammars (0.74–1.14× runtime) with 0.8–2.9 MB closure metadata and lookup/
  accounting overhead. The implementation changed logical dispatch shape but
  not enough physical work.
- **Decision/rationale:** Do not adopt as production execution. Keep closure
  evidence for the later compact/fused design and qualification receipts.
- **Evidence:** [CORE-QUALIFICATION-20261217](archive/CORE-QUALIFICATION-20261217.md)
  §2.2.3; `src/engine/grammar/closure.rs` (research archive façade).
- **Reconsider if:** A new workload shows closure lookup/accounting dominates
  less than table dispatch, with matched stable-host evidence and no table
  footprint or F3 regression.

## E-03 — Unary-reduction closure overlay (Kernel H candidate)

- **Status:** Inconclusive (single-run candidate; gate not met; not promoted).
- **Hypothesis:** Interning sequences of `(production, constant-goto)` unary
  reductions and overlaying sequence-start cells reduces dependent action
  lookups while preserving logical LR accounting.
- **Approach:** `KernelTables::build_with_unary_reduction_closures`; exact
  differential checks across valid/recovery/GLR/limit cases and mid-handoff
  boundaries.
- **Workload:** Matched-corpus JS/Python F2 probe; single recorded window under
  `powersave` governor with host linker contention.
- **Observed:** Closure H was 12.1% faster than Kernel H for JS and 3.2% for
  Python, but the procedural/closure ratio remained about 0.319× JS /
  0.248× Python (not reaching the 0.5× threshold), metadata was 384 B/table,
  and total physical instruction savings were not counted. One run is
  exploratory, not a stable trend.
- **Decision/rationale:** Do not freeze/promote from one noisy run; compact
  fused execution later became the adopted representation and this overlay
  remains archived research code.
- **Evidence:** [CORE-QUALIFICATION-20261217](archive/CORE-QUALIFICATION-20261217.md)
  §2.2.9; receipt `f2-unary-closure-matched-20261217`.
- **Reconsider if:** A dedicated-host matched multi-window run shows a
  material gain within the fused kernel and preserves all counters/fallback
  behavior.

## E-04 — Kernel v0 / early shared-kernel execution variants

- **Status:** Superseded by compact fused table kernels.
- **Hypothesis:** A shared switchable kernel over predecoded tables (with
  logical-state/handoff checks) could serve as the common optimized execution
  layer for recognition and semantics.
- **Approach:** Kernel toggles, predecoded action cells, constant-GOTO/unary
  reductions, stress/F3 attribution, and fallback to reference on unsupported
  structures.
- **Workload:** JS/Python subset, GLR/conflict/recovery fixtures, stress
  grammars, F3 workload probes.
- **Observed:** Correctness/accounting and contract coverage were established,
  but preliminary F2/F3 matrix results did not close gates; later compact fused
  representation delivered lower footprint/init with comparable behavior.
  Kernel/compact/contract code remains under `grammar::research`.
- **Decision/rationale:** Keep canonical scalar LR/GLR reference as truth; use
  compact fused tables for generated CoreTree execution; archive earlier kernel
  variants for differential evidence rather than multiple public kernels.
- **Evidence:** [CORE-QUALIFICATION-20261217](archive/CORE-QUALIFICATION-20261217.md)
  §2.2.4–§2.2.8; runtime reports in `archive/`; receipt `kernel-v0-ab-20261217`.
- **Reconsider if:** A replacement shared executor is proposed with a new
  architecture milestone and proves parity/efficiency across JS, Python, and a
  third language; do not resurrect old toggles ad hoc.

## E-05 — Runtime compact-to-dense table reconstruction and repeated validation

- **Status:** Superseded (M3 stabilization S2).
- **Hypothesis:** Storing only compact generated tables and rebuilding dense
  tables at runtime, while validating binding/recovery metadata on runtime
  paths, minimizes generated source size without hurting correctness.
- **Approach:** Generated frontends loaded compact tables, rebuilt dense actions
  to `ParseTable`, and repeated invariant checks/artifact setup.
- **Workload:** Generated JS/Python frontend init and full/projected parses;
  M3 pre-stabilization baseline vs stabilized source probes.
- **Observed:** Structural output was correct, but cold first-parse init
  included table reconstruction/validation overhead; repeated path checks
  duplicated already-established immutable invariants. After replacing with a
  static dense manifest and one-time `GeneratedArtifacts`/`ValidatedEntry`
  validation, cold init matched medians improved (JS 3.609→2.064 ms, Python
  2.715→1.869 ms) with identical structural/work/memory results.
- **Decision/rationale:** Superseded by ADR-005; accept larger generated
  source/binary in exchange for simpler/faster initialization. Do not restore
  runtime dense reconstruction on hot paths.
- **Evidence:** [STABILIZATION-20261219](archive/STABILIZATION-20261219.md)
  §3, §8.2–§8.3; receipt `stabilization-20261219` (`baseline_init.log`,
  `current_init.log`, final logs).
- **Reconsider if:** Compact dense encoding can keep static-load init speed and
  shrink generated/binary footprint with equal freshness/round-trip tests.

## E-06 — Wholesale zero-copy borrowed input replacement

- **Status:** Inconclusive as a universal replacement; resolved deliberately as
  a split clean/fallback strategy.
- **Hypothesis:** Replacing owned prepared input everywhere with a zero-copy
  borrowed token view removes allocations and peak memory without hurting parse
  latency/work.
- **Approach:** A/B matched runs on clean workload comparing borrowed versus
  owned prepared input; parser work counters held constant.
- **Workload:** 6 KB clean workload, 64 interleaved runs across two windows
  (historical shared host).
- **Observed:** Borrowed input reduced allocation ~32.9% and peak extra bytes
  ~40.9% but increased parse latency ~2.7–4.0% (e.g. 571.7→594.4 µs) with
  identical work counters. The trade-off is measurable and not a strict win on
  both axes.
- **Decision/rationale:** Use borrowed `PreparedView` on clean generated
  whole-document paths where allocation/peak matter; keep owned prepared input
  for recovery/checkpoint/fallback paths. Do not force one representation
  globally without workload-specific evidence.
- **Evidence:** [SEMANTIC-REPRESENTATION-RESEARCH-20261218](archive/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md)
  §4.1; receipt `semantic-representation-research-20261218`.
- **Reconsider if:** A single representation wins both latency and memory on
  matched dedicated-host workloads and all fallback/checkpoint contracts; or a
  specific deployment standardizes one axis.

## E-07 — Transparent-tail cache applied after every non-empty node reduction

- **Status:** Rejected.
- **Hypothesis:** Looking up/applying the transparent-tail cache after every
  node reduction (absorbing the first transparent action) further reduces
  redundant simulation work.
- **Approach:** Same-process paired A/B of cache variants; full budget/profile/
  checkpoint parity required.
- **Workload:** 24,320 B JS and 30,976 B Python direct semantic entry workloads
  (21 alternating samples), plus contract/counter assertions.
- **Observed:** The broader cache variant reduced paired speedup to ~0.88× in
  repeated windows because extra lookups/simulations outweighed clarity; the
  original transparent-only cache improved paired p50 (~0.785× JS, ~0.887×
  Python on the recorded shared host), with exact structural/counter parity.
- **Decision/rationale:** Retain cache only at transparent-tail entry points
  (ADR-009), with scalar fallback for invalid/cycle/budget cases; reject
  after-every-reduction placement.
- **Evidence:** [CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219](archive/CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md)
  §3.1/§4.1; receipt `transparent-cache-and-real-world-20261219`.
- **Reconsider if:** A profiler shows a different safe cache key/point with
  matched net gain and no extra lookups on common reductions.

## E-08 — Semantic fusion as default / formal F2-F3 closure

- **Status:** Deferred (formal F2/F3 gates open; production promotion rejected
  for now).
- **Hypothesis:** Compact fused semantic execution is uniformly faster or equal
  and should replace/ref default generated execution; contextual lookup cost is
  negligible.
- **Approach:** Matched attribution of reference vs fused recognition/semantic
  execution across 24 KB workloads, decoded/build counters, and contextual
  terminal fixes; evaluate footprint vs speed.
- **Workload:** Generated JS/Python common and expanded fixtures, 24 KB F3
  shapes, stress grammars; shared/unpinned host windows.
- **Observed:** Recognition fusion is materially faster on some workloads
  (~2.05× after interning in one window), but semantic fusion was near parity
  or ~6% slower in others, with larger table storage than dense/compact and
  contextual resolution adding overhead in one limited measurement. Results
  vary by window/workload, and stable-host F2/F3 gates remain unclosed.
- **Decision/rationale:** Keep reference semantics as canonical and fused as
  derived acceleration; keep generated/fused opt-in under `grammar-dev`; do not
  promote based on exploratory or unmatched windows.
- **Evidence:** [RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218](archive/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md),
  [CONSOLIDATED-PERFORMANCE-BASELINE-20261218](archive/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md),
  [QUALIFICATION.md](QUALIFICATION.md); receipts in `EVIDENCE.md`.
- **Reconsider if:** Dedicated stable-host matched probes pass predeclared
  F2/F3 thresholds including memory/lifecycle and third-language evidence, and
  semantic table footprint is addressed.

## E-09 — Wholesale flat-arena CoreTree migration

- **Status:** Deferred (no representation-independent win demonstrated).
- **Hypothesis:** Replacing immutable reference-counted `GreenNode` storage with
  a flat/chunked arena would improve allocation, destruction, or cache behavior
  enough to justify a public representation change.
- **Approach:** Architecture review of measured allocation/retained/peak data
  and representation prototypes; compare cost against persistent API,
  snapshots, sharing, and validation contracts.
- **Workload:** 24 KB generated/procedural F3 and multi-frontend lifecycle
  measurements recorded in research reports.
- **Observed:** Remaining allocation is dominated by persistent tree/children/
  validation work under current contracts; no evidence showed an arena alone
  solves root causes. A wholesale migration would change public tree/snapshot
  ownership and require a deliberate versioned migration, not a local
  optimization.
- **Decision/rationale:** Keep current immutable tree representation; defer
  arena/storage experiments until profiling identifies a concrete dominating
  cost and a migration is approved.
- **Evidence:** [ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219](archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md),
  [SEMANTIC-REPRESENTATION-RESEARCH-20261218](archive/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md)
  closeout; [CORE-CONTRACTS.md](CORE-CONTRACTS.md) C15.
- **Reconsider if:** New matched evidence shows arena/ownership changes win on
  ordinary parse + snapshot + incremental workloads while preserving all
  contracts, or a versioned major representation is explicitly approved.

## E-10 — `SemanticTree` arena as production representation / its layout optimization

- **Status:** Rejected as a canonical production tree; layout optimizations
  Deferred.
- **Hypothesis:** The compact qualification semantic tree/arena (`SemanticTree`,
  `parse_semantic*`) could replace the canonical CoreTree production path or be
  optimized (finalize-clone/capacity/compact layout) for product use.
- **Approach:** F3 semantic-build prototype with separate node/field/trivia/
  ownership model, work/ownership validation, and layout experiments.
- **Workload:** F3 semantic scaling/attribution workloads; qualification probe
  shapes, not production frontend sessions/projection.
- **Observed:** The spike established accounting/ownership and a separate
  semantic model, but was not integrated as a production representation, did
  not demonstrate a contract-migration win, and finalize/layout improvements
  were not shown to be representation-independent.
- **Decision/rationale:** Keep CoreTree as canonical; retain `SemanticTree` as
  separately named qualification/differential evidence; do not expand its
  public role or optimize its layout without migrating dependent tests to
  CoreTree snapshots first.
- **Evidence:** [CORE-CONTRACTS.md](CORE-CONTRACTS.md) C13–C15;
  [ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219](archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md);
  [ROADMAP.md](ROADMAP.md).
- **Reconsider if:** Differential tests are migrated and a new evidence-backed
  representation milestone selects it; otherwise leave qualification-only.

## E-11 — Mixed dense-unpadded fallback / lookup-branch tuning for latency sessions

- **Status:** Deferred (proposed, not implemented/qualified as a production path).
- **Hypothesis:** Decoupling fused pointer resolution or using a dense-unpadded
  fallback for latency-critical sessions could beat the tagged/interned
  directory's lookup cost without losing its footprint advantage.
- **Approach:** Literature review/results recommendation only; no full matched
  implementation campaign was run in the stabilized scope.
- **Workload:** Recorded runtime-footprint/lookup attribution windows on JS and
  stress grammars (1.42–1.46× generated/procedural, ~10–15% recognition
  micro-stage lookup-cost observations in the report) — diagnostic only.
- **Observed:** The interned directory reduced storage substantially but
  introduced lookup trade-offs on some workloads; the report recommended an A
  experiment if latency-sensitive sessions justify it. No definitive result is
  claimed.
- **Decision/rationale:** Deferred until a latency-critical workload and
  matched dedicated-host evidence justify adding a second table representation;
  avoid table-density micro-optimization without ROI.
- **Evidence:** [RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218](archive/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md);
  [ROADMAP.md](ROADMAP.md).
- **Reconsider if:** A target deployment/session workload shows directory
  lookup dominates matched total latency, and a sparse/dense hybrid preserves
  footprint/init/digest-fallback parity.

## Cross-cutting lessons / non-definitive comparisons

- Separate experiments' speedup ratios are **not additive**; each closeout
  baseline or fresh matched run is the comparison point.
- Shared/unpinned host windows can drift by run order and background load.
  Sequential baseline/current runs made unchanged procedural/tokenization
  controls slower in the later run; interleaved alternating-process probes and
  deterministic structural/counter equality are preferred evidence.
- Historical qualification summaries with interim PASS/FAIL labels retain their
  date/scope. Formal F2/F3 stable-host gates and release hardware claims remain
  open; no ignored probe, single-run result, or unmatched comparison overrides
  that status.
