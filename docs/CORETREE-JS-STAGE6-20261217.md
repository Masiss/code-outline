# Stage 6 — generated JavaScript production-schema CoreTree integration

Status: **Stage 6 complete for the bounded production `js_subset` slice
(2026-12-18); default JS backend remains procedural.** The original vertical-slice
checkpoint below connected small generated JS test grammars to a test
`Frontend`/`CoreTree`/incremental-session path. The completion addendum at the end
of this document records the registered generated frontend, production-schema /
generated-table binding, selective projection cuts, included ranges, recovery /
ambiguity / forest qualification, session-native changed-item checkpoints,
scaling/comparison qualification and receipt
`receipts/stage6-qualification-20261218/`.

## Implemented

- `GrammarSchemaBinding` supports a non-root start-entry kind and explicit
  per-production `NodeFlags`; the original `bind` API still binds the language
  root with no extra flags.
- `semantics::coretree_parser::parse_bound_entry` executes deterministic and
  declared-GLR LR actions over branch-local state/value stacks. Forks clone
  stack metadata and leading-trivia buffers while completed `Arc<GreenNode>`
  subtrees remain shared. The parser uses bounded parser-step, token, node,
  stack-depth, speculative-work, and GLR-branch accounting.
- Every generated node reduction now goes through `EventBuffer`:
  `StartNode`, token/`ReuseNode` child events, `FinishNode`, then the shared
  `event_buffer_to_green` builder. This is the parser's construction sink, not
  only a post-parse round-trip oracle. It is currently a per-reduction buffer,
  not a single streaming transaction for the entire parse.
- Multiple accepted GLR branches are **not** silently resolved. They are
  preserved as an `AmbiguityForest` of accepted `Arc<GreenNode>` alternatives;
  unresolved parses return `Partial("ambiguous_generated_parse")` and a
  diagnostic. An explicit `BoundAmbiguityResolver` can select one recorded
  alternative without discarding the forest. Hitting the branch cap returns
  explicit `ResourceExceeded("max_glr_branches")`.
- Recovery has two bounded, explicit paths. A binding may opt into insertion of
  one configured missing terminal at configured synchronization terminals; the
  parser emits a zero-width `MISSING|SYNTHETIC` token and `MissingToken`
  diagnostic, with repeated insertions guarded by branch state and charged to
  recovery/token budgets. Other syntax failures and unmapped tokens retain the
  bounded item-level error-node recovery and resume at the frontend's item
  boundary. This is a production-style repair primitive, not yet production JS
  recovery parity.
- `tests/core_grammar_coretree_stress.rs` retains canonical-terminal grammar
  stress for the Rust/C/C++/C#/contextual-JS test grammars. These cases isolate
  generated-runtime contracts and are not claimed as source-level frontend
  evidence. A separate test adapter, `GeneratedJsSubsetFrontend`, binds the checked-in
  `grammars/js_subset.gr` to the production JS tokenizer, token kinds, and
  incremental lexer; it feeds actual source through the generated LR parser
  into CoreTree. It is not the registered production JS frontend.
- The production-lexer vertical slice parses declarations, arithmetic,
  functions, calls, comments/whitespace, and explicit semicolons. The same
  sample is accepted losslessly by the procedural JS frontend, and generated
  versus procedural top-level source spans match. A real-source malformed
  declaration matches the procedural `Recovered` status and resumes
  at the following declaration. A separate deliberately ambiguous JS
  expression grammar parses `a / b / c;` through the production lexer and
  retains distinct, individually lossless/schema-valid forest alternatives.
- A real-source incremental edit changes `40` to `41`: the production JS
  incremental lexer converges, the generated parser reparses the changed item,
  reuses at least two unaffected top-level items, has no fallback, and matches
  a fresh parse. This is actual session-level incremental execution at
  top-item granularity; generated parser entry-state/reuse descriptors within
  a changed item are still not connected.
- `grammars/stress/javascript_context.gr` adds recursive nested templates,
  distinct `REGEX_LITERAL` vs division `SLASH` lexical goals, line-terminator
  ASI, array/object destructuring, async arrows, contextual `AWAIT`, malformed
  repair cases, and an actual unresolved slash/division GLR ambiguity. It is an
  architecture-stress grammar, not a claim of JS language coverage.
- `tests/core_grammar_coretree_frontend.rs` provides JS expression-statement
  adapters using the production JS lexer/spec and shared module parser. On
  `alpha /* left */ + 2;\nbeta + 3;`, the generated CoreTree matches the
  production JS tree structurally. Tests also cover a real declared GLR conflict
  (`alpha + beta + gamma;`), explicit ambiguity and branch-cap outcomes,
  malformed-item recovery followed by a valid item, recovery-budget exhaustion,
  and losslessness.
- Incremental coverage: both synthetic stress and real-source JS sessions match
  fresh parses. The real-source edit records lexical convergence, changed-item
  reparsing, and reuse of unaffected items; the existing 64-edit/24-item
  synthetic history checks per-revision parity and root/source reclamation.
  Large retained-history and production snapshot memory qualification remain
  open.
