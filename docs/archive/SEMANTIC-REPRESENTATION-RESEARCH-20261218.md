# Semantic execution & representation research — 2026-12-18

Status: **CLOSED 2026-12-18** as an optimization iteration after recording
the consolidated end-state baseline
(`docs/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md`). Work continues in
`docs/RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md` (runtime table
representation + cross-language generality). This report is an engineering
continuation from the Phase 12 closeout baseline
(`b4ce57932f62f00f770159a184792d6149294253`, dirty working tree as recorded in
the Phase 12 baseline manifest). Production defaults, public parse results,
commit/push/publish state and grammar semantics were not changed. The only
public API addition is an optional defaulted `Frontend::parse_document` driver
hook with `DocumentParse`; existing frontends keep the canonical item path
unchanged.

Receipts: `.cache/code-parser-20261215/phase12-20261217/receipts/semantic-representation-research-20261218/`.
Research harness: `tests/semantic_representation_research.rs` (correctness tests
run normally; the timing/allocator probe is `#[ignore]` and unpinned).

## 1. Baseline and measured root causes

Baseline 24.32 KB / 768 top-level items / 12,032 lossless tokens, release build,
single unpinned shared-host probe (`baseline_probe.log`):

| Signal | Baseline |
|---|---:|
| Full generated parse | 6.891 ms, 5,274,446 B allocated, 1.190 MB probe peak |
| Full procedural parse | 2.359 ms, 1,448,710 B allocated, 1.312 MB probe peak |
| Recognition ref / fused | 145.6 / 70.5 us (later F3 24 KB run), 17,923 steps |
| Semantic ref / fused (unprofiled) | 2.747 / 3.094 ms, ratio 1.126 |
| Semantic ref / fused (profiled) | 2.727 / 3.224 ms, ratio 1.183 |
| Raw semantic tree nodes / retained | 6,914 / 530,528 B |
| Final full tree nodes / retained | 4,609 / 417,832 B |

Attribution:

1. **Per-top-item orchestration dominated the generated full pipeline.** The
   module driver called `javascript-generated` once per top-level item (768
   times for the 24 KB workload). Each call re-mapped its token slice, allocated
   a fresh prepared input/parser stack, materialized transient grammar list
   wrappers and re-marked the item root. The baseline full tree allocated
   5.27 MB for a 417,832 B final tree; the semantic parse alone allocated
   1.34 MB. Per-item start-up, wrapper construction/finalization and repeated
   token mapping accounted for most of the extra allocation traffic and wall
   time. Procedural JS parses the document through one direct parse pass, which
   is why the generated/procedural ratio was 2.9x at baseline.
2. **Materialize-then-flatten wrapper trees were pure transient work.** Of
   6,914 raw semantic nodes, 2,305 were generated sequence-wrapper nodes
   (`statements`, `binding_list`, `param_list`, `class_members`, `arg_list`,
   `elements`, `element_list`) that the frontend immediately flattened away.
   Profile child entries were 18,945 before flattening and 16,640 in the final
   tree. The flatten pass also cloned/rebuilt nodes and child vectors.
3. **Recognition fusion does not accelerate tree construction.** On the same
   24 KB token stream recognition fusion reduces 145.6 us to 70.5 us (2.07x)
   with identical 17,923 steps. Semantic fusion serves 3,585 batches / 8,706
   fused actions and reduces physical dispatches from 17,923 to 12,802
   (-28.6%), yet it was 12.6–18.3% *slower* at baseline and is only at parity
   (1.004–1.020x) after the representation/cursor fixes below. The saved work is
   action-cell fetch/dispatch; the dominant cost is reduction + `GreenNode`/
   child-slice allocation + validation. Fusion's semantic table is also larger
   (162,624 B semantic fused storage vs 26,100 B dense action codes + 15,660 B
   GOTOs), and its decoder/cursor overhead offsets the saved dispatches. The
   inline pending `FusedProgram` array inside every `Branch` added ~100 B to
   every branch move/push and was the largest avoidable semantic-fusion cost.
