# CORE-ROADMAP — Phase 12 Execution Roadmap (Canonical, 2026-12-17)

> **Current status (2026-12-18): Phase 12 COMPLETE; F2 PASS.** This is a chronological roadmap. Earlier dated “open/FAIL” checkpoints and the broader contract-freeze verdict below are historical snapshots, not current Phase 12 gates. The final closeout section is authoritative. Phase 12 completion does not imply universal Tree-sitter equivalence, contract-freeze readiness, or production-default promotion; separately labeled future migration thresholds remain separate.


This is the canonical execution roadmap for the Phase 12 core work. It supersedes
older chat/memory summaries of the Phase 12 grammar-dev research direction and
consolidates the order corrections agreed on 2026-12-17:

- do not optimize a throwaway `SemanticTree` representation deeply before F3
  CoreTree feasibility is known;
- fix only representation-independent overheads before Stage 3;
- settle reuse-evidence invariants (content / structural identity / reuse
  eligibility), not a digest algorithm;
- evaluate direct CoreTree construction plus a lightweight construction scaffold
  early, without assuming either existing `CoreTree` is sufficient or that
  `SemanticTree` should become the production backing store;
- separate parity oracles by contract;
- keep F2 recognition qualification and work-amplification research running in
  parallel, not as a gate on F3 feasibility.

Comprehensive architecture/representation/execution audit: [`PHASE12-ARCHITECTURE-AUDIT-20261217.md`](PHASE12-ARCHITECTURE-AUDIT-20261217.md).

Local working memory summary: [`../MEMORY.md`](../MEMORY.md).

## 1. Completed baseline v0 (do not redo)

| Item | Status | Evidence | Remaining gap |
|---|---|---|---|
| Shared logical state contract + exactness harness (reference/stateful) | **Done v0; arbitrary-state handoff verified** | `docs/CORE-CONTRACTS.md` C13; `tests/core_grammar_kernel_contract.rs`; `parse_lr_kernel_with_reference_handoff_after` and A–H differential checks at logical positions 0/1/2/7/17 | Optimized→reference continues from the captured logical state without prefix replay; keep this as the fallback seam. No new deoptimization framework is planned absent a concrete trigger/use case. |
| Shared kernel v0 with exactly 3 toggles (`predecode`, `constant_goto`, `cached_top`) | **Done v0** | `docs/CORE-QUALIFICATION-20261217.md` §2.2.4–2.2.5; `tests/core_grammar_kernel_v0.rs` (3 pass, A–H combinations); receipts `receipts/kernel-v0-ab-20261217/`, `kernel-v0-f3-stress-20261217/`, `kernel-hw-counters-20261217/` | F2 gate still OPEN; not default backend; predecode footprint 2× action bytes; no semantic/production tree integration |
| Direct semantic instrumentation v0 | **Stage 1 complete; SemanticTree-only evidence** | `SemanticProfile`; `examples/e1_semantic_scaling.rs`; `tests/core_grammar_semantic_profile.rs`; `receipts/semantic-profile-scaling-20261217/` | Direct digest/build/clone/validation counters replace the span-sum proxy. Destructor/representation-transition counters remain gaps; these SemanticTree measurements do not qualify production CoreTree. |
| Minimal `GrammarSchemaBinding` prototype | **Prototype + bounded JS source slice** | `src/engine/grammar/semantics/coretree_binding.rs`; `tests/support/coretree_real_js_frontend.rs`; `docs/CORE-CONTRACTS.md` C14 | Real JS lexer/token kinds and JS subset grammar map to a generic test `LanguageSpec`; production JS node schema/fields are not yet bound |
| CoreTree direct feasibility experiment | **Stage 3 complete (bounded JS subset)** | `docs/CORETREE-JS-FEASIBILITY-20261217.md`; `examples/e1_coretree_js_feasibility.rs`; `GrammarSchemaBinding` | Uses a real JS `LanguageSpec` with a small generated grammar and checks selected-tree parity. It does not establish a full JS grammar, registered production-backend integration, broad recovery/GLR parity or a representation freeze. |

The former L0–L6 list is retired as a roadmap, **not** as a representation decision.
The current runtime has dense 32-bit action codes plus sparse conflict alternatives;
64-bit predecode is an optional derived sidecar, not the selected canonical layout.
Distinct candidates may be studied when they test different cost hypotheses; no
candidate must first be dominated. Require explicit evidence, exactness and lifecycle
cost for each, and do not proliferate layouts without a falsifiable hypothesis.

## 2. Stage order and status

| Stage | Status (2026-12-17) | Entry | Exit criteria |
|---|---|---|---|
| 1. Close measurement baseline | **Complete (2026-12-17)** | Baseline instrumentation v0 exists | Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/semantic-profile-scaling-20261217/`; direct counters, documented gaps, host/process snapshots and SHA-256; no decision rests on proxy span-sum |
| 2. Digest/reuse invariant + stage decision record | **Complete (decision-only, 2026-12-17)** | Stage 1 receipt | Decision: `docs/CORE-CONTRACTS.md` C15; identity terms separated, hash equality is not proof, algorithm/layout work deferred, no representation-independent implementation fix justified |
| 3. CoreTree direct feasibility on real schema | **Complete (bounded JS subset; feasible with light scaffold)** | Stage 2 decision record; baseline binding/fixture available as prototypes | Report: `docs/CORETREE-JS-FEASIBILITY-20261217.md`; exact valid-subset production parity + trivia; recovery/GLR/reuse gaps documented; cost metrics and limits recorded. No representation freeze. |
| 4–5. Selected-target experiments: construction/ownership, GLR sharing, minimal incremental sharing | **Complete (bounded JS experiments; no production changes)** | Stage 3 written decision | Report: `docs/CORETREE-JS-STAGE45-20261217.md`; branch Arc sharing/COW vs eager buffer evidence; real JS session descriptor guards, 248 clean item shares, full-parse parity and snapshot reclaim demonstrated. GLR executor and generated grammar reuse bridge remain untested; no representation freeze. |
| 6. Production F3 integration + full qualification | **Complete for bounded production `js_subset` slice (2026-12-18)** | Stage 3 decision + Stage 4–5 candidate | Registered `javascript-generated` frontend uses production JS schema/lexer/session, generated-table provenance, changed-item checkpoints, recovery/forest/resolver parity, selective projection cuts, included ranges, scaling and matched procedural/Tree-sitter qualification. Receipt: `receipts/stage6-qualification-20261218/`; report: `docs/CORETREE-JS-STAGE6-20261217.md`. Default backend remains procedural; full ECMAScript/ASI and optimizer/default-switch work remain separate. |
| F2 track (parallel, cross-cutting) | **PASS (2026-12-18 closeout)** | Fused compact candidate | Declared >=0.50x median gate passes on pinned CPU 6/14 JS/Python and supplementary unpinned distributions; cross-language stress parity passes. Historical kernel-v0 qualification gaps are superseded; no production default changed. |

Detailed stage scope follows. Exit criteria are gates: do not advance a stage
without the listed evidence, and do not combine stages in one checkpoint.

## 3. Stage details

### Stage 1 — Close measurement baseline
Scope:
- update the scaling harness (`examples/e1_semantic_scaling.rs`) to use direct
  `SemanticProfile` counters instead of the old span-sum proxy; compare profiled
  and unprofiled parse outcomes while timing only the unprofiled entrypoint;
- record which hidden-cost counters remain unmeasured and whether they can
  affect a planned decision;
- keep normal `parse_semantic` free of profiling overhead (`const PROFILE: bool`).

Current profile coverage: digest call/byte counts; selected child scans, field
lookups, node-index accesses, used-production inserts, and error-node creation;
GLR branch-clone element counts/branch-id rewrites; selected ownership-validator
visits/checks/trivia clones. The scaling harness uses the direct digest-byte
counter for slopes (not a sum of node spans) and prints parser and validator
profiles separately.

Remaining measurement gaps (not a complete execution or allocation trace):
- no allocation/reallocation count, allocated-byte total, or transient peak; the
  retained-tree estimate excludes branch/frame/config storage, `BTreeSet` and
  diagnostic allocations, temporary reduction/finalization storage, allocator
  metadata, and other non-retained scratch;
- no per-row terminal-vs-production constructor counts (the harness reports
  final node counts; a separate one-case inventory splits retained node kinds);
- clone counters report selected semantic node/child/field/trivia/production
  entry counts, not bytes moved or allocations; finalization's branch-node
  materialization clone, stack-frame, diagnostic, and container-capacity clone
  costs are not counted;
- parse timing is whole-call only and intentionally unprofiled; counters do not
  attribute time to digesting, child/field collection, construction, or drop;
- digest counters measure calls and input bytes, not hash CPU cost, structural
  identity, collision handling, or safe reuse eligibility;
- this scaling corpus is valid-input oriented; zero GLR/recovery counters on
  these rows are not evidence about malformed or ambiguous workloads.

Decision impact: these gaps do not block Stage 2's contract-only identity/reuse
record and do not justify selecting a digest algorithm or optimizing
`SemanticTree`. Allocation/peak, GLR branch-scaffold, and construction costs
remain material for Stage 3–5 target-specific feasibility decisions; collect
those against the selected real schema/CoreTree path before choosing a target.

Non-goals: no representation/layout changes; no digest/finalize changes.

Exit evidence:
- profile-driven scaling receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/semantic-profile-scaling-20261217/` (source SHA-256 in `metadata.txt`);
- this documented gap/impact list;
- `tests/core_grammar_semantic_profile.rs` and existing grammar-dev regressions pass.