- Within-entry generated parser-state reuse is implemented as a standalone
  opt-in API, `semantics::coretree_checkpoint::parse_bound_entry_checkpointed`
  (v2 compact shared evidence). A checkpoint captures the single deterministic
  LR branch, its semantic value stack (sharing completed `Arc<GreenNode>`
  subtrees), the resource-budget snapshot and provenance at a lookahead-free
  token boundary (initial state or immediately after a shift); only clean
  single-branch prefixes without recovery or ambiguity are recorded.
  Exact prefix evidence is stored once per parse in a shared immutable
  `Arc<PrefixEvidence>` referenced by all checkpoints captured in that parse:
  source-prefix bytes for the covered range, a packed varint stream of raw
  token `(kind, flags, width)` metadata (spans derive from contiguous widths),
  and mapped syntax terminals as `u16` IDs. Prefix source bytes and token
  widths are translation invariant, so an entry shifted by an edit before its
  start resumes when its own prefix is byte-identical. Resume verifies
  provenance, exact prefix source/raw-token/mapped-terminal/boundary evidence,
  restores budget counters and replaces the token reservation, prepares only
  the suffix tokens, and continues from the checkpoint token index.
  On a 48-statement JS-subset program with an edit near the end, the test
  records 915 fresh actions versus 18 resumed suffix actions and 332 reused
  prefix tokens; exact logical evidence is now 3,347 B (source 835 B + packed
  raw tokens 1,848 B + terminals 664 B) instead of 12,040 B, shared evidence
  storage is 3,492 B, and three checkpoints at different boundaries share that
  one allocation (sum of logical slices 9,689 B). Resumed tree, status,
  diagnostics, budget counters and resource accounting match a fresh parse;
  appends and edits inside prefix are covered, prefix edits/tampering are
  rejected, and the budget restoration equality is asserted. This capability
  is not yet wired into `Frontend`/`IncrementalSession`; checkpoint
  retention/reclamation and a session-facing selection policy remain open.



## Representation inventory, ownership and information flow (2026-12-18)

| Representation | Canonical owner / lifetime | Required information | Derived / referenced information | Physical shape and costs |
|---|---|---|---|---|
| Source `Arc<str>` + `DocumentSnapshot` | `IncrementalSession` / each snapshot owns a revision until dropped | Exact source bytes, revision id, source map, status, work | Line index is lazy; included ranges map document→original spans | One immutable string allocation shared by snapshots and visible to queries |
| Raw tokens `LexedSource` / `LexDocument` | Frontend tokenization, owned by session current `lex_document`; old doc dropped after edit | Exact lossless token kind/span/flags, diagnostics | Trivia flags, lexical modes/state; token text lives in source | `Vec<LosslessToken>` (12 B/token) + diagnostics; tokens never own text |
| Lex checkpoints `LexDocument { checkpoints, states }` | Same lex document; used only during incremental relex | Restartable boundary/horizon/state bytes/marker | Nonrestartable states are stored too today; checkpoint storage is O(tokens × state bytes) | `LexCheckpoint` 20 B/token + compact state arena; prefix copy currently O(prefix) per edit |
| Mapped terminals / prepared input | Generated parser call-local `BoundInputToken` and `PreparedInput` | For each raw token, optional terminal binding; prepared suffix terminals+leading trivia | Derived from frontend mapping + source; currently fresh entry preparation allocates full arrays | `Vec<(TerminalId, LosslessToken)>`, `Vec<GreenTrivia>`; resume prepares only suffix in v2 |
| Grammar tables (`ParseTable`) | Grammar-dev build/qualification, immutable after build | Dense packed actions, gotos, production metadata, conflict side tables, digests | Conflict actions sparse; action view decodes packed codes | Dense `i32` actions + `u32` gotos dominate bytes; shared by runtime candidates |
| Runtime predecode/kernel tables | `KernelTables`, immutable grammar-dev candidate | Optional 64-bit predecoded cells (kind/arg/lhs-or-const-target/rhs), constant-goto side vector, unary closure sidecar | Action cells duplicate canonical actions for speed; closure sidecar 384 B/tested table | `Vec<u64>` cells (8 B/cell) + production vectors; cached terminal/const target and carried post-reduce action reduce per-action lookups |
| Compact runtime tables | `CompactTables`, immutable grammar-dev candidate | Packed u32 action cell, inline constant target/rhs/prod, stride shift | Canonical actions duplicated in denser form | 4 B/cell; table builder `runtime/compact/compact_tables.rs` |
| Fused compact runtime candidate | `FusedTables`, immutable grammar-dev candidate | 64-bit cells: direct compact layout plus inline fused constant-GOTO chains + final action fields (stack writes, used prods, exact logical cost); synthetic error row | Canonical actions/chains duplicated; no second recipe table | 8 B/cell (JS 74.7 KB, Python 69.6 KB); fusion disabled >255 productions (12-bit direct cells); exactness fallback reference on clean-path violation |
| Parser logical/physical state | `Branch` stack during generated parse; snapshots via handoff/checkpoint | State stack, `BoundValue` stack (GreenChild + leading trivia + depth), token index, queue/recovery fields | Stack depth counters derived from `states.len()`; value Arc subtrees shared across GLR/checkpoint branches | `Vec<u32>` states + `Vec<BoundValue>` values; exact child builder avoids temporary child vectors/realloc |
| `EntryCheckpoint` | Standalone checkpoint API / caller; one `Arc<PrefixEvidence>` shared by all checkpoints of a parse | Branch+budget snapshot, token index, prefix length/evidence slice, provenance in shared evidence | Source/raw/terminal slices are exact compact evidence; spans derived from widths; branch heap bytes 212 B + struct 408 B in test | 3,347 B logical evidence for 332 syntax tokens; shared evidence 3,492 B; no hashes used as proof |
| `CoreTree`/`GreenNode` | Persistent tree returned by frontends/snapshots/checkpoints | Kind, flags, width, token_count, children with field ids, token leaves/trivia | Width/token_count derived/aggregated; leading trivia hoisted into nodes; `GreenChildren` inline for 0/1 child, boxed slice for 2+ | `GreenNode` header + inline child or `Box<[GreenChild]>`; retained bytes measured; direct construction uses exact-capacity boxed slices |
| Reuse descriptors / `ReuseCandidates` | `IncrementalSession` per edit; validated before insertion | Source intervals, token ranges/counts, schema/contract versions, continuation/context labels, node flags, boundary flags | Leaf token sequence verified via token stream/reused segments; node tree shared by `Arc` | Small fixed structs; queues per unit; exact evidence not stored in tree nodes |
| GLR branches / ambiguity forest | Parser call/result; accepted node Arcs in `AmbiguityForest` | Branch stacks/queued actions, diagnostics, accepted nodes | Completed values shared across forks; ambiguity forest owns alternatives | Branch clone duplicates stack vectors/leading trivia; ambiguity forest nodes shared |
| `IncrementalSession` history | Session current + caller-held `DocumentSnapshot`s | Tree root, source revision, diagnostics, opaque regions, source map, status/work | Reuse collection scans old tree/segments; session lex doc is current-only | Snapshot clones metadata vectors; tree/root/source shared by `Arc`; lex document is one current revision |

