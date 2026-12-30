# Failed, Rejected, Superseded, Inconclusive, and Deferred Experiments

> **Record only (non-normative).** Experiment outcome ledger; authoritative guidance is in the four root documents.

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

## E-12 — Go composite-literal contextual terminal vs bounded GLR

- **Status:** Accepted resolution (qualified); contextual fallback rejected for
  this construct.
- **Hypothesis:** A Go composite literal after an identifier could use a
  contextual `LBRACE` → `LBRACE_OBJECT` fallback like JavaScript object literals.
- **Approach:** Implemented the Go subset with context-sensitive `{` fallback
  and tested `Server{}`/`Server{Name: ...}` expressions.
- **Observed:** Parse failed inside expressions because LALR state merging with
  parenless `if expr {` puts a block-shift/reduce action on `LBRACE` after an
  expression, so contextual fallback never selected the alternate terminal.
  Replacing the alternate terminal with an explicit bounded-GLR conflict where
  `primary : IDENT` and `primary : IDENT LBRACE ...` are both marked `glr`
  exported exactly one accepted tree for clean Go fixtures and preserved
  independent `go/parser` declaration parity.
- **Decision/rationale:** Use the declared bounded-GLR conflict for inner
  composite-literal ambiguity; keep contextual terminals for unambiguous
  fallback cases. Do not rely on lexical capitalization or parser hacks.
- **Evidence:** `grammars/go_subset.gr` (`rule primary glr`),
  `tests/go_generated_frontend.rs`, `tests/go_oracle_qualification.rs`,
  `archive/M4-LANGUAGE-PACKAGE-AND-GO-20261220.md`.
- **Reconsider if:** The parser gains a general contextual restriction/policy
  mechanism that resolves this ambiguity without GLR branching, with matched
  structural/work evidence.


## E-13 — Stateful checkpoint continuation and generated-artifact initialization

- **Status:** Partially accepted (allocation/work changes kept); latency
  improvements not demonstrated; checkpoint memory trade-off open.
- **Hypotheses:** (a) recording new checkpoints after a resumed suffix parse
  reduces repeated parser work on later edits; (b) generated artifact
  initialization can avoid heap grammar construction, BTreeSet-heavy
  constant-GOTO adjacency, and repeated allocations without changing table
  semantics.
- **Approach:** Extended trusted-suffix and verified full-input resumes to
  record post-prefix checkpoints and share prefix evidence; added
  `tests/m4_stateful_convergence.rs` across JS/Python/Go (sequential edits and
  malformed fallback). Replaced constant-GOTO BTreeSet adjacency/cached vector
  clones with sorted vectors, flat range arena cache, and scratch buffers;
  emitted static `GRAMMAR_META`/`GRAMMAR_TERMINALS` metadata and changed
  terminal-id keys to static strings; preallocated opaque projection span token
  vectors.
- **Observed:** Six sequential big-item edits reduced cumulative resumed actions
  by 29.0-29.2% and allocation calls by 22.1-23.3% across JS/Python/Go, with
  checkpoints retained (8 vs 1). Allocated bytes over those edits rose
  29.4-39.0% and retained checkpoint bytes rose (under the 512 KiB cap) because
  snapshots clone flattened sequence children; timing was noisy and no speedup
  is claimed. Artifact init allocation calls fell 67.6-72.2% (3,089-3,607 →
  979-1,002), allocated bytes fell 4.5-11.4%, peak bytes fell ~20-26 KiB, and
  generated tables shrank by 1,282 lines; cold-init latency remained noisy and
  inconclusive. Projected Outline edit allocations fell 17.1-27.8% with
  unchanged allocation-call counts; timings were ~0.03-0.04 ms and inconclusive.
- **Decision/rationale:** Keep the deterministic parser-work and
  allocation-count reductions with fresh-parity/recovery tests; explicitly keep
  checkpoint snapshot representation and latency as open questions. Do not
  promote defaults or close F2/F3 from shared-host probes.
- **Evidence:** `tests/m4_stateful_convergence.rs`,
  `tests/core_grammar_stage6_checkpoint.rs`, `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`,
  `.cache/code-parser-20261215/m4-deep-20261220/`.
- **Reconsider if:** A persistent/chunked sequence snapshot or bounded retention
  policy lowers retained/allocated bytes with fresh parity; or a stable-host
  matched measurement shows initialization/latency benefit or regression.

## E-14 — Retained checkpoint accounting, projection collapse, and incremental-lex allocation attribution

- **Status:** Accepted for allocation/retention corrections; chunked sequence
  snapshots rejected for this round; latency not demonstrated.
- **Hypotheses:** (a) checkpoint retained bytes and continuation allocations are
  dominated by per-checkpoint duplicate tree-node accounting rather than actual
  snapshot state; (b) projection opaque-span collapse over-reserves its token
  vector; (c) incremental lex exact old-length capacities force full-document
  reallocation for small edits; (d) chunked flattened sequence snapshots lower
  snapshot bytes.
- **Approach:** Replaced per-checkpoint node traversal/HashSet with a shared
  session-owned scratch that counts shared immutable `Arc<GreenNode>` nodes
  once across all checkpoints; removed per-checkpoint stored `node_bytes`.
  Added exact output-length precomputation to `collapse_token_ranges`. Added
  bounded edit-derived token/state headroom and state-buffer capacity to
  incremental lexing. Implemented and reverted a chunked `SequenceChildren`
  experiment after measurement. Added a 128 KiB retained-accounting regression
  bound across JS/Python/Go session fixtures.