### Stage 2 — Digest/reuse invariant and stage decision record
Scope (decision/contract only):
- define separately:
  - **Content identity**: whether source content changed;
  - **Structural identity**: whether a subtree structure/kind changed;
  - **Reuse eligibility**: entry lexical state, parser entry state/continuation,
    accepted kind, boundary/lookahead guards, ownership, included-range/context.
- State explicitly that digest/hash equality alone is not proof of safe reuse.
- Decide which digest/hash/range/leaf-verification mechanism to use later,
  after Stage 3, rather than freezing an algorithm now.
- Explicitly defer: Merkle/structural digest implementation, eager full-span
  digest removal in semantic spike, finalize clone, node Vec capacity slack,
  compact `SemanticNode` layout, and any other optimization specific to the
  experimental `SemanticTree`.

Decision recorded: `docs/CORE-CONTRACTS.md` C15. Revision identity, exact
content identity, structural identity, and contextual reuse eligibility are
separate. Digests are hints, not proof; Stage 1 does not justify an algorithm
choice or a `SemanticTree` optimization. No representation-independent code fix
was selected; existing revision validation and full-reparse equivalence remain
normative, while reusable evidence stays outside the syntax-node layout.

Non-goals: no implementation in `SemanticTree` unless an overhead is proven
representation-independent and valuable regardless of CoreTree outcome.

Exit evidence: written decision/contract addendum in `docs/CORE-CONTRACTS.md`
(or linked roadmap note) plus the Stage 1 receipt.

### Stage 3 — CoreTree direct integration feasibility on a real schema
Scope:
- pick one real subset schema (JS or Python) and construct a minimal
  `GrammarSchemaBinding`:
  - terminal → token kind + flags;
  - production → `Transparent` or `Node { kind, fields }`;
  - RHS position → field id;
  - recovery error/missing mapping;
  - grammar/table/LanguageSpec compatibility checks.
- Build a direct CoreTree path with a light construction scaffold:
  - bottom-up reductions create `Arc<GreenNode>` where the binding says so;
  - transparent/list/intermediate reductions need not create nodes;
  - pending trivia/children routing must match the production tree contract;
  - branch/parse state, entry/exit states, and reuse descriptors stay outside
    `GreenNode`, in a lightweight scaffold/session layer.
- Parity policy (must remain split):
  - recognition/recovery/limits/GLR outcomes ↔ reference generated executor;
  - production node kinds/fields/trivia/flags/lossless ↔ production tree
    contract/EventBuffer path where equivalent;
  - semantic spike is an oracle only where the semantic contract matches; do not
    force procedural frontend and generated grammar trees to be identical when
    schema does not require it;
  - incremental reuse ↔ full reparse + production reuse protocol.
- Collect CoreTree-specific costs:
  - `Arc<GreenNode>` / `Box<[GreenChild]>` allocation and retained bytes;
  - refcount changes under GLR-style fork/discard;
  - absolute offset computation from width during walks/reuse validation;
  - external reuse descriptor collection/validation cost;
  - pending trivia/children buffers;
  - width/token_count computation cost in `GreenNode::new`.
- Produce a written gap/decision report: direct CoreTree + scaffold sufficient,
  or minimal specific CoreTree change required, or not viable.

Non-goals: no full generated backend, no full GLR shared engine, no full
incremental engine, no production migration, no representation freeze.

### Stage 4–5 — Experiments on the selected target
Only after Stage 3 decision:
- node construction/ownership validation experiments or minimal CoreTree changes
  that Stage 3 proved necessary;
- GLR branch-local scaffold/sharing:
  - completed subtree values are `Arc<GreenNode>`; fork must not deep-copy
    completed subtrees;
  - measure branch stack and pending child/trivia collection copy-on-write or
    reuse costs (Arc sharing alone does not solve these);
  - discarded branches release allocations and preserve exact counters.
- minimal incremental sharing/splice feasibility:
  - external reuse descriptor collection from old tree/parse context;
  - leaf-token/state/boundary guard validation;
  - structural sharing across old/new snapshots, ownership update only in edited
    path, snapshot reclaim over edit cycles;
  - no full incremental execution engine yet.

Selection criteria: Pareto frontier across throughput, memory, code/footprint,
correctness/invariant confidence, and maintenance complexity. Do not freeze a
layout; do not retain a dominated candidate.

### Stage 6 — Production integration and full qualification

Work is ordered by the requested priority; no full ECMAScript implementation is
required before these contracts are tested.

**P0 — correctness and integration (all complete 2026-12-18 for the bounded
production `js_subset` slice)**
1. **Source → real lexer → generated parser → CoreTree.** Complete: registered
   `javascript-generated` binds the production JS `LanguageSpec` and generated
   table provenance, uses the production lexer/incremental lexer and emits
   production node kinds/flags with lossless/schema-valid CoreTree; selected
   top-level item spans/flags match the procedural frontend.