### Root causes of duplication / amplification found

1. **Checkpoint evidence copied per checkpoint and per token structure**: old
   `prefix_raw_tokens`/`prefix_terminals` copied full `LosslessToken` spans
   (including redundant absolute offsets) and repeated the whole prefix for
   every checkpoint; source text was copied as another prefix string per
   checkpoint. v2 shares one immutable evidence allocation per parse, derives
   spans from widths in a varint stream, and stores mapped terminals as `u16`.
2. **Resume re-prepared the entire input**: old resume called `prepare_input`
   over the full entry (mapping/allocating terminals and leading trivia for the
   already-built prefix) then discarded prefix prepared data. v2 verifies
   exact prefix evidence in place and constructs only the suffix `PreparedInput`
   with a terminal offset.
3. **Lex prefix copied twice**: `to_vec()` + `reserve()` forced a second
   allocation/copy of the whole token/diagnostic prefix on every incremental
   lex; per-checkpoint state appends copied state bytes slice-by-slice. Bulk
   exact-capacity copies and bulk state/checkpoint copies remove the duplicate
   copy and per-checkpoint state loop.
4. **Generated CoreTree parser charged O(stack depth) per action**: every action
   loop entered/left one budget depth per state stack frame. `check_logical_depth`
   accounts the same logical stack depth and `max_depth` counter in O(1).
5. **Node construction traversed/buffered children twice**: reduction computed
   metadata from an intermediate pooled child vector after collecting children,
   then converted with `into_boxed_slice` (capacity mismatch/realloc risk).
   The exact child builder computes count/width/token_count in one pass over
   stack values and writes children directly to inline/one/exact-capacity box,
   with no temporary child vector and no second traversal.
6. **Runtime kernel repeated table/terminal work per physical action**:
   terminal lookup/validation ran on every action instead of only when the
   token index changed; each reduction followed by a non-reduction action
   re-fetched and decoded the same cell in the outer loop; constant-goto
   reductions looked up a production side vector. The candidate caches the
   terminal, carries the already-fetched pending action, and inlines constant
   goto targets in a dedicated const-reduce cell kind while preserving logical
   steps/accounting and all A–H config semantics. Used-set bitset was tried
   and reverted: no stable timing win under host contention and handoff needed
   conversion back to the public `Vec<bool>` contract.

## Implemented representation changes (2026-12-18)

- **Checkpoint v2** in `src/engine/grammar/semantics/coretree_checkpoint.rs`:
  shared `Arc<PrefixEvidence>`, packed varint token evidence, `u16` terminals,
  translation-invariant source slice, suffix-only prepared input with terminal
  offset in `coretree_parser.rs`, multi-checkpoint recording (`record_at` slice),
  exact budget/counters restoration equality tests, tamper/boundary/translation
  tests.
- **CoreTree construction**: O(1) logical stack depth accounting in
  `ParseBudget::check_logical_depth` + `coretree_parser.rs`/`coretree_reduce.rs`;
  exact-capacity direct child builder and single-pass metadata accumulation
  (`GreenTrivia::width_and_token_count` checked overflow) in `coretree_reduce.rs`.
- **Lex incremental splice**: bulk prefix allocation/copy for tokens,
  diagnostics, checkpoints and state arena in `lex_incremental.rs` (removes
  duplicate prefix reallocation/copy; exact token/diagnostic/state parity tests
  pass).