- **Observed:** On the 160-line continuation probe, node-byte accounting alone
  consumed 111,565 bytes / 59 allocation calls of the 431,386-byte JS edit2.
  Final continuation edit2/edit7 allocations fell 25.6/21.1% (JS), 21.7/18.2%
  (Python), 26.1/23.5% (Go); retained bytes at open fell 67.3–68.5% and edit7
  retained bytes fell 57.4–58.9%, with resumed actions, checkpoints, statuses,
  and fresh structural parity unchanged. Projection `item_outline` bytes fell
  37.6/37.3/24.7% and `Outline.edit` JS fell 53.3% (Python 8.3%, Go 10.1%) at
  unchanged item allocation-call counts. Incremental lex JS fell 120,703 →
  41,609 bytes (`realloc_calls` 4→0), while Python/Go rose 1.7/3.9% from fixed
  headroom. Chunked sequence snapshots cut edit2 bytes ~3.6–4.2% but raised
  allocation calls and retained accounting overhead, so they were reverted.
  Host load was noisy (load average ~4–6); allocation/work counters are
  deterministic, latency inconclusive and no speedup is claimed.
- **Decision/rationale:** Keep the simpler unique-node accounting and
  capacity/headroom fixes with fresh-parity/recovery tests; keep sequence
  snapshot chunking rejected/deferred, generated artifact initialization and F2/F3
  formal stable-host qualification open.
- **Evidence:** `tests/m4_stateful_convergence.rs`,
  `tests/core_grammar_stage6_checkpoint.rs`, `archive/M4-RETAINED-ALLOCATION-20261220.md`,
  `.cache/code-parser-20261215/m4-final-20261220/`.
- **Reconsider if:** A persistent/chunked snapshot design demonstrates matched
  retained/allocated and latency benefit with fresh parity; or a source-aware
  bounded preallocation reduces fresh-document growth without material
  over-reservation on comment-heavy inputs.

## E-15 — M4 closeout architecture and evidence audit

- **Status:** Audit accepted; two retention-accounting corrections kept; M4
  ready for closeout with F2/F3 OPEN.
- **Hypotheses/checks:** Verify original M4 objectives against actual source,
  tests, reports and receipts; check checkpoint ownership/lifetime/invalidation/
  retention, unique shared-node accounting, projection capacity, incremental
  lex edit-matrix coverage, artifact freshness, remaining duplication, and
  matched M3→M4 evidence.
- **Approach:** Audited checkpoint session flow and accounting; added missing
  `BoundValue.leading` `GreenTrivia::Many` heap-capacity accounting; reused a
  session-owned `evidence_seen` scratch vector instead of allocating a per-pass
  evidence `HashSet`; corrected stale ignored-test counts; ran the unchanged
  consolidated-milestones probe against an export of tag
  `m3-stabilized-framework` and the current M4 tree, plus Go `go/parser`,
  Python AST/stdlib oracle (64 files), Tree-sitter JS/Python observable probes,
  and full canonical verification.
- **Observed:** Matched M3/M4 JS/Python table digests and parse/recovery/
  incremental/memory invariants are identical; matched JS generated Outline
  allocated bytes fell 1,525,820→1,464,380 (4.0%), Python malformed recovery
  Outline fell 28,180→26,720, expanded JS Outline moved +80 bytes, and latency
  remains inconclusive on the shared noisy host. All Go/Python/Tree-sitter
  oracle probes passed. Final-tree allocation-probe counters shifted only by
  removal of temporary evidence-set allocations relative to the prior
  attribution report; retained logical accounting remains distinct from RSS.
- **Decision/rationale:** Keep the small accounting fixes and close out M4
  architecture/evidence without starting another optimization campaign; do not
  retry rejected chunked snapshots; keep F2/F3 open and M5 unimplemented.
- **Evidence:** `archive/M4-CLOSEOUT-20261220.md`,
  `.cache/code-parser-20261215/m4-closeout-20261220/` (`m3_*`/`m4_*` probe logs,
  oracle logs, final check logs, source checkpoint).
- **Reconsider if:** Formal stable-host F2/F3 qualification is authorized; or a
  deferred direction in the closeout report meets its reopen condition.

## E-16 — Post-M4 core hardening and autonomous extension readiness audit

- **Status:** Audit accepted; three package-validation corrections and four
  adversarial tests kept; no protected-core enforcement or new optimization
  campaign added.
- **Hypotheses/checks:** Determine whether core metadata/provenance validation
  and verification infrastructure detect invalid extension metadata, stale
  artifacts, bad checkpoint reuse, malformed input, and resource limits without
  locking evolvable core APIs; classify extension surfaces by technical blast
  radius under the trusted in-tree model.
- **Approach:** Audited codegen/package resolver, generated artifact assembly,
  `Frontend` trait defaults/reuse hooks, checkpoint provenance/tamper paths,
  package freshness, architecture rules, and validation suites. Added reserved
  schema-id checks, recovery-policy coherence checks, `validate_spec` at
  generated artifact construction, three negative manifest/package tests, one
  cross-frontend checkpoint-provenance test, and manifest/extension
  documentation. Did not add CODEOWNERS/access controls, sandboxing, a plugin
  ABI, randomized external property/mutation tooling, or a new optimization.
- **Observed:** Existing validation/freshness/oracle/fuzz/stress/metamorphic/
  architecture suites provide strong coverage; audit found and closed concrete
  gaps (reserved-id mismatch between resolver and `validate_spec`, incoherent
  recovery metadata accepted at codegen, no initialized schema validation at
  artifact assembly, missing adversarial package and provenance negative tests).
  Full matrix PASS: check.sh 389/4 + qualification 7/7; full grammar-dev 301/25;
  no-default PASS; deslop default/grammar-dev ok 0 diagnostics. No latency
  measurement or speedup claim.
- **Decision/rationale:** Treat core as technically ready for autonomous
  in-tree extension under the required verification matrix and review-based
  escalation for shared-contract/core changes; keep trusted in-tree trust
  model, no isolation/untrusted-plugin guarantees, F2/F3 open, and full
  mutation testing deferred as non-ROI.
- **Evidence:** `archive/CORE-HARDENING-20261220.md`,
  `.cache/code-parser-20261215/core-hardening-20261220/`,
  `tests/package_validation.rs`, `tests/core_grammar_stage6_checkpoint.rs`.
- **Reconsider if:** A new validation branch is added without negative tests;
  extension work needs an untrusted/external plugin boundary or stable public
  ABI; formal mutation/F2/F3 qualification is authorized; a core contract change
  is proposed without concrete language/feature evidence.

## E-17 — M5 representative depth and bounded query expansion