2. **Recovery parity and ambiguity/forest correctness.** Complete for the
   qualified corpus: missing expression/identifier/separator, error-token
   deletion and in-item restart match procedural status/diagnostic kind/span and
   continue at the next declaration; broader structural malformations are
   deterministic lossless `Recovered` parses with explicit diagnostics. GLR
   forests preserve lossless/schema-valid alternatives, resolver selection
   matches the selected node, and branch caps fail closed.
3. **Incremental parsing, not just tree sharing.** Complete: generated
   `entry-state` session state resumes inside a changed item from validated
   prefix checkpoints (24 resumes / 2,424 resumed actions on the qualification
   edit loop), reuses unaffected top-level items/snapshots and matches fresh
   parses after insert/delete/append/early-edit invalidation/reset.

**P1 — projection, scale, and comparative qualification (all complete
2026-12-18 for Stage 6 scope)**
4. Explicit `js.function_body` selective projection cuts run before LR execution
   and rewrite to original-token `OPAQUE_REGION` nodes; `Surface`/`Outline` work
   stays constant as cut bodies grow. Physical/selected included ranges are
   qualified through `Engine::parse`.
5. Deterministic scaling covers forest alternatives/branch caps, recovery,
   CoreTree construction/retention, projection selectivity and repeated
   incremental history/edit convergence in
   `tests/core_grammar_stage6_qualification.rs`.
6. Release comparison receipt (`stage6-qualification-20261218/`): matched
   5,047 B corpus procedural 305,447 ns/parse, generated full 807,234 ns/parse,
   generated outline 680,198 ns/parse, Tree-sitter CLI internal 0.76 ms/parse;
   incremental procedural 16,346 ns/edit vs generated 58,983 ns/edit; retained
   tree bytes and linear structural scaling recorded. Single shared-host window
   (loadavg ~1.6-1.8, powersave), not a stable gate or representation freeze.

Stage 6 is complete for this bounded production-slice scope. Remaining items are
explicit follow-up work rather than Stage 6 blockers: full ECMAScript/ASI
grammar coverage, byte-for-byte diagnostic parity for structural delimiter
malformations, generated-backend optimization/default switching, and F2/fused
runtime selection. See `docs/CORETREE-JS-STAGE6-20261217.md` and
`receipts/stage6-qualification-20261218/`. The older dated checkpoint entries
below are historical snapshots; their “Stage 6 open” statements are superseded
by this bounded completion. They do not reopen Stage 6. F2/F3 runtime integration
and the broader qualification gates remain separate follow-up work.

## 4. F2 parallel track

- The arbitrary logical-state handoff gap is closed: optimized → reference
  continues at the current logical state with no prefix replay; exactness is
  tested across A–H at selected positions. Reuse this seam; do not add a second
  deoptimization framework without a demonstrated runtime need.
- Continue work-amplification research, not only compact layout/codegen:
  actions/token, instructions/token, dependent loads per action, dispatch,
  stack reads/writes, repeated action fetch, bounds/check overhead, token-stream
  cost, semantic/tree construction cost.
- Re-profile residual work after each kernel change; fusion/transition
  elimination is one candidate, not the goal.
- Keep optimization corpus separate from qualification corpus; cover model
  JS/Python + stress Rust/C/C++/C# + synthetic large/overflow grammars + CPU
  classes.
- F2 gate comparison is against the procedural baseline (>= 0.5× required by
  current qualification); hardware counters against reference alone do not
  close F2.
- No new layout/codegen candidate without measured evidence; candidate L0–L6
  proliferation remains retired.

## 5. Non-goals and rules for this roadmap

- No deep optimization of `SemanticNode` while CoreTree direct feasibility is
  unresolved.
- No commitment to a digest algorithm before Stage 2 invariants + Stage 3
  representation decision.
- No SemanticTree-as-production-backing decision before Stage 3; avoid
  double-construction/double-memory if direct CoreTree/scaffold is viable.
- Do not remove derivable metadata blindly; storing derived data can reduce
  computation and must be evaluated by cost.
- Do not delete branch-local state/accounting when trying to reduce GLR
  allocations; per-branch outcomes/resources must stay exact.
- Do not expand Python/JS/TS coverage beyond what proves the core.
- Do not optimize recovery before malformed stress shows amplification.
- No representation/contract freeze; no commit/push/publish without explicit
  authorization.
- Every checkpoint records scope/non-goals/exit evidence; do not merge stages.

### F2/F3 continuation checkpoint (2026-12-17)

- F2 handoff: `parse_lr_kernel_with_reference_handoff_after` materializes the
  full `LogicalParseState` at action boundaries and resumes the reference
  executor there. The exactness test compares complete `LrOutcome`s against the
  reference at thresholds 0, 1, 2, 7, and 17 across every A–H toggle and all
  standard cases. Normal optimized execution specializes the probe off. Invalid
  kernel structure is still a preflight fallback from the initial state; there
  is no ordinary mid-run deopt trigger yet.
- F2 current matched baseline remains `e1-f2-opt-20261217/`: 0.318× JS and
  0.252× Python procedural throughput, below the unchanged 0.5× gate. The
  handoff probe does not change kernel work and is not a performance result.
- F3: `CoreTreeConstructionProfile` is an opt-in direct generated-parser
  attribution surface. The deterministic receipt
  `coretree-direct-profile-20261217/` records, for 94-byte/47-token JS source,
  45 reductions/nodes/buffers, 44 pool reuses, 181 events, 10,048 B summed and
  256 B peak event capacity, 44 node/field edges, 27 token edges, 48 leading/1
  trailing trivia items, and 13/12 state/value stack peaks. For `a / b / c;`,
  2 GLR forks cloned 8 state slots, 6 value slots and 4 leading-trivia entries.
  These are deterministic work counts, not allocator bytes or timing. The
  ignored allocator/timing/scaling harness is prepared but remains unexecuted
  under current CPU/memory pressure; no CoreTree performance claim is made.
- No representation is selected/frozen. Next F2 work must change/measurably
  reduce action cost or physical steps, then repeat the matched procedural run.
  Next F3 work should execute the ignored allocator/timing/scaling harness in a
  controlled window, measure ownership validation separately, and continue the
  P0 production-parity gaps before P1 scaling/Tree-sitter comparisons.

## 6. Evidence index

- `docs/CORE-CONTRACTS.md` — C1–C15 contracts, including shared logical state
  (C13), GrammarSchemaBinding/parity (C14), and identity/reuse decision (C15).
- `docs/CORETREE-JS-FEASIBILITY-20261217.md` — Stage 3 selected-target report,
  parity evidence, cost sample, and deferred gaps.
- `docs/CORETREE-JS-STAGE45-20261217.md` — bounded GLR-style ownership and
  production JS incremental splice/reclamation experiments.
- `docs/CORE-IMPLEMENTATION-20261216.md` — implementation log §8–12.
- `docs/CORE-QUALIFICATION-20261217.md` — qualification evidence §2.2.4–2.2.9.
- `docs/CORE-PERF-METHODOLOGY-20261217.md` — host-state, PMU calibration, and
  benchmark protocol.