4. **Input pipeline duplicated token metadata three times.** Lexed
   `LosslessToken`s were copied into `BoundInputToken`, then into
   `PreparedInput::{terminals,trivia_before}` with per-token `GreenTrivia`
   slots. Each syntax token scanned the grammar terminal name vector on every
   mapping (O(tokens × terminals)). In addition, trivia vectors allocated
   `Vec` capacity for all tokens even though only syntax tokens need slots.
5. **Root item stamping cloned every item root.** `mark_top_item` rebuilt each
   `GreenNode` and deep-cloned its child box even when the root `Arc` was
   uniquely owned.

## 2. Alternatives evaluated

| Alternative | Outcome | Evidence / rationale |
|---|---|---|
| Keep per-item driver, only micro-optimize parser | **Rejected** | Baseline allocations/time dominated by repeated entry setup and flatten pass; local parser tuning cannot remove 768 entry invocations. |
| Parse whole document through the existing grammar `program` entry | **Accepted** for clean `FullSyntax` | One program entry produces the same final tree/trivia order as the item driver; 768 entries become 1. Recovery/ambiguous/unsupported sources return `None` from the fast hook and fall back to the canonical item driver on the original speculative budget (no behavior change). |
| Move fusion program out of `Branch` into a compact pending-cell cursor | **Accepted** | Removes `Option<FusedProgram>` from `Branch`, no fixed-size operation array construction/copy, preserves atomic fallback validation and profile counters. |
| Keep local active branch instead of `branches.pop()`/`push()` per action | **Accepted** | Deterministic parses no longer move the whole `Branch` through the branch vector every action; GLR forks still use the vector. |
| Stream flattened sequence wrappers directly into parent children | **Accepted** | Sequence productions accumulate children in an inline empty/one or boxed-many value and splice them at the parent reduction. Removes 2,305 transient wrapper nodes and the whole flatten pass for the generated binding; final tree parity verified. |
| Specialized clean deterministic parser duplicate loop | **Deferred** | Estimated remaining generic-driver overhead is small relative to allocation/tree work; would duplicate recovery/GLR/checkpoint logic. Revisit only with a no-fallback design that shares the reducer. |
| Flat arena `SemanticTree` as production backing | **Rejected for this change / deferred as contract migration** | Existing persistent `Arc<GreenNode>` tree, snapshots, walk/cursor API and reuse descriptors rely on per-node Arc sharing/lifetime. A flat node-id arena could lower allocations and retained bytes, but would replace the public `CoreTree` representation and require new snapshot/reuse/validation contracts. Historical E1 `SemanticTree` feasibility work already showed its own layout/digest costs; no evidence justifies a risky backing-store migration now. Keep as a separate architecture decision if future qualification requires it. |
| Semantic-only fused dense table / sparse batch index | **Deferred** | Current fused semantic path is at parity after cursor/inlining; a sparse semantic-only index could shrink the 162 KB artifact toward the 42 KB reference table and may help cache pressure, but requires a second representation and changes profile/counter contracts. Re-evaluate with isolated cache-sensitive workloads. |
| Chunked/streaming whole-document input | **Recommended next for peak-memory critical workloads** | The one-shot path lowers allocation traffic but keeps the entire lexed + prepared input live; isolated single-parse live peak is 965,624 B vs 697,720 B for the item driver and 758,488 B for procedural. This is the main remaining trade-off (see §4). |

## 3. Implemented changes

- **Whole-document fast path** — optional `Frontend::parse_document` default
  `None` and `DocumentParse` (`src/engine/parse_plan.rs`,
  `src/engine/frontend.rs`, `src/engine/document_fast.rs`). The driver runs it
  on a cloned speculative budget only for clean, candidate-free stateless parses.
  `javascript-generated` implements it via one grammar `program` entry
  (`src/engine/frontends/javascript/generated/document.rs`), returning `None`
  for ambiguous/unsupported/unmapped inputs; validated recovered trees and
  parser-salvaged clean prefixes return `DocumentParse` with diagnostics/flags
  or `resume_token` so the canonical driver continues only the unmatched suffix.
  Returned item children are stamped `TOP_ITEM` by the shared driver (in-place
  when uniquely owned).