- **Status:** Accepted for scoped capability work; one Go closure hypothesis
  rejected; performance campaign deferred.
- **Hypothesis/gaps:** Frozen M5 audit found missing textual structural queries,
  JS destructuring/optional/nullish gaps in generated grammar, Python
  match/case+walrus gaps in generated grammar (and default parser over-accepting
  invalid standalone walrus), Go result-list/variadic/type-assertion gaps, and
  a JS incremental boundary split for destructuring items.
- **Implemented/verified:** See
  `archive/M5-QUALIFICATION-REPORT-20261220.md` and
  `tests/m5_qualification.rs`; 36-snippet conformance and 8-file licensed
  real-world corpus pass 100%, query diagnostics/limits and cross-language
  captures pass, existing grammar coverage corpus was extended to exercise all
  new reachable productions/tokens, and incremental fresh parity passes on the
  expanded fixtures.
- **Rejected experiment (Go closures/function types):** Adding
  `function_literal`/`function_type` rules produced a receiver-vs-parameter-list
  GLR ambiguity (`FUNC LPAREN parameter`); enabling bounded GLR on the involved
  productions preserved parsing but prevented session checkpoint recording for
  method items, failing the existing Go incremental checkpoint contract. The
  expansion was removed; method/declaration result, variadic and type-assertion
  additions remain.
- **Formal Gate C attempt (2026-12-22, NOT PASS):** Predeclared WP8 batch on
  a valid stable-host window (CPU 19 pinned, load guard/PSI passed) with pinned
  Tree-sitter grammar crates 0.25.0 and 300 samples per condition. Full-parse
  median/p95 passed for all five frontends (ratios 0.244–0.525), as did outline
  projection (geomean 0.235x), query execution (0.42–0.51x), and both
  predeclared ≥20% advantage metrics (incremental median geomean 0.452x).
  Gate failed per-frontend non-regression: `go-generated` incremental median
  1.994x / p95 2.184x and `javascript-generated` peak-memory delta 1.431x.
  No thresholds, workloads, or implementation were changed and the batch was
  not repeated; see `archive/M5-GATE-C-QUALIFICATION-20261222.md`.
- **Deferred:** Further Gate C optimization/implementation is blocked pending
  explicit scope; full stdlib/full-language parity, JSX/TS, Go
  generics/channels/select, and query regex predicates remain deferred.
- **Reconsider if:** A checkpoint-safe LR(2)/state-split or GLR design plus
  matched action/fresh-parity evidence exists for Go closures/generics; a
  qualified stable measurement window becomes available for F2/F3/Gate C; or a
  concrete consumer requires additional query predicate/range semantics.

## E-18 — Final bounded M5 Gate C remediation (2026-12-22)

Root-cause attribution and the finite Go incremental / JS peak-memory attempts
are recorded in `.cache/m5-remediation-20261222/root-cause.md` and `diag/`.
One final predeclared-method batch was run on a valid guarded host; no threshold,
comparator, or frozen workload changed. Go incremental became 1.956x median and
1.602x p95 (still above 1.10x); JS generated memory delta was 1.562x and Go
memory delta 1.1105x (both above 1.10x). Full-parse, other mandatory frontend
metrics, and the two predeclared advantages passed. The JS memory approach is
rejected for Gate C; Go's improvements are insufficient and deferred. The
campaign is exhausted; no more Gate C tuning is authorized. Full evidence is in
`docs/archive/M5-GATE-C-REMEDIATION-20261222.md`.

## E-19 — Owner-reviewed M5 remediation diff disposition (2026-12-22)

The final Gate C batch did not justify keeping the experimental packed/borrowed
fused-table representation or Go incremental tail/state-copy path. They were
reverted after preserving the candidate patch, diagnostics, and batch receipts.
The JS generated memory delta was 2068 KB / 1.562x Tree-sitter; Go incremental
median/p95 were 1.956x/1.602x and Go memory was 1.1105x. The token/diagnostic
`shrink_to_fit` and unmeasured validator micro-adjustments were also reverted.

The only M5 remediation code retained is the conservative opaque-region
collection capability check for generated-Go FullSyntax: root-cause attribution
identified an unnecessary ~52 us tree walk in the representative diagnostic;
the default remains conservative and projection plans still collect regions.
This local saving does not close Gate C or F2/F3. No benchmark was run during
this final-diff audit. Raw candidate and receipts remain in
`.cache/m5-remediation-20261222/`.


## M6-WP3 — Frozen real-world corpus and failure clusters (2026-12-22)

The pre-parse freeze is `tests/fixtures/m6/corpus/SOURCES.md` plus its
`SHA256SUMS`: 20 JavaScript files from npm 12.2.3, 20 Python files from
CPython 3.14.10, and 20 Go files from Go 1.27.5, with four stratified practical
categories per language. This is a bounded sample from one upstream source per
language, not a random or comprehensive ecosystem sample. Independent
`node --check`, `ast.parse`, and `go/parser` accepted all 20 files in their
respective cohorts; these checks establish source validity, not structural
parity with code-outline.

The single range-aware baseline/candidate sweep compares `7175095` against
`9a82f91` (the latter includes WP1/WP2 and the accepted M5 Go FullSyntax walk
skip). FullSyntax Complete/0-diagnostic is 1/60 on both revisions: 20/20 JS,
20/20 Python and 19/20 Go remain Recovered. Candidate FullSyntax diagnostics
are JS 49/49, Python 420/420, and Go 666 versus 688 at baseline. Outline
Go diagnostics are 386 versus 424; JS and Python are unchanged at 45 and 207.
Because the candidate revision bundles the scoped changes, the Go delta is
reported as a combined revision delta, not an isolated feature attribution.
Across the 240 parser observations (60 files x two plans x two revisions), all
have exact lossless yield, valid schema, and zero invalid node ranges. There
were no status regressions among baseline-Complete files. The 6-file global
gate threshold (including one new Complete file per language) is not met.

Root-cause evidence and priority:

1. **Python same-line suites — selected for WP4.** The generated grammar's
   `suite` accepts only `NEWLINE INDENT statements DEDENT`, while the
   procedural parser handles same-line suites. An AST source-location scan found eight
   same-line compound suites across 4/20 files. A `dataclasses.py` error
   begins at `class FrozenInstanceError(AttributeError): pass` and spans the
   remaining 66 KB, making this an early recovery barrier; class-pattern
   occurrences later in affected sources may be hidden by that earlier error.
2. **JavaScript class-member / expression contexts — next priority, not part
   of WP4.** Every selected JS file is Recovered (49 diagnostics total). The
   generated `class_member` production covers plain named methods and
   semicolon-only identifier fields, but not the observed async methods and
   initialized/private fields. There are 52 `async` occurrences in 15 files
   and 23 private-field declarations in four files. Arrow functions are
   already present in the grammar; their 129 occurrences in 17 files must not
   be misreported as a wholly unsupported construct. Some async arrow
   assignment contexts still fail and need a separate, bounded analysis.
3. **Go embedded/channel/generic forms — high breadth, higher grammar risk.**
   19/20 files remain Recovered. The grammar's `field_decl` requires a named
   field, `interface_methods` permits named methods only, and `type_expr` has
   no channel or generic-instantiation form. The corpus contains channel forms in two files and concrete generic type applications such as `reflect.TypeAssert[Unmarshaler]` and `reflect.TypeFor[Number]`; `switch` is already represented, so its presence alone is not a root-cause label. WP1
   and the accepted Go traversal change are bundled in the candidate, so only
   the combined diagnostic reduction is claimed.

The observed failures arise at separate language grammar productions; no
cross-language core abstraction is justified. WP4 is limited to the concrete
Python same-line suite gap, with one implementation experiment and one
candidate sweep. Its predeclaration and stop conditions were recorded before
implementation in `.cache/m6-wp4/FREEZE.md`. It is not M5 Gate C work and does
not change M5 thresholds or F2/F3 state.

## M6-WP4 — Generated Python same-line suites (2026-12-22)

The one predeclared grammar change adds `simple_stmt NEWLINE` as a `suite`
alternative, matching the procedural frontend's same-line suite handling while
remaining limited to a single simple statement. A focused FullSyntax regression
covers same-line `if`/`else`, `class`, and `def`. A corpus-backed regression
checks that the previously swallowing `dataclasses.py` error no longer blocks
`FrozenInstanceError` and a later `_tuple_str` declaration; FullSyntax remains
Recovered, as this work does not add broad Python syntax.

The sole candidate sweep over WP3's unchanged corpus found no status change
among 60 files and no JS/Go change. Only `dataclasses.py` FullSyntax diagnostics
changed (2 to 35) as the parser exposed later unsupported constructs instead
of swallowing the remainder under the old `error@5537-71537`. Schema validity,
exact lossless yield, and source ranges held for every observation. This is an
accepted local capability gain under WP4, not an M6 global gate pass (Complete
remains 1/60). WP4's finite implementation/sweep budget is consumed; no next
work package opens automatically. No performance measurement or M5
requalification was run.


## M6-WP5 — Generated JavaScript ASI (2026-12-22)