- `docs/CORE-PLAN.md` — long-term Phase 12 P0–P8 master plan (not this stage
  order).
- Receipts under `.cache/code-parser-20261215/phase12-20261217/receipts/`:
  - `kernel-v0-ab-20261217/`
  - `kernel-v0-f3-stress-20261217/`
  - `kernel-hw-counters-20261217/`
  - `attribution-20261217/`
  - `scaling-redundancy-20261217/`
  - `glr-recovery-incremental-20261217/`
  - `coretree-feasibility-20261217/`
  - `coretree-js-feasibility-20261217/`
  - `coretree-js-stage45-20261217/`
  - `coretree-direct-profile-20261217/` — deterministic CoreTree construction
    and GLR clone work counters (not timing/allocator evidence)
  - `coretree-direct-construction-20261217/` — one direct-builder allocation/
    timing/scaling run; timing is exploratory
  - `f2-unary-closure-matched-20261217/` — matched reference/H/closure/
    procedural candidate experiment
  - Stage 6 report/completion: `docs/CORETREE-JS-STAGE6-20261217.md`
  - Stage 6 qualification receipt: `stage6-qualification-20261218/`
    (`tests.txt`, `run.txt`, `command.txt`, `README.md`)

## 7. Immediate next actions

> Historical interim checkpoint; superseded by the final Phase 12 closeout below.

1. Stage 1 is complete: direct `SemanticProfile` scaling receipt and counter-gap
   assessment are recorded above.
2. Stage 2 is complete (decision-only): C15 records identity/reuse invariants
   and the explicit `SemanticTree` defer list.
3. Stages 3–5 remain completed as bounded experiments. Stage 6 is complete for
   the bounded production `js_subset` slice (2026-12-18), including opt-in
   semantic fused execution through the existing CoreTree reducer in
   `javascript-generated` stateless, projection, profiled and checkpoint/session
   paths. The default `javascript` frontend is unchanged. See the Stage 6 and
   F3 receipts below; do not treat this bounded result as full ECMAScript/ASI
   support.
4. **F2 PASS.** Pinned medians 0.508/0.501 (CPU 6 JS/Python) and
   0.672/0.670 (CPU 14) exceed the declared 0.50x floor. Unpinned medians are
   0.5211 JS and 0.5119 Python; both 95% CIs lie above 0.50 and all 12/12
   batches per language clear the floor. The 0.55–0.60 engineering margin is
   not a gate. Cross-language stress parity also passes. No production default
   changed.
5. F3 bounded integration and parity qualification pass from the empty module
   through 24.32 KB. Recognition fusion is 1.30–2.04x faster; semantic fusion
   is 8.5–13.1% slower and full generated JS about 2.5–3.0x slower on this
   subset corpus. These are research-baseline limitations, not unpassed F3
   correctness gates. The historical 24.32 KB resource limit was an accounting
   defect, and the multi-minute wall time was recursive harness debug formatting;
   both diagnoses are corrected and preserved.
6. **Phase 12 is COMPLETE for the canonical bounded scope.** The integrated
   qualification covers F2, F3 through 24.32 KB, cross-language stress/table
   footprint, incremental T1–T7 latency/reclamation, and concurrent frontend
   memory. Depth accounting now separates tree height from execution depth; a
   separate recursive stack ceiling prevents profile-sensitive native stack
   overflow. Production defaults remain unchanged. Full ECMAScript/ASI and
   separately labeled future migration gates remain outside this bounded phase,
   not blockers to its closeout.

### F2/F3 continuation checkpoint (2026-12-17, closure and direct CoreTree)

- F2 implemented one opt-in, evidence-led representation candidate:
  `KernelTables::build_with_unary_reduction_closures` stores sparse interned
  unary-reduction sequences in a sidecar and overlays start cells in existing
  predecode storage. It preserves every logical reduction/accounting update and
  supports exact handoff inside a sequence. Differential tests pass across
  standard valid, recovery, ambiguity, malformed/limit cases and all A–H
  toggles. One matched run found Kernel H → closure H p50 changes of -12.1% JS
  and -3.2% Python; ratios to procedural remain 0.319x / 0.248x, below 0.5x.
  Sidecar is 384 B/table in the tested JS/Python grammars. This is one
  exploratory run, not a layout decision; logical steps are unchanged, and
  total physical instruction savings were not separately counted. Receipt: `f2-unary-closure-matched-20261217/`.
- The historical .318x/.252x reference/procedural baseline remains recorded,
  but a new matched five-sample run on identical source/table digests measured
  reference/procedural at .236x/.188x. The older host snapshot had a linker at
  100% CPU; do not combine these as a controlled trend. Use within-run Kernel H
  vs closure comparisons only as exploratory evidence pending a clean repeat.
- F3 ran the prepared direct-construction release harness once across 3/8/32/128
  JS operands. The 128-operand sample produced 257 nodes / 510 tree tokens,
  20,480 B retained estimate, 151,182 allocated bytes, 60,606 B peak-extra,
  1,415 allocations, 281 reallocations and 80,425 ns (one timing sample).
  Production JS schema/lossless/exact-walk parity passed. Receipt:
  `coretree-direct-construction-20261217/`; timing is exploratory under
  `powersave`, not qualification.
- F3 recovery parity improved for the selected malformed JS source: generated
  and procedural frontends now return the same `UnexpectedToken` diagnostic
  span 13..14 and `Recovered` status, and generated parsing resumes at the next
  declaration. This does not establish general recovery/error-node parity.
  At this 2026-12-17 checkpoint, production schema coverage and recovery corpus
  parity plus changed-item parser-state reuse were still open; the 2026-12-18
  bounded production-slice completion above supersedes that status. Broader
  ECMAScript/ASI support, out-of-corpus diagnostic parity and wider performance
  qualification remain follow-up work, not reasons to reopen bounded Stage 6.


### Representation and information-flow continuation (2026-12-18)

- **Stage 6 P0 status:** standalone generated parser-state resume is now
  compact-shared v2. Exact evidence for 332 prefix syntax tokens fell from
  12,040 B to 3,347 B logical (source 835 B + packed raw token varints 1,848 B
  + mapped terminals 664 B); shared evidence storage is 3,492 B for all
  checkpoints of an entry parse (three checkpoints sum to 9,689 B logical).
  Resume prepares only suffix tokens, restores exact budget counters, supports
  translation-invariant shifted entries, and rejects prefix/trivia/terminal
  tampering. Fresh-vs-resumed tree/diagnostics/status/budget parity and
  multi-checkpoint/edit-boundary tests pass. Still P0: session/Frontend wiring
  and production-schema/recovery parity; do not freeze checkpoint layout as a
  public contract.
- **Incremental/ledger representations:** incremental lex prefix output now
  allocates at amortized final capacity and copies tokens, diagnostics,
  checkpoints and lexical-state arena in bulk instead of reallocating the
  prefix and appending state bytes per checkpoint; exact fresh-token/state
  parity tests pass. CoreTree generated construction now accounts logical
  parser depth in O(1), builds node children directly into inline/one/exact
  boxed slices with one metadata pass, and removes temporary child-vector
  realloc/traversal amplification. Current measurement harness shows directional
  large reductions vs the 2026-12-17 receipt; host conditions differ.