- **Fused compact candidate (2026-12-18)**: `runtime/compact_fused` inline
  constant-GOTO chain/final-action cells (unary k<=4, general const step,
  prefix+unary), synthetic GOTO error row, early next-cell loads, derived
  step cost and deferred peak check; exactness tests cover standard fixtures,
  canonical LR(1) and 160/300-rule chains. F2 gate probe in
  `receipts/fused-compact-20261218/` measured proc/fused 0.626x/0.567x on CPU6
  and 0.652x/0.631x on CPU14 (threshold 0.5x; one shared-host window, not
  frozen). `tests/core_grammar_fused.rs`; old macro recipe-table candidate
  removed as rejected.
- **Runtime kernel candidate**: cached terminal loaded per token boundary,
  fast predecoded fetch, carried pending action after reduction, inline
  constant-goto reduce cell (`KIND_CONST_REDUCE`) with fallback path for
  `constant_goto=false`, and closure-sidecar recognition of const-reduce cells.
  `KernelConfig` A–H semantics and logical counters unchanged.

### Verification evidence (exploratory; host shared with other agents)

- Checkpoint v2 release test (`core_grammar_stage6_checkpoint`): 915 fresh
  actions → 18 resumed; logical evidence 3,347 B vs previous 12,040 B;
  shared evidence 3,492 B for 3 checkpoints vs summed logical slices 9,689 B;
  resumed tree/diagnostics/budget counters equal fresh. One sample on the
  test host printed create parse `~93 µs` vs plain parse `~84 µs` and resume
  parse `~7.5 µs` (includes verification+18 actions; timing is exploratory and
  depends on host/CPU frequency/allocator state; not a qualification gate).
- Generated CoreTree measurement harness (`core_grammar_coretree_measurement`,
  release, one run under load ≈1.1): `stage6_coretree_measurement` measured
  `16,179 ns/parse`, `6,784` allocations and `1,342,816` allocated bytes over
  64 runs; prior recorded `coretree-stage6-measurement-20261217` receipt was
  `145,543 ns/parse`, `33,024` allocations and `2,621,792` bytes. Host/governor
  conditions differ and the prior receipt predates other in-flight direct
  construction work, so treat the comparison as directional only.
  `coretree_construct_profile` on the 4-line real-JS sample: `9,632 ns/parse`,
  `79` alloc calls, `15` realloc calls, `9,485` allocated bytes per parse,
  `3,320 B` retained tree; structural/recovery tests pass.
- Kernel correctness: `core_grammar_kernel_contract` 5/5,
  `core_grammar_kernel_v0` 5/5, `core_grammar_optimization` 4/4 pass;
  closure/handoff/malformed/limit matrices unchanged. F2 gate remains **not
  passed**: the shared kernel still executes far more physical instructions
  than direct codegen (the scalable representation gap remains in dispatch,
  per-action accounting and table decode). Exploratory gate2 probe samples
  under competing host load are recorded in `receipts/representations-20261218/`
  only as directional, not as gate evidence.

### Remaining bottlenecks / prioritized next actions

1. Session-wire checkpoint v2 through an opt-in, layout-independent
   `Frontend`/session checkpoint store (avoid freezing `EntryCheckpoint` as a
   public trait contract): retain one shared evidence allocation per item and
   define selection/retention bounds for multiple edits/revisions.
2. Exactness without O(prefix) scan on every edit: use session revision/edit
   evidence plus immutable token/source snapshot identity to narrow validation,
   while keeping exact content proof (no hash-only shortcut); evaluate owned
   lex splicing to remove remaining O(prefix) copy.
3. F2 physical-work gap: a scalable representation beyond per-cell predecode
   (e.g. state/row-specialized or compact instruction stream with shared code)
   is still needed to approach direct-codegen instruction counts without
   code-size explosion; measure with stable host/PMU conditions before selecting.
4. CoreTree retained/peak memory and query traversal: evaluate token wrapper
   node/inline-child layout and ambiguity forest sharing with realistic mixed
   source, not just current fixtures; keep validation exact.
5. Recovery/schema parity remains P0 for Stage 6 (production schema binding,
   broader recovery diagnostics/error-node shape, included ranges).

## Remaining qualification gaps

- The production-lexer path exercises a bounded source subset and generic test
  schema, not production JS node kinds/fields or the full lexer lexical-goal
  matrix. Template/regex/JSX/ASI/destructuring/arrow stress remains isolated in
  its explicit canonical-terminal architecture grammar.
- Forest integrity is tested on a real JS-lexer input, and explicit resolver
  selection remains covered by the earlier bound-parser test; no production
  JavaScript ambiguity resolver is supplied. Generated insertion recovery is
  opt-in and deliberately narrow. Broader production JS error productions,
  deletion/restart behavior, diagnostic/range parity, recovery limits, and
  recovery qualification remain outstanding.
- The event sink is exercised for every reduction, but its per-reduction
  temporary-buffer allocation/cost has not been measured. Incremental reuse
  uses the generic session's validated top-item protocol; generated-parser
  state/reuse descriptors are not connected.
- The 64-edit/24-item reclaim check is a regression, not a large-history or
  retained-snapshot stress campaign. Projection/included-range suites, full
  frontend conformance, comparative performance qualification, and
  representative retained-snapshot memory stress remain outstanding. The
  one-shot microprobe below is not a gate-quality benchmark. No production
  parser migration is authorized or implied.

## Evidence

- `cargo test --features grammar-dev --test core_grammar_coretree_frontend -- --test-threads=1`
  — 6/6 tests pass, including GLR ambiguity/cap, recovery/resume/budget, and
  edit-history/reclaim cases.