- **Sequence-wrapper accumulation** — private flattened sequence kinds in
  `GrammarSchemaBinding` (`coretree_binding.rs`), `BoundChild::{Tree,
  SequenceEmpty, SequenceOne, Sequence}` (`coretree_types.rs`) and
  `reduce_sequence` (`coretree_reduce.rs`). No wrapper node is materialized for
  opted-in list productions; children/trivia/fields/width/token counts splice
  exactly as the old flatten pass produced. The generated finalizer no longer
  traverses/rebuilds wrappers.
- **Branch/active execution and compact semantic fusion cursor** —
  `Branch::fused_program` removed; active branch stays local across deterministic
  actions (`coretree_parser.rs`); `FusedSemanticDispatch::Batch` carries only
  the first operation + `PendingSemanticCell` cursor (`compact_fused.rs`,
  `compact_fused/semantic_program.rs`, `coretree_dispatch.rs`). Whole-cell
  chains are validated before the first operation, preserving atomic fallback.
  Hot decoder functions are inlined.
- **Input/trivia representation** — terminal mapping uses a prebuilt
  `HashMap<terminal_name, id>` (`generated/binding.rs`); prepared vectors are
  right-sized to syntax-token count; per-token leading trivia uses compact
  `PreparedTrivia` (empty / one token / boxed multi-run) instead of 32-byte
  `GreenTrivia` in the owned prepared input (`coretree_input.rs`). Clean
  whole-document entry streams lexed tokens through a **zero-copy borrowed
  `PreparedView`** (`BorrowedMappedInput<'a>`): it stores compact terminal ids
  (u16) and raw syntax-token indices (u32), derives lossless token metadata and
  leading/trailing trivia directly from the lexed slice on demand, and skips
  `BoundInputToken` and the owned terminals/trivia buffers entirely. The shared
  parser is generic over `PreparedView` (owned and borrowed), preserving all
  checkpoint/recovery suffix paths. `parse_bound_entry_fused_clean` lives in an
  inline private module inside `semantics/mod.rs` (keeps the directory at 15
  files after consolidating `parse_state` into `build.rs`).
- **In-place tree flag stamping** — `mark_top_item`/`apply_item_status_flags`
  use `Arc::get_mut` when the parsed root is unique (`document_fast.rs`).

## 4. Matched evaluation (24.32 KB workload)

Deterministic allocation/node/counter evidence is exact; timings are one
unpinned shared-host release run (`final_probe.log`, host load ~1.5–2.5, CPU
pressure some ~0.1) and should be read as direction + order of magnitude, not a
gate. The F3 harness run (`f3_24k_research.log`, host snapshots beside it)
validates parity and reports the same tree/work counts.

| Metric | Baseline | After | Change |
|---|---:|---:|---:|
| Full generated parse (sequential probe) | 6.891 ms | 2.921 ms | 2.36x faster |
| Full procedural parse (same probe) | 2.359 ms | 2.100 ms | host drift |
| Full generated/procedural ratio | 2.92x | 1.39x | 52% closer |
| Full generated allocated bytes | 5,274,446 | 1,521,346 | -71.2% |
| Procedural allocated bytes | 1,448,710 | 1,448,710 | reference |
| Retained full tree (generated/procedural) | 417,832 / 462,888 | 417,832 / 462,888 | unchanged |
| Full generated final nodes | 4,609 | 4,609 | unchanged |
| Raw semantic retained / nodes | 530,528 / 6,914 | 417,832 / 4,609 | -21.2% / -33.3% |
| Semantic ref/fused unprofiled | 2.747 / 3.094 ms (1.126x) | 2.249 / 2.276 ms (1.012x) | overhead removed |
| Semantic ref/fused interleaved | — | 2.268 / 2.278 ms (1.004x) | parity |
| Semantic ref/fused profiled | 2.727 / 3.224 ms (1.183x) | 2.342 / 2.390 ms (1.021x) | parity |
| Semantic allocated bytes | 1,335,861 | 994,356 | -25.6% |
| Semantic materialized nodes / child entries | 6,914 / 18,945 | 4,609 / 16,640 | -33.3% / -12.2% |
| Physical dispatches (fused semantic) | 17,923→12,802 | 17,923→12,802 (unchanged) | 28.6% avoided |
| Fused semantic batches/actions | — | 3,585 / 8,706 | — |
| Tokenize / map (24 KB) | 348 / 254 us | 341 / 236 us final probe | map improved via lookup |
| Isolated single-parse live peak (generated) | — | 965,624 B | vs 697,720 B item driver / 758,488 B procedural |