- **F2 status:** kernel candidate now caches terminal state per token boundary,
  carries the post-reduction pending action instead of re-fetching it, and
  inlines constant-goto targets in const-reduce predecoded cells (with exact
  config-fallback semantics and closure-sidecar compatibility). Logical
  outcomes/accounting and kernel contract/closure/handoff suites pass. F2
  >=0.5x procedural gate remains **OPEN**; host contention prevented a stable
  timing selection, and a scalable representation that closes the physical
  instruction gap to direct codegen is still required. `Vec<bool>` used-set
  bitset candidate was reverted after no stable win under contention and an
  extra handoff conversion allocation.
- **F3 status:** direct CoreTree construction verification remains exact on
  structural/lossless/schema tests; recovery parity remains narrow/selected;
  production schema coverage, broader malformed corpus, session-wired
  checkpoint reuse and included ranges remain open. Next priorities: opt-in
  session checkpoint store with retention bounds, owned-proof incremental
  validation without hash shortcuts, F2 shared execution representation
  measured in a stable window, and retained/peak memory/lifecycle scaling across
  grammars and edits.
- Evidence: `receipts/representations-20261218/` (checkpoint, CoreTree,
  incremental-kernel test/measurement outputs and host snapshots). Canonical
  inventory/ownership map is in `docs/CORETREE-JS-STAGE6-20261217.md`.

### Fused compact representation checkpoint (2026-12-18)

- **F2 throughput sub-rule reached in one matched receipt:** opt-in
  `runtime/compact_fused` encodes direct compact cells plus inline fused
  constant-GOTO chains/final actions in 64-bit cells (no generated code, no
  second recipe load), with synthetic error row, early next-cell load ordering,
  and reference replay on any clean-path violation. Exactness passes standard
  restore/recovery/limits/GLR fixtures, canonical LR(1)/LALR model tables, and
  160/300-rule chain stress (direct 12-bit cells for >255 productions).
- **Measured:** JS 174 us/parse, Python 138 us/parse at 128 units (compact:
  206/184 us); F2 gate p50 ratio proc/fused = 0.626x/0.567x on CPU 6 and
  0.652x/0.631x on CPU 14 (threshold 0.5x), both core classes, repeats=11,
  host snapshots and raw outputs in `receipts/fused-compact-20261218/`.
  Derived cell tables are 74.7/69.6 KB (compact codegen table rules remain
  15.9/13.9 KB); a 48-column <64 KiB variant costs ~8-10% cycles and is
  deferred. Single shared-host window; not a release gate or freeze.
- **Next high-value actions:** (1) qualify canonical LR(1) + stress table
  timing/build and compressed runtime-table footprint; (2) wire fused/compact
  selection behind the internal parser session boundary with checkpoint/handoff
  compatibility (standalone compact handoff path preserved; fused currently
  clean-path only); (3) integrate semantic/CoreTree construction without
  reintroducing per-action allocations; (4) close F3/production frontend gaps
  before any default-switch decision.


### Integrated F3 and F2 qualification follow-up (2026-12-18)

- **F3 integration action complete:** `javascript-generated` now carries
  `FusedSemanticTables`; stateless full parse, projection, profiled parse and
  checkpoint/session resume invoke fused operations directly through the
  existing `reduce_branch` CoreTree construction path. Recognition-only
  `FusedTables` retains no semantic proof metadata. Error/conflict/limit
  boundaries, exact budget/accounting, used-production sets, tree/diagnostic
  parity, GLR reference fallback and checkpoint shift-boundary rules are
  covered. No event-list materialization, prefix replay, second long-lived
  semantic parser or production-default change was added.
- **F2 table construction/footprint action complete:** three fresh processes
  per condition measured canonical JS/Python LR(1) models plus 160/300-rule
  LALR chains, with one warmup and one timed build per process. Canonical JS
  p50: 359.4 ms table build, 620.2 us fused table build, 645.8 us semantic
  metadata build; retained vector capacities 674,816 B (675,136 B semantic).
  Canonical Python p50: 245.1 ms, 441.5 us, 415.2 us; 489,472 B (489,764 B
  semantic). Stress fused storage is 328,192 B at 160 productions and
  922,112 B at 300 productions; the 300-production direct-cell table has no
  fused cells. These are table-construction/capacity samples, not parse-speed
  qualification; packed `compact_bytes` from the probe is a distinct codegen
  artifact and is not an apples-to-apples runtime-table baseline. Evidence:
  `receipts/fused-table-build-qualification-20261218/`.
- **F3 attribution is diagnostic only:** the same 95-byte source was run 64
  times per arm in three short release processes. Fused recognition measured
  0.905–1.059 us versus reference 1.074–1.360 us. Profiled semantic CoreTree
  execution measured 8.520–13.829 us fused versus 7.490–10.720 us reference
  (5–29% slower); profile counters recorded 73 logical actions, 52 physical
  dispatches, 15 fused batches and 36 fused actions. Full generated lossless
  parsing was 14.984–20.556 us versus procedural 5.694–8.320 us (2.47–2.63x),
  with status, diagnostics, losslessness and top-item shape parity.
  Fused/reference semantic allocated bytes were nearly equal (8,365/8,380 B
  per parse); one retained semantic tree was 2,168 B. Only three short runs on
  a shared host were recorded;
  no broad size sweep, PMU data or lifecycle peak-memory claim follows. Evidence:
  `receipts/f3-integrated-workloads-20261218/`.
- **Current disposition:** F3 implementation and bounded Stage 6 acceptance are
  complete; F2 stability/coverage was recorded as open at this interim checkpoint, superseded by the final closeout below. The user froze this
  implementation milestone and authorized the four-part integrated batch. The
  batch ran on 2026-12-18; its shared-host measurements and limitations are
  recorded in `receipts/integrated-qualification-20261218/`. F2 ratios crossed
  the sub-rule in all four conditions, but this is not a formal pass because
  I/O pressure was sustained and CPU frequency varied. F3 semantic fused
  construction was slower at all three tested sizes; the 160/300-rule chains
  had zero fused cells. These results are diagnostic only and do not yet justify
  representation changes. This was the interim disposition before the final
  unpinned F2 and corrected F3 closeout below; it is superseded there. The prior
  checkpoints above and this section record the historical state at that time.

### 2026-12-18 integrated follow-up: depth contract correction

The depth-contract investigation found a genuine accounting defect in the CoreTree LR path:
`ParseBudget::node(depth)` treated the materialized `GreenNode` height as `ParseLimits.max_depth`,
although `max_depth` is the parser execution-depth budget. This made LR-flat inputs fail at tree height
513 while their logical state/value stacks remained 8/7 (expression) or 10/9 (argument/list). A
24,320-byte semantic-entry run previously stopped after 11,850 steps / 7,280 reductions at tree
height 513 despite LR stack peaks of only 13/12. The procedural Python parser already accepted a
1,200-term expression with tree height 1,203 and execution depth 3, which exposed the cross-frontend
inconsistency.