**Predeclaration:** `.cache/m6-wp5/FREEZE.md`, frozen against the WP4 state and
unchanged WP3 60-file corpus. The one selected family was state-aware ASI in
the opt-in generated JavaScript frontend, including session item-boundary
parity. No corpus expansion, performance work, M5 requalification, or
production-default change was permitted. Semantic reference: ECMA-262 2026
§12.10, [Automatic Semicolon Insertion](https://tc39.es/ecma262/2026/#sec-automatic-semicolon-insertion).
The implemented subset covers default linebreak/`}`/EOF insertion, selected
restricted/forbidden line-terminator boundaries, and parser continuations; it
does not claim full ECMA-262 coverage.

The package manifest declares the semicolon terminal and restricted, forbidden,
and non-terminating boundary classes. The shared CoreTree runtime checks LR
actions before inserting a zero-width token, prevents fused dispatch from
bypassing forbidden boundaries, and records the last shifted terminal plus
pending/attempted insertion state in checkpoints. The generated JS item scanner
splits safe top-level line-broken statement starts (including declaration and
expression starts) while retaining member, call, index, and operator
continuations. Manifest validation rejects missing terminator declarations,
self/duplicate references, and conflicting restricted boundary classifications.
A generated-table freshness test caught rustfmt wrapping the emitted ASI constant;
the emitter now marks that generated constant `#[rustfmt::skip]`, and regenerated
tables pass the exact freshness/round-trip test.

The fixed corpus sweep compares `.cache/m6-wp4/receipts/candidate_probe.tsv`
with `.cache/m6-wp5/receipts/candidate_probe.tsv`. FullSyntax Complete is 1/60
→ 3/60, both new Complete files in JavaScript; JS diagnostics 49 → 23, with
141 additional non-error top-level nodes across 19 JS files and status/
diagnostic improvement in 17/20. Python/Go are unchanged; all 120 current
observations preserve exact lossless yield, schema, and ranges. Focused valid/
invalid examples were checked independently by Node v26.8.2 (`--check`).

**Known limit:** ECMA-262's special same-line insertion after `do ... while
(...)` remains outside this WP5 policy. Node accepts `function f() { do {}
while (false) next() }`; generated-JS FullSyntax currently returns Recovered
for that nested example, while Outline can elide the body and remains Complete.
This is explicitly deferred rather than hidden by the corpus aggregate. Final
serial grammar-dev verification passed 318 tests (0 failed, 25 ignored);
`tools/check.sh` passed 397 (0 failed, 4 ignored), and the featureless leaf
check passed. M6's global gate remains OPEN / NOT PASS; M5 Gate C/F2/F3 remain
unchanged and open.


## M6-WP6 — Bounded multi-language capability batch (2026-12-22)

A single capability batch was selected after the WP5 sweep showed many JS
files at 1–2 diagnostics while Python and Go had specific grammar barriers.
The batch extended generated JavaScript assignment/class/catch/computed-key
forms, Python parameter/assignment/expression/trailing-comma forms plus a
layout-boundary recovery fix, and Go qualified/channel/embedded type forms
plus package-declared automatic-semicolon reuse. It did not reopen WP5,
M5 performance work, or the frozen corpus.

On the unchanged 60-file corpus, FullSyntax Complete moves 3/60 → 11/60
(JS 2→8, Python 0→1, Go 1→2), with zero baseline-Complete regressions.
FullSyntax diagnostics fall JS 23→16, Python 453→283, Go 666→443; Outline
diagnostics fall JS 22→8, Python 207→87, Go 386→193. One incomplete Go file
(`common.go`) increases diagnostics 15→24 as previously hidden later failures
become visible; all observations remain exact lossless, schema-valid, and
range-valid. The M6 global coverage/reuse gate therefore passes within the
bounded subset; no full-language claim or benchmark is made. Project owner
accepted M6 **COMPLETE** within this frozen bounded coverage/reuse scope
(2026-12-22; annotated tag `m6-coverage-reuse-qualified`). Raw receipts:
`.cache/m6-wp6/receipts/`; details: `ROADMAP.md`, `QUALIFICATION.md`,
`EVIDENCE.md`.


## M7 first checkpoint — frontend scaling experiments (2026-12-22)

- **Accepted direction:** frozen six-language checkpoint scope in
  `docs/M7-SCOPE.md`; deterministic per-language subset grammars for Rust and
  C# with shared generated item/document/session/projection wiring
  (`frontends/simple_generated.rs`), and TypeScript qualification through the
  existing shared JS/TS engine core. Practical JS/Python/Go work was selected
  from frozen M6 diagnostics rather than broad grammar expansion.
- **Rejected/abandoned trial:** an early Rust grammar attempt that modeled a
  broad expression/GLR surface produced unresolved conflicts and branch-cap
  failures during table construction. It was replaced before qualification by
  the smaller deterministic declaration/statement grammar plus lossless
  recovery; no GLR ambiguity was allowed to become an opaque FullSyntax
  conformance result. Detailed C#/Rust language constructs beyond the
  representative grammar remain future work.
- **Observed limits:** Rust and C# real-world files all classify Complete in
  the bounded generated grammar, but these are subset frontends, not full
  language parsers; TypeScript retains three recovered real-world declaration
  files with explicit diagnostics; M6 practical JS/Python/Go remains 15/60
  Complete (45 incomplete files). No performance optimization or benchmark
  campaign was run; performance bottlenecks remain for M8.
- **M8 research handoff (existing findings only):** conflict/ambiguity/branch
  limits (JS/Go retain one bounded conflict each; rejected Rust GLR attempt),
  shared `simple_generated` versus procedural TS boundaries, generated-table
  and authoring productivity cost, M5 Gate C incremental/memory debt and the
  absence of M7 performance measurements are recorded in `ROADMAP.md`. M7 is
  COMPLETE in frozen six-language scope (tag `m7-six-language-checkpoint`);
  no M8 implementation was started.
- Raw experiment receipts and probes: `.cache/m7/`; canonical results:
  `ROADMAP.md`, `QUALIFICATION.md`, `EVIDENCE.md`.

## E-M8-M12 — Overnight 11-language scale increment (accepted bounded implementation)

- **Status:** Accepted implementation increment, qualified within
  `M8-M12-SCOPE.md`; not a performance/optimization experiment and not a
  full-language/parity claim.
- **Hypothesis:** Package token-coverage validation + shared declaration lexer,
  three additional generated subset frontends (C/C++/Java), a mixed-region
  routing layer, and shared component lexer/parser (Vue/Svelte) can scale the
  framework to the existing 11-language portfolio without changing production
  defaults or weakening contracts.
- **Workload:** Frozen licensed 12-file real-world corpora per new language
  (C/C++/Java/Vue/Svelte), conformance fixtures, malformed recovery and
  incremental boundary/attribute/content edits, independent compiler/Vue/
  TypeScript syntax oracles.
- **Observed:** M9 corpora 12/12 FullSyntax Complete each; M11 document
  structure 12/12 Complete each with Vue embedded scripts 10/12 and Svelte
  12/12 Complete; all lossless/schema/range/source-map/recovery/incremental
  gates pass; `tools/check.sh` and full grammar-dev/no-default verification
  pass (receipts in `EVIDENCE.md`). M11 template markup/style remain explicit
  opaque/unsupported regions.
- **Decision/rationale:** Keep the increment opt-in under `grammar-dev`, keep
  the existing 11-language boundary, and defer performance optimization and
  M5 Gate C/F2/F3 requalification until matched measurement conditions exist.
- **Evidence:** `M8-M12-SCOPE.md`, `QUALIFICATION.md`, `EVIDENCE.md`,
  `tests/m9_frontend_qualification.rs`, `tests/m11_frontend_qualification.rs`,
  `.cache/overnight-20261222/`.
- **Reconsider if:** Matched stable-host measurements justify optimization,
  template/style syntax or additional frontend syntax is needed, or a future
  mandate changes the 11-language boundary.

## E-M13 — Incremental tail-splice work avoidance (M13, 2026-12-23 accepted)

- **Status:** H1 **accepted** and M13 **COMPLETE** within the frozen bounded Core
  Improvement scope (project-owner accepted Gate A PASS in frozen scope
  2026-12-23 after finite closeout audit; annotated tag
  `m13-core-evolution-qualified`). Mandatory Stop Policy active: remaining 5/6
  experiment budget unused, no further optimization/benchmark campaign. H2
  deferred (Gate A reached); H3/H4 evidence-only; H5 not reopened; no formal
  Gate C batch attempted (0/1 used).
- **Hypothesis (H1):** Per-edit incremental lexing copies and shifts every tail
  token, checkpoint and state byte, and rebuilds the checkpoint state arena
  checkpoint-by-checkpoint even when the edit delta is zero; this is O(tokens)
  avoidable work matching the M5 Go incremental root-cause evidence.
- **Mechanism:** In `lex_incremental.rs`, zero-delta tail tokens are
  bulk-copied (`extend_from_slice`); tail checkpoint states are copied in one
  bulk state-arena extension with a constant `state_start` rebase; the
  per-checkpoint copy helper was removed. Non-zero-delta edits retain the
  existing span-shifting path. No parser/tree/query semantics changed.
- **Baseline / candidate (paired, release, pinned CPU 19, 5 alternating pairs
  per workload, 100 samples after 16 warmups):** incremental edit median
  ratios: javascript-generated 0.761 (244,168→185,783 ns), python-generated
  0.795 (240,574→191,317 ns), go-generated 0.675 (120,440→81,269 ns);
  procedural javascript 0.784, python 0.763. p95 ratios 0.742/0.817/0.678 on
  the three generated frontends; per-edit allocation bytes and peak unchanged.
  Fresh full/outline paired ratios 0.987–1.016 (noise), deterministic
  allocation calls/bytes identical and peak ratios 1.000. Thresholds
  (>=15% median reduction on all three generated workloads, no p95/alloc/peak
  regression) met. Allocation bytes/peak are counting-allocator accounting,
  **not physical RSS**; no physical-RSS reduction is claimed.
- **Correctness:** targeted incremental lexer/session/checkpoint and
  M7/M9/M11 qualification tests pass; final full verification (check.sh/full
  grammar-dev/no-default/deslop/oracles) and closeout audit (14/14 targeted
  tests) passed and are recorded in the M13 closeout/evidence registers.
  Closeout audit found no concrete blocker in zero/non-zero delta token
  handling, state-arena rebasing, or EOF/no-tail checkpoint behavior. The
  provenance limitation (one exploratory H1 diagnostic preceded the consolidated
  scope record) is retained in `docs/M13-SCOPE.md`.
- **Decision/rationale:** Keep the change; it targets shared generated
  execution (JS/Python/Go) and the exact root cause identified by M5
  remediation without new speculative machinery. Remaining Gate C debt is
  memory-dominated and was not changed; H1 latency evidence is not a formal
  Gate C PASS and M5 Gate C/F2/F3 remain OPEN/NOT PASS.
- **Evidence:** `docs/M13-SCOPE.md`, `.cache/m13-20261223/exp1/` (raw paired
  samples, host trace, fresh non-regression, patch, binaries), campaign state
  `.cache/m13-20261223/CAMPAIGN-STATE.md`.
- **Reconsider if:** A future memory mechanism addresses JS/Go peak-memory
  blockers under a separately authorized formal Gate C batch, or incremental
  allocation bytes (unchanged by H1) become the target workload.


## E-M13-B — Checkpoint representation, Go pressure and conflict diagnostics (2026-12-23; accepted with scope exception)

- **Status:** M13-B is **TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION**. H4 v1 remains rejected; H4 v2 is accepted technically. The frozen H4 one-implementation cap was exceeded. Two compile-only sketches failed codegen and their experiment classification was not predeclared; campaign-level budget compliance is not declared PASS. This is not M5 Gate C, F2/F3, or full-language completion.
- **H3 (R3/R5):** removed redundant checkpoint `byte_offset` after exact token-start invariance across 476,334 checkpoints. The record falls 20%; combined record+state-arena logical bytes fall 12.45% JS, 6.75% Python, 18.18% Go. Five-pair H1-baseline comparison met frozen median/p95 and allocator criteria; normalized checkpoint states match fresh lexing through edit-matrix and deterministic-fuzz tests. These logical/allocator counters are not physical RSS.
- **H4 v1 rejected; v2 accepted by owner (R1/R4/R5):** v1 delivered a Complete/0 lossless/schema-valid Go `function_literal` but introduced a GLR branch that made the existing method-body session test record/resume no checkpoints. The assertion was not weakened. V2 separates file-level declarations from block statements, keeps methods deterministic and preserves the Complete/0 literal plus explicit generic gap. Go table: 477 LALR states, 261,396 action+goto bytes (+3.76% vs H3, below the frozen 5% cap), one pre-existing GLR cell, zero unresolved conflicts. The existing Go session checkpoint test resumes. Corrected five-pair median/p95 ratios are 0.966/1.033; allocation calls/bytes/allocator peak and logical checkpoint bytes are unchanged, zero fallbacks. No literal-specific latency or RSS claim.
- **H5 (R8):** unresolved LR errors now include production IDs, readable rule text, source lines and a nonzero primary diagnostic line. Existing valid table outputs are unchanged; qualification asserts both conflicting rules.
- **Final verification:** `tools/check.sh` PASS; full serial grammar-dev suite 339 passed/0 failed/25 ignored; no-default PASS; deslop 0 diagnostics; 11 Markdown files/0 broken links. Raw commands, paired traces, host/process telemetry and oracle logs remain ignored under `.cache/m13b-20261223/`. M5 Gate C remains OPEN / NOT PASS and F2/F3 remain OPEN; no formal Gate C batch was run.

## M14 — Application runtime and workspace qualification (2026-12-23)

- The frozen application contract, 148-file workload, uncertainty labels,
  resource thresholds, seven gates and stop/accounting rules are in
  [`M14-SCOPE.md`](M14-SCOPE.md). It was frozen before the first implementation
  package; its identity is recorded in `.cache/m14-20261223/CAMPAIGN-STATE.md`.
- Work-package and experiment accounting are distinct: five planned vertical
  work packages; zero speculative implementation experiments, compile-only
  sketches or candidate A/B variants. Two earlier process runs were superseded:
  one preceded final runtime/index source, and one preceded a closeout candidate
  metadata-integrity fix. The first binary identity and receipts, and the second
  binary and receipts, are preserved and excluded. The corrected source received
  one qualifying run on the predeclared workload.
  There was no A/B or repeated condition on the corrected final candidate; the
  physical probe count and sequencing deviation are recorded in `M14-SCOPE.md`.
- No gate, comparator, workload denominator, default or uncertainty contract
  was changed after freeze. M14 makes no M5/F2/F3, LSP-memory, full-language or
  compiler-semantic claim. See the M14 scope's final gate record for measured
  results and oracle dispositions.


## M19 — relationship extraction and parsed-outline reuse

- **E1 rejected:** suspected quadratic `next_non_ws_byte` lookahead; paired
  release probe showed no 5x gain (slice `skip` is O(1)) and was reverted.
- **E2 accepted:** indexed declaration name-range exclusion and active span
  tracking; W1 repeat extraction 4.7x faster, delta 3.8x faster, workspace
  changed update 2.7x faster with unchanged retained bytes.
- **E3 accepted:** shared parsed outlines across helper index/relationship/
  runtime lifecycle with unchanged-document fast paths; W3 helper sync 17%
  faster vs E2 (27% cumulative vs baseline), context within +1% noise.


## Bonus E4 — background indexing parsed reuse (rejected, reverted)

Frozen acceptance required >=20% faster 148-file corpus registration. Paired
release median improvement was 10.3% (135.74 -> 121.77 ms; W3 register 11.9%)
with identical counts/declarations and neutral RSS, so E4 was rejected and
reverted per frozen criteria. Receipt:
`.cache/m18-m20-20261223/receipts/m19/e4-paired.json`.


## M21 — engine optimization and intelligence precision

- **E7 accepted:** Core document outline parse cache; W2 warm JS context -61% (2.56x), cold -15%, sync/memory neutral.
- **E8 rejected/reverted:** scanner chain allocation + qualified-map skip yielded only ~1–3% corpus extraction gain (below 20%).
- **E8b rejected/reverted:** whitespace/punctuation tokenizer batching yielded 1.6% (below 20%); no further scanner experiments.
- **E5 accepted:** exclude qualified/member usages from cross-file candidates; fixture false positive removed, bare positive preserved.
- **E6 accepted:** explicit local let/const/var bindings marked `local_binding` and excluded from affected/cross-file candidates; fixture false positives removed, corpus overhead +3.2% / retained -0.8%.
- **E9 accepted:** cross-file feedback de-duplicates display paths; post-fix H1 harder task passed and exposed hidden file.


## M22 — adaptive scale-driven architectural experiments

- **Accepted compact storage/lazy relationship index:** packed workspace
  metadata + inverted distinct-name relationship storage reduced 10k helper RSS
  from baseline 271 MiB to 53.52 MiB and allowed 50k files (243.19 MiB, zero
  rejections) while preserving exact delta/cross-file candidates and explicit
  stale/truncation reporting.
- **Accepted trivia-tail reuse:** appends/comment-only tails over an identical
  code prefix reuse cached remote names and parsed outline; non-trivia edits
  recompute. 1 MiB edit p95 fell from 98.2 ms (first integrated candidate) to
  40.10 ms; normal 10k edit p95 0.253 ms.
- **Rejected then corrected:** unconditional structural-delta declaration fast
  path failed duplicate-name ambiguity regression; replaced with
  uniqueness-guarded fast path (duplicate keys fall back), regression passes.
- **Unresolved stretch:** 50k RSS target 128 MiB missed (243.19 MiB under
  256 MiB max); 5 MiB edit p95 426.20 ms and 475.25 MiB RSS exceed 50 ms target
  with no coverage reduction; retained as explicit limitation for future work.


## M23 — scale continuation (large-document evolution)

- **H1 accepted:** scale-only Core limits 4M tokens / 4M nodes / 50M steps
  turn the frozen 5 MiB document from ResourceExceeded(max_tokens) into
  Complete with full 104,694-node/5.14 MB incremental reuse; isolated apply
  297 -> 114 ms, RSS 335 -> 238 MiB; default limits unchanged.
- **H2 accepted:** helper document source/parsed Arc ownership removes
  per-sync legacy outline/source clones; 5 MiB helper edit p95 211.7 -> 187.5 ms,
  RSS 430.9 -> 393.5 MiB; helper tests pass.
- **H3 accepted:** internal source identity fast 64-bit word hash (public
  snapshot FNV unchanged), skip redundant passive relationship index in sync,
  skip structural delta for identical parsed Arc; relationship active
  23.0 -> 6.6 ms, workspace replace 12.0 -> 5.1 ms (isolated profile); final
  5 MiB edit p95 144.34 ms / 384.28 MiB, 10k edit p95 0.137 ms, 10k cross
  p95 1.737 ms.
- **H4 rejected/reverted (50k compact name index):** open-addressed packed
  single-name table passed workspace/accounting tests but increased 50k index
  RSS (191,776 -> 194,184 KB) and helper RSS (243.2 -> 251.4 MiB) from growth
  high-water retention; deeper columnar/non-reallocating redesign remains.
- **Deferred/evidence frontier:** 5 MiB apply still 122 ms (lex prefix copy
  53 ms, reuse collection 22 ms, parser 33 ms, assign 10 ms); 50k workspace
  is 188 MiB index + 57 MiB relationship (243 MiB helper) requiring deep
  columnar/name-index representation work; explicit import-alias binding facts
  deferred to avoid qualified/member false-positive regression. No completion
  tag; M23 PARTIAL.


## M24 — prefix-preserving incremental lexing

- **H5 accepted:** `Frontend::lex_prefix_in_place` (JS/TS) avoids copying the
  2.198M-token/checkpoint/state prefix on pure EOF appends and preserves whole
  documents for same-length suffix-equal edits; non-preserving edits fall back
  unchanged. Isolated 5 MiB marker lex 60.16 ms -> 0.011 ms (>99.9%); helper
  5 MiB p50 112.77 -> 79.65 ms, RSS 384.28 -> 307.68 MiB (-20%); 1 MiB RSS
  80.90 -> 65.77 MiB; p95 5 MiB 143.16 vs 144.34 (two changed-boundary samples
  still general; OR criterion met via lex phase).
- **Open frontier:** fast tree reuse for document-invariant edits (~50 ms
  collect/parse remains), suffix span replacement for whitespace-merge appends,
  50k columnar representation, qualified/import recall; grammar qualification
  preserved unchanged.


## M25 — verified trivia tree reuse

- **H6 accepted:** trivia-only same-length edits with identical lex documents
  bypass reuse-candidate collection and parser reconstruction, returning the
  exact immutable tree/diagnostics/ambiguity/region/status with updated source,
  revision and work counters; non-trivia edits keep normal parsing. 5 MiB
  marker apply ~50 -> 0.7–2.7 ms; helper p50 79.65 -> 25.06 ms (-69%), RSS
  307.68 -> 300.86 MiB; 1 MiB p50 18.64 -> 11.27 ms. Middle comment/code tests
  and randomized edit suites pass. p95 5 MiB remains 144.34 ms due to
  whitespace-merge append and length-changing comment general path.
- **Next:** suffix-span replacement, localized tree/reuse discovery, 50k
  columnar representation, explicit import binding facts; grammar coverage
  unchanged.


## M26 — literal parse invariance and suffix convergence

- **H7 accepted:** same-length literal-only edits (number/string/regex) with
  unchanged lex document reuse the immutable tree directly; identifiers and
  general code still reparse, preserving parse-text semantics.
- **H8 accepted:** same-length in-place suffix validation stops at relexed
  state/source convergence, eliminating full-suffix work for middle edits.
  Middle 5 MiB number 76.18 -> 6.75 ms, identifier 130.11 -> 61.66 ms; insertion
  newline/deletion space remain 107–115 ms general path (localized root/tree
  reconstruction next). Fresh-tree/lossless/randomized suites pass; no coverage
  narrowing or overfit to marker/append benchmarks.

## 2026-12-30 — Gate E incremental checkpoint and structural-transform trials

- **Rejected/reverted (SimpleGenerated session checkpoints):** enabling the
  existing `GeneratedEntrySessionState` for all `SimpleGenerated` frontends
  (C/C++/C#/Java/Rust) caused C item-driver vs whole-document tree divergence on
  4/120 exposed valid files (macro/declaration split such as
  `const ENCODING *const NS(encodings)[] = {...};`) and produced no consistent
  incremental p50 improvement (checkpoint invalidation when edits precede
  checkpoint prefixes and small items below checkpoint stride); reverted. C++
  and C#/Java/Rust initial tree parity was 120/120, but the shared contract was
  not safe for C and the latency benefit was not demonstrated.
- **Accepted micro-optimizations:** `structural::transform_node` now keeps a
  lazy transformed-child vector (avoiding per-node allocation when subtrees are
  unchanged) and block materialization preallocates child vectors. Validation
  pair checks short-circuit on RHS delimiter tokens before left-operator checks
  in shared and Go validators.
- **Accepted (session structural block cache + local Go validation):** localized
  `parse_region` shares a bounded per-session cache of transformed block
  subtrees keyed by exact raw block source slice hashes (512 blocks / 512 KiB
  width FIFO bound), avoiding flattening/allocation on cache hits while keeping
  unchanged method/function bodies as atomic structural nodes. Shared generated
  C/C++/Java/C#/Rust validation has a conservative local fast path around edits
  (full fallback for preprocessor/bracket/`@`/line-sensitive changes), alongside
  Go's local validation path. Generated-entry checkpoint session state was
  re-enabled only for C++/C#/Java/Rust (verified open-tree parity 120/120 and
  holdout 600/600; C excluded due item/whole-document divergence), wired with
  the structural block cache and combined with localized root reuse instead of
  replacing it. Localized reconstruction now counts positive-width leaves when
  generated parsers insert zero-width synthetic tokens (Go implicit semicolons;
  44/120 exposed Go files previously bypassed localization), reuses unchanged
  recovered/error prefix/suffix items when diagnostics remain attributable, and
  treats strategy diagnostics as half-open over the reparsed region. Exposed
  `b` Gate E final incremental p50/p95 ratios: C 0.50/0.31, C++ 0.26/0.36, C#
  0.28/1.17, Go 0.53/1.30, Java 0.41/1.29, JS 0.84/5.71, Python 0.37/0.51,
  Rust 0.45/0.71, Svelte 0.21/0.21, TS 0.41/0.46, Vue 0.47/0.49, with fresh
  equivalence 600/600 all languages (receipt
  `.cache/review-gate-e-compare-b-final.json` sha256
  `891b0caf66df958601ccfc2b34f7c13a4b79e5f23945ba9f24bd8f5e942f92d7`).
  Incremental fallback counts are C 3, C++ 8, C# 0, Go 0, Java 1, JS 109,
  Python 106, Rust 2, Svelte 108, TS 123, Vue 120. The parse-invariant
  zero-reparse path covers roughly half of exposed generated edits and keeps
  all 11 languages at incremental p50 ≤1.0. Java/C# additionally splice only
  the edited member through the synthetic recovery wrapper, preserving
  unchanged sibling members and transformed subtrees; this reduced C# p95
  ratio 2.76→1.17 and Java p95 ratio 2.68→1.29. Trusted localized
  Complete/Recovered results from generated frontends are kept without a
  redundant full canonical reparse; other localized recovery work admits
  region-local lexer diagnostics, lets generated frontends replace
  region-owned old diagnostics (other frontends stay conservative), applies
  local validation anchors around edits in recovered documents, and avoids
  stale stateful checkpoints in conservative localized parsing. Shared
  structural fast paths also use header-only declaration tokens,
  direct-index/binary-search schema lookups, and 8-byte chunk block hashing.
  Full-parse p50/p95 ratios are 0.08–0.58/0.08–0.58; incremental p95 still
  exceeds baseline for C#/Java/Go/JS and remains open (JS p95 is the largest
  remaining gap).
- **Measured but open (Gate E query equivalence):** exact all-node query
  latency is 0.00–0.03x Tree-sitter baseline, but exact `(identifier) @id`
  capture digest equivalence matches only 0–6/120 files per language with
  substantial identifier count differences (for example Rust 28,184 vs 62,478;
  C# 31,672 vs 56,317), so semantic query equivalence is not established and
  remains open. Malformed detection preflight: Core detects 60/60 all languages;
  pinned Tree-sitter reports errors on Go 58/60, Python 57/60, Svelte 31/60,
  Vue 30/60, others 60/60; recovery localization/reachability quality and peak
  memory remain unmeasured.