The F3 24 KB run reports recognition 145.6→70.5 us (2.07x), semantic
2.354/2.340 ms (parity), and full generated/procedural 3.086/2.162 ms (1.43x),
with all parity assertions passing. Earlier retained result timing in the probe
also makes `probe_peak` (~1.46 MB generated vs 1.31 MB procedural) include the
previous loop result; isolated peak above is the cleaner peak-memory number.

Residual behavior after zero-copy input: the one-shot path retains the lexed
slice (already owned by the caller) and ~45 KB of compact index metadata; its
isolated peak is within ~0.65% of procedural and ~9.4% above the per-item
driver, with lower allocation traffic than both. The item driver remains the
fallback for non-clean inputs and for sessions with state/candidates that are
not covered by the prefix/recovery paths in §4.2.

### 4.1 Follow-up: zero-copy input representation (priority #1)

The first prepared-input improvement still copied lexed tokens/trivia into a
second owned buffer (`l_zero_copy_probe.log`). Replacing the clean-path input
with `BorrowedMappedInput` removes that copy:

| Metric (24.32 KB) | Compact owned input | Zero-copy borrowed | Procedural ref |
|---|---:|---:|---:|
| Full generated allocated bytes | 1,521,346 | 1,310,914 (-13.8%; -75.1% baseline) | 1,448,710 |
| Isolated single-parse live peak | 965,624 B | 763,384 B (-21.0%) | 758,488 B |
| Isolated item-driver live peak | 697,720 B | 697,720 B | — |
| Probe loop peak extra | 1,457,216 B | 1,254,976 B | 1,311,520 B |
| Borrowed input metadata | ~238 KB duplicate | ~45 KB (15 KB terminal ids + 30 KB raw indices) | — |
| Final retained tree | 417,832 B | 417,832 B | 462,888 B |

After zero-copy input, isolated transient live peak is only ~0.65% above the
procedural parser (and ~9.4% above the lower-memory per-item driver), so the
one-shot latency/allocation win no longer trades a material peak-memory
regression. F3 24 KB (`f3_zero_copy_24k.log`) deterministic counts/lossless
parity are unchanged: generated alloc 1,310,914 B vs procedural 1,448,710 B;
recognition 153,991/73,187 ns (2.10x); full generated/procedural timing
3.570/2.481 ms (1.44x, host noisy); semantic reference/fused 2.858/3.274 ms
(1.146x) in that window, while the research probe windows gave 0.90–1.04x
across runs. There is still no consistent semantic-fusion speedup; report
semantic fusion as parity within host noise, not a win.

The matched owned-vs-borrowed A/B (`zero_copy_ab_probe.log`, 64 interleaved
runs, 6,080 B, same parser and fused tables) compares the realistic owned path
(`map_tokens` + owned prepared input + parse) with the borrowed path (validation
+ compact index + parse):

| Zero-copy A/B | Owned compact | Borrowed zero-copy | Change |
|---|---:|---:|---:|
| Median latency per parse | 571,744 ns | 594,417 ns | +4.0% |
| Allocated bytes (single parse) | 287,348 B | 192,756 B | -32.9% |
| Peak extra live bytes (single parse) | 241,144 B | 142,456 B | -40.9% |
| Work tokens / steps / nodes | 3,008 / 4,483 / 1,153 | 3,008 / 4,483 / 1,153 | identical |

The memory win is large and deterministic; across two unpinned A/B windows
borrowed on-demand token/trivia conversion cost 2.7–4.0% latency versus the
dense owned buffer (final window shown above), so the trade-off is near-neutral
latency for the whole path (whole-document fast parse remains ~0.70–0.80× the
item driver). This confirms the separate representation decision from the
execution-speed decision.