The correction removes tree height from `max_depth` accounting; node count, step, source, and other
resource budgets still bound construction. `max_depth` now means recursive parser-call depth or logical LR state-stack depth. The explicit LR
stack ceiling remains 512; recursive-descent call sites additionally enforce a conservative 128-frame
native-stack ceiling, because a default-stack Python test thread overflowed before reaching 512. The generated-JS sequence-wrapper
flattening and shared trivia-hoisting pass now use explicit work stacks, so deep but bounded tree
shapes do not reintroduce native recursion during production finalization. No limit was raised and no
grammar was changed.

Regression coverage now proves: generated JS expression/argument/array/function inputs with 1,200
units parse completely, reference and fused CoreTrees remain structurally equal, and green-tree height
may exceed 512; deeply nested generated-JS parentheses still return `ResourceExceeded("max_depth")`
at LR depth 512; procedural-JS and Python recursive descent stop at 128 with lossless partial output;
Python flat/function/expression controls remain accepted. CoreTree
frontend, GLR, recovery, checkpoint/resume, Stage 6, cross-language recognition, and repository checks
were run after the correction (see the completion receipt).

The old 24.32 KB `resource_limit(max_depth)` result is **superseded and invalidated as a current CoreTree
limit**. It measured grammar-produced tree height, not parser execution depth. Separately, the old
230–250 second F3 wall-time anomaly remains attributed to recursive pretty-debug formatting in the
measurement harness; it was not parser time. A corrected matched F3 run now completes both reference
and fused semantic parsing through 24.32 KB with parity. The final empty-baseline matrix observed
fused semantic execution 8.5–13.1% slower and full generated parsing about 3.0x slower than
procedural JS across this synthetic subset corpus. Tokenize/map, per-reduction, per-node, and
recognition-to-semantic estimates are recorded; the construction increment is not a pure builder
microbenchmark. This was one unpinned shared-host window, so it is diagnostic evidence, not yet a
multi-window representation decision.

Supplementary F2 normal-scheduling batches (no `taskset`, inherited CPU affinity 0–19) produced
12/12 ratios above 0.50x for both JS and Python. Median procedural/fused ratios were 0.5211
(bootstrap 95% CI 0.5189–0.5355) and 0.5119 (0.5077–0.5216), respectively. Neither reached the
0.55 engineering target in any batch. This does not replace CPU-class formal F2 qualification.

A deep multi-frontend lifecycle probe shared one generated table across two handles (536,706 B first
initialization allocation; 0 B second-instance allocation), then parsed two generated-JS functions,
procedural JS, and Python concurrently. Three batches peaked at 3.09–3.17 MB extra live allocation;
after dropping all results, live delta was 56 B. Existing F2/F3 and multi-frontend evidence is recorded
in `.cache/code-parser-20261215/phase12-20261217/receipts/integrated-qualification-20261218/`.

**Historical pre-closeout status, superseded by the final closeout section below.** At that interim
checkpoint, the depth contract was resolved but F2 and the semantic/full-pipeline evidence had not yet
been reconciled with the unchanged canonical gates.


## Phase 12 closeout & research handoff (2026-12-18)

**Phase 12: COMPLETE for the canonical bounded scope.** This closeout supersedes
interim “F2 open / wait for another stable window” dispositions above. Those
were cautious interpretation, not additional acceptance criteria. The declared
F2 floor is median procedural/fused >=0.50x; the 0.55–0.60x engineering margin,
CPU affinity as a technique, dedicated hardware, and additional windows are not
gates. Performance and resource caveats below remain explicit; they do not
reopen a completed milestone without a canonical failed criterion.

| Criterion | Closeout | Evidence / bounded scope |
|---|---|---|
| F2 compact/fused runtime | **PASS** | Pinned CPU 6/14 JS/Python medians 0.508/0.501 and 0.672/0.670; supplementary normal-scheduling medians 0.5211/0.5119 with 95% CIs [0.5189, 0.5355]/[0.5077, 0.5216], 12/12 batches per language above 0.50. Table-size/density, build-time, deterministic/codegen and parity sub-rules also pass. |
| F3 semantic integration | **PASS, bounded** | Opt-in `javascript-generated` uses direct semantic fused CoreTree execution in stateless, projection, profiled and checkpoint/session paths. Exact parity through empty, 95 B, 380 B, 1.52 KB, 6.08 KB and 24.32 KB; fallback continues at logical boundary. No production-default promotion implied. |
| Incremental | **PASS, bounded** | T1–T7: 24/24 conditions, exact fresh-parse parity, zero fallbacks, zero post-release live growth. Edit p50 generated/procedural ratios 0.743–1.070 through 2,048 units; trace, latency and peak/live numbers are in the qualification dossier/receipt. |
| Depth/resource contract | **PASS** | Tree height is no longer charged to parser `max_depth`; LR stack ceiling 512 and recursive-descent ceiling 128 are distinct. Deep flat/tree, nested, lossless partial, recovery, GLR, checkpoint and boundary tests pass. |
| Cross-language generality | **PASS within tested scope** | Rust/C/C++/C# stress grammars preserve reference parity; JS/Python exercise CoreTree, incremental, deep-shape and lifecycle contracts. This is bounded framework evidence, not a claim of full-language conformance. |
| Memory/table lifecycle | **PASS within measured scope** | Shared generated table initialization/reuse and four-frontend release were verified; stress-table build/drop was measured. No declared memory threshold failed. Large-table footprint is a recorded limitation, not a coverage gate. |

### Research baseline (handoff, not a design proposal)

- Semantic fused currently runs **8.5–13.1% slower** than semantic reference
  across the F3 source sweep; recognition fusion is **1.30–2.04x faster**.
  Full generated parsing is about **2.5–3.0x slower** than procedural on the
  matched workloads. These are measurement results, not new pass/fail gates.
- F3 attribution at 24.32 KB: tokenize/map 293.757/201.953 us (24/16 ns per
  token); semantic 253/283 ns per reduction and 403/451 ns per materialized
  node; recognition-to-semantic increments 2.639/3.051 ms (an approximation,
  not a pure node-builder timer). Empty-module fixed baselines and all sizes are
  in `CORE-QUALIFICATION-20261217.md` and the closeout receipt.
- Generated incremental edit p50 stays near procedural through 2,048 units;
  fresh generated parsing is still about 2.7–3.3x slower at 512/2,048 units.
- Cross-language stress fusion improves measured 32x fixture throughput
  1.75–2.57x with 2.85–6.53% fused-cell coverage, but fused storage was
  3.1–4.0x dense and 13–26x compact in those fixtures. Coverage is descriptive,
  not an objective. The 300-production chain used direct cells (zero fused
  cells); canonical JS/Python fused runtime capacities were 674,816/489,472 B.
- Accepted: the fused compact recognition candidate and bounded semantic
  CoreTree integration; direct cells for wide tables; iterative tree
  finalization and corrected accounting. Rejected: the earlier direct-codegen
  candidate (missed the CPU-14 throughput floor) and second-level recipe-table
  experiment (worse cycles/instructions than compact or fused). Deferred: the
  48-column stride (8–10% cycle penalty) and further representation changes;
  no default was changed. A state-only inline stack remains unsuitable as the
  default because semantic ownership/GLR/recovery require value frames.