- Earlier targeted generated frontend tests passed 6/6; generic architecture
  stress tests passed 2/2; cross-language grammar/runtime tests 2/2; F3 spike
  regressions 4/4. The added real-source JS P0 tests pass 4/4: source lexer to
  generated CoreTree, procedural status/lossless parity, recovery continuation,
  real incremental lex/parse/reuse parity, and actual-input ambiguity forest
  validation. This focused run does not replace the full qualification suite.
- `CARGO_BUILD_JOBS=1 ./tools/check.sh` passes: formatting, architecture
  rules 5/5, strict Clippy in default/analysis/grammar-dev, default and
  analysis suites, grammar qualification 7/7, and package-list hygiene.
  `cargo check --no-default-features` also passes. Two Python AST oracle tests
  were ignored because they require external Python reference oracles.
- One allocator/timing probe, receipt
  `.cache/code-parser-20261215/phase12-20261217/receipts/coretree-stage6-measurement-20261217/`:
  277-byte/3-statement canonical JS stress input, 64 measured parses after
  8 warmups; median not estimated (single batch), `145,543 ns/parse`,
  `3,776 B` retained tree, `2,621,792 B` cumulative allocations,
  `14,864 B` peak extra allocator-live bytes, 56 nodes/69 tokens. `/usr/bin/time`
  reports 4,392 KiB max RSS. Table construction is excluded. Host load/IO
  pressure was elevated and CPU governor was powersave with frequency changing
  from 690,532 to 3,398,243 kHz across the snapshots; treat timing as noisy and
  non-comparative. Checksums verify the receipt.
- The full Stage 6 performance/memory qualification matrix remains open.

## Historical measurements that constrain Stage 6 (not Stage 6 qualification)

These earlier receipts were missing from the original Stage 6 report. They are
relevant design evidence, but are from grammar-dev prototypes and do not qualify
the generated CoreTree path.

### Shared predecoded LR kernel and candidate representations (F2)

The A–H matrix compares reference, predecode, constant-goto, cached-top, and
combinations. In the 256-unit model-only P-core run, median milliseconds were:

| Variant | JS | Python |
|---|---:|---:|
| A reference | 0.7759 | 0.8799 |
| B predecode | 0.7281 | 0.7173 |
| C constant-goto | 0.6982 | 0.6865 |
| D cached-top | 0.7825 | 0.8071 |
| E predecode + constant-goto | 0.6504 | 0.6824 |
| F predecode + cached-top | 0.6295 | 0.6600 |
| G constant-goto + cached-top | 0.6964 | 0.6814 |
| H all | 0.5984 | 0.5635 |

This is a noisy, single-host preliminary matrix, not a representation choice.
Predecode doubles canonical action-table bytes (JS 26,100→52,200 B; Python
24,300→48,600 B). Cached-top alone regressed in these model cases. H was fastest
in this particular run but toggle interactions are non-additive: on E-core
Python, predecode alone was slightly slower than A, and on stress cases
cached-top alone often regressed. The separate P-core stress matrix found H/A
ratios 0.78 Rust, 0.84 C, 0.85 C++, 0.87 C#, and 0.72 synthetic K120; E-core
results differed. Keep representation/layout unfrozen. Evidence:
`kernel-v0-ab-20261217/` and `kernel-v0-f3-stress-20261217/`; the full F2 record
is in `docs/CORE-QUALIFICATION-20261217.md` §2.2.4–2.2.5.

### Physical execution work

The 256-unit reference runtime executed 145,923 logical shifts/reductions for
55,808 JS tokens (2.62 actions/token), and 140,803 for 55,552 Python tokens
(2.53 actions/token). Macro reduction chains previously saved about 9% of
instructions; in-place single-symbol reductions improved the benchmark by
about 11–12%. Grouping analysis gives an upper bound near 19% fewer dispatches,
not an observed end-to-end step reduction. These transformations preserve
logical shifts/reductions and accounting. Therefore no evidence yet shows that
the generated CoreTree path itself reduces physical execution steps. F2 still
fails the procedural throughput gate (best current ratios in the qualification
record: 0.239x JS and 0.187x Python, where 0.5x is required). Hardware counts
and gate comparisons are not interchangeable with Stage 6 CoreTree timings.

### Digest complexity from Stages 1–2

Stage 1 direct `SemanticProfile` measurements show digest bytes grow
superlinearly while retained node count is approximately linear:

| Family | Parameter range | Digest bytes | Digest/source | Digest slope vs parameter |
|---|---:|---:|---:|---:|
| JS subset | 1→64 units | 9,561→18,878,970 | 17.6x→518.1x | 1.84 |
| Python subset | 1→32 units | 10,418→2,975,234 | 19.7x→174.2x | 1.64 |
| Synthetic flat arity | — | — | — | 1.01 |
| Synthetic list chain | — | — | — | 1.88 |

Measured node-count slopes are 1.00 for the JS/Python subsets. This points to
repeated descendant-span digest work in the experimental semantic tree, not a
proven cost or algorithm requirement for CoreTree. Stage 2 contract C15 therefore
still stands: hash equality is only a hint, not content/structure/reuse proof;
no digest algorithm or layout optimization was selected. Receipt:
`semantic-profile-scaling-20261217/`.