### 4.2 Whole-document execution, speculative fallback, and prefix reuse (priority #2)

**Before this change** (`fallback_before_probe.log`): any syntax error caused
the speculative whole-document program parse to decline and the shared driver
to reparse the entire document from token zero through the item driver. On the
24.32 KB / 768-item workload with malformed syntax near EOF, the fast frontend
was 1.56–1.58× slower than the canonical `BaselineFrontend` item driver
(7.18–7.41 ms vs 4.49–4.70 ms), allocated 3.48–3.68 MB vs 2.70 MB (+29–36%),
and still reported only the canonical fallback work (the speculative attempt's
work was discarded). All tree/status/diagnostics parity assertions passed, but
the work was wasted.

**Implemented recovery-aware reuse** (no duplicate parser loop; the existing
reducer, recovery diagnostics, and module driver are reused):

1. **Validated whole recovered document** (`generated/document.rs`): when the
   generated program entry returns `Recovered` with `entry_kind` root and no
   ambiguity, the hook verifies source/root width, maps every recovery
   diagnostic to a containing top-level item child, stamps `TOP_ITEM` plus
   `RECOVERED` only on affected items, accounts diagnostic slots, and records
   reparsed token/byte accounting. The validated children are returned as the
   complete document; no fallback parse occurs for insertion-recoverable errors
   (missing expressions/identifiers/tokens, multiple such errors, leading
   trivia, or errors at the start/middle of a long document).
2. **Parser prefix salvage on unrecoverable errors**: the shared parser's
   failure path can return the bottom completed `BoundChild::Sequence` from the
   branch (`SalvagedPrefix`: children, width, prefix diagnostics) instead of
   discarding it with the branch. This includes a clean prefix plus any
   complete prefixes containing previously insertion-recovered items. The
   generated hook validates the source boundary, maps prefix diagnostics onto
   top-level items, stamps recovered flags, accounts prefix diagnostics and
   token-slot reservations (releases only the speculative suffix reservation so
   tokens are not double-charged), and returns `DocumentParse` with
   `resume_token` at the first raw token after the prefix. The shared module
   driver keeps the prefix children and runs the canonical item path only for
   the remaining suffix (`coretree_input` unchanged for canonical suffix).
3. **Safe partial fallback**: if a recovered program tree fails the whole-tree
   diagnostic mapping, the hook cuts at the first diagnostic-affected top-level
   item and returns the clean prefix + resume token; if no non-empty prefix can
   be validated, it returns `None` and the driver uses the canonical item path
   from token zero. Ambiguous, resource-exhausted, lexer-dirty, session/reuse
   paths remain unchanged. `WorkCounters` record actual speculative + suffix
   work; tokens, reparsed tokens/bytes, and stored/suppressed diagnostics match
   canonical accounting; steps/nodes are lower for near-EOF reuse (and may be
   higher on a recovered tree whose program-entry recovery explores more work,
   as the 198-mutation sweep notes).

**After** (`fallback_after_probe.log`, same host-window comparison):

| Malformed case (24 KB unless noted) | Before fast/baseline | After fast/baseline | Alloc before → after (baseline) | Parity |
|---|---:|---:|---:|---|
| `let x = ;` near EOF | 1.57× | 0.782× | 3.48 → 1.32 MB (2.70) | tree/status/diag exact |
| malformed before last item | 1.57× | 0.804× | 3.48 → 1.33 MB (2.70) | exact |
| extra `}` near EOF | 1.58× | 0.803× | 3.68 → 1.25 MB (2.70) | exact |
| unclosed function near EOF | 1.58× | 0.804× | 3.68 → 1.25 MB (2.70) | exact |
| `let = 2;` near EOF | 1.56× | 0.798× | 3.48 → 1.32 MB (2.70) | exact |
| `let x = 1 +` at EOF | 1.58× | 0.802× | 3.68 → 1.25 MB (2.70) | exact |
| multiple errors near EOF | 1.56× | 0.792× | 3.49 → 1.28 MB (2.70) | exact |
| error at start then clean 24 KB † | 1.60× | 0.806× | — → 1.28 MB (2.70) | exact |
| error in middle with clean suffix (36 KB) † | 1.34× | 0.808× | 4.27 → 2.14 MB (4.27) | exact |
| invalid brace in middle (36 KB) † | 0.96× | 0.967× | 4.27 → 3.59 MB (4.27) | exact |
| recovered error then unrecoverable `}` (36 KB) | — | 0.795× | — → 2.10 MB (4.27) | exact |