- Preserve contracts in any research: recognition-only pays no semantic-stack
  metadata cost; semantic values/fields/trivia/tree and resource counters remain
  exact; fallback resumes at the current logical boundary without replay or
  double charge; GLR conflict paths retain dynamic reference GOTO; checkpoint
  state remains resumable; outputs remain lossless; depth accounting continues
  to distinguish parser execution from constructed tree height; shared-table
  ownership and reclamation remain correct.
- Open research questions, not blockers: explain the per-reduction cost of
  semantic fusion despite fewer physical dispatches; identify the generated
  full-pipeline overhead beyond tokenization/mapping; understand fused-table
  capacity growth for production-scale grammars; determine whether transient
  peak allocation affects real concurrent workloads; evaluate broader language
  and malformed-input coverage. This handoff specifies no solution.

No canonical Phase 12 blocker remains. The methodology's separately labeled
future migration thresholds and the measured performance opportunities remain
for a later research phase; they are not retroactively added to Phase 12 exit
criteria. Production defaults are unchanged. Baseline source revision is
`b4ce57932f62f00f770159a184792d6149294253` (`main`, matching `origin/main` at
capture); the working tree is intentionally dirty with modified/deleted tracked
files and untracked source/test/docs, and no staged changes. The exact porcelain
status is retained in `baseline_git_state.txt`; SHA-256 fingerprints for 288
source/documentation files are in `baseline_source_manifest.sha256`. The receipt
manifest authenticates both. No commit, push or publish was made.


## Post-closeout research continuation — semantic representation (2026-12-18)

Phase 12 closeout stands. This continuation investigated why recognition
fusion did not transfer to semantic execution and why generated full parsing
was slower than procedural parsing; full report and receipts:
`docs/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md` and
`.cache/code-parser-20261215/phase12-20261217/receipts/semantic-representation-research-20261218/`.

Accepted and implemented (uncommitted, opt-in `grammar-dev` / core driver
internals):

- Clean whole-document `program` fast path through an optional defaulted
  `Frontend::parse_document` hook, with speculative-budget fallback to the
  canonical per-item driver for any non-clean/partial/ambiguous source.
- Flattened sequence-wrapper accumulation during reductions (inline empty/one,
  boxed many) instead of materializing wrapper nodes then traversing/rebuilding
  the tree in the frontend finalizer.
- Local active-only semantic branch, compact pending-cell cursor for fused
  cells (no inline fixed-size program in `Branch`), and inlined hot decoder
  paths. Sequence/trivia/terminal representation reductions (right-sized
  vectors, compact prepared trivia, direct mapped preparation, HashMap terminal
  lookup, in-place root flag stamping).

Measured on the 24.32 KB / 768-item workload (unpinned shared host; deterministic
allocation/counter evidence is exact, timings diagnostic): full generated parse
~2.9–3.6 ms vs procedural ~2.1–2.5 ms across host windows (ratio ~1.39–1.44x,
down from 2.92x); full generated allocated bytes 1.52 MB after wrapper removal,
then 1.31 MB after zero-copy borrowed input (-75% from 5.27 MB baseline and
below 1.45 MB procedural); raw semantic nodes 4,609 vs 6,914 (-33%); semantic
reference/fused around parity within host noise (~0.90–1.15x across windows)
vs baseline 1.126–1.183x fused slowdown; recognition fused remains ~2.07–2.10x
faster (145.6→70.5 us); semantic retained tree/final retained bytes unchanged;
isolated single-parse live peak 965 KB compact input, then 763 KB with zero-copy
input vs 758 KB procedural / 698 KB item driver. deslop-please passes in
default and grammar-dev after module-cycle/wide-directory cleanup.