### Semantic allocation/materialization amplification

The F3 model workload (8 repeated units) materialized about 4,562 semantic
nodes for 1,744 JS tokens and 4,402 nodes for 1,736 Python tokens (about 2.62
and 2.54 nodes/token). Semantic construction took 1.025 ms JS / 0.898 ms Python
versus 23.3/19.7 µs recognition with kernel H (about 44x/46x); separate
ownership validation took 134/122 µs. A separate attribution run recorded
17,763 JS allocations +120 reallocations / 7,931,800 B cumulative and
1,615,968 B retained; Python 16,307 +88 / 7,739,240 B cumulative and
1,557,480 B retained. Recognition-only allocated about 1,760 B. These are
semantic-spike measurements, not direct CoreTree cost: production tree mode was
unavailable in that probe. They motivate CoreTree-specific allocation and
materialization measurements; they do not prove the CoreTree path has the same
amplification. See `docs/CORE-QUALIFICATION-20261217.md` §2.2.5 and
`attribution-20261217/`.

## Decision

This extends the vertical slice to actual declared-GLR branch execution,
retained ambiguity forests/resolver selection, bounded missing-token repair,
lossless item fallback, cross-grammar CoreTree construction, and reduction-
level SyntaxEvent construction. It does **not** establish production JS
coverage, production recovery parity, generated incremental descriptors, or the
performance/memory acceptance gates. Keep Stage 6 open; do not freeze the
representation or switch production frontends on this evidence. This is the
2026-12-17 interim verdict and is superseded by the bounded 2026-12-18 Stage 6
completion recorded at the top of this document; it does not reopen that scope.


## Follow-up F2/F3 checkpoint (2026-12-17)

### F2 optimized-to-reference continuation

Added `parse_lr_kernel_with_reference_handoff_after`, a qualification-only
entrypoint which pauses an optimized executor at a requested logical action
boundary, snapshots every `LogicalParseState` field (stack, input index,
steps/shifts/reductions, used productions, diagnostics, recovery state and
limits counters), and resumes the reference executor from that point. Complete
`LrOutcome` equality passed at boundaries 0, 1, 2, 7 and 17 for all A–H kernel
toggles and standard exactness cases. The ordinary kernel uses a const-disabled
handoff branch, so this does not add the probe to its hot loop. Existing
malformed-table fallback remains a preflight fallback before any optimized
prefix; the code does not claim an automatic mid-run deoptimization trigger.

This is correctness evidence only. Latest matched optimized/procedural ratio
remains 0.318× JS / 0.252× Python (`e1-f2-opt-20261217/`), below the 0.5× gate.
The handoff path makes no kernel optimization and was not used to infer
throughput. Continue both representation research and physical-step reduction;
A–H alone is not a representation decision.

### F3 direct CoreTree attribution

Added an opt-in `CoreTreeConstructionProfile` for the generated CoreTree path.
It counts reduction/materialization work, emitted SyntaxEvents, per-reduction
event-vector capacity and pool reuse, child/field/trivia routing, value/state
stack peaks, and GLR branch clone counts/slots. Real production-lexer JS source
and a real-input ambiguous JS grammar have tests that check tree validity and
counter behavior. Receipt `coretree-direct-profile-20261217/` records one
94-byte/47-token source profile: 45 reductions/nodes/buffers, 44 pool reuses,
181 events, 10,048 B summed/256 B peak event capacity, routing of 44 node/field
edges, 27 token edges, 48 leading/1 trailing trivia items, and 13/12 state/value
stack peaks. The ambiguous `a / b / c;` case records 2 branch clones (8 state,
6 value, 4 leading-trivia slots), 10 reductions/nodes and 1,152 B event
capacity sum. These are work counters, not allocator bytes or timing. A
separate ignored measurement harness is prepared to collect
allocator/timing snapshots over the actual generated CoreTree builder, with
mapped tokens prepared before the construction window and lossless/schema
validation checked afterward.

**CoreTree timing/allocation/scaling was not measured here.** The deterministic
counter receipt is not a performance measurement; the ignored allocator/timing
harness was not run because the host was under substantial CPU/memory pressure
and disk was 96% full. SemanticTree digest/construct amplification remains a
separate historical result and is not transferred to CoreTree.

At this 2026-12-17 checkpoint, Stage 6 and recovery parity with production,
generated-state reuse inside changed items, projection/included-ranges and full
qualification remained open; the bounded 2026-12-18 Stage 6 completion above
supersedes that status. Full ECMAScript/ASI and out-of-corpus diagnostic parity
remain outside the bounded scope; no frontend switch or representation freeze
follows from this checkpoint.

### F2/F3 follow-up — closure candidate and direct construction measurement

**F2 candidate, not selected:** `KernelTables::build_with_unary_reduction_closures`
adds an opt-in sparse/interned sidecar for deterministic runs of at least two
unary reductions with constant-goto targets. It overlays closure starts in the
existing predecoded action array; it does not add another dense table. Each
logical reduction still updates the stack, `steps`, `reductions`, and used
productions. A handoff requested within a closure snapshots that exact logical
state. Differential `LrOutcome` equality passed across standard valid,
recovery, ambiguity, malformed/limit fixtures, and all A–H runtime toggles;
mid-chain handoffs at 0/1/2/7/17 also matched reference.