† Start/middle rows were added after the initial near-EOF probe. Their Before
column is the intermediate state before whole recovered acceptance (start and
middle-suffix still double-parsed at 1.60×/1.34×; middle invalid brace already
used imported-prefix salvage at 0.96×). They are not from
`fallback_before_probe.log`.

For all measured cases `work.tokens`, `reparsed_tokens`, `bytes_reparsed`,
tree, status, and diagnostics match the canonical item driver exactly; near-EOF
reuse lowers steps/nodes (e.g., 20,240/5,380 → 17,936/4,612 for `let x = ;`),
and peak extra is 739–765 KB vs 698 KB canonical (+6–9.5%). The failure classes
not covered by whole recovered acceptance still get the prefix path; the
`middle_invalid_brace` case shows the smaller win when the prefix cut is half
the document and suffix is reparsed canonically. No public production default
was changed.

## 5. Correctness and regression evidence

- New tests (`tests/semantic_representation_research.rs`):
  `generated_program_entry_accepts_multiple_items_and_preserves_items` (raw
  program tree matches final module tree node count/children);
  `whole_document_fast_path_matches_canonical_item_driver` (seven sources:
  clean/multi-item/comments/classes/empty/one-item/recovered; asserts tree,
  status, diagnostics, lossless/schema validation, token/byte accounting);
  `prefix_reuse_matches_canonical_on_malformed_inputs` (12 malformed/leading/
  middle/start/error-only cases, exact tree/status/diagnostics/tokens/reparsed
  accounting, bounded actual steps/nodes); and
  `recovered_document_fast_path_matches_baseline_on_mutations` (ASCII-deletion
  mutations across three bases; exact parity/lossless/schema/accounting).
- Differential evidence: an independent 198-mutation deletion sweep across
  five bases compared the recovered whole-document transform with canonical
  parsing and reported `checked=198 mismatches=0`
  (`recovered_doc_parity_sweep.log`). Ignored cost probes:
  `fallback_before_probe.log`, `fallback_after_probe.log`,
  `zero_copy_ab_probe.log`.
- `cargo test` (default) passes.
- Release `core_grammar_*`, `core_grammar_coretree_frontend`,
  `core_grammar_session_checkpoint`, `core_grammar_stage6_*`,
  `core_grammar_depth_contract`, cross-language, stress, fused/kernel tests pass.
  `generated_coretree_tree_height_is_not_parser_execution_depth` was updated
  because list-wrapper accumulation makes list-shaped raw trees LR-flat; the
  test now requires only the left-deep expression shape to exceed the parser
  depth ceiling while still checking all shapes' complete/lossless/parity
  properties.
- The two stale registry assertions in `tests/core_engine.rs` now expect the
  feature-appropriate sorted list: default `javascript, python, typescript`;
  global `grammar-dev` adds `javascript-generated`. The final full grammar-dev
  release run (`all_grammar_tests_prefix_reuse.log`) has **all suites passing**,
  including the 17-test `core_engine` suite and the 4 research tests (3 ignored
  manual probes). `cargo test` default also passes.
- `cargo fmt --check`, architecture rules (including 600/800-line limits),
  Clippy `-D warnings` for default/analysis/grammar-dev, default/analysis tests,
  grammar qualification, and package-list hygiene pass via `tools/check.sh`
  (`check_sh.log`). `coretree_parser.rs` was kept under 600 lines by moving
  shared input wrappers to `coretree_input.rs`, salvage helper/reduce-side logic
  to `coretree_reduce.rs`, and generated document helpers to
  `generated/document.rs`.