Decision/recommendation: keep persistent `Arc<GreenNode>` CoreTree contracts;
do not migrate to a flat arena without separate snapshot/reuse contract work.
Treat recognition fusion and semantic tree construction as separate optimization
targets; keep semantic fusion only at parity unless a compact semantic-only
dispatch table is later justified. Zero-copy/indexed prepared input is now
implemented (priority #1). Next priorities are whole-document scaling/fallback
cost on malformed input with resource accounting, semantic intermediate work,
runtime table footprint if semantic fusion is retained, and applying the
pattern outside generated JS. Production defaults and the procedural default
frontend are unchanged.


## Priority #2 result — malformed/recovered whole-document execution (2026-12-18)

Implemented recovery-aware reuse on top of the zero-copy fast entry:

- Validated `Recovered` program-entry documents are accepted directly when the
  root width and diagnostic-to-top-item map are exact; actions stamp per-item
  `TOP_ITEM | RECOVERED`, charge diagnostic slots, and preserve canonical work/
  parity accounting. A 198-mutation character-deletion sweep matched canonical
  trees/status/diagnostics with zero mismatches.
- On unrecoverable syntax errors, the parser salvages its completed top-level
  sequence prefix (including diagnostics from earlier recovered items) and the
  shared module driver resumes the canonical item path at the first raw token
  after that prefix. Speculative suffix token reservations are released so
  tokens are not double-charged; subset diagnostics/flags are mapped on validated
  prefixes; ambiguous/session/candidate paths stay canonical.
- Measured 24.32 KB malformed near-EOF: before 1.56–1.58× slower than the
  canonical item driver, after 0.78–0.81× faster; allocation 3.48–3.68 MB →
  1.25–1.33 MB (baseline 2.70 MB). Middle-error 36 KB cases 0.795–0.967× with
  16–51% lower allocation. Tree/status/diagnostics, lossless/schema validation,
  tokens/reparsed tokens/reparsed bytes/diagnostic accounting match canonical.
  Peak extra stays 739–765 KB vs 698 KB canonical (+6–9.5%).
- Zero-copy input A/B: borrowed vs owned prepared input = +2.7–4.0% latency
  (final 571.7→594.4 µs) but -32.9% allocated bytes and -40.9% peak extra
  bytes, identical parser work. Latency and memory decisions are independent.
- Two stale `core_engine` registry assertions now select the expected frontend
  list by feature (`grammar-dev` includes `javascript-generated`); full
  grammar-dev suites, `tools/check.sh`, and `deslop-please` pass.

Next priorities: semantic intermediate computation (currently fusion parity),
compact semantic-only tables if retained, then apply validated recovered/prefix
reuse and borrowed input outside generated JS. No production default, commit,
push or publication changed.


## Iteration boundary — 2026-12-18 close and next iteration open

The semantic execution & representation iteration is **CLOSED** for
optimization after its consolidated end-state baseline:
`docs/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md` (receipts:
`.../receipts/iteration-close-baseline-20261218/`). This baseline is the single
current-tree reference for future comparisons; earlier speedups across
different probes/harnesses cannot be multiplied or summed.

The next research iteration is **OPEN**:
`docs/RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md`, running in parallel:

1. **Runtime representation** — action/GOTO/fused instruction and semantic
   metadata footprint, sparse/adaptive/lazy layouts, build/lifecycle cost, and
   lookup/throughput preservation.
2. **Cross-language generality** — decide which fast-document, validated
   recovery, prefix reuse, borrowed input and table mechanisms are core-owned
   versus JS-specific, then prove a second grammar/front-end can inherit them
   without copied JS adapters.

Parked pending fresh evidence: zero-copy/speculative fallback further tuning,
fusion-kernel micro-optimization, and wholesale CoreTree arena migration. No
production defaults changed; no commit/push/publish.


First slice of the runtime-representation and generality iteration (2026-12-18):
- A: Fused tables moved to exact unpadded rows/GOTO plus a tagged u32 cell
  directory and sparse u64 fused instruction pool. Footprint vs closeout
  baseline drops 75.3% on `js_subset`, 73.2–80.9% on stress grammars; new fused
  storage is below dense bytes and 2.5–4.9× compact (was 10–26×). Full-tree
  generated/procedural ratio remains noise-equivalent; recognition remains
  faster than reference though micro-loop advantage narrows. Details and
  trade-offs in `docs/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md`.
- B: generic generated-document recovery/prefix/accounting moved to core
  `document_fast::parse_generated_document`; JS generated adapter reduced to
  thin artifacts/map terminal; public binding sequence-flattening hook;
  independent `tiny-calc` second-language test proves clean/recovered/prefix/
  fallback parity without JS code. No default/commit/push changes.

Second slice of the runtime-representation and generality iteration (2026-12-18):
- A: fused tables now use an interned-cell directory (`u16` dense directory +
  deduplicated `u64` cell dictionary). Only 2.3–3.8% of grid cells are unique;
  footprint drops 82.8–87.0% from closeout baseline (~0.52–0.55× dense;
  1.47–3.35× compact). Full-tree generated/procedural remains 1.42–1.46×;
  recognition micro-stage loses ~10–15% fused speedup to second dependent load.
  Reports: `docs/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md`; receipts:
  `.../receipts/runtime-density-python-20261218/`.
- B: second real generated frontend `python-generated` implemented behind
  `grammar-dev` with own schema binding, layout normalization, item splitting,
  incremental token-diff reuse, explicit FullSyntax-only projection rejection,
  and clean/recovery/incremental parity tests; baseline 1.7–1.9× slower than
  procedural Python on shared host. No production default/commit/push changes.


## Final continuation (2026-12-18/19): density + Python generated frontend completed

- **A (runtime information density):** interned-cell fused tables retained;
  directories are exact-grid `u16` -> unique `u64` cells, fused chains sparse,
  GOTO transposed exact-size, with exact storage accounting. Both subset
  grammars were rewritten to unambiguous precedence tiers: JS 255 states /
  Python 274 states, **0 stored conflicts** (previously 1,539/1,258 canonical
  states and 561/598 conflicts with ambiguity-driven construction); canonical
  LR closure now uses precomputed suffix FIRST sets and hash state lookup, and
  qualification dropped from ~941 s to ~66 s debug. Final artifact footprint in
  `tiered_perf.log`: JS fused 64,760 B vs dense 122,208 B (0.530x) and compact
  33,040 B; Python fused 84,776 B vs dense 157,718 B (0.537x) and compact
  32,264 B. Density ratios are stable; absolute growth reflects expanded
  syntax coverage.

- **B (second generated frontend):** `python-generated` now supports lossless
  layout normalization, incremental lexing/resume, genuinely selective
  Surface/Outline projection (visible headers + explicit opaque cut regions),
  incremental projected session edits (`parse_item_plan`), expanded real
  syntax/corpus coverage including compound comparisons, and exact
  fast-document/canonical parity. Shared mechanisms are exercised by two real
  languages. Final shared-host release probes: generated vs procedural Python
  2.26-2.36x, JS 1.89-2.34x (generated allocates less total bytes); Python
  incremental session edit 0.309x fresh time with ~3.4% bytes lexed and
  checkpoint reuse. Production defaults, procedural JS and public
  contracts unchanged (procedural Python only gained compound-comparison
  parsing for corpus parity); no commit/push.

- Canonical report: `docs/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md`;
  receipts: `.cache/code-parser-20261215/phase12-20261217/receipts/runtime-density-python-20261218/`.


## Consolidated milestone checkpoint & benchmark (2026-12-19)

Implementation was paused for a reproducible current-tree checkpoint and a
consolidated comparison against the historical Phase 12 baseline (M0) and the
frozen consolidated baseline (M1). Historical source snapshots were not present
in the workspace/git object store; their raw receipts were preserved read-only
and explicitly separated from current matched-harness measurements. No
production default or implementation optimization changed in this window.

- Report: `docs/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md`.
- Receipts/checkpoints:
  `.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-milestones-20261219/`
  (`checkpoint/current-source-pre-benchmark.tar.gz`,
  `checkpoint/current-source-with-harness.tar.gz`, manifests/checksums, raw
  F3 scaling/concurrency/consolidated logs, historical reference hashes).
- Headline findings:
  - Runtime footprint: JS fused storage 162,304 → 64,760 B (−60.1%) despite
    145→255 states; stress fused −82.8% to −87.0%, semantic metadata similarly.
  - Runtime execution trade-off: fused recognition speedup 2.05× → ~1.15×
    (stable across runs/sizes); fused semantic ~6% slower than reference
    instead of near parity; directory dependent lookup is the leading
    hypothesis for next runtime representation work.
  - Grammar tiering/expanded coverage: JS common workload parser steps
    17,923 → 27,651 (+54%), reductions 11,010 → 20,738 (+88%) with identical
    retained tree (417,832 B); generated/procedural full ratio 1.427× → ~1.67×.
    Per-reduction F3 semantic cost improved 267/258 → 156/167 ns, so grammar
    action inflation, not only builder inefficiency, drives total time.
  - Frontend/fast paths: common full allocation 5.274 MB (M0) → 1.311 MB (M1)
    → ~1.263 MB single-call current; JS full incremental 0.127× fresh (7.9×
    faster), Python full incremental 0.287×; incremental lex 0.197–0.356×.
    Generated Outline is slower than FullSyntax on common sources (1.31× JS,
    1.54× Python) and expanded broad-corpus projection/session currently
    returns Recovered vs procedural Complete (recorded in
    `observed_contract_gaps.log`; not fixed during benchmark).
- Verification: `tools/check.sh` PASS, full `grammar-dev` 273 passed / 0
  failed / 21 ignored (new manual probes ignored), clippy default/analysis/
  grammar-dev `-D warnings` PASS, `cargo check --no-default-features` PASS,
  `deslop-please` default/grammar-dev ok (one pre-existing stale allowlist
  note). No commit/push/publish.


### Post-research stabilization closeout (2026-12-19)

S0–S4 stabilization is tracked in `docs/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md`
and reported in `docs/STABILIZATION-20261219.md`. Completed scope: shared
document/entry validation context, dense codegen table manifest with
artifact-level validation, release trusted-tree post-validation bypass for
built-in frontends (debug/external full validation retained), fused-table
provenance fallback to the canonical reference, and research-only API facade
for archived E1/closure/compact/kernel/contract implementations. Language
coverage (JS `match`-style/modern gaps, Python `match`/`case`/walrus/deeper
formats, third-language generality) and future architectural evolution remain
backlog items with separate scopes; no new optimization campaign was opened
during stabilization.