One matched 5-sample-per-backend exploratory run is recorded in
`receipts/f2-unary-closure-matched-20261217/`. It used identical source hashes
and table digests to `e1-f2-opt-20261217/` and measured reference LR, Kernel H,
closure H, and procedural parsing in one process. Closure H p50 was 526,436 ns
(JS) / 537,076 ns (Python), versus Kernel H 599,079 ns / 554,683 ns: one-run
relative changes of -12.1% / -3.2%. Closure metadata reserved 384 B per table
(9 JS / 16 Python unique chains, 18 / 32 stored steps). Logical work and
per-parse allocated bytes did not change. Procedural/closure ratios were
0.319x / 0.248x, still below the 0.5x gate. CPU governor was `powersave`; the
result is exploratory and does not select/freeze the representation or
establish total physical instruction savings. Historical `.318x/.252x` remains the
prior recorded baseline; its host snapshot shows an active linker at 100% CPU,
so the new ratios are not pooled with that run.

**F3 direct-construction measurement:** `receipts/coretree-direct-construction-20261217/`
contains one release-harness run over 3/8/32/128 JS operands. At 128 operands,
production-lexer source passed through the generated subset parser into direct
CoreTree construction and exactly matched the production JS walk signature:
257 nodes, 510 tree tokens, 20,480 B retained tree estimate, 151,182 allocated
bytes, 60,606 B allocator peak extra, 1,415 allocations / 281 reallocations,
and 80,425 ns for the single timed sample. The four sizes are useful scaling
points for allocations and retained structure, but a single timing sample per
size under `powersave` is not a performance qualification. The generated path's
selected semicolon-sync recovery case now also matches the production
procedural diagnostic kind and span exactly (`UnexpectedToken`, 13..14), while
remaining lossless and continuing to the next declaration. This narrows but
does not close recovery parity: error-node shape, broader malformed corpus,
session-integrated generated-state reuse inside a changed item, and
included-ranges remain open.


**Stage 6 checkpoint/representation evidence (2026-12-18):**
`cargo test --release --features grammar-dev --test core_grammar_stage6_checkpoint -- --nocapture --test-threads=1`
passed all three tests. The main test printed `fresh_actions=915
resumed_actions=18 prefix_tokens=332 logical_evidence=3347 source=835
raw_evidence=1848 terminals=664 shared_evidence_storage=3492
checkpoint_struct=408 branch_state=212`; the three-checkpoint test printed
`shared_evidence_storage=3492 sum_logical=9689 logical_sizes=[3100, 3242,
3347]`. Resumed tree, diagnostics and budget counters match a fresh parse;
translation invariance, suffix-trivia edits, append parity, mapped-terminal/raw
tampering rejection and prefix-edit rejection are covered. Receipt:
`receipts/representations-20261218/`.

## Stage 6 completion addendum (2026-12-18)

Status: **qualified for the bounded production-schema `js_subset` slice; Stage 6
P0/P1 closed.** This is not full ECMAScript support and does not change the
default backend (`javascript` remains procedural; `javascript-generated` is the
opt-in generated production slice).

### Implementation delivered

- `src/engine/frontends/javascript/generated/{mod,binding,projection}.rs`:
  - `GeneratedJsFrontend` is registered as `javascript-generated`, shares the
    production JS `LanguageSpec` root/error kinds, fields, token kinds, projection
    cuts, and schema/grammar versions, and binds the generated `js_subset` LR
    table with matching `TABLE_DIGEST` / `GRAMMAR_DIGEST` provenance.
  - Stateless and `IncrementalSession` paths use the production JS lexer and the
    production incremental lexer. Top-level items are emitted as production node
    kinds with production `TOP_ITEM` flags and schema-valid fields; flattening of
    grammar-sequence wrappers preserves source coverage and exact spans.
  - `GeneratedEntrySessionState` wires the generated LR entry-state adapter into
    `IncrementalSession`; changed-item prefix checkpoints resume from validated
    session state while unaffected top-level items reuse shared `Arc` nodes.
    `Finalize` remains owned by the generated adapter boundary.
  - **Runtime execution boundary:** all generated production paths (stateless
    full, selective projection through `parse_item_plan`, and session checkpoints)
    currently execute `parse_bound_entry*` in `semantics::coretree_parser` — the
    semantic CoreTree reference runtime. The compact/fused/kernel candidates in
    `grammar::runtime` are not wired into `javascript-generated` or
    `IncrementalSession`. The comparison below therefore measures the semantic
    reference + CoreTree construction path, not the fused compact kernel.
- `projection.rs`: `Surface`/`Outline` plans use explicit declared
  `js.function_body` cuts. Balanced function/method bodies are collapsed to a
  synthetic trivia range **before LR execution** (recognition selectivity), then
  rewritten to explicit `OPAQUE_REGION` nodes whose direct token children are
  the original source tokens (including braces and interior lexemes). Result:
  exact widths, lossless source, `OpaqueRegionKind::ProjectionCut`, no identifier
  nodes inside cuts, and constant parser steps as cut bodies grow. The session
  adapter exposes `parse_item_plan` so projected plans take the selective path
  while `FullSyntax` keeps checkpoints.
- Included ranges are qualified via `Engine::parse` on the registered language:
  `PhysicalSource` combines included slices with explicit
  `ExcludedGap` opaque tokens and full-source losslessness; `SelectedRanges`
  concatenates included text with caller-visible `source_map` segments mapping
  back to original spans and no opaque gap.