- `deslop-please code-outline --allow .deslop-allow` passes in default and
  `--features grammar-dev` (`deslop_default.log`, `deslop_grammar_dev.log`)
  after the `document_fast` cycle fix and semantics directory cleanup.
  `.deslop-allow` itself was not modified; the tool notes one stale allowed
  entry is now fixed and can be tightened separately.

## 6. Architectural implications and recommendation

- Treat **recognition fusion and semantic fusion as different costs**. Keep
  the compact recognition kernel; do not require semantic fusion to deliver
  recognition's loop speedup. The semantic path now uses a compact cursor with
  parity, and semantic table footprint remains ~3.9x the reference action/GOTO
  tables. If semantic fusion is not mandated by a gate, the simpler reference
  semantic table is a valid production choice for backends whose tree
  construction dominates; keep fused semantic as an opt-in qualified path.
- **Remove intermediate representations rather than micro-optimizing them.**
  Superseding the per-item driver for clean whole parses and streaming list
  wrappers removed the largest transient layers while preserving final trees.
  The remaining unavoidable cost under the public contracts is persistent
  `Arc<GreenNode>` + child-slice allocation and validation; a flat arena would
  require a deliberate public `CoreTree`/snapshot/reuse migration, not an
  incremental optimization.
- **Recovery reuse is now evidence-backed**: clean and recovered whole-document
  parses reuse validated top-level nodes; unrecoverable errors salvage the
  parser's completed-sequence prefix with diagnostics/token-slot accounting and
  resume the canonical driver only for the suffix. Keep exact recovery parity
  tests and the mutation sweep when extending this to other generated grammars.
  Residual: a recovered program tree whose diagnostic map fails validation
  falls back to prefix cut/full canonical parse; ambiguous and session/candidate
  paths deliberately stay canonical.
- **Next steps** (in priority order):
  1. Semantic construction: continue removing intermediate computations only
     where profile counters show non-negligible work beyond materialization;
     current fusion is at best parity.
  2. Runtime tables: evaluate a semantic-only sparse/compact fused-cell table if
     semantic fusion is retained for large grammars; target at or below
     reference action/GOTO footprint.
  3. Framework generality: apply the per-document deterministic execution,
     recovered/prefix reuse and borrowed prepared-view pattern outside
     generated JS when a frontend can share the safe fallback contract.
  4. Measure retained/peak/RSS on a clean dedicated host for final migration
     gating; current timings are diagnostic and host-shared.
  5. If a future gate prioritizes resource-work parity over latency, cap
     speculative recovered parsing when program-entry steps/nodes exceed a
     canonical budget estimate; current actual counters are reported and
     default-limit behavior is verified.
- Phase 12 production defaults and committed/public behavior remain unchanged;
  this work is an uncommitted engineering continuation with receipts.


## Closeout — 2026-12-18

This iteration is **closed** for optimization work. The end-state measurement
is consolidated in `docs/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md` with
raw receipts in
`.cache/code-parser-20261215/phase12-20261217/receipts/iteration-close-baseline-20261218/`.
The improvement ratios from separate experiments are not additive; use that
baseline (or a fresh matched run) for the next iteration.

- **Closed contributions:** zero-copy borrowed input and its latency/memory
  trade-off; whole-document validated recovered-tree reuse; parser prefix
  salvage and canonical suffix resume; diagnostic/token-slot accounting parity;
  differential recovery sweep; registry assertion cleanup and full grammar-dev
  qualification.
- **Not continued without new evidence:** zero-copy or speculative fallback
  micro-optimization, fusion-kernel tuning, and a wholesale CoreTree arena
  migration. No evidence from the consolidated baseline justifies restarting
  those independently.
- **Carried to the new iteration:** runtime table footprint/sparsity and
  construction/lifecycle amplification (Direction A); core-vs-frontend
  ownership and applying the fast/fallback/representation mechanisms to a
  second grammar/front-end without copying JS adapters (Direction B). See
  `docs/RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md`.
- **Residual limitations retained as known behavior:** ambiguous/session/
  candidate paths stay canonical; if recovered-tree validation fails, fallback
  cuts to prefix/full canonical parse; F3 fused semantic peak includes
  retained-result harness artifacts; current timings are unpinned shared-host
  diagnostics, not dedicated-host migration gates.