- Recovery/ambiguity: the generated adapter uses bounded sync/insertion policy
  with production token kinds and error/missing token bindings. Supported bad
  expression, missing binding/separator and error-token deletion cases match the
  procedural frontend in status, diagnostic kind/span and restart at the next
  declaration. Declared-GLR conflicts preserve an explicit `AmbiguityForest`
  with lossless/schema-valid shared alternatives; resolver selection returns the
  selected `Arc` node, and branch limits fail closed with
  `ResourceExceeded("max_glr_branches")`.
- `examples/stage6_qualification_harness.rs` (release receipt driver) and
  `tests/core_grammar_stage6_qualification.rs` (7 tests) provide reproducible
  matched-procedural, Tree-sitter CLI, projection, included-range, recovery,
  ambiguity and scaling comparisons.

### Qualification evidence

Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/stage6-qualification-20261218/`
(`run.txt`, `tests.txt`, `check.txt`, `command.txt`, `build.log`, `README.md`).

- Targeted serial suites: **33 passed / 0 failed** across
  `core_grammar_stage6_qualification` (7), `core_grammar_stage6_checkpoint` (3),
  `core_grammar_session_checkpoint` (3), `core_grammar_coretree_frontend` (6),
  `core_grammar_coretree_stress` (8), `core_grammar_fused` (3), and
  `core_grammar_compact` (3).
- Matched corpus: 5,047 B / 24 units (declarations, functions, classes, control
  flow), release build, `taskset -c 6`, 30 iterations, median of 5 repeats,
  single shared-host window with loadavg ~1.6-1.8 and powersave governor.
  - Procedural JS full: **305,447 ns/parse**, retained tree 133,896 B.
  - Generated production-schema full: **807,234 ns/parse**, retained tree
    122,488 B (5,540 steps / 2,130 nodes).
  - Generated outline projection: **680,198 ns/parse**, retained tree 105,016 B
    (4,220 steps / 1,674 nodes).
  - Tree-sitter CLI 0.26.9 with `tree-sitter-javascript` 0.25.0 shared library,
    its `-t` internal parse time: **0.76 ms/parse** (760,000 ns; CLI process
    startup excluded).
- Incremental 853 B module / 40-statement function item, 24 edits alternating
  near the item tail: procedural **16,346 ns/edit**; generated **58,983 ns/edit**
  (wall-time comparison between backends, not a checkpoint speedup claim).
  Accounting in `accounting.txt` and exact source definitions:
  - fresh full-module parse baseline = **813 actions**; fresh changed function
    item baseline = **797 actions**;
  - each edit resumes once and executes **101 post-resume suffix actions**
    (`resumed_actions` is the legacy name for this executed suffix work, not
    prefix actions avoided; total **2,424 = 24 × 101**);
  - `fresh_actions = 813` is only the initial fresh session open; it remains
    unchanged across resumed edits and is not a per-edit baseline;
  - per edit, prefix reuse is **261 mapped tokens / 483 raw tokens / 739 source
    bytes**, so changed-item logical actions avoided are **696/797 = 87.3%**
    (or **712/813 = 87.6%** against full-module fresh baseline).
  Fresh parse equality, lossless/schema validity, snapshot sharing, reset and
  bounded retention are asserted in tests.
- Structural scaling (generated full, matched corpus 8 / 32 / 128 units):
  source 1,649 / 6,759 / 27,667 B; retained tree **41,464 / 163,000 / 649,144 B**;
  steps **1,876 / 7,372 / 29,356**; nodes **722 / 2,834 / 11,282**.
- Projection selectivity: constant work is **LR work only** (33 steps / 15 nodes
  / 20 parser-budget tokens for both 1-statement and 80-statement bodies). Lexer,
  cut discovery and opaque construction still scale with source/body size in the
  focused fixture (`accounting.txt`): raw tokens **25→1,065**, syntax tokens
  **15→575**, `bytes_lexed` **39→1,459**; cut scanning inspects all syntax tokens;
  opaque reconstruction materializes **8→1,048** token leaves. End-to-end parse
  therefore grows (shared-host exploratory timing ~9.96µs→32.2µs here) despite
  constant LR actions; no constant end-to-end claim is made. Full syntax in the
  same fixture is 42→1,562 steps / 18→578 nodes and ~7.88µs→256.9µs.

### Boundaries and follow-up

- The grammar is the production-schema bound `js_subset` slice (explicit
  semicolons and supported declarations/control flow), not full ECMAScript/ASI.
  Structural delimiter malformations are bounded lossless `Recovered` parses with
  recovery diagnostics, but their diagnostic kind/range shapes are not claimed to
  be byte-for-byte procedural parity beyond the qualified malformed corpus.
- Generated full throughput is ~2.6x the procedural JS frontend on the matched
  corpus and comparable to the single Tree-sitter CLI internal parse figure; it
  uses the semantic CoreTree reference runtime, not the fused compact kernel, so
  this is functional Stage 6 qualification and an F3 gap measurement, not a
  fused-kernel result, optimization claim or default-switch claim. Wiring
  compact/fused execution behind the session/frontend boundary (with recovery,
  handoff and checkpoint semantics) remains follow-up work, and no representation
  is frozen.

