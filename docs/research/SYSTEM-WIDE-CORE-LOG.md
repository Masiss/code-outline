# Research Log — `research/system-wide-core`

**Branch:** `research/system-wide-core`, created from `7afb426` (2026-12-26).
**Status:** active long-lived research; do not merge main until deliberate
consolidation/owner approval. No new milestone; product gates and historical
qualification verdicts unchanged; M32 remains OPEN.
**Method:** problem-driven system-wide investigation, falsifiable hypotheses,
verified counterexamples as regression evidence, minimal machinery/maximal
useful capability, preserve T1–T10, one heavy Rust build/test/benchmark at a
time. Record discoveries, experiments, evidence, rejected alternatives and open
questions; remove/fold experiments deliberately.

## Inputs

- Owner decisions ARCH-02 (shared machinery, empirical parser competition, no
  declarative-first default, language packages own language knowledge/observable
  behavior), ARCH-13 (observed source revision separate from successful analysis
  revision; source integrity independent of parser cache; transactional rollback
  retained where needed; never publish stale intelligence as current), ARCH-04
  (file-level summaries + semantic differences as research baseline; finer
  dependency tracking only with benefit evidence).
- Astra independent architecture review (2026-12-26):
  [ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md](ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md).
- Canonical docs: PRODUCT.md, DESIGN.md, ARCHITECTURE.md, AGENTS.md.

## Research tracks (live; not a prescribed R1–R8 checklist)

1. Correctness/publication of computation (fresh equivalence, resource exhaustion,
   eviction/source integrity, query limits/facts accuracy).
2. Language knowledge ownership and boundary between frontend, intelligence,
   application and runtime.
3. Computation/data representation and actual cost accounting (source copy,
   materialization, tree/table layouts, workspace storage/recompute).
4. Semantic summaries/differences and dependency-aware reuse/invalidation
   (negative dependencies, workspace query planning/freshness).
5. Parser/grammar strategy experiment space (procedural/generated/hybrid/LR/GLR/
   alternative algorithms) with cross-family correctness oracles.
6. Multi-client views/shared runtime/provider semantics (research inputs; no
   speculative daemon/ABI infrastructure).

## Checkpoint 1 — vision/docs sync and counterexample verification (in progress)

- Saved Astra review and synced ARCH-02/ARCH-13/ARCH-04 into canonical docs;
  removed conflicting Goal+Gate+Detail wording; corrected stale M31 current-PASS
  wording with M32 final-verification caveat.
- Next: independently reproduce Astra counterexamples with tests/probes, identify
  shared root causes, fix architecture-boundary defects and add regression
  evidence before pursuing broader experiments.

## Checkpoint 2 — verified counterexamples and root-cause fixes (2026-12-26)

Verified Astra's production counterexamples against source/control flow and
added regression tests (`tests/core_research_regressions.rs`,
`tests/application_research_regressions.rs`, `integrations/pi-helper/tests/protocol.rs`).
Fixed root causes rather than individual keyword/case patches:

1. **Incremental outline divergence (stale reuse certification).** Root cause:
   `src/application/incremental.rs` copied cross-language keyword knowledge and
   certified same-length identifier edits itself (`union` absent → stale outline
   survived). Removed application-level identifier reuse certification entirely;
   unsupported shapes fall back to fresh parsing until a frontend/language-owned
   reuse certificate exists. Regression: Rust `union X`→`uniox X` returns no
   reused outline and matches fresh. Rejected alternative: adding `union` to the
   shared list (local knowledge patch, leaves architecture ownership broken).
2. **Resource exhaustion committed revision.** `IncrementalSession` only
   rolled back `Cancelled`; `ResourceExceeded` published source/revision/tree.
   ApplicationRuntime only special-cased cancellation. Both now roll back on
   `Cancelled` or `ResourceExceeded`, restore lex state and reset parser state
   on rollback, returning old committed state with explicit exhausted/cancelled
   status. Regression: active session/runtime under `max_tokens: 32` preserves
   revision/source/tree. Observed-source vs successful-analysis distinction is
   recorded in docs (ARCH-13); full public artifact-revision API remains open.
3. **Query budget not request-wide; range traversal full-tree.** Step state was
   recreated per item/root; range filter walked entire tree then discarded.
   Unified single MatchState across all items/roots with total capture budget,
   and added `tree.walk_range` pruning disjoint subtrees while preserving
   containment semantics. Regression: `_ @x` with `max_steps=1` returns
   LimitExceeded; range walk/captures exclude later declarations. New iterator
   isolated in `src/engine/tree/walk_range.rs` to preserve file-size guardrails.
4. **Facts misidentified parameters/missed declarators.** Replaced first
   descendant identifier heuristic with schema `name` field-role collection,
   pruning nested declaration roles and emitting all names for variable
   declarators. Regression: anonymous `export default function(x)` has no false
   `x` name; `const a=1,b=2` emits both. Rejected alternative: more node-name
   special cases in generic extractor; language-owned fact lowering remains the
   long-term direction (schema field role is the current minimal step).
5. **Pi cache eviction treated as source conflict.** Helper now retains compact
   source-integrity evidence (document revision + source content identity) per
   path independently of 8-document parser cache. `verify` after eviction
   revalidates current disk source against evidence; real source change remains
   `stale_revision`; missing context returns `analysis_unavailable`. Extension
   blocks only on stale/source-missing evidence codes, not helper unavailability.
   Regression: evicted unchanged document verifies current with
   `source_revalidated=true`; changed disk still stale.
6. **Workspace path constraint after limit and coverage rescan.** Added
   path-constrained lookup before sort/truncation (`lookup_in_path` /
   `lookup_query_in_path`), helper `search` optional validated `path` filter,
   extension sends filter with request instead of post-filtering candidates.
   WorkspaceIndex now maintains rejected-file counter incrementally for
   stats/coverage instead of scanning all files per lookup. Regression: 33-file
   foo search with path returns the 33rd despite global result limit; rejection
   coverage counters update.

### Verification (checkpoint 2)
- `cargo test -- --test-threads=1` PASS (116 unit + suites, 2 oracle ignored).
- `cargo test --features application -- --test-threads=1` PASS.
- `cargo test --manifest-path integrations/pi-helper/Cargo.toml -- --test-threads=1`
  PASS (44 protocol/process tests).
- `node --test extension.test.ts` PASS (17 tests) with rebuilt helper.
- `cargo clippy --features application --all-targets -- -D warnings` PASS.
- `tests/architecture_rules.rs` PASS after splitting `walk_range`.
- `cargo fmt --all` applied.
- `tools/check.sh` PASS on checkpoint source (rustfmt, architecture rules,
  clippy matrix, default/analysis/application/application-serde/mixed suites,
  grammar-dev qualification, package hygiene; grammar-dev qualification ran
  serial as one heavy workload).

### Still open / research next
- **Workspace freshness/negative results:** explicit-registration index misses
  newly introduced candidates in a changed-but-unrefreshed file until a hit
  triggers revalidation. Index completeness, input freshness and discovery
  completeness need distinct representation; cost of mtime/identity validation
  vs client refresh/full scan not yet measured. No unsafe cheap fix chosen.
- **Observed vs successful analysis revision API:** rollback fixed transactional
  contracts, but runtime/workflow exposing observed newer source alongside last
  successful analysis artifact is not yet a first-class public model.
- **Language knowledge ownership:** application still contains relationship/
  import interpretation and legacy outline scanners duplicate parser knowledge;
  needs language-package ownership experiment (TS/Python/Go) rather than more
  local fixes.
- **Workspace query candidate coverage/path indexing:** path constraint still
  scans name postings; evaluate postings/path index under scale benchmarks.
- **Speculative/physical work accounting, summary/difference invalidation,
  parser algorithm comparison, representations** remain open research tracks;
  no speculative infrastructure added.

## Checkpoint 3 — representation cost probe and compact restart-state encoding (2026-12-26)

Active execution started 2026-12-26 23:00 +07 (session clock; includes tool
runtime, excludes any later idle gap). Focus shifted from counterexamples to
foundational representation/data-movement costs.

### Measurement probe (temporary examples, removed after recording)
Synthetic JS/Python workloads (1k/10k functions, 65KB/678KB JS, 50KB/528KB Py):
- `GreenNode` = 40B, `GreenChild` = 16B, `GreenChildren` = 24B; tree retained
  bytes ≈ 21–24× source (678KB JS → 14.3MB tree, 170k nodes, 380k tokens).
- Incremental session additionally retained lex token vector (12B/token), dense
  checkpoints (16B/token) and state bytes; before this checkpoint 678KB JS
  session had 1.07MB checkpoint storage (466KB state bytes), Python 528KB had
  1.20MB (674KB state bytes).
- JS/Python state bytes repeated structurally identical values (e.g. 11B/14B
  JS, 18–22B Python with mostly zero/small fields), and ~42%/12% of checkpoints
  were non-restartable (`horizon != boundary`).

### Change
- Added bounded LEB128/zigzag helpers in
  `src/engine/frontends/shared/varint.rs`.
- Compacted JS/Python lexer restart-state codecs (bit-packed flags, varint
  offsets/widths/depth/indent stack), moved JS codec to
  `src/engine/frontends/javascript/lexer/lexer_state.rs` to respect file-size
  guardrail; decoders reject truncated, overflowing, trailing/invalid states.
- Evidence: JS state arena 466,008B → 168,003B (-64%), Python 674,000B →
  153,000B (-77%); checkpoint storage 1.07MB → 0.776MB JS, 1.20MB → 0.681MB
  Python. Debug-probe mid-file edit time roughly halved (93→51ms JS, 88→48ms
  Python), consistent with reduced state-arena copy; not a release benchmark.
- Tests: `core_incremental_lex` (12), `core_incremental_inplace` (2),
  `core_engine` (17) pass. Full canonical verification to be run at consolidation
  or before merge; this is a research branch checkpoint.

### Rejected/deferred for now
- Omit non-restartable states: only ~96KB remaining on probe and convergence
  compares all states; requires convergence-contract change (only restartable
  boundaries) before it is safe.
- Deduplicate identical state byte sequences / sparse checkpoints: dense
  `checkpoints: Vec<LexCheckpoint>` is public and indexed by token boundary in
  tests and splice/prefix algorithms; redesigning to sparse/aliased storage
  could remove ~6MB per 678KB source but needs coordinated contract/API update.
- Replacing `GreenNode`/`Arc` layout with arena is the larger next step for
  tree memory (14MB vs 0.68MB source): requires parser-builder and persistent
  incrementality redesign, not a local patch.

### Next hypotheses
1. Sparse/compact checkpoint representation (keep exact token checkpoints via
   compressed metadata or change contract to sparse restartable checkpoints) to
   remove per-token 16B fields and cut edit memmove.
2. Persistent tree representation experiment: compare inline-`GreenChildren`
   small tree vs arena/packed layout on memory, construction CPU, path-copy
   incremental cost; do not replace blindly.
3. Measure release pipeline costs (legacy outline + relationship extraction +
   core parse duplication) and investigate language-knowledge ownership /
   shared lexical substrate.

## Checkpoint 4 — certified incremental workspace/relationship updates (2026-12-27)

Found two remaining copies of language-neutral reuse assumptions during
pipeline/ownership inspection; both could publish stale intelligence:
1. `WorkspaceIndex::upsert_parsed_incremental` same-length edits outside a
   declaration name reused symbols without checking the new parsed outline.
   Concrete: JS `class Foo {}` → `clazz Foo {}` (equal length, edit outside
   `Foo`) leaves fresh parse with zero declarations but kept indexed `Foo`.
2. `RelationshipWorkspace::upsert_active_parsed` patched declaration renames
   using only identifier bytes and ignored `after_parsed`; name-dependent
   attributes were stale. Concrete: Python `def foo()` → `def _oo()` same-length
   rename kept `visibility=Public` instead of `Protected` (similarly Go
   uppercase export).

### Change
- Workspace incremental same-length path now validates old/new `ParseResult`
  declarations against the fresh parse (facts equal except certified changed
  declaration name; unchanged declarations names equal) and returns `None` for
  fallback when not certified. Removed generic ASCII identifier byte rule from
  the certified path; fresh parser owns identifier validity.
- Relationship incremental path now recomputes `exported`/`visibility` for the
  renamed declaration using language helpers and validates all snapshot
  declarations + derived attributes against `after_parsed`
  (`extract::declarations_match_parsed`); invalid patch falls back to full
  recompute.
- Regression tests added in `tests/application_research_regressions.rs` (now 6
  tests): workspace keyword edit matches fresh empty declarations; Python
  rename updates visibility and equals fresh snapshot.
- Cross-file owned values remain out of scope for this checkpoint; this is a
  local validity certificate over the fresh parse, not a new global cache.

### Verification (checkpoint 4)
- `cargo test --features application --test application_research_regressions`
  PASS (6).
- `application_workspace` (13), `application_relationships` (11),
  `application_workspace_intelligence` (5) PASS.
- `cargo check --features application` PASS.

### Next
- Investigate larger architectural leverage: runtime/application currently
  builds both Core FullSyntax and legacy outline parse for the same document
  (duplicate syntax frontends/computation); measure release costs and compare
  language-owned fact lowering or selective Core plans.
- Evaluate workspace/relationship storage and sparse/compact checkpoint/tree
  experiments with matched workloads; avoid importing more heuristics.

## Checkpoint 5 — remove quadratic prefix-lex scan on token-merging edits (2026-12-27)

Release probe on 1.03MB synthetic JS (15,000 top-level functions) exposed an
edit-dependent anomaly: replacing a single space inside `export function` with
`z` (same length, token boundaries merge so lexical state never reconverges)
took 4.9–7.4s in `IncrementalSession::apply_edit`, while ordinary identifier
edits took 0.2–2ms and full open 55–65ms.

Instrumentation localized the cost to `lex_incremental/prefix.rs`:
- Every emitted token re-compared the *entire remaining source suffix* (`O(n)`
  bytes), making non-converging edits `O(n²)` (~285GB byte comparisons on the
  probe).
- Even after removing that comparison, the prefix path relexed the entire
  1MB suffix (~66ms) because it could only reject unchanged-document shortcuts
  after reaching a matching restartable state; a token-boundary change can
  never converge on this path.

### Change
- Same-length prefix preservation now relies on the edit-offset invariant for
  suffix equality (length-preserving edit leaves all bytes at/after edit_end
  identical), eliminating per-token suffix scans.
- Abort the unchanged-document prefix path at the first emitted token that
  differs from the old token at the corresponding index; token-boundary edits
  no longer relex the rest of the file before falling back to splice.
- Added regression test `js_same_length_edit_that_merges_tokens_matches_fresh_without_stale_reuse`
  in `tests/core_incremental_lex.rs` (13 tests pass) and verified
  `core_incremental_inplace` (2), maintenance/lex tests.
- Evidence on same 1MB probe: outlier edit 4.9–7.4s → 4.21ms after both fixes
  (66ms after only first fix), with fresh-equivalent output; ordinary edits
  remain unaffected. This is a probe, not a product gate benchmark.

### Next
- Investigate why non-converging prefix attempts can still scan to EOF when
  token sequence matches but lexical state differs (e.g., long-range scanner
  mode), and evaluate bounded/lookahead-aware convergence or direct splice
  selection.
- Continue representation/ownership track: compare Core Outline/FullSyntax
  transcript duplication, relationship extraction substrate, and persistent
  tree layout experiments.

## Checkpoint 6 — relationship extraction removes quadratic same-name scope/type scans (2026-12-27)

Release profiling on 15,000-function synthetic JS/Python (~1.0/0.8MB) found
`relationship_snapshot` taking ~56–65ms baseline despite outline parse only
3–11ms. Stage timing showed `values::infer_argument_types` dominating
(22ms JS / 44ms Python in trace):
- `identifier_in_scope` scanned every binding with the same name for every
  identifier argument, so repeated parameter names (`x`, `a`, `b`) across many
  functions produced quadratic work.
- `binding_type_at` / `declaration_type_at` scanned the full variables and
  assignments arrays for every argument before choosing the latest assignment.

### Change
- Replaced per-query scope scan with a sorted sweep over argument query
  positions, activating bindings at `max(declaration_start, scope_start)` and
  expiring by inclusive `scope_end`; active bindings per name use
  `(scope_span, Reverse(binding_index))` so smallest-scope/last-index tie
  semantics match the prior linear search.
- Pre-indexed variable/assignment facts by binding/declaration once
  (`TypeIndex`) and post-indexed Value declarations by name for binary search.
- Added regression test
  `relationship_argument_types_preserve_shadowing_and_flow_sensitivity`
  (shadowed outer literal, untyped params, flow-sensitive reassignment).
- Existing relationship/live-check/workspace-intelligence suites pass
  (`application_relationships` 11, `application_live_checks` 7,
  `application_workspace_intelligence` 5).

### Observed probe result
- Same 15k-function synthetic workload in release: JS ~56–65ms baseline →
  ~37–48ms after; Python ~65–75ms baseline → ~26–37ms after (single host/noisy
  runs; not a formal benchmark). Remaining costs include multiple token passes
  and per-signature re-tokenization in declaration/parameter projection.

### Next
- Reuse the single token stream for per-declaration parameter shape/name
  extraction instead of re-tokenizing each signature (duplicated computation).
- Evaluate whether missing semantic stages (returns/control/values) can share
  one token cursor/pass without changing coverage bounds.

## Checkpoint 7 — one lexical substrate for relationship parameter/declaration facts (2026-12-27)

After checkpoint 6, release probes still had relationship extraction ~37–48ms
JS / ~26–37ms Python on 15k-function synthetic files. Stage tracing showed
`build_declarations` and `Analyzer::new` re-tokenized every declaration
signature (thousands of small `tokenize(signature)` calls), duplicating the
full-source token stream already built by `analyze`; annotations also
re-tokenized signatures when inferring callback shapes.

### Change
- `snapshot_impl` now tokenizes once when lexical analysis is supported and
  passes that `TokenStream` to declaration projection and `analyze`.
- Added token-range parameter bounds/name/shape extractors in
  `lexical/syntax/params.rs`; declaration projection and analyzer setup use the
  shared token stream; annotation callback shapes slice the same tokens via
  `parameter_shape_from_tokens`. Fallback tokenization remains only when no
  lexical token stream exists (unsupported lexical languages).
- Removed the duplicate signature `parameter_names` tokenizer path; moved line
  helpers out earlier to keep files under size limits.
- Tests: `application_relationships` 11, `application_semantic_contracts` 8,
  `application_live_checks` 7, `application_research_regressions` 7 pass.

### Observed probe result
- Same synthetic release probe: JS ~37–48ms → ~28–34ms; Python ~26–37ms →
  ~22–28ms (single noisy host; not a gate benchmark). Combined with checkpoint
  5/6, relationship extraction on this workload is roughly 2× faster and the
  quadratic scope/suffix scans are gone.

### Next
- Inspect remaining relationship analyzer passes (`analyzer_run`, semantic
  fact collection) for repeated full-token scans; consider one reusable token
  cursor or precomputed token indices where coverage/semantics stay identical.
- Return to foundation-level experiments: tree/checkpoint representation and
  workspace freshness/provenance.

## Checkpoint 8 — observed source revision separated from committed analysis (2026-12-27)

Owner decision ARCH-13/T5 requires runtimes to distinguish source that failed
or was cancelled from the last committed analysis. Previously a failed edit
returned the old snapshot with failure status but no identity for the observed
new source; `ApplicationSnapshot` only exposed the committed revision/bytes.

### Change
- Added `ObservedRevision` and snapshot fields `observed_revision`,
  `observed_source_bytes`, `observed_is_current`; existing `revision` and
  `source_bytes` remain the latest committed source/analysis.
- Open/committed replace/committed edit initialize/advance observed identity
  to the committed source (`observed_is_current = true`). Resource-exhausted or
  cancelled edits that pass validation advance observed revision/bytes and mark
  `observed_is_current = false` while preserving committed source/revision/status
  rollback semantics; validation/limit errors still return `Err` without state
  mutation.
- Pi helper compact snapshots/overview include the observed fields (additive).
- Tests: application runtime 8 + research regressions 7 (extended resource
  exhaustion test to verify observed/committed split and recovery); Pi helper
  protocol 44 pass. Updated DESIGN/ARCHITECTURE C1/C18 current contract text.

### Next
- Make helper-level stale/coverage reporting consume observed identity where
  source sync fails, and explore progressive workspace freshness/provenance
  (new files/unindexed reasons) rather than boolean coverage only.

## Checkpoint 9 — parse-scoped structural sharing of single-token leaf nodes (2026-12-27)

Checkpoint 4 showed CoreTree retained memory still dominates sessions
(~21× source bytes for the 65KB JS probe). A large fraction of nodes are
single-token leaves (`identifier`, `literal`, `number`, string, etc.) whose
green representation stores only kind/width/flags/token data, never source
text or position. Within one parse, repeated leaf shapes are structurally
identical.

### Change
- Added `engine/tree/leaf_cache.rs`: bounded parse-scoped `LeafCache` (8192
  entries) keyed by `(node kind, node flags, token kind, token width, token
  flags)`.
- `ParseBudget` owns the cache; cloning a budget for speculative branches starts
  with an empty cache (immutable interned leaves cannot leak observable state),
  and `WorkCounters` records `reused_leaves` for transparent accounting.
- `finish_direct_node_inner` reuses cached leaf Arcs on `make_node` and selected
  direct-builder leaf sites; prefix trivia/prefices remain separate, so
  lossless ownership, source spans, red traversal, and incremental reuse are
  unchanged. No cross-parse global cache or retained cache after parse.
- Regression test: repeated JS declarations preserve lossless yield and query
  captures, with `0 < reused_leaves < nodes`.

### Observed probe (global allocator net-live bytes, release, single run)
Same 5k-function synthetic sources (337,780 JS / 262,780 Python bytes):
- JS retained net allocation: 8.52MB → 7.40MB (−13%), reused 19,995 leaves;
  parse 22.9ms → 22.4–25.0ms (host noise; no slowdown assumed).
- Python retained net allocation: 7.12MB → 5.72MB (−20%), reused 24,994 leaves;
  parse 15.9ms → 14.9–16.3ms.
- After drop, live delta returned to ~0 (all tree allocations reclaimed).
This is a local representation win, not a claim about all real-world corpus
distributions; node-count/array layouts remain the larger limitation.

### Next
- Evaluate whether leaf interning also helps generated/python/go frontends via
  `GreenNode::new`/event paths, and whether wider width/kind classes or
  per-session sharing across incremental edits are justified vs cache lifetime.

## Checkpoint 10 — explicit unindexed-path provenance for progressive workspace coverage (2026-12-27)

Closed the transparency gap in owner direction 19/progressive workspace
discovery: the workspace index tracked rejected-file counts and per-path
`rejection_reason`, but lookup/helper responses did not expose which known
registered paths were unindexed or why, so callers could only see aggregate
`complete_for_registered_inputs`/counts.

### Change
- Added `UnindexedFile { path, reason }` and deterministic bounded
  `WorkspaceIndex::unindexed_files(limit) -> (Vec<UnindexedFile>, bool)` over
  compact storage; rejects/updates/removals already maintain the state.
- Helper `stats` and `search` now carry bounded `unindexed` path/reason lists and
  `unindexed_truncated` plus existing coverage/registration flags (no
  completeness claim for never-registered files).
- Workspace test extended for sorted bounded rejection provenance and limit 0
  truncation.
- Tests: application_workspace 13, application_research_regressions 7, helper
  protocol suite rerun.

### Next
- Consider working-set prioritization/eviction in bounded index and explicit
  observed-vs-indexed freshness on helper sync errors; revisit sparse checkpoint
  / tree layout or grammar execution representation experiments.

## Checkpoint 11 — fix Python incremental append across layout boundaries (2026-12-27)

While probing incremental edit classes, appending any non-trivia top-level
item to Python source ending in an indented body produced `Recovered` with an
`UnexpectedToken` on the appended item, while fresh parsing was `Complete` even
though incremental and fresh lexer tokens matched exactly.

### Root causes (two boundary defects)
1. Procedural `PyFrontend` did not declare `INDENT`/`DEDENT` as item-boundary
   layout tokens, unlike the generated Python frontend. Localized region
   reconstruction encountered the zero-width `DEDENT` before the appended item,
   parsed it as an error top-level item, and corrupted the following item's
   status.
2. After adding the layout hook, incremental structure still differed from
   fresh: reusing the old preceding Python item skipped the trailing blank
   newline + `DEDENT` that fresh item parsing absorbs into that item's node.
   `PyFrontend::reuse_boundary_impl` treated a following `DEDENT` as a safe
   line-break boundary.

### Change
- Added `PyFrontend::is_item_boundary_layout_token` (`TOK_INDENT | TOK_DEDENT`).
- Python reuse-boundary safety now rejects candidates whose next non-trivia
  token is `INDENT`/`DEDENT` (structural boundary changed; parser reuses/widens
  instead of attaching layout tokens differently).
- Added regression over simple and compound Python sources appending an
  indented function: incremental status/diagnostics/structural dump equal fresh
  parse, tree lossless validation passes.
- Updated ARCHITECTURE §3.3 incremental/layout contract.

### Verification
- `cargo test --test core_incremental_lex` PASS (14, including new regression).
- Core language/research suites and clippy/format checks rerun with commit.

## Checkpoint 12 — incremental/fresh equivalence under malformed edits (2026-12-27)

Extended incremental edit testing beyond clean edit matrices: deterministic
sequential edit fuzzing (2,000 trials per JS/Python, up to 8 random
insert/delete/replace edits per trial, comparing every step to fresh parse:
status, diagnostics, structural dump, losslessness). On clean sources an
exhaustive one-edit matrix (990/1024 edits) had zero mismatch; recovery-heavy
fuzzing exposed four classes of real defects, all fixed.

### Defects and fixes
1. **Python reuse boundary allowed line-leading punctuation.** Deleting part of
   a line to leave e.g. `,x > 0:` could make fresh recovery swallow tokens into
   the previous statement while incremental reused the old statement node.
   `PyFrontend::reuse_boundary_impl` now rejects punctuation at a reused
   boundary except decorator `@`; punctuation cannot safely continue/repair a
   malformed previous statement.
2. **Recovered node diagnostics lost on reuse.** Diagnostics are not encoded in
   clean descendant nodes; reusing descendants inside a flagged recovered/error
   subtree dropped or duplicated diagnostics. `ReuseCollector` now refuses to
   descend into dirty (`ERROR|RECOVERED|OPAQUE|PARTIAL|CONTEXT_SENSITIVE`)
   nodes, and top-level item reuse is disabled when the prior session was not
   `Complete`. While prior state is recovered/error/diagnostic-bearing,
   non-trivial edits use conservative fresh parsing of the token stream with an
   explicit `recovered_state_conservative` fallback reason; clean sessions
   resume local reuse. (Exact per-subtree diagnostic ownership remains future
   work if malformed-heavy incremental reuse becomes important.)
3. **JavaScript regex fallback lookahead horizon missing.** A `/` at regex-allowed
   position attempts `scan_regex`; on failure (no closing `/`) it emits division
   `/` but only recorded token-end horizon. Inserting a slash later in the same
   line could turn that earlier `/` into a regex literal while prefix reuse kept
   the old division token. Scanner state now tracks `lookahead_horizon` (max
   examined offset from failed regex lookahead, carried forward) and JS state
   codec encodes it only when active via a high flag bit + varint (zero overhead
   for ordinary states; decoding validates offset/ordering/trailing bytes).
   Checkpoints before the examined range are no longer restartable.
4. **Python layout boundary and append structural ownership** (checkpoint 11):
   `PyFrontend::is_item_boundary_layout_token` for `INDENT|DEDENT` and rejecting
   reuse before layout tokens; verified by the new regression.

### Verification
- Sequential fuzz after fixes: JS 2,000 trials and Python 2,000 trials, 0
  mismatches across status/diagnostics/structural dump at every step.
- New regressions in `tests/core_research_regressions.rs` (7 tests total)
  covering Python deletion boundary, JS regex fallback lookahead + parse,
  recovered-edit diagnostics/structure; `core_incremental_lex` 14, `core_engine`
  17, `core_incremental_inplace` 2, `core_fuzz_qualification` 3 pass.
- `cargo clippy --features application --all-targets -- -D warnings` pass.
- Updated ARCHITECTURE §3.3/C2 on layout boundaries, recovered conservative
  fallback, and lexer lookahead horizons.

## Checkpoint 13 — JSX lookahead fallback horizon for incremental lex equivalence (2026-12-27)

Random malformed-source lex fuzzing (3,000 trials per JS/Python, up to 6
sequential random edits, comparing full token/diagnostic sequences to fresh
lexing) found one remaining JavaScript mismatch after the regex-horizon fix:
a failed JSX scan from `<` fell back to a `<` punctuation token but did not
record how far the JSX lookahead examined. A later edit inside that examined
range could turn the earlier `<` into a valid JSX token while prefix reuse kept
the stale punctuation.

### Change
- `JsxScanner` now tracks the maximum examined source offset via `Cell<usize>`;
  `scan_jsx_element_horizon` returns `(Option<end>, examined)`.
- `Scanner::next_lexeme` propagates failed JSX lookahead into the scanned
  lookahead horizon (captured in restart-state checkpoints); successful JSX
  still emits one opaque token as before.
- Added regression `js_jsx_fallback_lookahead_invalidates_incremental_prefix`
  (core research regressions now 8).
- Re-ran lex fuzz after fix: JS 3,000 trials and Python 3,000 trials, 0
  mismatches in tokens/diagnostics; prior session fuzz 2,000 trials each also
  passed.

### Verification
- `cargo test --test core_research_regressions` PASS (8).
- JS/Python incremental lex suites and clippy/format checks rerun with commit.

## Checkpoint 14 — restore architecture size budgets and canonical gate PASS (2026-12-27)

The first canonical gate run after the leaf-cache/session changes exposed two
production files over the 600-line review band: `src/engine/budget.rs` (615)
and `src/engine/session.rs` (617). Rather than add allowlist entries, moved
cohesive private support out:
- `src/engine/budget/leaf_cache.rs`: `ParseBudget` clone/leaf-cache methods.
- `src/engine/session/reuse_collector.rs`: `collect_reuse_candidates` alongside
  the collector it constructs.
Resulting sizes: budget.rs 588, budget/leaf_cache.rs 33, session.rs 573,
reuse_collector.rs ~? (small); no behavior changes.

### Verification (canonical `tools/check.sh`, PASS)
- rustfmt/check, architecture rules (5), clippy matrix default + analysis +
  grammar-dev + application + application/analysis + application/grammar-dev +
  application-serde all `-D warnings` pass.
- default tests, analysis tests, application runtime/workspace, application+
  analysis adapter, application+grammar-dev mixed source maps, application-serde
  bounded response, grammar-dev qualification (7, including generated table
  freshness/roundtrip) pass.
- package-list hygiene OK. Total gate wall time included ~732s grammar-dev
  qualification; no failures.

## Checkpoint 15 — explicit session memory breakdown and capacity trimming (2026-12-27)

Added `SessionMemoryStats` / `IncrementalSession::memory_stats()` exposing
source, unique tree node/token/retained-tree bytes, lex token capacity,
checkpoint storage, state arena and estimated retained total. `RuntimeStats`
aggregates open Core document tree/lex estimates; Pi helper `documents` stats
include the same estimates. Estimates are explicitly logical structure sizes,
not RSS.

### Measurement (release, 5k synthetic functions, single run)
Synthetic JS 337,780B / Python 262,780B:
- After adding estimates, before trimming Vec spare capacity:
  JS tree 6.36MB + token capacity 3.15MB + checkpoint capacity 4.19MB + state
  capacity 1.05MB + source = 15.09MB estimated (44.7× source);
  Python 13.65MB (52.0×).
- `build_lex_document` now calls `shrink_to_fit` once on tokens, diagnostics,
  checkpoints and states before returning (incremental splice reuses storage
  afterwards):
  JS 12.86MB (38.1×, −14.8%); Python 10.65MB (40.5×, −22.0%).
  Trimmed capacities match counts exactly (JS tokens 190,000 / checkpoints
  190,001 / states 840,003B; Python tokens 164,999 / checkpoints 165,000 /
  states 765,000B).
- Tradeoff recorded: one final copy/trim per full lex document; incremental
  edit paths still reuse/mutate storage without per-edit shrink.

### Verification
- `core_incremental_lex` 14 pass; application runtime 8 pass (stats grow on
  open, stay atomic on failed operations, return zero after close); new
  core-research memory-stats regression (now 9) pass; Pi helper protocol rerun
  with commit.
- Updated ARCHITECTURE C8 and DESIGN §3.1 outputs/estimates contract.

## Checkpoint 16 — final canonical gate PASS and churn-capacity observation (2026-12-27)

Canonical `tools/check.sh` PASS on commit `167a8ad` (12 code/docs files for
checkpoint 15): rustfmt, architecture rules (including production file size
budgets; `application/runtime.rs` stats moved to `application/runtime/stats.rs`
to stay under 600 lines), full clippy feature matrix, default/analysis tests,
application runtime/workspace/adapter/mixed/serde suites, grammar-dev
qualification (7 tests, ~793s) and package-list hygiene all pass.

Additional churn measurement (release, single run): 200-function JS source
grown by 300 single-item append edits. Session retained estimate vs fresh
session of same source: 1.48× at first edit, 1.34× after 50 edits, 1.46× after
300 edits (session ≈1.13MB vs fresh ≈0.77MB at end). Geometric Vec capacities
(tokens/checkpoints/states) remain bounded around 1.3–1.5× fresh; no per-edit
shrink was added because it would recopy storage on every small edit. This is
recorded as a known logical-retained tradeoff for future chunked/exact-capacity
lex storage, not a correctness issue.

Open next research items (not started): compact/sparse checkpoint storage under
edit churn; working-set/progressive workspace selection in application indexes;
shared frontend/declaration knowledge ownership; grammar compilation/execution
specialization; tree representation experiments beyond leaf interning; LSP
provider/fallback boundary and Neovim coexistence.

## Checkpoint 17 — file-level interface summaries and multi-file incremental relationship patching (2026-12-27)

Two computations still ignored the ARCH-04 file-summary/semantic-difference
baseline and T1:
1. `RelationshipWorkspace` disabled certified incremental snapshot patching
   whenever more than one file was cached, so every small live edit in a real
   workspace recomputed the full relationship snapshot.
2. `checks_cached` keyed dependent check reports on the dependency's full source
   fingerprint even when a body/usage-only edit left every cross-file observable
   fact unchanged.

### Change
- Factored bounded cross-file affected-usage calculation into
  `relationship/workspace/impact.rs` shared by full replacement and incremental
  patching; incremental patching now applies in multi-file workspaces and
  updates cross-file affected candidates and knowledge consistently.
- Added `relationship/summary.rs` computing a deterministic file-level
  observable-interface fingerprint over cross-file-observable fields only:
  language/coverage, declarations (names/kinds/ranges/signatures/export/
  visibility), imports/exports and semantic contracts/returns/types/flow/
  heritage/nullable facts. Same-document usages/bindings and source
  fingerprint/length are excluded.
- `WorkspaceKnowledge` caches that fingerprint per path and `check_signature`
  uses it for dependency targets (falling back to full snapshot mixing if
  absent), so interface-preserving edits reuse dependent reports while
  signature, export/import, semantic, coverage, language or target-range changes
  invalidate.
- Added regressions: multi-file active relationship patch equals fresh
  workspace and reports cross-file added usage; dependent check report reuse
  across `x + 1` → `x + 2` body edit, invalidation on signature change and range
  shift (unit test for certified patch path plus integration tests in
  `tests/application_research_regressions.rs`, now 9).

### Measurement (release, temporary probe removed)
- Synthetic 118,950-byte TypeScript library (2,001 exported functions) plus 8
  cached consumer files, 10 alternating body literal edits: multi-file
  certified patch 670.6 µs/op vs full snapshot recomputation 4,182.6 µs/op
  (~6.2×); snapshot equality verified by tests.
- Dependent `checks_cached` for 8 consumers: cold miss pass 154.6 µs; after an
  interface-preserving dependency body edit, pass 48.8 µs with 8 hits / 0
  misses (~3.2×). Single host/noisy probe, not a formal benchmark.

### Verification
- `cargo test --features application --test application_research_regressions
  --test application_workspace_intelligence --lib --test-threads=1` PASS
  (119 unit + 9 + 5).
- `application_relationships` (11), `application_initializer_flow` (2) PASS.

### Next
- Extend similar summary/difference reuse to the compact scale index/check
  path; investigate workspace freshness/provenance for negative results and
  remaining representation (checkpoint/tree) experiments.

## Checkpoint 18 — compact scale relationship indexing skips non-consumed semantic work (2026-12-27)

`RelationshipIndex` scale registration/update uses `remote_name_index` to retain
only cross-file usage names and counts, but its shared analyze path still ran
closure-range collection, binding/declaration annotations, variable facts and
per-call argument shape extraction that only full snapshots consume; analyzer
also allocated one `HashMap` per declaration for parameter scopes.

### Change
- `analyze` now runs closure ranges, binding/declaration annotation, declaration
  type facts and variable facts only when semantic facts are requested; compact
  name-index extraction skips call-argument shape computation.
- Analyzer parameter scopes use `Vec<Vec<String>>` (with duplicate suppression)
  instead of per-declaration `HashMap<String, ()>`; active-scope lookup scans
  the small per-declaration parameter list.
- Added regression `compact_remote_name_index_preserves_imported_and_unresolved_names`
  (application_relationships now 12) verifying imported/unresolved bare names
  remain indexed while local bindings, declarations and qualified members are
  excluded.

### Measurement (release, 1,000,085-byte synthetic JS, 10,995 declarations,
54,975 usages, temporary probe removed)
- `RelationshipIndex::index_snapshot_parsed` (remote name/index path):
  24.26 ms → 18.99 ms (−21.7%); full snapshot 37.25 ms → 36.38 ms (unchanged).
  Single-host probe, not a formal benchmark; all relationship/workspace/
  semantic-contract suites pass.

### Verification
- `application_relationships` (12), `application_research_regressions` (9),
  `application_workspace_intelligence` (5), `application_semantic_contracts`
  (8) pass; application clippy/fmt/architecture rules rechecked before commit.

## Checkpoint 19 — helper context/outline reuse live cached outline declarations (2026-12-27)

Helper `context`/`outline` computed the live document's outline during sync
(`DocumentState.parsed`) for relationship/workspace/structural use, then called
`ApplicationRuntime::declarations`, which for Core backends re-ran
`parse_outline` on first request and materialized a full `DeclarationView`
vector (including copied name/signature strings) for every declaration on every
request.

### Change
- Helper context/outline consume `DocumentState.parsed` when present and
  materialize compact declaration JSON only for the selected focus / first
  `MAX_ITEMS` declarations; runtime declarations remain the fallback when no
  cached outline exists.
- Focus selection scans outline ranges directly; `requested_source_range` now
  takes the resolved focus range rather than a `DeclarationView`. Output JSON
  shape and candidate evidence are unchanged.

### Measurement (release, helper Service via temporary test removed,
4,900,016-byte JS library, 53k declarations, scale profile)
- After open + body edit sync: first `context` 42.39 ms → 2.99 ms; repeated
  `context` 11.30 ms → 2.57 ms; `outline` 17.80 ms → 2.64 ms. Edit sync
  remained ~15–20 ms. Single-host probe; not a formal M31/M32 gate rerun.

### Verification
- Pi helper full test suite: protocol 44, process 3 pass; architecture rules
  and fmt checked. (Helper crate is outside canonical `tools/check.sh` clippy
  matrix and has pre-existing clippy lints; not newly introduced.)

## Checkpoint 20 — compact relationship index retained-byte projection without per-name string searches (2026-12-27)

While probing worst-case helper scale edits on a 4.9MB JS synthetic file
(53k declarations / matched unique helper usage names), an identifier body edit
that missed the numeric fast path triggered `RelationshipIndex` remote-name
refresh. Instrumentation localized ~110ms to remote name scanning (recorded as
remaining cost) but also exposed avoidable `relationship/index/storage.rs`
retained-byte projection: it rebuilt a `HashMap` over all old name ids and
binary-searched every old name string against the new name list on every file
replacement.

### Change
- `replace_file` now resolves existing name ids once and passes the retained
  old-id bitset to `projected_retained`; projection derives name-table byte
  deltas from sorted integer ids and name lengths instead of a hash map plus
  per-name string binary search. Net name add/free accounting handles shared
  names across files.
- Added regression
  `compact_scale_index_retained_bytes_match_fresh_after_name_set_changes`
  (application_relationships now 13) covering rename, shared-name removal and
  last-reference removal with retained-byte/name-count equality against fresh.
- Experiment not retained: overlapping outline parse with runtime apply in the
  helper edit path was prototyped, but on the 4.9MB identifier-edit probe the
  ~110ms remote-name scan dominated and the extra duplicated thread logic had
  no measurable end-to-end benefit in the dominant case; reverted to keep
  minimal machinery. The probe also confirmed helper context/outline checkpoint
  19 reuse is the higher-leverage duplicate-work fix.

### Measurement
- Instrumented release probe on 4.9MB JS, 49,944 remote names: `replace_file`
  path now ~4.9ms breakdown (existing-id lookup 1.61ms, projection 0.72ms,
  mutation 1.10ms) vs ~15ms before projection rewrite; full identifier-edit
  `RelationshipIndex` update ~118ms after vs ~128ms before, dominated by the
  separately observed ~110ms remote-name scan. Single-host probe, not a formal
  benchmark.

### Verification
- `application_relationships` 13 pass; helper full suite (protocol 44,
  process 3) pass after the checkpoint 19 helper changes; architecture rules
  and application clippy/fmt pass.
- Canonical `tools/check.sh` PASS on commit `ef00218`: rustfmt, architecture
  rules, full clippy feature matrix, default/analysis tests, application
  runtime/workspace/adapter/mixed/serde suites, grammar-dev qualification
  (7 tests, ~652s), package hygiene. No source changes after this gate except
  this log record.


## Checkpoint 21 — re-verification audit: uncertified outline line-insertion reuse removed (2026-12-27)

Inputs re-read: canonical docs, Astra independent review, research log. The Luna
independent audit reports referenced by the task were not present in the
workspace at session start (no matching files under repository, home, or temp
research paths); findings below were independently re-verified against current
source and recorded as non-normative evidence when available.

### Finding (verified defect, not a hypothesis)
`application::incremental_outline_parse` accepted line insertion based only on
declaration overlap and parsing the inserted line standalone. Counterexample:
source `"/* comment\n*/\nfunction real() { return 1; }\n"`, insert
`"const fake = 1;\n"` after the first newline (inside the block comment). The
reuse path returned declarations `[fake, real]` while fresh `parse_outline`
returned only `[real]`. Root cause: application declaration facts cannot certify
lexical/comment/string/expression context; this is language-frontend knowledge.

### Change
- Removed `insert_declaration_line` reuse from `incremental_outline_parse`;
  line insertion now returns `None` and callers fresh-parse until a
  frontend-owned contextual certificate exists. Kept numeric same-length reuse
  (digits outside declaration signatures, verified against fresh parse) and
  declaration-line deletion (requires existing declarations exactly matching
  standalone parsed line).
- Added regression `outline_line_insertion_inside_block_comment_falls_back`
  (`application_research_regressions` now 10).

### Independent probes (temporary examples removed)
- RelationshipWorkspace active incremental fuzz: 3,200 deterministic random
  edits across JS/TS/Python/Rust sources; compared updated snapshot against
  fresh workspace snapshot; 0 mismatches (patch/reject fallback conservative).
- Core-derived Python declaration prototype vs legacy `parse_outline` on 31
  fixture files: 21/31 files exact on declarations; remaining differences were
  mostly legacy trailing-comment range behavior and one legacy class-body bound
  quirk, not missing Core declaration structure. This supports a future
  language-owned Core declaration lowering experiment, but exact legacy parity
  requires resolving legacy quirks/compatibility rather than copying them.

### Verification
- 119 unit tests and `application_research_regressions` 10 pass; application
  clippy and architecture rules to recheck before commit.


## Checkpoint 22 — workspace lookup planning: direct path scope + bounded qualified selection (2026-12-27)

Workspace lookup still violated the constrain/match/rank/limit model internally
even after path-before-limit fixes:
- exact path filter called `name_refs` globally and filtered all postings;
- common-name unqualified lookup sorted every posting before truncation;
- qualified lookup sorted all postings, materialized `SymbolCandidate` strings
  for every discarded candidate, and could retain unbounded fallback vectors.

### Change
- `refs_for_name` now resolves an exact normalized path filter directly to that
  file's compact symbol tier and scans only its symbols; invalid/nonexistent
  path filters yield empty refs without touching global name postings.
- Unqualified lookup uses `select_nth_unstable_by` + bounded sort (top-k) when
  postings exceed `max_results`, preserving path/symbol order and truncation.
- Qualified lookup classifies refs without materializing candidates, keeps
  bounded top-k `(IndexRef, match_kind)` lists by path/symbol key (exact/suffix
  priority preserved over fallback), and materializes only returned candidates.
- Added regression
  `qualified_lookup_keeps_bounded_path_sorted_exact_and_fallback_results`
  (`application_research_regressions` now 11).

### Measurement (release, 50,000 synthetic JS files, `max_results=32`, matched
host worktree comparison at `b180504` vs current, temporary probe removed)
- Path-filtered unqualified lookup on a common name: ~571 µs → ~0.23 µs
  (direct file symbol scan replaces 50k posting scan).
- Qualified `Box.shared` all-fallback lookup: ~10.25 ms → ~2.54 ms (~4× lower;
  bounded ref-level selection + deferred materialization).
- Global common-name lookup: ~1.03 ms → ~0.84–1.19 ms (host noise; no claimed
  improvement). Single-host probe, not a formal benchmark.

### Verification
- `application_workspace` 13, `application_research_regressions` 11 pass;
  application clippy/fmt/architecture rules to recheck before commit.


## Checkpoint 23 — explicit input-freshness provenance for workspace search (2026-12-27)

Re-verified Astra finding 2.7 / owner direction 19 on current helper: direct
bounded-workspace search without a `changed` notification returned no candidate
for a newly edited symbol while reporting `complete_for_registered_inputs=true`.
Coverage describes successful updates of registered inputs, not whether disk
inputs still match indexed content; freshness and discovery completeness need
separate representation.

### Change
- Added `WorkspaceIndex::registered_paths(limit)` (sorted bounded provenance of
  explicitly registered paths, indexed or rejected).
- Helper tracks per-path metadata observations (`SourceStamp`: length +
  modification time, updated on accepted index writes/removals) and adds
  `verify_registered_freshness` that stats registered paths, refreshes changed
  files through the existing bounded `sync_paths_inner` batch, removes missing
  paths, and reports `mode` (`verified`/`partial`/`unverified`), `basis`
  (`metadata`), checked/refreshed/removed counts and truncation/uncertainty.
- `search` defaults to metadata verification for the bounded profile and
  `unverified` for the scale profile unless request sets `verify_freshness`
  (boolean validated). `freshness` is additive to search payloads; existing
  `coverage` semantics are unchanged and explicitly not a freshness claim.
- Added helper protocol regressions:
  `search_freshness_metadata_verification_refreshes_unnotified_changes`
  (new/old symbol and removed file with no `changed` list) and
  `search_freshness_scale_profile_requires_explicit_metadata_verification`.

### Limitations / contract clarity
- Metadata (size/mtime) is a cheap freshness signal, not content identity proof;
  a same-size same-mtime content replacement can still escape detection. It is
  reported as `basis: "metadata"`, and a future per-request content verification
  mode can extend the same provenance fields without changing coverage claims.
- Scale profile keeps search fast by default and reports `unverified` honestly;
  explicit verification uses the bounded batch/path limits and can report
  `partial` with truncation/uncertainty.

### Verification
- Helper protocol 46 (44 existing + 2 new), process 3 pass; architecture rules
  and fmt to recheck before commit.

## Checkpoint 24 — Core-native Python declaration lowering experiment (not retained) (2026-12-27)

Hypothesis: eliminate duplicate legacy outline parsing for Core-backed Python
documents by deriving language-owned declaration facts directly from the
existing immutable `CoreTree`, with the Python frontend owning declaration
roles/spans/signatures/documentation/parent scopes and application adapting
facts to compatibility views.

### Experiment
Implemented a temporary neutral `DeclarationFact` contract in `engine::facts`
and Python `declaration_facts(source, tree)` walker, plus runtime
`declarations` adaptation/cache for Complete Python Core documents. Compared
against legacy `parse_outline`:
- Parity across 31 Python fixture files (m5/m6/real_world): 31/31 exact after
  matching legacy trailing-comment range behavior and falling back to legacy
  parsing for the rare same-line header-comment legacy quirk (e.g. `class
  Task(Base):  # comment` followed by body). Failed/half-implemented parity
  earlier exposed legacy quirks that should not be copied into a new canonical
  model without a compatibility decision.
- Release probe on 4.9MB synthetic Python (89,495 declarations): first runtime
  `declarations` 37–40 ms baseline vs 39–41 ms Core-facts path (no speed win);
  cached path ~7–10 ms both. Temporary code/worktree removed.

### Decision / deletion criteria
Not retained: the walker adds a third declaration implementation
(legacy outline, Core tree, fact adapter) and compatibility-quirk adaptation
before any consumer migration removes the legacy parse from helper/workspace/
relationship paths. With no measured integrated cost win and added maintenance
surface, retaining it would violate minimal machinery until a consumer-wide
lowering plan (including helper/workspace relationship inputs and JS/TS) has
evidence. Future revisit criterion: Core declaration facts must either match
legacy outputs without quirk emulation or serve at least the main helper/
workspace/relationship consumers, with lower end-to-end parse cost.

### Verification
- All temporary experiment files removed; tree clean relative to checkpoint 23
  (`28be991`) before this log record.
- Canonical `tools/check.sh` PASS on `157ba7d` (all source/doc changes through
  checkpoints 21–23): rustfmt, architecture rules, full clippy feature matrix,
  default/analysis tests, application runtime/workspace/adapter/mixed/serde
  suites, grammar-dev qualification (7 tests, ~719s), package hygiene. Helper
  protocol 46 + process 3 pass separately. No source changes after that gate
  except this log record.

## Checkpoint 25 — Luna audit intake, current-source re-verification and root-cause fixes (2026-12-27)

Saved the owner-provided consolidated Luna evidence handoff verbatim as
[LUNA-CODE-OUTLINE-AUDIT-EVIDENCE.md](LUNA-CODE-OUTLINE-AUDIT-EVIDENCE.md)
(SHA-256 `ce63800368f2b709fed31a87f2717318b64859682d79fbe701a4b690c5b87e44`),
preserving non-normative status, provenance and verification limits. Added
[LUNA-FINDINGS-REVERIFICATION-20261227.md](LUNA-FINDINGS-REVERIFICATION-20261227.md)
with per-finding current status (fixed / remaining / contract ambiguity /
hypothesis) and reconstructed minimal probe evidence. No Luna finding was
turned into a new gate or mandatory checklist.

### Re-verified fixes
- **L5-F01 byte-only trivia reuse (defect):** reconstructed Python line
  continuation `x = 1 \` / `//old_name` → `//new_name`; pre-fix cached
  `RelationshipWorkspace` retained `old_name` while fresh extraction saw
  `new_name`. Removed `trivia_only_tail_change` and all call-site reuse
  (workspace active, compact index active, helper outline refresh). Recompute
  now goes through certified local patch/full extraction; regressions cover
  workspace snapshot equality and compact-index name replacement.
- **L5-F03 physical-range budget overshoot (defect):** two 8-token ranges with
  `max_tokens=8` consumed 16 tokens and returned ResourceExceeded after
  overshoot. Physical/virtual dispatch now passes remaining additive request
  limits across ranges; regression asserts `ResourceExceeded("max_tokens")`,
  aggregate `work.tokens <= max_tokens` and lossless coverage.
- **L4-F01 rejected index candidate revision (defect):** helper
  `context`/`sync` now emit `index_file_revision` only for accepted indexed
  state (null when rejected); protocol regression covers accepted→rejected
  sync. Extension treats absent revision as untracked; TS extension tests not
  run (node_modules absent).
- **L3-F01 retry short-circuit / coverage visibility (reported concern):**
  unchanged workspace source now rehydrates a missing relationship entry before
  returning `unchanged`; helper `stats.relationships` exposes relationship file
  count and `complete_for_indexed_inputs` separately from workspace coverage.
  Original 100-file × 25k-name capacity probe not rerun.
- **L1-O3 redundant symbol allocation (source observation):** `build_symbols`
  now selects Tiny/Compact/Wide fit before allocating the chosen tier vector
  instead of always building/discarding a full `WideDeclaration` vector.
- **Contract clarifications:** DESIGN/ARCHITECTURE now state caller-supplied
  parsed outlines are trusted-caller source/revision-bound artifacts without
  semantic validation, and helper `sync_paths` is a sequential bounded batch
  that may partially apply earlier paths before a later error/rejection.

### Re-verification outcomes not fixed here
- L2-F01 three supplied incremental/fresh diagnostic fixtures now match fresh
  status/diagnostics/tree; whole class not claimed eliminated (historical fuzz
  harness absent).
- L2-F02/L5-F02 pre-parsed source binding, L3-F02/L5-F04 batch partial
  publication, L2-O1 source-map boundary convention remain contract ambiguity
  documented rather than atomic/validated redesign.
- L4-O1 symlink check/use race remains source-confirmed risk (not reproduced).
- L1-O1/O2/O4/O5/O6/O7 architecture observations remain research inputs.

### Verification (targeted)
- `application_relationships` 13, `application_research_regressions` 12,
  `application_workspace` 13, `application_workspace_intelligence` 5,
  `core_research_regressions` 10, helper protocol 47 pass; fmt/clippy/
  architecture rules and canonical gate to recheck before/after commit.


## Checkpoint 26 — source-bound parsed-outline boundary (2026-12-27)

Addressing the repeated Luna L2-F02/L5-F02 ambiguity without breaking legacy
compatibility surfaces:
- Added shared `source_content_identity` + public `SourceBoundOutline` binding a
  `ParseResult` to exact source text identity and language. Added safe APIs
  `ApplicationRuntime::open_with_bound_outline`,
  `WorkspaceIndex::upsert_bound_parsed[_incremental]` and
  `RelationshipWorkspace::upsert_bound_parsed`; mismatches return explicit
  errors before document/index/snapshot mutation.
- Migrated helper document open and workspace index write paths to the bound
  boundary; legacy trusted-caller methods remain with documented precondition.
- Added `source_bound_outline_rejects_stale_supplied_artifacts` regression
  covering runtime/workspace/relationship rejection and successful valid use.
- Removed dead byte-trivia reuse branch in `RelationshipWorkspace` active path.

Verification: `application_research_regressions` 13, helper protocol 47 pass;
canonical `tools/check.sh` PASS on `0594362` (rustfmt, architecture rules, full
clippy matrix, default/analysis tests, application runtime/workspace/adapter/
mixed/serde suites, grammar-dev qualification 7 tests ~782s, package hygiene).

## Checkpoint 27 — Foundation probes and compact interned lexical checkpoints (2026-12-27)

### First-principles probes (temporary examples removed)
- **Pipeline cost (release, 2k functions JS/Python):** legacy outline parse
  1.60ms/0.72ms, Core full parse 8.49ms/9.17ms, relationship snapshot
  5.20ms/5.11ms, check_file 1.55ms/1.38ms, workspace index 1.89ms/1.17ms,
  runtime open+declarations 10.90ms/8.62ms. Duplicate legacy parse is a small
  CPU fraction, but relationship extraction is a larger consumer than parsing
  and knowledge duplication remains (runtime Core tree is unused by helper
  declaration/relationship consumers while legacy outline is separately parsed).
- **All-node structural interning (rejected):** a post-parse bottom-up
  canonicalization pass tested on 3k-function synthetic and 10 real Python
  fixtures. It reduced tree retained bytes 98–99% on highly repetitive
  synthetic code but only 16–30% on real Python files, while costing 0.7–0.9×
  the parse time (e.g. 3.15ms parse → +2.82ms pass on typing.py; 1.81ms →
  +1.41ms on dataclasses.py). Existing leaf interning already captures repeated
  single-token leaves; general interning adds CPU and cache complexity without
  enough real-code memory payoff. Not retained.
- **Workspace/relationship ownership (open direction):** synthetic 1k/10k-file
  indexing measured workspace retained bytes 0.20KB/file and relationship index
  0.28KB/file (~40/60 split), with duplicated file metadata, paths, name tables
  and synchronization responsibility. This is a candidate for a future shared
  workspace metadata/name layout experiment, not implemented here.
- **Lexical checkpoint representation (accepted):** normalized state arenas were
  found to be 99%+ duplicate bytes: synthetic JS 94k checkpoints had 414KB of
  state bytes but only 25 distinct states (122 unique bytes); real Python files
  had ~60–86 distinct states in 65–150KB state arenas. Dense checkpoints also
  stored 4×u32 (16B) per token boundary.

### Change
- `LexCheckpoint` is now 12 bytes (`horizon: u32`, interned `state_id: u32`,
  `diagnostic_marker: u32`). `LexDocument` keeps one refcounted `StateStore`
  with unique state payloads, a compact open-addressed hash table and a small
  hot cache; `state_bytes(index)` resolves checkpoint state bytes. `states` as
  a dense byte arena is removed.
- Fresh lexing, out-of-place incremental lex, in-place splice and prefix append
  all intern states and release replaced/truncated checkpoint references;
  state ids remain stable across edits and no state-arena offsets are shifted
  or copied. Algorithm state-copy/remap code is removed (~90 net fewer lines in
  lex_incremental/prefix/splice).
- `IncrementalSession::memory_stats`/`RuntimeStats` account compact checkpoint
  capacity plus the interned state table; ARCHITECTURE C2/C8 and DESIGN updated.

### Comparative measurement (release probe, baseline `c668a8d` vs current,
same probe; 41 fresh tokenizations, 61 alternating edits, host noisy)
- `typing.py` (136KB): estimated retained 1,623,035B → 1,404,279B (-13.5%);
  checkpoint+state 498,591B → 279,835B (-43.9%); fresh tokenization 1.10–1.23ms
  → 1.09–1.14ms; append/ident/insert edits ~0.036–0.049 / 0.024–0.028 /
  0.085–0.095ms both.
- synthetic JS 3k functions (200KB): estimated retained 6,406,979B → 5,625,339B
  (-12.2%); checkpoint+state 1,899,019B → 1,117,379B (-41.2%); fresh
  tokenization 2.88–4.16ms → 3.36–3.51ms (overlapping host noise); edits
  ~0.076–0.122ms append, 0.156–0.249ms ident, 0.165–0.269ms insert (no
  systematic edit latency regression observed).
- synthetic Python 3k functions (155KB): estimated retained 5,198,092B →
  4,523,836B (-13.0%); checkpoint+state 1,611,000B → 936,744B (-41.9%); fresh
  tokenization 2.97–3.59ms → 2.96–3.12ms.

### Verification (targeted)
- `core_incremental_lex` 15, `core_incremental_inplace` 2,
  `core_research_regressions` 10, `architecture_rules` 5, full
  `cargo test --features application -- --test-threads=1` pass; helper protocol
  47 pass; application clippy `-D warnings` pass; fmt applied. Canonical gate
  to run after commit.

### Canonical verification (checkpoint 27 source)
- `tools/check.sh` PASS on `b9a8ba2` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 670.99s, package
  hygiene). Grammar-dev stress test support was adapted to use
  `LexDocument::without_checkpoints` (`b9a8ba2`).

## Checkpoint 28 — Selective materialization probe: item-summary diagnostic session (2026-12-27)

### Motivation
The M31 receipts record helper 5 MiB general sync HWM 445,824 KiB and core/
application 5 MiB edit HWM ~253,000 KiB. Fresh measurement on the frozen
`.cache/m22-scale/large-5m/src/large.js` (5,242,607 bytes, 104,694 top-level
items) with current source shows the full-syntax `IncrementalSession` retains
133,808,708 logical bytes (tree 75,798,936; lex tokens 26,382,888; checkpoints
26,382,900; interned state table 1,377), open HWM 185,900 KiB, and median/p95
12.06/18.00 ms for 20 mid-file same-length identifier edits. The helper's
declaration/relationship/runtime snapshots never query this Core tree; it is
materialized solely to obtain full-syntax status/diagnostics and incremental
edit validation.

### Prototype (temporary example removed)
Implemented a self-contained research prototype that:
- retains source + incremental `LexDocument` + per-top-level-item summaries
  (`start_tok`, `end_tok`, status, diagnostics), dropping each item's green tree
  immediately after parsing;
- on edit, runs in-place incremental lexing, reuses unaffected prefix/suffix
  item summaries (shifting token indices/diagnostic spans), reparses only the
  fresh middle item range, and falls back to full item reparse on boundary
  uncertainty;
- compares resulting status/diagnostics with a fresh full `IncrementalSession`.

Release results (separate processes for HWM; same 20 alternating mid-file
identifier edits; parity true, 0 fallbacks):
- `summary-open`: 66,332 KiB HWM, 388.13 ms open, estimated retained 66,398,380B
  (source 5,242,607; tokens/checkpoints ~52.8MB; item summaries ~8.3MB; tree
  eliminated) vs base 185,900 KiB HWM, 417.70 ms, 133,808,708B.
- `summary-edit`: HWM 94,684 KiB, p50/p95 5.21/11.60 ms vs base HWM 185,608 KiB,
  p50/p95 12.06/18.00 ms. HWM growth during edits reflects temporary old/new
  item vectors; production would mutate/splice in place to lower the edit peak.
- Open parse recognition time is unchanged (full syntax must still be parsed for
  diagnostics); the win is retained memory and edit work from not retaining/
  rebuilding the full tree and root item vector.

### Decision / next step
Retain as a promising selective-materialization track (ARCHITECTURE §0
directions 1/11/14, Astra problem 3/H3). Production candidate: an engine
diagnostics-only item-summary session used adaptively for clean helper/workspace
documents (falling back to full `IncrementalSession` when recovery/opaque/
query needs require tree materialization), with transactional rollback,
cancellation/budget parity and lazy query materialization. Not productionized in
this checkpoint; temporary example removed.

## Checkpoint 29 — Production selective diagnostics session and helper integration (2026-12-27)

### Change
- Added public engine `DiagnosticSession` (`src/engine/session/diagnostic.rs` +
  `diagnostic/summary.rs`): for clean whole-document `FullSyntax` inputs it
  retains source, lossless lex tokens/compact checkpoints and top-level item
  token ranges (8 bytes/item) only; each parsed item green tree is dropped
  immediately. Edits run in-place incremental lexing, reuse unaffected prefix/
  suffix item ranges, reparse only the fresh middle range, and preserve
  transactional rollback/cancellation/resource-failure state. Recovered,
  diagnostic, opaque, mixed-region or non-FullSyntax documents fall back to full
  `IncrementalSession`. `DiagnosticSession::query` lazily materializes a
  temporary full session from committed source and releases it; snapshots expose
  diagnostics/opaque/source/work and memory stats report tree/lex/item-range
  components.
- Added `Engine::open_diagnostic_session` and
  `ApplicationRuntime::diagnostics_only(limits)`; runtime backend selection is
  explicit (`new` retains full trees, `diagnostics_only` uses summaries with
  full fallback and lazy query materialization). The Pi helper uses
  `diagnostics_only` for both profiles; snapshot/diagnostic/declaration/query
  contracts are unchanged (helper protocol 47 + process tests pass).
- Updated ARCHITECTURE (module map, C8, C11, C18) and DESIGN (engine interfaces,
  §3.1 runtime) with selective-materialization behavior/limits.

### Verification
- New `tests/core_diagnostic_session.rs` (7): clean snapshot/diagnostics parity
  with fresh `IncrementalSession` JS/Python, lazy query parity, edit parity
  through unclean fallback, malformed/opaque/plan fallback, cancellation and
  budget rollback, boundary edits, and 160/120-step randomized JS/Python edit
  streams matching fresh status/diagnostics/opaque. Application regression covers
  `diagnostics_only` declarations, queries, clean edit and recovery fallback.
- Full `cargo test --features application -- --test-threads=1`, clippy
  `-D warnings --all-targets`, fmt, architecture rules, helper protocol 47
  + process tests pass.

### Integrated measurement (release probes; host load ~3 with external `zg`,
single-run, not a formal gate; M31/M32 verdicts unchanged)
- Direct 5,242,607B `large-5m/src/large.js` (104,694 items), same mid-file
  identifier edit: `DiagnosticSession` retains 59,058,348B vs full
  `IncrementalSession` 133,808,708B (tree 75,798,936B eliminated); open
  261.6ms vs 237.5ms; clean edit 4.54ms vs 10.87ms; HWM via helper:
- Helper `--scale` literal-edit stream (20 same-length numeric literal edits):
  current HWM 178,996 KiB vs baseline `c668a8d` 298,800 KiB (-40.1%); p50
  18.51ms vs 21.50ms; p95 24.58ms vs 27.42ms; stats tree bytes 0 vs 75,798,936.
- Helper rename stream (20 same-length identifier edits at mid-file): current
  HWM 433,124 KiB vs baseline 555,340 KiB; both ~500ms p50 (532.5 vs 585.9ms).
  The latency is not from summary runtime: after removing application-level
  identifier reuse, `incremental_outline_parse` returns `None` for identifier
  renames, so scale `RelationshipIndex` falls back to full 5MiB relationship
  snapshot extraction. This is recorded as the next foundational track:
  language/frontend-owned reuse certification for outline/relationship updates,
  rather than reintroducing copied keyword rules in application code.

### Canonical verification (checkpoint 29 source)
- `tools/check.sh` PASS on `0fbd486` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 705.49s, package
  hygiene).

## Checkpoint 30 — Lexical snapshot tier and scale active reuse for declaration renames (2026-12-27)

### Problem / hypothesis
Checkpoint 29's integrated helper probe exposed ~500ms p95 on same-length
declaration renames because `RelationshipIndex::try_incremental_active` was
gated by the removed application-level identifier reuse certificate and then
fell into two full `RelationshipSnapshot` extractions (including semantic tables
never retained by the scale index). Hypothesis: split a lexical snapshot tier
(no semantic side tables), use it for scale change deltas, and validate patched
active declaration-name edits against the fresh parsed outline, which is the
same conservative pattern already used by bounded `RelationshipWorkspace`.

### Change
- Added internal `extract::lexical_snapshot` (`snapshot_impl` gains explicit
  `annotate_semantics` flag); it computes declarations, usages/evidence,
  imports, exports, bindings and coverage exactly as the full snapshot but skips
  semantic side-table construction. Full snapshots/checks are unchanged.
- `RelationshipIndex::upsert_active_parsed` changed-declaration fallback and
  active old-snapshot extraction use the lexical tier; after patching, the
  active snapshot updates its source fingerprint.
- `RelationshipIndex::try_incremental_active` permits a conservative
  declaration-name-only same-length non-newline edit (both old/new parsed
  diagnostics empty, exactly one contained declaration name, declaration count
  preserved) to attempt `patch_snapshot` without `incremental_outline_parse`;
  it accepts only if `declarations_match_parsed` and `parse_uncertain` parity
  pass, otherwise falls back to full lexical extraction. The existing
  `incremental_outline_parse` path remains for other certified shapes.
- Tests: unit parity test proves lexical vs full snapshot delta/declaration/
  import/export/coverage equality while semantic tables are absent; regression
  covers two consecutive scale-index declaration renames and compares remote
  name membership with fresh indexes. Full application suite (including
  `core_diagnostic_session`), clippy `-D warnings`, architecture rules and
  helper protocol 47 + process tests pass.

### Comparative measurement (release, single host/noisy; not a formal gate)
- Direct `large-5m` probe, baseline `0fbd486`/`c668a8d` vs current:
  full snapshot build 237ms → 202ms; active rename 1 539.8ms → 153.1ms (`old`
  lexical extraction + patch); active rename 2 506.7ms → 18.2ms (patched active
  snapshot reuse, ~28× faster); names/retained index bytes identical.
- Integrated helper `--scale` 20-rename stream on 5 MiB: p50 585.9ms → 80.8ms,
  p95 739.2ms → 87.3ms, max 823.4ms → 256.9ms; HWM 555,340 KiB → 217,300 KiB
  (-60.9%). First rename remains cold (~257ms); subsequent renames ~80ms include
  the mandatory fresh legacy outline parse (~40ms) and summary/runtime/index
  stages. Numeric-literal helper stream remains HWM 178,580 KiB, p50 22.5ms,
  p95 27.8ms.

### Canonical verification (checkpoint 30 source)
- `tools/check.sh` PASS on `a392826` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 648.93s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 31 — Language-parser-certified local declaration slice reuse (2026-12-27)

### Problem / hypothesis
After checkpoint 30, helper 5 MiB rename latency was ~80ms: ~37-40ms was a
full legacy `parse_outline` call after identifier reuse had been removed as
unsound. Naive Core-tree fact lowering was measured as worse: generic
`extract_syntax_facts` over `large-5m` added ~106ms (full parse+facts 325ms vs
core item parse 219ms; 157,041 facts / 104,694 declaration-like facts) versus
legacy parse ~42ms. Hypothesis: instead of copying keyword rules into
application code, reparse only the edited top-level declaration slice with the
language-owned legacy parser and certify that the resulting declaration block
has identical kind/range/signature/scope structure.

### Change
- `application::incremental_outline_parse` now handles same-length
  identifier-byte edits contained in one top-level declaration by calling
  `parse_outline` on the edited declaration's new source slice, rejecting
  diagnostics/documentation fragments, requiring the same block declaration
  count/contiguity and matching kind/range/signature/name-range and relative
  scope structure; it preserves outer documentation fragments and remaps slice
  scopes to global declaration indices. Unsupported shapes (non-identifier bytes,
  newline, nested/context mismatch, diagnostics, keyword changing structure)
  fall back to fresh full parsing. Numeric-literal and line-deletion paths remain.
- Added regressions for JS/Python/Rust/C declaration renames matching fresh
  parse equality, stale keyword-change assertions across JS/Rust/Python, and
  preserved existing malformed/keyword tests.

### Comparative measurement (release, noisy host; not a formal gate)
- Direct `large-5m` declaration rename: `incremental_outline_parse` 1.45–2.26ms
  (fresh equality true, 104,694 declarations) vs full `parse_outline` 37–40ms.
- Integrated helper `--scale` 5 MiB 20-rename stream: p50 80.8ms → 33.9ms,
  p95 87.3ms → 35.7ms, max 256.9ms → 185.8ms; HWM 217,300 → 221,364 KiB
  (active snapshot retained; still -60% vs checkpoint 29 baseline 555,340 KiB).
- Numeric-literal helper stream remains p50 19.3ms, p95 24.1ms, HWM 178,640 KiB.
- Correctness cost: 1.4–2.3ms slice reparse/clone per certified edit; full parse
  fallback unchanged for unsupported shapes.

### Verification (targeted)
- `application_research_regressions` 17 pass (including 4-language slice parity
  and keyword fallback), full `cargo test --features application --
  --test-threads=1`, application clippy `-D warnings`, architecture rules,
  helper protocol 47 + process tests pass. Canonical gate to rerun after commit.

### Canonical verification (checkpoint 31 source)
- `tools/check.sh` PASS on `b31f6c9` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 617.63s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 32 — Shared source ownership and 50k name/metadata representation probe (2026-12-27)

### Change
- Added shared-source APIs: `IncrementalSession::open_shared`,
  `DiagnosticSession::open_shared`, `Engine::open_session_shared` /
  `open_diagnostic_session_shared`, `ApplicationRuntime::open_shared` /
  `open_with_bound_outline_shared`, and `ApplicationRuntime::source(id,
  expected_revision)`. Session/runtime state keeps the caller's `Arc<str>`
  allocation instead of reallocating the source on open.
- Pi helper opens documents with the shared source and, after a committed edit,
  replaces its `DocumentState.source` with the runtime-owned source Arc; the
  temporary disk-read Arc is dropped after sync. This removes duplicated
  persistent source bytes/state between helper, index/relationship consumers
  and the summary/full runtime while keeping source identity and snapshot
  contracts unchanged.
- Tests: `core_diagnostic_session` shared Arc retention (8 tests),
  `application_research_regressions` shared-source runtime test for both full
  and diagnostics-only modes with revision/stale checks (18 tests), full
  application suite, clippy `-D warnings`, architecture rules, helper protocol
  47 + process tests pass.

### Comparative measurement (release, noisy host; not a formal gate)
- Helper `--scale` 5 MiB 20-rename stream: p50 33.9ms → 32.7ms, p95 35.7ms →
  38.3ms on this noisy-host run; HWM 221,364 KiB → 212,876 KiB (−8,488 KiB).
- Helper numeric-literal stream: HWM 178,640 KiB → 173,188 KiB (−5,452 KiB);
  p50 19.3 → 19.6ms; p95 24.1 → 22.9ms. Transient edit peak still includes the
  disk-read source plus the session's `Edit::apply` source allocation; only the
  persistent duplicate is eliminated. Outline-only languages still retain
  helper- and runtime-owned `ParseResult` copies (next legacy artifact ownership
  cleanup); Core summary mode never stores a runtime copy of the helper outline.

### 50k workspace/relationship name/metadata probe (frozen corpus-50k)
- Parsed 50,000 corpus files (3,827,252 declarations, max 120 names/file):
  declaration name bytes 35,415,402; 3,827,252 per-file distinct names; global
  distinct names 3,281,852 (3,281,732 occurring once; top repeated names occur
  4,546 times each). Sorted per-file front-coded estimate 12,181,747 bytes;
  global front-coded estimate 10,002,065 bytes. Thus simple global name
  interning removes only ~545k duplicate occurrences, while prefix/front-coded
  name storage could cut the raw name payload by ~23MB (before lookup/update
  overhead, restart indexes and CPU trade-offs). Shared file/path metadata
  between workspace/relationship indexes is only a few MB on this corpus;
  workspace declaration/name encoding and lazy/cold metadata are the larger
  representation levers. No production encoding change retained from this probe
  beyond the source ownership improvement.

### Canonical verification (checkpoint 32 source)
- `tools/check.sh` PASS on `d9e7f23` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 615.78s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 33 — Shared parsed outline artifact ownership for Outline backends (2026-12-27)

### Change
- `ApplicationRuntime` Outline backend now stores `Arc<ParseResult>` instead of
  cloning caller-supplied parsed outlines/edits. Added
  `open_with_bound_parsed_shared`, `apply_edit_with_parsed_shared`, and
  `outline_artifact` accessor; existing borrowed APIs keep compatibility by
  wrapping a clone. Pi helper open/edit paths now pass shared Arc parsed
  artifacts, avoiding one full `ParseResult` deep clone per open/edit for
  Outline-backed languages while preserving source-bound validation and
  revision semantics.
- Regression `outline_runtime_shares_parsed_artifacts_without_deep_clone`
  verifies `Arc::ptr_eq` across open and edit; helper protocol 47 + process
  tests, full application suite, clippy `-D warnings`, architecture rules pass.

### Comparative measurement (release, synthetic 5,000,044B Rust file, 111,112
items; helper `--scale` open + 10 rename syncs; noisy host, not formal gate)
- Before (checkpoint 32 helper): HWM 280,752 KiB, RSS 258,176 KiB, open
  226.22ms, edit p50 26.69ms.
- After (shared parsed artifact): HWM 268,808 KiB (−11,944 KiB), RSS 244,380 KiB
  (−13,796 KiB), open 220.74ms, edit p50 26.32ms. No behavioral output change
  observed; remaining memory is legacy outline/relationship/workspace working
  state rather than duplicated parsed artifact copies.

### Canonical verification (checkpoint 33 source)
- `tools/check.sh` PASS on `60091c4` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 702.13s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.


## Checkpoint 34 — Per-file front-coded workspace name prototype and comparative measurement (2026-12-27)

### Prototype (temporary probe removed; frozen corpus-50k)
- Tested a genuinely alternative workspace declaration representation on the
  frozen 50,000-file corpus (3,827,252 declarations, 35,415,402 raw declaration
  name bytes, max 120 names/file): declarations keep the compact 11-byte
  bit-packed record but store a per-file name id; each file's sorted distinct
  names are front-coded in 16-name restart blocks (1-byte prefix length +
  suffix bytes; per-name `u16` offsets; UTF-8-unsafe partial prefixes handled
  by decoding raw bytes and validating only the final reconstructed name).
  Names are resolved through a tag+ref bucket index (`1 << 18` buckets, 5 bytes
  per entry), with compact single-ownership path arena/hash table and no
  source storage. A counting global allocator measured live heap delta in
  separate processes; both indices parsed the same corpus and were compared on
  insert, lookup, update and retained-byte parity.
- Prototype outcome: **not retained in production**. It saved modest physical
  memory and built/updated faster, but direct random-access name slices
  disappeared and duplicate-heavy lookups regressed; production integration
  would also need adaptive raw-table fallback for files exceeding prototype
  offset/id limits, collision-group exactness, rename/incremental-table
  maintenance and new retained-byte accounting tests.

### Comparative results (release, noisy host, single-process parity + separate
single-mode live heap; not a formal gate)
- Block size sweep (16 / 8 / 4): front name table 17,907,439 / 19,792,244 /
  23,378,527 bytes (vs 35,415,402 raw name bytes). All modes produced
  **0 lookup mismatches** on 20,132 sampled lookups (17,382 distinct names:
  17,262 single-occurrence, 120 multi-occurrence), **0 update mismatches** on
  100 same-length rename upserts, and matched path/symbol ordering/truncation.
- Block 16 insert: current 3,789.3 ms vs proto 1,863.2 ms; update: current
  101.96 ms vs proto 6.40 ms (100 updates). Lookup: single-occurrence names
  current 17.28 ms vs proto 12.76 ms (proto faster); multi-occurrence names
  current 32.72 ms vs proto 118.32 ms (~3.6× slower); occurrence-weighted all
  lookups current 1,180.47 ms vs proto 3,742.50 ms. Block 4 kept single lookup
  faster (11.34 vs 15.20 ms) and reduced multi regression to ~2.7× (87.44 vs
  32.55 ms) at +5.47 MB name table cost.
- Actual live heap delta (`GlobalAlloc` counter, same baseline): current
  110,886,998 B (105.75 MiB); proto 102,282,227 B (97.54 MiB), saving
  8,604,771 B (7.76%). Per-bucket `Vec` growth slack dominated proto overhead;
  after `shrink_to_fit` live delta was 93,430,319 B (89.10 MiB) for block 16,
  saving 17,456,679 B (15.74%), and 98,901,407 B for block 4 (10.8%), at the
  cost of a temporary copy peak and higher RSS from allocator retention.
- Observation: current `IndexStats::retained_logical_bytes` reported
  164,877,332 B for the same index while live heap was 110,886,998 B because
  `name_arena` is charged 2× and name-index buckets are charged logically;
  accounting remains conservative, but physical memory comparisons should use
  the measured live heap. The larger frontier is not tighter encoding of the
  same declaration metadata, but eliminating or lazily deriving stored
  declaration/name/range state and sharing computation across capabilities.

## Checkpoint 35 — Compact source-span-derived active relationship snapshot (2026-12-27)

### Memory breakdown probe (frozen large-5m JavaScript, 5,242,607B, 104,694
declarations, 209,388 lexical usages; counting allocator, release probe)
- Persistent helper components measured independently: source Arc 5.00 MiB;
  legacy outline `ParseResult` 7.00 MiB; `DiagnosticSession` delta 51.32 MiB
  (stats retained 58.01 MB including source); `WorkspaceIndex` 5.54 MiB;
  `RelationshipIndex` compact name index 0.00 MiB (3 names, 312 logical bytes).
- First incremental rename in the scale `RelationshipIndex` previously retained
  a full `RelationshipSnapshot`: **35.12 MiB** (two 88-byte vertex vectors alone
  were 11.53 + 23.07 MB with capacity slack; only ~2 MB was string payload).
  That cache was also outside `RelationshipIndex::retained_bytes` accounting.
  Subsequent active rename patched in 8.9 ms versus 134–162 ms for full lexical
  re-extraction, so the cache itself is valuable; the representation was wrong.

### Change
- Added `ActiveSnapshot` for the scale `RelationshipIndex` active-document cache:
  declarations (kind/ranges/parent/member/exported/visibility), usages
  (range/target/enclosing/form/evidence/qualifier presence), bindings
  (name/range), import/export ranges, and coverage. Names are **not stored**:
  declaration/usage names are derived from exact source spans, and binding names
  are small boxed strings. Conversion consumes the full snapshot column by
  column (frees full declaration column before growing usage column) and
  validates source-span name derivation; failure drops the cache safely.
- `upsert_active_parsed` stores the compact snapshot after full active
  extraction (including initial open), so the first local edit no longer pays a
  full `RelationshipSnapshot` extraction/transient graph. Extracted the shared
  representation-neutral `TokenEditSnapshot` + generic `token_edit` so full and
  compact snapshots execute one edit-semantics implementation rather than
  duplicated patchers; compact snapshot falls back to full extraction for edits
  it does not own (e.g. line insert/delete).
- Added `tests/application_active_snapshot.rs` (JS + Python edit sequences:
  declaration rename, usage rename, second declaration rename, numeric literal,
  line deletion fallback) comparing scale compact update deltas and name
  membership against full `RelationshipWorkspace` + fresh `RelationshipIndex`.
  `application_relationships` 13, `application_relationship_scenarios` 6,
  `application_research_regressions` 19, `architecture_rules` 5, helper protocol
  47 + process tests, clippy `-D warnings` pass.

### Comparative measurement (release, noisy host, single runs; not a formal gate)
- Probe retained final state after open + rename: **102.89 → 75.11 MiB**
  (−27.78 MiB, −27.0%). Active snapshot retained: **35.12 → 7.35 MiB**
  (−27.78 MiB); first rename latency **134–162 ms → 8.7 ms**; edit transient
  peak delta **132.71 → 32.07 MiB** because no full snapshot extraction occurs on
  the local edit.
- Integrated helper `--scale` 5 MiB 20-rename stream: HWM **215,032 → 173,784
  KiB** (−41,248 KiB, −19.2%); RSS after stream **210,432 → 132,076 KiB**
  (−78,356 KiB, −37.2%); p50 **31.98 → 28.69 ms**; p95 **38.96 → 33.20 ms**;
  max (first-edit spike) **198.04 → 33.37 ms**.
- Integrated helper numeric-literal stream: HWM **172,548 → 173,660 KiB**
  (effectively unchanged/noise); RSS **112,800 → 122,596 KiB** (+9.8 MiB) because
  initial active open now retains the 7.35 MiB compact snapshot even when the
  stream only performs numeric literal edits; p50 19.94 → 20.65 ms (numeric fast
  path unchanged, host noise). Trade-off is explicit: rename/edit-heavy streams
  save 78 MiB RSS and 41 MiB HWM and remove the 198 ms first-edit spike, while
  literal-only streams retain the compact snapshot on open.
- Remaining open frontiers: full snapshot extraction transient still allocates
  ~129 MiB during initial open (compact column extraction directly would reduce
  that peak); `ActiveSnapshot` is not yet included in `retained_bytes` limit
  accounting; helper still allocates a transient Edit::apply runtime source
  distinct from the disk-read source; workspace/relationship source-span/name
  ownership remains a separate representation frontier.

### Canonical verification (checkpoint 35 source)
- `tools/check.sh` PASS on `348f6de` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 613.74s, package
  hygiene). First canonical run exposed the new test suite missing
  `#![cfg(feature = "application")]` under the default clippy matrix; fixed in
  `348f6de` before rerun. M32 remains OPEN; no product gates/historical verdicts
  changed.

## Checkpoint 36 — Direct compact active extraction and in-place usage merge (2026-12-27)

### Problem / hypothesis
- Checkpoint 35 left the first active open building a full `RelationshipSnapshot`
  and converting it. Hypothesis: direct compact extraction avoids the full
  vertex graph and the retained token stream, lowering the ~122 MiB initial
  relationship extraction peak.
- Instrumenting the extraction path showed a second duplication: analyzer
  `merge_site_usages` unconditionally allocated a fresh `Vec<RawUsage>` sized
  `main + site` and copied every main usage even when there were no site usages
  (314,082 raw usages on `large-5m`), doubling the raw usage buffer at peak.

### Change
- Added `extract::active_snapshot` direct extraction path used by
  `RelationshipIndex::upsert_active_parsed` when no pre-edit source is supplied
  (open/reopen): reuses the same declaration builder, lexical analyzer, shared
  `extract_usages` resolution loop and binding-evidence rules as full snapshots,
  but pushes compact usages/declarations/bindings directly and returns sorted
  remote-eligible names. The token stream is dropped immediately after analysis;
  raw usages are dropped before declaration conversion; compact usage capacity
  is shrunk before storage.
- Extracted the representation-neutral usage resolution loop into
  `extract/usages.rs` (shared by full and compact snapshots) and split binding
  scope index/containment helpers in `extract/finish.rs` so shadowing evidence
  is not duplicated. `Analysis::merge_site_usages` now returns the main vector
  unchanged when no site usages exist, otherwise inserts sorted site entries in
  place instead of copying the main usage buffer.
- Added internal parity unit test comparing direct compact extraction against
  full `lexical_snapshot` across JS/Python sources with imports, exports,
  classes, members, shadowed bindings and bounded/truncated limits (coverage,
  declarations, usages, bindings, imports/exports and remote-name set all
  match). Existing application/relationship, active-snapshot, helper and clippy
  checks pass.

### Comparative measurement (release, noisy host, single runs; not a formal gate)
- Probe on frozen `large-5m` JS: relationship initial retained **7.35 MiB
  unchanged**; initial extraction peak delta **122.12 → 95.92 MiB** (−26.2 MiB,
  −21.5%). Remaining 95.9 MiB peak is the lexical analyzer/token stream/raw
  usage graph itself (1,308,675 tokens, 314,082 raw usages). Runtime open peak
  remains 96.00 MiB and later edit peak 11.80 MiB; helper initial sync
  504.95 → 488.5 ms (host noise).
- Integrated helper `--scale` 5 MiB rename stream: HWM **173,548 → 146,548
  KiB** (−27,000 KiB, −15.6%); p50 29.48 → 29.97 ms, p95 34.40 → 32.94 ms, max
  36.05 → 34.15 ms; final RSS 132,008 → 138,188 KiB (+6.2 MiB allocator/free
  pattern retention, not retained live state).
- Integrated helper numeric-literal stream: HWM **173,780 → 146,964 KiB**
  (−26,816 KiB, −15.4%); p50 19.54 → 21.03 ms, p95 26.83 → 25.73 ms (numeric
  fast path unchanged, host noise); final RSS 122,684 → 128,348 KiB (+5.7 MiB).
- Observation: the next dominant transient is no longer snapshot construction;
  it is the relationship analyzer's per-file token stream + raw usage graph
  (and duplicate lexing versus the runtime diagnostic session). Streaming
  resolution or sharing core lexical output is the next foundational lever.

### Canonical verification (checkpoint 36 source)
- `tools/check.sh` PASS on `02d81b5` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 614.39s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 37 — Streaming raw relationship usages into the compact resolver (2026-12-27)

### Problem / finding
- Checkpoint 36 reduced logical allocated peak from 122→73 MiB after prealloc/merge
  work, but integrating the same changes did not lower process `VmHWM`: untouched
  `Vec` capacity slack is reserved virtual memory, not resident pages. On
  `large-5m`, the analyzer materializes 1,308,675 tokens and 314,082 raw usages
  (~32.7 MiB actual touched data) even though the compact active snapshot stores
  only 209,388 20-byte usages.
- Streaming raw usages directly into the shared resolver removes the raw usage
  buffer entirely for the active open path, while preserving exact ordering
  (including import site usages) and the existing full-snapshot semantics path.

### Change
- `extract::usages::UsageResolver` now exposes stateful `resolve(raw, limits,
  sink)`; `extract_usages` is a thin slice loop over the same resolver. Active
  extraction creates a resolver + compact sink before analysis and passes a raw
  usage consumer into `analyze`; the lexical analyzer emits each raw usage (and
  import site usages in source order) directly to that consumer instead of
  retaining a `Vec<RawUsage>`. Full snapshot/name-index extraction keeps using
  the contiguous Vec path (with capacity reservation from non-keyword identifier
  count and in-order site usage injection), preserving semantic passes and delta
  behavior.
- Tokenizer reserves a conservative `source.len()/8` token capacity to reduce
  reallocation churn. Parity unit test compares streaming compact extraction
  with full `lexical_snapshot` across JS/Python imports/exports/classes/bindings
  and truncated limits; application/relationship/active/helper suites pass.

### Comparative measurement (release, noisy host, single runs; not a formal gate)
- Probe on frozen `large-5m` JS: `rel_initial` logical peak delta **95.92 →
  51.45 MiB** (−44.47 MiB, −46.4%); process `VmHWM` **142,052 → 123,760 kB**
  (−18,292 kB, −12.9%); retained active snapshot unchanged at **7.35 MiB**;
  relationship extraction latency 123.9 → 113.9 ms. Probe `VmHWM` is the
  authoritative resident peak (`Counting` logical bytes over-count untouched
  capacity slack).
- Integrated helper literal-edit stream: HWM **146,900 → 121,828 kB** (−25,072
  kB, −17.1%); final RSS 128,184 → 121,576 kB (−6,608 kB, −5.2%); p50 19.00 →
  17.99 ms; p95 22.68 → 26.75 ms (single noisy host run; p95 not treated as
  signal).
- Integrated helper rename stream: HWM 146,848 → 144,720 kB (−2,128 kB, −1.4%)
  because initial-sync HWM is now **122,328 kB** (−24,608 kB) but repeated rename
  scale-check/edit allocator growth later reaches ~144.7 MB; final RSS 138,276 →
  144,720 kB (+6.4 MiB retention/fragmentation); p50 29.05 → 28.32 ms, p95
  33.32 → 31.00 ms, max 36.71 → 32.82 ms; initial sync ~477 ms unchanged (host
  noise). The edit-stream physical peak is now the exposed frontier (initial
  extraction peak no longer masks it).
- Remaining open frontiers: repeated-edit helper allocation peak/allocator
  retention; runtime DiagnosticSession duplicate lexing versus relationship
  analyzer (1.31M tokens per 5 MiB file); `ActiveSnapshot` retained_bytes
  accounting; transient `Edit::apply` runtime source.

### Canonical verification (checkpoint 37 source)
- `tools/check.sh` PASS on `8537fa1` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 611.61s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 38 — Adopt caller-owned replacement source Arcs on edit (2026-12-27)

### Problem / finding
- Helper `sync` already reads the edited file into an `Arc<str>` for workspace/
  relationship/runtime-open consumers, but every edit path still called
  `Edit::apply`, allocating a `String` and then copying it into a new `Arc<str>`
  inside the session (`IncrementalSession`/`DiagnosticSession`) or runtime
  Outline backend. That added two source-sized allocations/copies per edit and
  allocator churn across repeated edits; a repeated-edit core probe showed live
  heap stable (85.13 MiB) and core VmHWM stable (123.7 MB), so the residual
  helper edit-stream growth is allocator/helper-side churn rather than retained
  live state.

### Change
- Added allocation-free `Edit::matches_result` and `SourceError::SourceMismatch`.
  Sessions expose `apply_edit_with_source` / `apply_edit_with_source_cancellable`
  (with incremental session methods split into `session/source_edit.rs` to keep
  the architecture size budget), and `DiagnosticSession` summary/full fallback
  paths preserve the provided Arc (`fallback_full_edit` opens shared).
- `ApplicationRuntime` exposes `apply_edit_with_source_shared`; its internal
  edit path validates the provided source against the old source+edit, reuses
  the Arc for Core/CoreDiagnostics/Outline backends, and rejects mismatch
  atomically. `runtime_apply`/`open` wrappers were moved to `runtime/backend.rs`
  to keep `runtime.rs` within the 600-line budget.
- Pi helper sync now passes its disk-read source Arc and parsed outline into
  `apply_edit_with_source_shared`; the runtime-owned source returned after edit
  is the same allocation as the helper's local source Arc (no second runtime
  source allocation). Added engine/session and runtime pointer-equality/mismatch
  tests for both summary/full Core and Outline paths.

### Comparative measurement (release, noisy host, single runs; not a formal gate)
- Core repeated-edit probe: live heap stable 85.13 MiB and core `VmHWM`
  123,560 kB across 20 renames; runtime apply logical peak delta 11.80 → 10.00
  MiB after source adoption.
- Integrated helper `--scale` 5 MiB rename stream (A/B vs checkpoint 37):
  initial HWM 122,296 → 122,084 kB; edit1 HWM 126,236 → 122,084 kB; edit19 HWM
  **132,028 → 126,196 kB** (−5,832 kB, −4.4%); final RSS 132,028 → 126,196 kB
  (−5,832 kB). Residual repeated-edit HWM growth above initial is now ~4 MB
  (was ~10 MB).
- Integrated helper literal stream: HWM **124,872 → 122,140 kB** (−2,732 kB,
  −2.2%); RSS 124,872 → 116,032 kB (−8,840 kB, −7.1%); p50 19.92 → 18.28 ms,
  p95 25.21 → 22.18 ms, max 27.03 → 22.44 ms (single noisy host run).
- Remaining frontiers: helper edit-stream allocator retention (~4 MB above
  initial), duplicate runtime DiagnosticSession vs relationship analyzer lexing,
  `ActiveSnapshot` retained_bytes accounting, and workspace/relationship
  metadata ownership.

### Canonical verification (checkpoint 38 source)
- `tools/check.sh` PASS on `dc4cc38` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 622.15s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 39 — Account compact active snapshot in retained-byte limits (2026-12-27)

### Problem
- Checkpoint 35 introduced the compact active `ActiveSnapshot` (7.35 MiB live on
  `large-5m`) but it was outside `RelationshipIndex::retained_bytes` and
  `RelationshipLimits::max_retained_bytes`; passive `index_snapshot_parsed`
  replacement of the same path could also leave the old active cache retained
  until a later mismatch. This made the documented bounded-retained-state
  contract incomplete.

### Change
- Added `ActiveSnapshot::retained_bytes()` (struct + vector capacities + boxed
  binding name bytes) and made `RelationshipIndex::retained_bytes()` include the
  active path + compact snapshot estimate.
- Active snapshot installation/update now only retains the cache when
  `index retained bytes + active bytes <= max_retained_bytes`; otherwise the
  index/update still succeeds and the cache is dropped (safe full-extraction
  fallback on the next edit). Passive `index_snapshot_impl` clears a matching
  active cache after successful replacement.
- Added `compact_scale_index_accounts_active_snapshot_and_bounds_retention`:
  asserts active accounting exceeds passive index bytes, tight `max_retained_bytes`
  keeps the index valid at the limit while dropping active cache, passive
  replacement restores fresh passive accounting, and removal returns zero.

### Observation
- This changes only retained-state accounting/limit semantics, not actual helper
  heap layout: `large-5m` active snapshot remains ~7.35 MiB and helper scale
  limits (128 MiB) still retain it; newly reported retained bytes now include it.

### Canonical verification (checkpoint 39 source)
- `tools/check.sh` PASS on `7caf4a1` (rustfmt, architecture rules, full clippy
  feature matrix, default/analysis tests, application runtime/workspace/adapter/
  mixed/serde suites, grammar-dev qualification 7 tests 616.65s, package
  hygiene). M32 remains OPEN; no product gates/historical verdicts changed.

## Checkpoint 40 — Lazy/cold workspace declaration metadata prototype (2026-12-27)

### Prototype (temporary probe removed; frozen corpus-50k)
- Competing design for the remaining 110.9 MiB live `WorkspaceIndex` footprint:
  store only per-file sorted front-coded declaration names (17,907,439 B) plus a
  flat sorted `(name_hash u32, packed file_id<<16|name_id)` reference table and
  single-copy path/file metadata; **omit per-declaration ranges, signatures,
  kinds, scope indices and raw name arena entirely**. Lookup computes the query
  hash, binary-searches the hash range, exact-verifies the query by decoding the
  file's front-coded name table, sorts matching files by path, and lazily reads
  + `parse_outline`s candidate files through a root/source provider to return
  the requested declaration candidates; truncation is determined without
  parsing all matching files once the limit is reached.
- Parity checks against current `WorkspaceIndex` on corpus-50k (50,000 files,
  3,827,252 declarations): 43,042 sampled unqualified queries matched every
  candidate field and truncation flag (including 6,120 truncated common-name
  queries); 100 path-filtered queries also matched with 0 mismatches.

### Comparative measurement (release, counting allocator single-mode; noisy host)
- Current `WorkspaceIndex`: live heap delta **110,886,998 B (105.75 MiB)**;
  retained logical 164,877,332 B; insert 4,728.9 ms (both-mode 3,921.6 ms).
- Lazy prototype: live heap delta **57,884,455 B (55.20 MiB)**; reported
  57,884,399 B (names 17,907,439 + other 39,976,960); saving **53,002,543 B
  (47.8% of live; 50.5 MiB)**. Insert 470.8 ms + sort/finalize 63.7 ms (~9×
  faster than current index build because no compact symbol/name-index work).
- Lookup latency: current 1,607.40 ms vs lazy cold 12,043.70 ms for 43,042
  queries (~37 µs vs ~280 µs per query, ~7.5× slower) due to file read +
  `parse_outline` per matched file; a single cold query remains sub-millisecond.
  No parsed-file cache was used in this probe.

### Trade-off / decision
- Lazy/cold metadata is the first representation yielding a ~2× reduction in
  workspace live memory at 50k scale, but changes `WorkspaceIndex` from a
  self-contained in-memory snapshot to a source-backed query index: it requires
  a source provider/root, source-identity validation against disk staleness,
  reparse for qualified lookup/context/checks, and a sorted-ref update strategy
  (or rebuild) instead of current incremental index maintenance. Not integrated
  as a production replacement yet; retained as the leading scale-index research
  direction (potential helper-source-backed cold index with bounded parsed-file
  cache). No production code changed in this checkpoint.

### Verification
- Prototype parity and measurements completed on frozen corpus-50k; temporary
  probe removed from repository. Docs-only change; `git diff --check` checked.
  Canonical gate last PASS on `7caf4a1` (checkpoint 39); not rerun per AGENTS
  docs-only rule. M32 remains OPEN.

## Checkpoint 41 — Source-backed lazy workspace index prototype with cache and qualified lookup (2026-12-27)

### Prototype (temporary probe removed; frozen corpus-50k and synthetic fixture)
- Extended the lazy/cold workspace representation to a source-backed prototype:
  per-file front-coded sorted names + flat sorted `(name_hash, packed
  file_id<<16|name_id)` refs + source-content identity per file; no declaration
  ranges/signatures/kinds/scopes/raw names retained. Lookup exact-matches names
  from the compact name table, sorts candidate files by path, reads and validates
  each candidate source against the stored content identity, and lazily parses
  candidates (with a bounded LRU/FIFO parsed-file cache; prototype used a 4 MiB
  budget). Qualified lookup reuses the existing `WorkspaceIndex` qualified
  algorithm over a temporary index built from candidate files that contain the
  last query segment, preserving exact/suffix/bare-fallback semantics and path
  filters; malformed qualified syntaxes are rejected/represented as in the
  parsed-query contract.
- Synthetic fixture parity: qualified queries (`Box.shared`, `Other.shared`,
  `Widget.run`, missing qualifier bare fallback, path filters, etc.) matched
  `WorkspaceIndex` with 0 mismatches; mutating disk source caused lazy lookup to
  reject stale content; lazy upsert update restored lookup parity with a fresh
  current index. Corpus-50k parity: 43,042 sampled unqualified queries
  (6,120 truncated common-name results) and 100 path-filtered queries had 0
  mismatches; one corpus qualified query (`C2017.fn_0`) matched current
  candidates/truncation.

### Comparative measurement (release, counting allocator; noisy host)
- Corpus-50k (50,000 files, 3,827,252 declarations):
  - current `WorkspaceIndex` live heap delta **110,886,998 B (105.75 MiB)**;
    insert 3,678–4,457 ms.
  - lazy prototype live heap delta **56,520,903 B (53.90 MiB)** (names
    17,907,439 B; other 38,613,408 B), saving **54,366,095 B (~49% of current
    live; 51.84 MiB)**; insert 560–654 ms + finalize/shrink 62–66 ms (~6× faster
    build).
  - with 4 MiB parsed cache populated: reported total 60,066,135 B (57.28 MiB),
    cache bytes 3,545,288 B (625 cached files after warm query stream).
- Lookup latency for 43,042 queried names:
  - current 2,116.71 ms (~49 µs/query)
  - lazy cold 21,791.03 ms (~506 µs/query, ~10× slower)
  - lazy with 4 MiB parsed cache 10,905.96 ms (~253 µs/query; 232,137 hits /
    625 misses) — cache reuse cuts parse work, but every lookup still re-reads
    and content-hashes the source for source-identity validation, dominating
    warm latency.
- Corpus qualified query `C2017.fn_0` (common last segment across many files):
  224.42 ms lazy lookup (parsed thousands of last-segment candidate files to
  recover enclosing chains) vs current in-memory lookup; exact parity held.
- One-file same-length rename update: current incremental
  `upsert_parsed_incremental` 0.02 ms (`Some`) vs lazy ref-table rebuild
  263.31 ms (lazy prototype lacks incremental ref/index maintenance).

### Trade-off / decision
- Source-backed lazy metadata cuts retained workspace memory by ~49% (about
  50 MiB live at 50k) and is faster to build, with exact unqualified/qualified
  parity on tested samples/fixtures and explicit stale-content rejection.
- Remaining blockers to productionization: content-identity validation per
  lookup is expensive on warm paths (helper metadata/stamp or cached-source
  validation needed); qualified lookup must avoid reparsing every file matching
  a common last segment (qualified-chain index or retained chain metadata);
  lazy updates need an incremental ref/name-index structure rather than a full
  ref rebuild; and API needs source-provider/root ownership. Retained as the
  main scale-index research direction; not integrated in this checkpoint (no
  production code changed).

### Verification
- Prototype parity/measurements on frozen corpus-50k + synthetic fixture;
  temporary probe removed from repository. Docs-only change; `git diff --check`
  checked. Canonical gate last PASS on `7caf4a1` (checkpoint 39); not rerun per
  AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 42 — Source-backed lazy workspace prototype with stamp cache, qualified-chain index and merge updates (2026-12-27)

### Prototype (temporary probe removed; frozen corpus-50k, large-5m, synthetic fixture)
- Extended the lazy workspace prototype with the blockers identified in
  checkpoint 41:
  - Per-file source-content identity plus bounded source+parsed cache validated
    by filesystem `(len, modified)` stamps on warm hits; metadata changes or
    cache misses still read the file and verify full content identity before
    parsing. Cache budget is configurable (8 MiB in tests).
  - Compact qualified-chain index (`QualRef { hash(u64), file_id<<16|name_id }`)
    for every enclosing-chain suffix of nested declarations, avoiding reparsing
    all files sharing a common last segment; qualified lookup resolves chain
    suffix entries directly, verifies chains from only candidate files, and
    falls back to exact last-segment lookup (bare fallback) when no qualified
    match exists.
  - Incremental ref updates for already-finalized indexes: remove the changed
    file's narrow/wide/qualified refs and merge sorted new refs instead of
    rebuilding hashes for every file.
- Fixture parity: qualified/unqualified/path-filter queries matched
  `WorkspaceIndex` (0 mismatches), stale disk content was rejected
  (`stale source`), and lazy upsert update restored parity with a fresh index.

### Comparative measurement (release, noisy host)
- Corpus-50k (50,000 files, 3,827,252 declarations):
  - current `WorkspaceIndex` live heap **110,886,998 B (105.75 MiB)**; insert
    ~3.0–5.8 s.
  - lazy prototype with qualified-chain index live heap **65,249,223 B
    (62.23 MiB)** (names 17,907,439 B; rest 47,341,728 B), saving
    **45,637,775 B (~41% of current live; 43.52 MiB)**; insert ~0.44–1.44 s +
    finalize/shrink ~0.07–0.12 s.
  - with 8 MiB cache populated: reported total **73,636,896 B (70.22 MiB)**,
    cache bytes 8,387,729 B (hits 230,406 / misses 2,356 / evictions 1,838).
  - parity: 43,042 sampled unqualified queries **0 mismatches** (6,120
    truncated), 100 path-filtered queries **0 mismatches**; corpus qualified
    query `C2017.fn_0` parity true, now **0.04–0.05 ms** (down from 224 ms with
    temporary candidate reparse) thanks to the qualified-chain index.
  - latency: current 1.9–3.3 s vs lazy cold 12.2–18.8 s vs lazy warm (8 MiB
    cache) 7.0–12.1 s for 43,042 queries; warm cache reduces parse work and
    skips read+content-hash on stamp hits, but duplicate/truncated queries still
    load many files and per-query metadata checks remain slower than in-memory
    lookup.
  - one-file same-length rename update: current incremental
    `upsert_parsed_incremental` 0.01–0.04 ms (`Some`) vs lazy sorted ref-merge
    update 20–30 ms (prototype has no compact mutable name-index table).
- large-5m (single 5,242,607 B JS document, 104,694 declarations; adaptive u32
  name offsets + wide refs needed above 65,535 names/file):
  - current live **5,814,037 B (5.54 MiB)** vs lazy **1,926,138 B (1.84 MiB)**,
    saving 3,887,899 B (66.9%); insert 78.3 ms vs 28.3 ms; 53 sampled exact
    lookups 0 mismatches.
  - lazy lookup cold 3,633 ms / warm 3,543 ms for 53 queries because the single
    file's source+parsed entry exceeds the 8 MiB cache budget, so every query
    reparses the 5 MiB file; update current full `upsert_parsed` 119.9 ms vs
    lazy ref merge 20.1 ms.

### Decision / open blockers
- Qualified-chain indexing removed the last-segment reparse cliff
  (224 ms → ~0.05 ms corpus query), stamp cache validation avoids content-hash
  work on warm hits, and adaptive wide refs/u32 offsets cover 5 MiB files.
- Still not production-integrated: lazy warm lookup remains several times slower
  than in-memory lookup for duplicate-heavy queries; single huge files need a
  cache budget larger than the savings or an eager fallback; lazy update is
  ~20–30 ms versus 0.01 ms current incremental patch; and source-backed API
  needs provider/root/freshness contract. Helper/scale integration should be a
  deliberate source-backed mode (or hybrid: eager for hot/large files, lazy for
  cold many-file bulk index) rather than replacing self-contained WorkspaceIndex.

### Verification
- Prototype parity/measurements on corpus-50k, large-5m and synthetic fixture;
  temporary probe removed from repository. Docs-only change; `git diff --check`
  checked. Canonical gate last PASS on `7caf4a1` (checkpoint 39); not rerun per
  AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 43 — Production source-backed helper scale index integration (2026-12-27)

### Change
- Promoted the checkpoint-42 lazy prototype into library API
  `SourceBackedWorkspaceIndex` (`src/application/workspace/lazy.rs` with
  `names`, `lookup`, `api`, `update` submodules), preserving the
  `WorkspaceIndex` update/query/context/coverage surface:
  - `WorkspaceSourceProvider` abstraction (stamp + read) and
    `FileSystemSourceProvider`; helper scale supplies a validated provider
    rejecting symlinks/excluded paths/root escapes and bounding reads.
  - Front-coded per-file names, narrow/wide name refs, qualified-chain suffix
    hashes, sort-on-first-lookup, and bounded pending ref/qualified-ref deltas
    with dirty-file compaction so single-file edits avoid whole-index rewrites.
  - Bounded source+parsed cache (helper scale: 16 MiB) with stamp-validated warm
    hits and full content-identity verification on reads/misses; `context`
    reuses the validated cached parse when available and otherwise materializes
    from supplied source with canonical field checks.
  - `WorkspaceIndex`-compatible `IndexOutcome`/`IndexRejection` coverage,
    `unindexed_files`, `registered_paths`, `file_revision`, `stats`, `clear`,
    bound parsed/incremental entry points and stale-source rejection.
- Helper `Service::new_scaled` now uses `WorkspaceIndexStore::Lazy`; default
  bounded helper mode remains eager `WorkspaceIndex`. Production helper scale
  tests (all 47 protocol tests, including rejection/coverage/freshness/context)
  pass unchanged; new `tests/application_workspace_lazy.rs` checks lookup,
  qualification, path-filter, context and update/stale parity with eager
  `WorkspaceIndex`.

### Integrated helper measurement vs eager helper binary (release, noisy host)
- Corpus-50k (50,000 files, 3,827,252 declarations), 303 sampled searches +
  qualified/bare-fallback/missing queries, same protocol scripts and source:
  - eager helper: registration **22,471 ms**, queries **163.4 ms** (539 us avg),
    sync single-file edit **0.85 ms**, VmHWM/RSS **126,396 / 126,396 KiB**,
    workspace retained logical **164,877,332 B**.
  - lazy source-backed helper: registration **17,689 ms**, queries **289.0 ms**
    (954 us avg), sync **0.93 ms**, VmHWM/RSS **86,324 / 86,324 KiB**,
    workspace retained logical **94,977,775 B** (cache starts empty at stats).
  - parity: **303/303 query results identical** (candidates, ranges,
    signatures, scopes, revisions, qualification/truncation/coverage), including
    `C4.fn_0`, `C4.missing`; memory saved **40,072 KiB RSS (~31.7%)**.
    Registration is slightly faster than eager; cold query latency is ~1.8x
    eager but sub-millisecond average on this sample; one edit is near eager.
- large-5m (single 5,242,607 B JS file, 104,694 declarations), 55 searches cold
  then warm + sync edit:
  - eager helper: query passes **547 / 598 / 585 ms** (~10.6–10.9 ms/query);
    register **419 ms**; sync **997 ms**; HWM/RSS after sync **128,240 /
    126,156 KiB**; workspace logical **5,295,066 B**.
  - lazy helper: query passes **688 / 598 / 605 ms** after `context` reuses the
    validated cached parse (before that fix query passes were ~4.8–5.1 s
    because context reparsed the 5 MiB file per candidate); register **359 ms**;
    sync **876 ms**; measured HWM **138,220 KiB** at that post-sync point while
    the HWM edit script observed **128,776 KiB** vs eager **131,924 KiB**
    (~3.1 MiB lower); workspace logical **14,509,115 B** including ~12.6 MiB
    source+parsed cache. Parity **55/55** on all three query passes.
  - Takeaway: lazy wins bulk cold workspace memory and is competitive for
    updates/registration, but duplicate-heavy cold queries and repeated context
    on uncached large files remain the cost; the bounded cache + context cache
    reuse makes hot large-file lookups parity-level while still retaining
    source-backed semantics.

### Decision
- Keep eager `WorkspaceIndex` for default/bounded workspace use; helper
  `--scale` now uses source-backed lazy indexing with validated provider,
  16 MiB cache, qualified-chain indexing, pending delta refs and context cache
  reuse. This removes 3.8M eager declaration records from resident memory for
  cold scale workspaces while preserving the public semantics tested by the
  helper protocol suite.

### Verification
- `cargo test --features application --test application_workspace_lazy -- --test-threads=1` PASS.
- `cargo test --manifest-path integrations/pi-helper/Cargo.toml --test protocol -- --test-threads=1` PASS (47/47).
- Release helper rebuilt and measured as above. Canonical `tools/check.sh`
  PASS after final code/docs edits (rustfmt, architecture rules, clippy matrix
  through application-serde, default/analysis/application tests, grammar-dev
  qualification 939.28s, package-list hygiene). M32 remains OPEN.

## Checkpoint 44 — Duplicate lexical ownership experiment: Core tokens vs relationship token stream (2026-12-27)

### Problem / hypothesis
- The helper/runtime pipeline lexes JS/TS/Python twice per file revision:
  `DiagnosticSession` (engine frontends) builds lossless Core tokens for
  diagnostics/parsing, while `relationship` owns a separate lightweight scanner
  producing coarse `TokenStream` tokens for declaration/usage/import/flow
  analysis. Hypothesis: eliminate that duplicated language knowledge/compute by
  projecting existing Core lexical output into the relationship token stream,
  and potentially share runtime-owned tokens instead of scanning again.

### Prototypes (temporary, removed)
- **A — Core `Frontend::tokenize` projection**: map `LosslessToken` plus
  `LanguageSpec::token_kinds` names to relationship `TokenKind` (ident/keyword →
  Ident, number → Number, string/template/regex/jsx → String, punct → Punct with
  legacy pair normalization, JS private `#name` split to `#`+`name`, line-break
  flags accumulated from skipped trivia) for JS/TS/Python.
- **B — canonical `engine::js_lex::Scanner` projection**: consume the existing
  canonical JS/TS lexer directly (`LexemeKind`/spans/line-break flags) instead of
  the duplicated relationship JS scanner; same normalization.
- Both prototypes were compared against the existing relationship scanner and
  full relationship snapshots over 13,714 JS/TS/Python files
  (fixtures + frozen corpus-50k), plus release timing and helper HWM runs.

### Parity results (13,714 files)
- Raw Core projection token streams differed on 59/13,714 files (408 issues);
  after legacy punct-pair and private-identifier normalization, 26/13,714 files
  (155 issues) still differed. Remaining differences were real lexical-edge
  classes, not storage details:
  - JS regex with escaped slash and regex-vs-division lookahead (scanner had
    mis-tokenized regex bodies as punctuation/identifiers).
  - JS nested template literals (`\`outer ${\`inner ${x}\`} end\``): Core spans
    the complete outer template; scanner stops at the inner backtick and emits
    spurious `$`/`inner` etc.
  - JS JSX elements: Core emits one opaque JSX token; scanner emits tag/attribute
    identifiers. Core projection therefore **dropped existing usages** such as
    `Widget`/attribute names in `<Widget label="x" />` (regression for JSX
    cross-file candidates).
  - Python f-strings with nested same-quote strings (scanner accidentally emits
    identifiers from interpolation; Core spans whole string; both miss simple
    f-string interpolation), Python line-continuation backslash differences
    (e.g. changed `decode` usage form `Call`→`QualifiedCall` in
    `async-io/server.py`), and `::`-vs-`:` tokenization.
- Full relationship snapshot parity: **17/13,714 snapshots differed** (JS regex/
  nested-template spurious usages removed, JSX usages lost, Python f-string/
  line-continuation fact/evidence changes). Existing application relationship
  tests (14+6) and helper protocol tests still passed with the Core projection,
  but the unqualified snapshot semantic changes mean a direct swap is not a
  behavior-preserving refactor.

### Comparative cost (release, noisy host, single runs; not a formal gate)
- large-5m JS (5,242,607 B, 104,694 declarations):
  - Core `Frontend::tokenize` 54.3–65.9 ms; `tokenize_document` 131.6–152.4 ms.
  - relationship snapshot with existing scanner **119.55 ms**.
  - prototype A (independent Core tokenize + projection + analysis)
    **168.50–177.21 ms** (+41–48%); prototype B (`js_lex` direct projection)
    **124.70–136.08 ms** (+4–14%). Projection still must allocate the coarse
    `Vec<Token>`; trivial tokenization is small relative to ~100+ ms analysis
    (inferred scanner tokenization ~5–6 ms).
  - Python fixture (94,478 B): scanner 5.53 ms vs Core projection 5.83–5.85 ms.
- Integrated helper `--scale` 5m initial sync (same lazy-index baseline binary
  from checkpoint 43):
  - baseline: initial sync 761.47 ms, VmHWM after initial 121,776 KiB.
  - Core projection helper: initial sync 773.38 ms, VmHWM **124,096 KiB**
    (+2,320 KiB, +1.9%) because independent Core `tokenize` transiently
    duplicates the runtime's token allocation; edit-0 HWM same 124,096 KiB,
    edit-19 HWM 128,856 vs 128,768 KiB.
- Sharing runtime session tokens instead of independently tokenizing could
  remove the duplicate 54–66 ms Core lex pass only if runtime exposes borrowed
  tokens; projection still allocates the coarse token vector, the edit path is
  currently parallelized with runtime apply (serialization cost), and the
  semantic JSX/regex/template/f-string differences remain.

### Decision / next direction
- Not integrated: keep the relationship scanner for now; direct Core/js_lex
  token projection trades duplicate language rules for slower standalone
  extraction, added transient memory, and unqualified fact changes (including
  JSX usage regressions).
- Foundational requirement identified: a **language-owned relationship
  lexical projection contract** — coarse token categories plus explicit embedded
  regions/expressions (template `${}`, JSX expressions/tags, Python f-string
  interpolation) — with one canonical lexical document per source revision
  exposed by the runtime session and consumed by both parser and relationship
  analyzers. Qualification must freeze snapshot parity or explicitly approve
  lexical corrections (escaped-slash regex, nested templates) and define JSX/
  interpolation usage semantics before sharing computation.

### Verification
- Prototype changes reverted; working tree has only this research log change.
- `cargo test --features application --test application_relationships --test application_relationship_scenarios -- --test-threads=1` PASS (14 + 6).
- `cargo test --manifest-path integrations/pi-helper/Cargo.toml --test protocol -- --test-threads=1` PASS (47/47).
- `git diff --check` PASS. Canonical `tools/check.sh` last PASS on `65a17cb`
  (checkpoint 43); not rerun per AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 45 — Allocation-free incremental outline validation removes helper edit-stream growth (2026-12-27)

### Problem / finding
- Repeated same-length identifier edits in helper `--scale` on frozen large-5m
  still grew VmHWM/RSS from initial 121,756 KiB to 128,788 KiB after 20 syncs
  even though checkpoint 38 established live heap was stable. Profiling the edit
  path found a duplicated full artifact materialization inside
  `RelationshipIndex::try_incremental_active`: every edit called
  `incremental_outline_parse(...)` solely to check whether the supplied `parsed`
  outline equaled the conservative incremental result. For a local declaration
  rename the helper's `incremental_outline_parse` already parsed the changed
  declaration slice; the relationship check then reparsed that slice and
  allocated a second full `ParseResult` (104,694 declarations cloned, ~5.9 MiB)
  to compare equality, then dropped it. That repeated per-edit transient clone
  drove allocator heap retention/HWM growth without changing live retained
  state.

### Change
- Added `incremental_outline_matches(language, before_source, before, edit,
  after_source, after) -> bool` which verifies equality with the conservative
  incremental outline result without materializing a full `ParseResult`:
  - extracted shared `local_declaration_slice_replacement` and
    `numeric_literal_edit_preserved` helpers from the parse path;
  - local declaration slice matches compare prefix/block/suffix declarations
    directly against `after` (block replacement is small; no full declarations
    Vec clone);
  - numeric-literal matches compare `after == before`;
  - insertion/deletion retain deterministic behavior (deletion still uses the
    existing parser result).
- `RelationshipIndex::try_incremental_active` now uses
  `incremental_outline_matches`; `incremental_outline_parse` public behavior is
  unchanged. Added unit test comparing both APIs across JS/Python rename,
  numeric-literal, delete, insert and mismatched-shape edits.

### Integrated measurement (release helper, same lazy-index baseline from
checkpoint 43; noisy host, single runs; not a formal gate)
- 20 alternating same-length renames near mid-file in frozen large-5m JS:
  - baseline (helper c43): initial HWM 121,756 KiB, edit-0 121,756, edit-1
    121,756, edit-19 HWM/RSS **128,788 KiB**; p50 55.90 ms, p95 61.79 ms,
    max 65.94 ms.
  - allocation-free validation (helper c45): initial HWM 122,084 KiB, edit-0
    122,084, edit-1 122,084, edit-19 HWM **122,084 KiB** (flat across all 20
    edits; **−6,704 KiB / −5.2%** HWM vs baseline), RSS at end **121,700 KiB**
    (−7,088 KiB); p50 **51.82 ms** (−7.3%), p95 65.39 ms (one 84.6 ms host
    outlier; single-run noisy), max 84.62 ms.
- 20 numeric-literal edits: p50 45.65 → **42.79 ms** (−6.3%); final RSS
  117,512 → **110,496 KiB** (−7,016 KiB); HWM 121,740 → 122,480 KiB (+740 KiB,
  within single-run noise; both already near initial baseline).

### Decision
- Integrated. Validating incremental outline equality no longer allocates a
  second full declaration set per rename/edit; repeated-edit HWM now stays at
  the initial-sync level for the 5 MiB rename stream. Remaining research
  frontiers: language-owned relationship lexical projection/shared runtime
  lexical document (checkpoint 44 open direction), workspace/relationship
  metadata ownership, and source-backed index freshness/update policy.

### Verification
- `cargo test --features application --test application_relationships --test
  application_relationship_scenarios --test application_research_regressions
  -- --test-threads=1` PASS (14 + 6 + 20).
- `cargo test --manifest-path integrations/pi-helper/Cargo.toml --test protocol
  -- --test-threads=1` PASS (47/47).
- Unit test `application::incremental::tests` PASS.
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, grammar-dev
  qualification 7 tests in 176.38s release + 22.10s compile vs 912.07s debug in
  the prior run, package-list hygiene). Tooling update also added
  `tools/check-quick.sh` / `tools/check.sh --quick` (nextest focused gate) and
  documented it in `AGENTS.md`; quick-gate smoke run PASS (14 tests in 0.057s).
  M32 remains OPEN.

## Checkpoint 46 — Canonical SourceIdentity/VerifiedSource ownership and one hash per helper revision (2026-12-27)

### Problem / finding
- `application::types::source_content_identity` and
  `relationship::types::content_fingerprint` implemented the same 64-bit
  mixing hash twice (one packed with length into u128, one raw u64 for compact
  relationship caches). A release probe on frozen large-5m measured
  `WorkspaceIndex::source_identity` at **1.574 ms p50** (min 1.567, max 1.813)
  per full 5,242,607 B scan. One helper `sync` nonetheless hashed the same new
  source several times across workspace `source_matches`/bound verification/
  upsert, relationship active entry/patches/storage replacement, and helper
  provenance, plus recomputed the old revision identity in the relationship
  active path. Scale `ActiveSnapshot` also mixed public FNV-1a and internal
  content fingerprints.

### Change
- Added `application::source_identity::{SourceIdentity, VerifiedSource}` as
  the single owner of source-content identity (`len` + 64-bit mixing hash;
  `fingerprint()` exposes u64, `as_u128()` preserves the legacy packed layout,
  `VerifiedSource::new` computes once for a borrowed revision).
- `SourceBoundOutline` now stores `SourceIdentity`; added
  `from_verified`/`matches_verified` while preserving `new`/`matches` wrappers.
- Workspace `WorkspaceIndex` and `SourceBackedWorkspaceIndex` expose
  `source_matches_verified`, `upsert_verified`, `upsert_parsed_verified`,
  `upsert_bound_parsed_verified` and
  `upsert_bound_parsed_incremental_verified`; incremental update accepts the
  already-computed after-identity instead of hashing the new source repeatedly.
- Scale `RelationshipIndex` exposes `matches_source_verified`,
  `index_snapshot[_parsed]_verified`, and `upsert_active_parsed_verified`
  (with optional `before_identity` provenance hint); `storage::replace_file`
  takes the fingerprint via `StoredMetadata`, active extraction/snapshot use
  the same `SourceIdentity.fingerprint`, and the duplicate
  `content_fingerprint` implementation was deleted. Numeric fast-path active
  snapshots now refresh `source_fingerprint` consistently.
- Helper entries (`context`, `outline`, `sync`, `sync_index_path`, verify_index/
  search refresh) compute `VerifiedSource` once per loaded source and pass it
  through workspace index, relationship update/index, `ApplicationRuntime`
  bound open (removed tautological double hash in
  `open_with_bound_parsed_shared`) and `SourceEvidence` (now stores
  `SourceIdentity`); the previous revision identity is reused as the
  relationship active cache hint instead of rehashing old source.
- Canonical docs updated (ARCHITECTURE/DESIGN source-identity ownership).

### Integrated measurement (release helper, same frozen large-5m; noisy host,
single runs; not a formal gate)
- 20 alternating same-length rename edits (two A/B runs vs checkpoint 45 helper):
  - run 1: p50 **45.26 → 38.03 ms** (−16.0%), p95 **50.14 → 42.65 ms**;
  - run 2: p50 **48.04 → 28.31 ms** (−41.1%), p95 **70.48 → 30.93 ms**, max
    **75.65 → 31.47 ms**; VmHWM 120,648 → 121,980 KiB (+1.3 MiB layout/allocator
    noise; RSS similar 120,284 → 121,720 KiB).
- 20 numeric-literal edits: p50 **29.90 → 25.80 ms** (−13.7%), p95
  **42.80 → 34.19 ms**, max **44.89 → 34.31 ms**; HWM 120,696 → 122,028 KiB,
  RSS 109,108 → 110,444 KiB (within noise).
- HWM edit script initial sync **564.2 → 536.35 ms** (−4.9%); HWM 120,792 →
  122,452 KiB (noise; edit HWM remained flat for both).
- Corpus-50k regression: 303/303 sampled search payloads identical to the
  checkpoint-43 lazy baseline (0 mismatches), query pass 228.6 ms, HWM 86,300 KiB;
  registration single-run 29.4 s vs historical ~17.7–22 s (host-load/noise
  caveat, not treated as signal).

### Verification (pending canonical gate)
- `tools/check.sh --quick --features application` PASS (189 tests via nextest,
  including 2 new `source_identity` unit tests; clippy default/application;
  architecture rules).
- Helper protocol suite 47/47 PASS.
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 108.63s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 47 — Single verified source read/hash per search candidate and verified context (2026-12-27)

### Problem / finding
- Helper `search` loaded each candidate source from disk twice: once in the
  freshness/identity loop (`load_source` + `VerifiedSource::new` +
  `source_matches_verified`) and again in the response-building loop
  (`load_source` + `WorkspaceIndex::context`, which re-hashed source for its
  identity check). On large-5m each candidate query read and hashed 5 MiB at
  least twice even when the index was fresh; lazy context also revalidated
  identity against the supplied source separately.

### Sub-experiment rejected (not retained)
- Tried reordering helper `context`/`outline` to run `update_document` before
  workspace/relationship indexing (skipping relationship `index_snapshot`'s
  remote-name extraction on fresh open). Large-5m fresh `context` improved only
  575.7 → 556.3 ms while `outline` regressed/noised 550.3 → 583.8 ms and
  VmHWM increased 119.7 → 122.3 MiB due allocator ordering; reverted.

### Change
- Added `WorkspaceIndex::context_verified` and
  `SourceBackedWorkspaceIndex::context_verified` accepting `VerifiedSource`;
  existing `context(&str)` wrappers construct `VerifiedSource` once and delegate.
  Both verify stored source identity from the already-computed identity and
  avoid rehashing.
- Helper `WorkspaceIndexStore::context_verified` delegates to either index.
- Helper `search` now performs freshness validation, stale retry and response
  context construction in a single candidate loop: one `load_source` and one
  `VerifiedSource::new` per candidate are reused for `source_matches_verified`
  and `context_verified`; stale candidates still trigger the existing bounded
  retry, and response item fields/ordering are unchanged.

### Integrated measurement (release helper, noisy host, single runs; not formal gate)
- large-5m (5,242,607 B), 55 search queries per pass, 3 passes:
  - baseline c46: query passes **348.1 / 324.0 / 432.5 ms**; HWM 88,556 KiB.
  - c47: **344.7 / 271.9 / 263.2 ms** (cold pass parity ~same; warm passes
    −16% and −39%); HWM 89,916 KiB (+1.3 MiB noise); parity **55/55 × 3 passes,
    0 mismatches**.
  - post-query sync 448.9 → 441.5 ms (noise), renamed candidate lookup 1/1.
- Corpus-50k, 303 sampled searches:
  - query pass **228.6 → 188.86 ms** (−17.4%); HWM 86,300 → 86,364 KiB;
  - payload parity vs checkpoint-43 lazy baseline **303/303, 0 mismatches**;
    single-run registration 23.3 s (host-noise caveat).

### Verification (pending canonical gate)
- `tools/check.sh --quick --features application` PASS (189 nextest tests,
  clippy default/application, architecture rules).
- Helper protocol PASS 47/47.
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 87.98s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 48 — Language-owned relationship lexical projection prototype with embedded expression spans (2026-12-27)

### Prototype (temporary engine module + adapter, removed after measurement)
- Added a temporary engine-owned coarse projection contract (`ProjectedKind`
  Ident/Number/String/Punct/Directive, `ProjectedToken` spans +
  `line_break_before`, `EmbeddedKind` TemplateExpression/JsxExpression/
  FormatExpression, `EmbeddedSpan`, `LexicalProjection { tokens, embedded }`):
  - JS/TS consumed canonical `engine::js_lex::Scanner`, JSX brace spans from the
    canonical JSX scanner, and existing `scan_template_interpolation_end`;
    template/JSX literal regions were emitted as String tokens and embedded
    expression slices recursively projected into tokens.
  - Python consumed the Python frontend tokenizer plus formatted-string
    expression spans from the Python string scanner; literal chunks stayed
    String tokens and f-string expression slices recursively projected.
- Temporary relationship adapter mapped projected tokens to the legacy
  `TokenStream` (with existing punct-pair/private-id normalization) behind a
  measurement-only env toggle; no production path was changed.

### Frozen snapshot parity oracle (13,714 JS/TS/Python fixture + corpus-50k files)
- 13,700 files produced projection streams; 14 fell back to scan parity.
- **29 snapshots differed (0.21%)**:
  - New embedded-expression usages discovered: templates fixture 12→21 usages
    (+9), `python_fstrings.py` 1→9 (+8), `config.js` 420→461 (+41),
    `publish.js` 401→435 (+34), `tar.js` 175→231 (+56), etc.
  - Regex corrections removed previously spurious identifier usages (e.g.
    `entry.js` 91→85, `cmd-list.js` 88→83).
  - JSX outer tag/attribute identifiers are not yet projected (JSX region is
    currently an opaque String span), losing usages (`javascript_remaining_gap.js`
    2→0; other negative-delta edge fixtures).
- Embedded span inventory: **25 files / 320 spans** (templates + f-strings +
  JSX expressions; all in fixtures; generated corpus-50k has no embedded
  syntax). `javascript_templates.js` has 8 embedded spans and
  `python_fstrings.py` has 10.

### Comparative cost (release; single-run timing probes, not formal gate)
- large-5m JS (5,242,607 B; 1,308,675 projected tokens, 0 embedded spans):
  - standalone projection p50 **31.53 ms** (min 30.46);
  - relationship snapshot with existing scanner **113.65 ms** vs projection
    adapter **142.02 ms** (+25%, +28.4 ms) due to separate canonical projection
    allocation/conversion on top of analysis.
- Python `typing.py` fixture: relationship snapshot **5.43 ms** vs projection
  **5.74 ms** (+5.7%).

### Decision / next steps
- Prototype not integrated; temporary module/helpers reverted. The frozen
  oracle shows the exact semantic delta a language-owned contract must decide:
  template/f-string interpolation captures new real usages (valuable capability
  change needing explicit approval/qualification), regex corrections remove
  spurious tokens, and JSX needs canonical tag/attribute lexemes (not opaque
  String chunks) to avoid losing component/attribute usages.
- Next: extend the contract with JSX tag/attribute tokens (and normalized
  embedded-expression token inclusion), then consume the runtime session's
  canonical lexical document directly (avoiding an extra projection token Vec)
  so parser/runtime and relationship share one lexical computation per revision.

### Verification
- Temporary prototype changes reverted; working tree contains only this log.
- `cargo fmt --check` and `cargo check --features application` PASS after revert;
  `git diff --check` PASS.
- Canonical `tools/check.sh` last PASS on `c47f2a8` (checkpoint 47); not rerun per
  AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 49 — Canonical source identity in bounded RelationshipWorkspace (2026-12-27)

### Problem / finding
- Checkpoint 46 unified `SourceIdentity` across workspace indexes, scale
  relationship caches and helper provenance, but bounded `RelationshipWorkspace`
  still matched cached files through public `RelationshipSnapshot.matches_source`
  (FNV-1a over source) and had no verified-source API. Helper bounded profile
  therefore rehashed old and new sources in cache checks despite already holding
  `VerifiedSource` and previous `SourceEvidence.identity`.

### Change
- Added internal `source_identity: SourceIdentity` to bounded workspace
  `Cached` entries (preserved on incremental rollback/restore) and verified APIs:
  `matches_source_verified`, `index_snapshot[_parsed]_verified`,
  `upsert_verified`, `upsert_parsed_verified`, `upsert_bound_parsed_verified`, and
  `upsert_active_parsed_verified` with optional `before_identity` cache hint.
- Cache-hit checks now compare canonical `SourceIdentity`; public
  `RelationshipSnapshot.source_fingerprint` remains FNV-1a compatibility output
  and `matches_source(&str)` wraps `VerifiedSource`.
- Incremental bounded patch reuses the caller-provided old identity hint to
  validate old cache identity without rehashing old source, computes the new
  public FNV fingerprint once, and stores the new `SourceIdentity` in the
  restored/replaced cache entry. Helper `RelationshipStore::Bounded` branches
  now pass `VerifiedSource`/`before_identity` instead of raw source strings.
- Canonical docs updated (ARCHITECTURE/DESIGN bounded identity ownership).

### Integrated measurement (release helper bounded default profile; 299,946 B
JS slice with 6,276 declarations; 20 alternating rename edits; noisy host)
- baseline c47: initial sync 46.2 ms, edit p50 **19.79 ms**, p95 **22.70 ms**,
  max **25.17 ms**, HWM/RSS 13,924 / 12,784 KiB.
- c49: initial sync 45.6 ms, edit p50 **17.66 ms** (−10.8%), p95 **20.88 ms**
  (−8.0%), max **22.48 ms** (−10.7%), HWM/RSS 14,152 / 13,352 KiB (single-run
  noise; cache stays small).
- Scale profile remains covered by checkpoints 46–47 measurements; full
  application relationship/research-regression and helper protocol suites pass.

### Verification (pending canonical gate)
- `tools/check.sh --quick --features application` PASS (189 tests via nextest,
  clippy default/application, architecture rules).
- Application relationship/active/research regression suites and helper
  protocol PASS (47/47).
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 111.25s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 50 — JSX tag/attribute projection and runtime lexical-document sharing cost model (2026-12-27)

### Prototype extension (temporary; removed after measurement)
- Extended the checkpoint-48 engine-owned coarse lexical projection prototype:
  - canonical JSX tokens now include opening/closing delimiters, tag-name
    identifiers (including member `.` punctuation), attribute-name identifiers,
    `=`/quote punctuation and quoted attribute string tokens, while child text
    remains String content and `{...}` expressions are recorded as
    `JsxExpression` embedded spans and recursively projected;
  - template `${...}` and Python f-string `{...}` semantics remain recursive
    projection with explicit `TemplateExpression`/`FormatExpression` spans.
- Re-ran the frozen snapshot parity oracle over the same 13,714 JS/TS/Python
  fixture + corpus-50k files with a measurement-only relationship token adapter.

### Frozen snapshot parity results
- **28 snapshots differed (was 29 in checkpoint 48)**:
  - JSX tag/attribute projection restored parity for the prior JSX regression:
    `javascript_remaining_gap.js` returned to matching the frozen oracle
    (2 usages) and dropped out of the diff set; closing/opening tag and
    attribute identifiers now match the legacy lexical view.
  - 24 files have positive usage deltas from embedded template/f-string
    expressions (e.g. `javascript_templates.js` +9, `python_fstrings.py` +8,
    `config.js` +41, `tar.js` +56, `verify-signatures.js` +53; two files also
    gain a local binding from an embedded expression).
  - 4 files have negative deltas from canonical regex lexing removing spurious
    identifiers (`entry.js` −6, `cmd-list.js` −5, `javascript_modern.js` −3,
    `javascript_supported.js` −3).
  - Declarations changed 0 everywhere; no new JSX regression remains.

### Runtime lexical-document sharing prototype measurements (release, large-5m)
- Existing `DiagnosticSession` on frozen 5,242,607 B JS:
  - `lex_tokens=2,198,574`, token capacity **26,382,888 B**, checkpoint bytes
    **26,382,900 B**, state bytes 1,377 B, item_ranges 104,694, estimated
    retained **59,058,348 B**.
  - Core `Frontend::tokenize`: 2,198,574 tokens, p50 **59.15 ms** (includes
    trivia).
- Projection on same source: 1,308,675 tokens (no embedded spans), p50
  **23.63 ms**, projected token Vec **15,704,100 B**; relationship `Token` Vec
  estimate also ~15.70 MB (12 B/token).
- Sharing implication: runtime already owns one canonical lossless token
  document per revision, so a relationship analyzer consuming a borrowed view
  could avoid the separate 23.6 ms projection build and the ~15.7 MB coarse
  token vector (currently both stale scanner and projection allocate a
  relationship token Vec). Merely mapping runtime tokens into another owned
  `Vec<Token>` would keep the ~15.7 MB allocation; checkpoint-44 mapping costs
  suggest it is not a clear latency win unless the analyzer reads the borrowed
  runtime view directly.

### Decision / next direction
- Prototype not integrated; all temporary engine/relationship changes reverted.
- The contract now addresses the JSX ownership gap: remaining frozen-oracle
  deltas are exclusively intended embedded-expression discovery + canonical
  regex corrections. These still need explicit product qualification/acceptance
  before changing relationship facts.
- Next: prototype a borrowed relationship token view over one runtime
  `DiagnosticSession` lexical document (no second token Vec), measure helper
  initial-open/context HWM/latency and 13,714-file frozen oracle parity, then
  decide whether to qualify the 28 semantic corrections and integrate.

### Verification
- Temporary prototype changes reverted; working tree contains only this log.
- `cargo fmt --all -- --check`, `cargo check --features application`,
  `git diff --check` PASS after revert.
- Canonical `tools/check.sh` last PASS on `4acdb7a` (checkpoint 49); not rerun
  per AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 51 — Borrowed runtime-lexical-document relationship token view prototype (2026-12-27)

### Prototype (temporary adapter; removed after measurement)
- Added a temporary relationship token adapter taking a borrowed canonical
  lossless token slice (`frontend.tokenize(source).tokens`; same token kind/span
  stream retained by runtime `DiagnosticSession`: verified 2,198,574 tokens on
  frozen large-5m) and mapping it directly to relationship tokens with kind-table
  projection, trivia skipping, line-break accumulation, punct-pair normalization
  and JS private-id splitting, behind a measurement-only env toggle.
- Evaluated the prototype as a stand-in for a borrowed relationship token view
  over the runtime `DiagnosticSession` lexical document (no separate scanner
  lex pass; still materializes the relationship `Vec<Token>` during the probe so
  analyzer compatibility can be assessed separately).

### Frozen snapshot parity oracle (13,714 JS/TS/Python files)
- **17 snapshots differed** (`+2` usage files, `−13` usage files, 2 same-count
  hash differences) — matching checkpoint-44 Core-token projection deltas:
  regex escaped-slash corrections, nested-template edge behavior, JSX opaque
  region losing tag/attribute usages, and Python f-string/continuation quirks.
- This confirms borrowing runtime lossless tokens alone is not semantically
  equivalent to the checkpoint-50 finalized projection contract; canonical JSX
  tag/attribute expansion (and the 28 accepted embedded-expression/regex deltas)
  must be layered before qualification.

### Comparative cost (release, noisy host, single runs)
- large-5m JS (5,242,607 B):
  - existing relationship scanner snapshot: **84.15–94.04 ms**;
  - runtime-lossless-token adapter snapshot: **126.95–157.14 ms** (+51–67%).
  - `frontend.tokenize` itself measured **42.0–47.2 ms** for 2,198,574 tokens;
    the runtime stream includes trivia (vs ~1,308,675 non-trivia coarse tokens),
    and mapping into the owned relationship token Vec plus analyzer dominates.
- Python `typing.py` fixture: scanner **3.51–4.31 ms** vs runtime adapter
  **4.13–5.52 ms** (+18–28%).
- Memory accounting from checkpoint-50 probe: runtime `DiagnosticSession`
  retains `26,382,888 B` token capacity + `26,382,900 B` checkpoints (est.
  59,058,348 B total) vs a separate ~`15,704,100 B` relationship token Vec.
  A true borrowed analyzer view could avoid that ~15.7 MB transient allocation
  and projection build (~23.6 ms), but mapping into another owned `Vec<Token>`
  retains the allocation and is slower than the lightweight scanner.
- Helper `--scale` baseline large-5m fresh `context`/`outline` (helper c49):
  context **538.4 ms**, HWM/RSS **121,136 KiB**, 920-byte response sha
  `94dc4f9420c66526`; outline **540.2 ms**, HWM/RSS **121,292 KiB**, 7,210-byte
  response sha `14b31088f452c9ef`. These serve as the frozen baseline for a future
  borrowed-view integration measurement; no integrated borrowed-view helper
  variant was measured because the analyzer currently accepts `&[Token]` slices
  across ~40 lexical/analyzer modules.

### Decision / next direction
- Not integrated; adapter reverted. Runtime/relationship lexical sharing still
  needs a zero-copy `TokenView`/trait refactor (random access + borrowed slices
  for segment helpers) so the analyzer can read the runtime token document
  without allocating/owning a second `Vec<Token>`. The lexical projection also
  still needs canonical JSX tag/attribute lexemes layered onto the shared view
  and explicit qualification of the 28 frozen-oracle semantic deltas.
- Borrowed-view helper HWM/latency target: eliminate ~15.7 MB transient token
  allocation; latency win requires avoiding per-token `specs.iter().find`/string
  dispatch and not materializing a second token vector.

### Verification
- Temporary prototype reverted; working tree contains only this log.
- `cargo fmt --all -- --check`, `cargo check --features application`,
  `git diff --check` PASS after revert.
- Canonical `tools/check.sh` last PASS on `4acdb7a` (checkpoint 49); not rerun
  per AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 52 — Compact zero-copy random-access runtime token view data-structure prototype (2026-12-27)

### Prototype (temporary; removed after measurement)
- Exposed `DiagnosticSession::lexed_tokens` / `IncrementalSession::lexed_tokens`
  temporarily and built an engine-side borrowed token view over the canonical
  runtime lossless token slice with coarse kind mapping table, line-break
  bitset, and two random-access index variants:
  1. rank/select over a nontrivia bitset (`word_prefix` + bitset);
  2. direct coarse->runtime `u32` index (`direct` + line-break bitset).
- Token count matched the checkpoint-50 projection exactly on frozen large-5m:
  runtime lossless tokens **2,198,574**, coarse view tokens **1,308,675**.
- Probe checksums over sequential iteration and 2,000,000 deterministic random
  accesses matched between view and materialized token vector.

### Measured data-structure costs (release, large-5m JS, single runs)
- rank/select variant: index **674,410 B**, build p50 **6.13 ms**, all-token
  iteration **37.75 ms**, 2M random accesses **229.13 ms** vs materialized Vec
  **8.41 ms** (too slow for analyzer-style random access).
- direct-u32-index variant: index **5,496,870 B (~5.24 MiB)** vs materialized
  coarse token Vec **15,704,100 B (~15.0 MiB)** (65% smaller, ~10.2 MiB saved);
  build p50 **8.83 ms**, all-token iteration **3.39 ms**, 2M random accesses
  **43.21 ms** vs Vec **19.11 ms** (~2.26× slower; ~21.6 ns vs ~9.6 ns/access).
- Helper baseline from checkpoint 51 remains the integration reference (fresh
  large-5m scale `context` 538.4 ms / 121,136 KiB HWM, `outline` 540.2 ms /
  121,292 KiB). No integrated borrowed-view helper variant was measured yet
  because the relationship analyzer still consumes `&[Token]` slices across
  ~40 modules (253 indexing sites); the direct view demonstrates the memory
  representation is viable, while the analyzer migration is the remaining
  integration cost.

### Decision / next direction
- Not integrated; temporary view and session accessors reverted. The direct
  sparse index (or a compressed coarse->runtime index) is the viable borrowed
  storage format if the analyzer is migrated to a `TokenSlice`/`TokenView`
  trait. Rank/select alone is rejected for hot analyzer access due to random
  access latency.
- Next step: mechanical analyzer migration to borrowed `TokenSlice` semantics
  (preserving segment helpers), layer canonical JSX tag/attribute/embedded
  projection, measure helper initial-open/context HWM/RSS/latency and re-run
  the 13,714-file frozen oracle with qualification classification for the 28
  semantic deltas.

### Verification
- Temporary source reverted; working tree contains only this log.
- `cargo fmt --all -- --check`, `cargo check --features application`,
  `git diff --check` PASS after revert.
- Canonical `tools/check.sh` last PASS on `4acdb7a` (checkpoint 49); not rerun
  per AGENTS docs-only rule. M32 remains OPEN.

## Checkpoint 53 — Line-local bounded declaration validation for token edits (2026-12-27)

### Problem / finding
- Bounded `RelationshipWorkspace` edits validate the entire cached declaration
  set against fresh parsed outlines after every patch. On a 299,946 B JS file
  with 6,276 declarations, `declarations_match_parsed` recomputed
  member/export/visibility facts for every declaration (~1.7 ms p50 locally; a
  temporary validation-skip upper-bound probe moved p50 16.27 → 14.57 ms,
  −10.4%). Most same-length token edits only affect declarations whose name
  line intersects the edited line; other declarations' export/visibility facts
  depend solely on their own line/name.

### Change
- Added
  `declarations_match_parsed_after_token_edit(snapshot, source, language,
  parsed, edit_start, edit_end)`:
  - validates every declaration's structural fields (name/kind/ranges/parent/
    member) and rejects mismatches;
  - recomputes export/visibility only for declarations whose name line intersects
    the edited line; other declarations retain prior validated facts because
    their line/name is unchanged;
  - bounded incremental `try_upsert` uses this fast path only for same-length,
    single-line token edits (`edit.start < edit.end`, replacement length equals
    removed length, no newline); insertions, deletions, line edits and other
    shapes keep the full validator.
- Added regression test comparing fast-path and full validation across JS
  rename, other-line edit, and Python leading-underscore visibility rename.

### Measurement (release bounded helper, same noisy host, 299,946 B JS /
6,276 declarations, 20 alternating rename edits)
- baseline c49: initial 106.0 ms, edit p50 **33.46 ms**, p95 **35.47 ms**, max
  **35.51 ms**, HWM/RSS 12,664 / 12,124 KiB.
- c53: initial 83.1 ms (host noise), edit p50 **29.26 ms** (−12.6%), p95
  **32.10 ms** (−9.5%), max **33.21 ms** (−6.5%), HWM/RSS 14,100 / 13,224 KiB
  (host/allocator noise; no retained-state increase).

### Borrowed runtime-token view status
- The relationship analyzer still owns an owned `Vec<Token>` and consumes
  `&[Token]` slices across ~40 lexical/analyzer modules; the checkpoint-52
  direct coarse->runtime index prototype (`5.24 MiB` vs `15.0 MiB` token Vec,
  ~2.26× slower random access) remains the viable representation candidate, but
  full `TokenSlice` trait migration was not attempted in this checkpoint. The
  integrated optimization above targets the same duplicated-work class
  (recomputing all declaration facts for local edits) without changing token
  ownership.

### Verification (pending canonical gate)
- `tools/check.sh --quick --features application` PASS (190 nextest tests,
  clippy default/application, architecture rules).
- Helper protocol PASS 47/47.
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 106.55s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 54 — 8-byte compressed lexical checkpoints for runtime sessions (2026-12-27)

### Problem / finding
- `LexCheckpoint` stored three `u32` fields (`horizon`, interned `state_id`,
  `diagnostic_marker`) = 12 bytes per token boundary. On frozen large-5m
  (2,198,574 runtime tokens) the checkpoint vector retained 26,382,900 B;
  normalized states are already tiny (1,377 B) and state ids/diagnostic markers
  are empirically small.

### Change
- Changed `LexCheckpoint` layout to `horizon: u32`, `state_id: u16`,
  `diagnostic_marker: u16` (8 bytes). All checkpoint creation/splice/prefix
  paths use checked `u16::try_from` conversions; id/marker overflow returns
  `state_id_overflow`/`diagnostic_overflow`, causing existing frontend
  `tokenize_document` fallback to `LexDocument::without_checkpoints` (fresh
  lex, no silent truncation).
- Updated checkpoint layout tests and any conversions; canonical docs updated
  (ARCHITECTURE/DESIGN).

### Integrated measurement (release, frozen large-5m JS; noisy host)
- `DiagnosticSession` memory stats:
  - before: checkpoint bytes **26,382,900 B**, estimated retained
    **59,058,348 B**;
  - after: checkpoint bytes **17,588,600 B**, estimated retained
    **50,264,048 B** (−8,794,300 B, −14.9% estimated; ~8.39 MiB saved).
- Helper `--scale` large-5m sync/edit stream (hwm script):
  - baseline c53: initial sync 467.84 ms, HWM/RSS 122,276 / 98,828 KiB;
    edit-19 HWM/RSS **122,276 / 121,800 KiB**.
  - c54: initial sync 458.97 ms, HWM/RSS **113,464 / 89,912 KiB**; edit-19
    HWM/RSS **113,464 / 113,152 KiB** → **−8,812 KiB HWM (−8.6 MiB, −7.2%)**,
    initial RSS −8,916 KiB; edit HWM remains flat across 20 edits.
- Note: single-run helper `context` command showed allocator-order HWM
  141.9 MB (vs 121.1 MB baseline) while final RSS dropped to 77.1 MB (vs
  121.1 MB); this context-order allocator effect is recorded as noisy, while
  the sync/edit stream shows the expected ~8.8 MiB reduction. Full incremental
  lex PDF suite (15 tests) and format/diagnostic parity pass.

### Verification (pending canonical gate)
- `cargo test --test core_incremental_lex -- --test-threads=1` PASS (15/15);
  `cargo test --test core_incremental_inplace -- --test-threads=1` PASS (2/2).
- `tools/check.sh --quick --features application` PASS (190 tests via nextest,
  clippy default/application, architecture rules).
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 90.44s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 55 — Exact-capacity helper source reads remove buffer growth/RSS overshoot (2026-12-27)

### Problem / finding
- Helper `load_source` and lazy workspace `HelperSourceProvider::read` knew
  file size from metadata but read UTF-8 source into `String::new()` via
  `read_to_string`, causing geometric Vec growth/reallocation copies and
  overshoot capacity for multi-MiB files (notably every scale search candidate
  validation/context read).

### Change
- `Service::load_source` and `HelperSourceProvider::read` now preallocate
  `String::with_capacity(metadata.len())`; provider reuses the last component
  metadata length captured during its symlink/excluded-path validation loop
  (no extra metadata syscall).
- Validation still caps reads at `max_source_bytes`/`max_read_bytes` and uses
  `take(limit + 1)` so files growing during read are explicitly rejected.
- Borrowed-TokenView analyzer migration status unchanged (analyzer still owned
  `Vec<Token>`; checkpoint-52 direct runtime index prototype remains the
  candidate representation).

### Integrated measurement (release helper `--scale`, frozen large-5m JS,
3 query passes of 55 searches; noisy host single runs)
- baseline c54: query passes **251.3 / 228.8 / 201.8 ms**; post-query
  HWM/RSS 89,880 / 41,040 KiB; register 204.8 ms; sync 415.3 ms.
- c55: query passes **223.2 / 165.7 / 172.8 ms** (−11.2% / −27.6% / −14.4%);
  post-query HWM/RSS 89,844 / **35,972 KiB** (−5,068 KiB RSS); register
  217.4 ms; sync 424.1 ms (noise). Parity **55/55 × 3 passes, 0 mismatches**;
  payload hashes unchanged.

### Verification (pending canonical gate)
- Helper protocol PASS 47/47.
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 80.69s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 56 — Borrowed runtime lexical token view integrated into relationship analyzer (2026-12-27)

### Change
- Mechanical `TokenSlice` migration across relationship lexical analyzer,
  imports, syntax and extraction modules (29 files): analyzer signatures now
  take copyable `TokenSlice<'_>` over owned scanner storage or borrowed runtime
  view; added value accessors (`len/get/at/slice/iter/partition_point`) and
  `TokenSliceIter::nth` O(1) jump so existing `.iter().skip(n)` paths do not
  regress (verified fix: borrowed active extraction dropped from >60 s stuck
  behavior to 207 ms after implementing `nth`).
- Added `BorrowedTokenView` over canonical runtime `DiagnosticSession` lossless
  tokens using a compact direct `u32` coarse->runtime index (~5.5 MiB on
  large-5m), kind map and line-break bitset (no second owned token Vec).
  Normalizes punct pairs and JS private identifiers on demand; falls back to
  the existing scanner for JS/TS template/regex/JSX tokens and Python
  formatted strings, backslash continuations or `::` to preserve frozen
  semantics.
- Exposed `DiagnosticSession::lexed_tokens` / `IncrementalSession::lexed_tokens`
  and `ApplicationRuntime::core_lexed_tokens`; helper scale initial/open active
  extraction passes runtime tokens into
  `RelationshipIndex::upsert_active_parsed_verified`; helper bounded profile
  keeps existing behavior.
- Split borrowed view into `lexical/token/view.rs` to stay under the source
  size budget.

### Parity and measurements
- Token-stream oracle: fixtures + corpus-50k + large-5m JS (13,714 files):
  borrowed view used for **13,669** files with **0 token mismatches**;
  **45** files fell back to scanner; therefore frozen snapshot oracle remains
  **13,714/13,714 exact** (borrowed path only used when its token stream equals
  the scanner; otherwise scanner handles). Representative embedded/edge
  constructs are covered by permanent unit test.
- Helper scale large-5m sync/edit stream (release, noisy host):
  - baseline c55: initial sync 593.56 ms; HWM/RSS after initial 114,136 /
    85,556 KiB; HWM flat through edit-19 114,136 KiB.
  - c56: initial sync 589.49 ms; HWM/RSS after initial **105,832 / 87,440 KiB**
    (**−8,304 KiB HWM**, −7.3%); edit-19 HWM 111,560 KiB; RSS 111,560 KiB
    (allocator/arena effects on repeated edits; still below baseline HWM).
  - `context` command c55/c56: 542.3/574.6 ms, HWM 140,484/141,908 KiB — helper
    `context` still indexes relationship compact names before opening the
    runtime session, so it does not yet take the borrowed active path; noted
    for next integration step.
- Helper protocol PASS 47/47; quick gate PASS (190 nextest tests).

### Verification (pending canonical gate)
- `cargo test --features application --lib borrowed_view_matches_scanner_and_falls_back -- --nocapture` PASS.
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 101.66s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 57 — One relationship owner on helper context/outline open path (2026-12-27)

### Problem / first-principles framing
Helper `context` and `outline` indexed the workspace and relationship snapshot
*before* opening/updating the live runtime. On the scale profile this meant:
1. legacy `parse_outline` produced declarations;
2. `SourceBackedWorkspaceIndex` indexed them;
3. `RelationshipIndex::index_snapshot_parsed_verified` ran the passive
   relationship extraction with its own scanner tokens and discarded the
   temporary snapshot after compacting remote names;
4. the runtime opened its `DiagnosticSession`, and the later active relationship
   update saw a source-identical cached file and returned `changed=false`
   without building the borrowed-token active snapshot.

Surplus: a full passive extraction (peak ~70.8 MiB transient on large-5m), no
active snapshot for the first edit, and two relationship ownership paths on
the same request. Measured stage breakdown with a counting allocator on
`.cache/m22-scale/large-5m/src/large.js` (5,242,607 B):
- `legacy_parse`: +7.00 MiB live, 46.7 ms
- `workspace_index`: +1.84 MiB live (6.16 MiB temp peak), 14.6–21.0 ms
- passive `rel_passive`: 0 live retained, **70.82 MiB temp peak**, 147.6 ms
- `runtime_open` (`DiagnosticSession`): +42.94 MiB live (80.0 MiB temp peak), 310–365 ms
- borrowed `rel_active` (reordered): +7.35 MiB live (41.69 MiB temp peak), 222.2 ms

### Change
- Helper `context`/`outline` now call `update_document` first, then
  `index_source_parsed_with_before_verified`; passive relationship refresh is
  requested only when `relationship.matches_source_verified` is false (fallback
  if active upsert failed), with an `Arc` clone to keep the parsed outline for
  workspace indexing. No public relationship/runtime contract changed.
- Removed a duplicate `#[allow(clippy::too_many_arguments)]` left by the
  checkpoint-56 mechanical edit.

### Integrated measurements (release helper, frozen large-5m corpus)
- Fresh `context`: HWM **140,372 → 105,832 KiB** (−34,540 KiB, −24.6%), RSS
  75,540 → 87,392 KiB (+active snapshot retained, within retained-byte limit),
  latency noisy (~514 → ~645 ms single run).
- Fresh `outline`: HWM **139,964 → 105,864 KiB** (−24.4%), response payload
  hash unchanged.
- `context` then 5 alternating mid-file identifier edits (`sync`): HWM
  **198,716 → 109,408 KiB** (−89,308 KiB, −44.9%); first edit latency
  **220.0 → 36.4 ms** (~6.0×), steady edits ~30–40 ms; active snapshot enables
  incremental relationship patching from the first edit.
- Exact response JSON equality between c56 and c57 for `context` and 3
  alternating edits (identical SHA-256 per response).
- Helper protocol tests PASS **47/47**.

### Verification
- Canonical `tools/check.sh` PASS on this checkpoint (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 85.48 s, package-list hygiene); helper
  protocol 47/47 PASS. M32 remains OPEN.

## Checkpoint 58 — Open-path transient-peak study: chunked lex build rejected, active extraction dominates (2026-12-27)

### Question
After checkpoint 57 helper `context`/`outline` HWM is ~105–106 MiB on frozen
large-5m (live ~64 MiB; runtime session ~43 MiB, legacy parsed outline ~7 MiB,
active relationship snapshot ~7.3 MiB, source 5 MiB). Both fresh lex build
(`build_lex_document`) and borrowed active relationship extraction allocate
large transient buffers. Which transient now determines integrated HWM?

### Prototype A — chunked fresh lex build (not retained, reverted)
Hypothesis: geometric growth of the lossless token/checkpoint `Vec`s in
`build_lex_document` inflates peak (isolated counting-allocator measurement:
89,131,668 B peak vs 49,217,012 B live after tokenization of large-5m, 2,198,574
tokens/checkpoints). Implemented an append-only chunk buffer (`64K` item chunks,
small first chunk sized from source length) flattened once into exact-capacity
`Vec`s.
- Isolated result: peak **89.13 MB → 76.20 MB** (−12.94 MB, −14.5%), but
  `tokenize_document` p50-ish run **86.1 → 116.0 ms** (+35%) from chunk copies.
- Integrated helper result (c57 vs prototype, release, large-5m):
  - `context` HWM 105,612 → 106,188 KiB (no gain); `outline` 105,976 →
    106,620 KiB; `context`+edit stream HWM 107,188 → 109,512 KiB.
  - response payload hashes unchanged; edit latencies unchanged/noisy.
- Finding: after checkpoint 57, tokenizer build peak is no longer the integrated
  helper HWM limiter; adding build cost/flatten copies is unjustified. Prototype
  reverted entirely.

### Measurement B — borrowed active extraction transient breakdown
Temporary RSS/HWM stage prints around `active_snapshot_with_identity_and_tokens`
(probe run with runtime open + legacy parse already live; large-5m):
- start after runtime/parse: RSS 71,848 KiB;
- borrowed token view build (direct coarse index + line-break bits): +5,116 KiB
  → 76,964 KiB;
- declaration projection (`build_declarations`, owned `RelationshipDeclaration`
  names/vectors): +9,000 KiB → 85,964 KiB;
- `analyze` + streaming resolver (imports/exports/bindings + scope tables):
  RSS +20,000 KiB, HWM to **110,512 KiB**;
- finalize bindings/evidence: no further RSS growth;
- converting declarations to compact `ActiveDeclaration` and dropping
  intermediate columns: RSS falls to 91,648 KiB, HWM remains 110,512 KiB.
- `upsert_active_parsed_verified` elapsed ~230 ms.

### Next frontier
The open/active path now owns relationship state and helper HWM is dominated by
temporary structures inside active extraction: owned declaration/import/export
name strings and analyzer scope/binding tables materialized before compact
columnar conversion. Research candidate: analyzer/active-extraction-native
span-derived declaration/binding views (no owned name strings, streaming
exports/imports ranges) so the compact active snapshot is built directly while
preserving full-snapshot parity. Checkpoint source is clean relative to `5f69780`
(experiments reverted); no production contract changed by this checkpoint.

### Verification
- `core_incremental_lex` 15/15 and `core_incremental_inplace` 2/2 passed during
  the temporary chunk-build prototype; source reverted.
- Docs-only record; `git diff --check` clean. M32 remains OPEN.

## Checkpoint 59 — Span-derived compact active extraction removes owned fact names and intermediate columns (2026-12-27)

### Problem / structure
Checkpoint 58 identified borrowed active relationship extraction as the helper
open-path HWM limiter. The scale helper is configured with the default
`max_bindings_per_file=2048`, yet the analyzer allocated and retained owned
`String` parameter names for all 104,694 declarations in a `Vec<Vec<String>>`
(declaration scopes), cloned names into binding facts, materialized owned
`RelationshipDeclaration` names, callable signature shapes/fingerprints that
the compact active view immediately discarded, and cloned full owned
import/export records only to reduce them to ranges. These were duplicated
knowledge/representation columns, not just allocator overhead.

### Change
- Active extraction (`build_declarations` compact mode) validates declaration
  name/span limits but leaves `RelationshipDeclaration.name` unallocated and
  skips callable signature shape/fingerprint work; `ActiveDeclaration` is
  converted from validated spans instead of comparing owned names. Full
  snapshots keep owned names/signatures for their public contract.
- Declaration scope parameter extraction returns `(start, end)` byte ranges
  instead of `(String, start, end)`; analyzer declaration scopes use one flat
  `ByteRange` arena + fixed per-declaration `(offset, len)` + sparse runtime
  additions (Python assignment bindings) instead of a `String` vector allocated
  per declaration.
- `RawBinding` no longer owns `name` (range already is the name token span).
  Full `finalize_bindings` allocates the public name once from source; active
  extraction validates/truncates raw bindings in place, applies binding
  evidence from source spans, and retains only `ActiveBinding { range }`.
  `TokenEditSnapshot::binding_name` takes source text; semantic consumers
  derive binding/usage names from spans.
- `UsageResolver` derives declaration lookup keys from declaration name spans
  (shared by full/active paths); `active` declaration names need no owned
  string. `analyze` gained a compact-range mode: active extraction collects
  import/export ranges directly without cloning owned `RelationshipImport`/
  `RelationshipExport` records; full snapshots retain cloned facts.
- Updated the active-retained-bytes test threshold from `>= 256` to `>= 64`
  bytes because span-derived bindings are intentionally smaller; accounting
  and drop-at-limit behavior unchanged.

### Parity and measurements (release, frozen corpora)
- Full relationship snapshot oracle: **13,714/13,714 files exact** vs
  `/tmp/opencode/snapshot_scanner.tsv` (full snapshot hash lines unchanged).
- Large-5m stage probe (`context_stage_probe`, old order vs final):
  - `rel_active` transient peak **43,714,317 → 36,622,505 B** (−7,091,812 B,
    −16.2%);
  - `rel_active` elapsed **222.2 → 142.0 ms** (−36.1%);
  - retained active relationship bytes **7,737,092 → 7,554,836 B**
    (bindings truncated at 2048 in scale profile).
  - Helper open HWM now **93,764 KiB** in stage probe (from ~105 MB baseline);
    runtime_open build peak (80 MiB) is now the largest remaining transient.
- Helper `context` c57→final: HWM **105,844 → 94,796 KiB** (−11,048 KiB,
  −10.4%), RSS **87,392 → 77,076 KiB** (−10,316 KiB, −11.8%), latency ~484 →
  ~475 ms (noisy).
- Helper `context` + 4 alternating edits: HWM **109,332 → 104,084 KiB**;
  edit responses byte-identical between c57 and final (4/4 SHA-256 matches).
  `outline` response hash unchanged; helper protocol **47/47 PASS**.
- Quick nextest gate **191/191 PASS**; canonical `tools/check.sh` pending.

### Verification
- Frozen 13,714-file snapshot diff exact; unit relationship tests PASS;
  helper protocol 47/47; `tools/check.sh --quick --features application`
  PASS (191/191); canonical `tools/check.sh` PASS (rustfmt, architecture rules,
  full clippy matrix, default/analysis/application suites, release grammar
  qualification 7 tests in 87.92 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 60 — Shared declaration view removes full declaration materialization from active extraction (2026-12-27)

### Problem / structure
After checkpoint 59, `active_snapshot_with_identity_and_tokens` still built a
temporary `Vec<RelationshipDeclaration>` (104,694 records on large-5m, including
empty name/signature/capacity columns) solely so the generic analyzer and usage
resolver could read spans/kinds/flags, then converted that vector into
`Vec<ActiveDeclaration>` and dropped the original. The compact active snapshot
is the only retained artifact; the full declaration records were pure
intermediate state (stage probe ~9 MiB live).

### Change
- Added internal `DeclarationRef` trait (`decl_ref.rs`) over `RelationshipDeclaration`
  and `ActiveDeclaration` exposing name/range/signature ranges, parent/member
  and source-span name lookup; full-declaration downcast is available only for
  semantic analysis (active extraction never requests it).
- `UsageResolver`, analyzer declaration setup, syntax parameter extraction and
  `chain_key`/`declaration_chain` are generic over `DeclarationRef`; shared
  logic is unchanged for full snapshots while active extraction uses the same
  resolver/analyzer over compact declarations.
- Refactored declaration projection into one generic builder with a
  `BuildDeclaration` target: full snapshots construct owned
  `RelationshipDeclaration` with names/signatures/digests; active extraction
  constructs `ActiveDeclaration` directly (no owned name/signature/fingerprint)
  with exact `Vec::with_capacity(take)` capacity and moves that vector into
  `ActiveSnapshot` without a second conversion vector.
- `ActiveDeclaration::new` is the single compact constructor; unused
  `from_full` conversion removed.

### Parity and measurements (release)
- Frozen full snapshot oracle: **13,714/13,714 files exact** vs
  `/tmp/opencode/snapshot_scanner.tsv`.
- Large-5m stage probe (c61 baseline vs final):
  - `rel_active` transient peak **36,622,505 → 28,438,377 B** (−8,184,128 B,
    −22.3%);
  - `rel_active` elapsed ~142.0 → 139.6 ms;
  - retained active relationship bytes unchanged **7,554,836 B** after exact
    declaration capacity preallocation;
  - stage HWM **93,764 → 87,424 KiB**.
- Helper `context` c57 baseline vs final: HWM **106,020 → 88,688 KiB**
  (−17,332 KiB, −16.3%); RSS **87,472 → 76,596 KiB** (−10,876 KiB, −12.4%);
  versus c61 HWM 94,796 → 88,688 KiB; latency ~492 → ~478 ms (noisy).
- Helper `context` + 4 alternating edits: HWM c62 **101,772 KiB** (c57
  109,332 KiB, c61 104,084 KiB); all context+edit response JSON SHA-256 exact
  matches (4/4).
- Helper protocol **47/47 PASS**; unit relationship tests PASS.

### Verification
- Frozen oracle exact; helper protocol 47/47; canonical `tools/check.sh` PASS
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 90.68 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 61 — Sparse lexical checkpoints cut runtime session state by one-third (2026-12-27)

### Problem / representation
Dense per-token lexical checkpoints cost 8 bytes for every token boundary:
2,198,574 runtime tokens on frozen large-5m retained 17,588,600 B of
checkpoints (plus normalized states), 31.9% of `DiagnosticSession` retained
bytes. Incremental edits only need restart checkpoints near the edited region;
the dense table stored state at every token boundary even though a sparse
stride bounds relex work to a handful of tokens.

### Change
- `LexDocument.checkpoints` is now `Vec<CheckpointEntry>` where
  `CheckpointEntry { token_index: u32, checkpoint: LexCheckpoint }` (12 bytes);
  `LexCheckpoint` stays 8 bytes. Persisted checkpoints are written at token 0,
  every `CHECKPOINT_STRIDE = 16` tokens, EOF, and edit restart/convergence
  boundaries; shifted tail entries preserve order/density.
- Fresh lexing, out-of-place incremental lex, in-place splice and
  prefix-preserving append/comment paths were rewritten over sparse entries:
  restart search scans stored entries backwards, convergence matches old
  sparse checkpoint token boundaries (continuing relex up to the next stored
  boundary), state-table refcounts release only replaced token ranges, and
  tail token indices/horizons/markers shift with edits. Prefix-preserving
  comments still validate every stored old checkpoint state/horizon/marker and
  return the untouched document; appends rewrite only the suffix checkpoint
  entries.
- Public checkpoint accessors updated: `checkpoint_byte_offset(token_index)`
  derives any valid token/EOF boundary; `checkpoint_at_token` /
  `checkpoint_at_or_before_token` resolve sparse entries;
  `checkpoint_is_restartable(entry_index)`, `state_bytes(entry_index)` and
  `state_at_token(token_index)` preserve token-boundary state access.
  Memory stats account `CheckpointEntry` bytes. Tests updated to sparse
  density/state parity invariants (tokens/diagnostics/structures remain exact
  against fresh parses).

### Parity and measurements (release)
- Frozen full relationship snapshot oracle: **13,714/13,714 files exact**
  (`snapshot_c63.tsv` diff against `snapshot_scanner.tsv`).
- Core incremental lex suite: `core_incremental_lex` 15/15,
  `core_incremental_inplace` 2/2, `core_diagnostic_session` 9/9,
  `core_research_regressions` 10/10, default lib 127/127.
- `DiagnosticSession` large-5m memory stats:
  - checkpoint bytes **17,588,600 → 1,648,944 B** (−15,939,656 B, −90.6%;
    2,198,574 tokens → 137,412 sparse entries);
  - estimated retained **50,264,048 → 34,323,973 B** (−15,940,075 B, −31.7%).
- Stage probe (large-5m):
  - `runtime_open` retained delta **45,023,713 → 29,083,638 B** (−15.94 MB);
    allocation peak delta **83,887,489 → 53,478,366 B** (−36.3%);
    stage HWM **66,688 → 45,344 KiB**;
  - final context stage HWM **88,688 → 72,288 KiB** (−16,400 KiB).
- Helper `context` release large-5m:
  - HWM **105,912 → 73,404 KiB** (−32,508 KiB, −30.7% vs c57;
    −15,284 KiB, −17.2% vs c62);
  - RSS **87,480 → 61,348 KiB** (−26,132 KiB, −29.9% vs c57;
    −15,248 KiB vs c62);
  - latency **471.6 → 406.5 ms** (single-run noisy; ~−13.8%).
- Helper initial `sync` stream: initial latency **468.6 → 402.3 ms**, HWM
  **106,224 → 73,224 KiB**; edit-19 HWM **111,592 → 107,008 KiB**.
  Context + 4-edit stream HWM **107,232 → 87,708 KiB**.
- Response semantics: `context` JSON SHA-256 unchanged. After edits, only
  `snapshot.work` counters differ (sparse restart relexes up to stride tokens;
  e.g., one large-5m edit reports nodes/steps/tokens 12/15/27 → 33/40/69);
  all declarations/usages/relationships/diagnostics/checks/status and edit
  deltas are byte-identical.
- Helper protocol **47/47 PASS**; quick nextest gate **191/191 PASS**.

### Verification
- Frozen 13,714-file relationship oracle exact; core incremental/diagnostic/
  research suites PASS; helper protocol 47/47; quick nextest gate 191/191;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 100.41 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 62 — Compact analyzer scratch state for active relationship extraction (2026-12-27)

### Problem / structure
After checkpoints 59–61 the remaining active-extraction transient peak on
large-5m was ~24–28 MB, dominated by analyzer/resolver work tables: a
`Vec<bool>` token-skip table (2.2 MB), a `HashMap<&str, Candidates>` whose
`Candidates` enum carried a `Vec<usize>` for every declaration name (~10 MB
resolver build RSS), a duplicated sorted parameter-range vector, and per-
declaration parameter-name `Vec` allocations during setup.

### Change
- `parameter_names_for_declaration_into` fills a reusable setup scratch vector
  per declaration instead of allocating a tiny `Vec` for each of 104,694
  declarations; declaration-scope parameter ranges reuse the flat scope arena
  directly for the skipped-token sweep when already sorted (copy-sort fallback
  preserves ordering guarantees).
- `UsageResolver::by_name` now stores `u32` declaration indices with a
  `MULTIPLE_CANDIDATES` sentinel instead of `Candidates` (unique/many enum with
  `Vec`); resolution only needs unique target vs ambiguous vs unresolved.
  Qualified candidates and `declaration_order` use compact `u32` indices; the
  now-unused `Candidates` helper was removed.
- Token skipping in the lexical analyzer uses a bitset (`SkippedMask`) instead
  of `Vec<bool>`, preserving get/set/range semantics across setup, nested
  bindings and the analyzer loop.

### Parity and measurements (release, frozen corpora)
- Full relationship snapshot oracle: **13,714/13,714 exact** vs
  `/tmp/opencode/snapshot_scanner.tsv`.
- Large-5m stage probe (checkpoint 61 baseline vs final):
  - `rel_active` transient peak **28,438,377 → 24,777,350 B** (−3,661,027 B,
    −12.9%);
  - stage HWM **72,288 → 68,268 KiB** (−4,020 KiB, −5.6%).
- Helper `context` release large-5m:
  - HWM **73,144 → 69,520 KiB** (−3,624 KiB, −5.0%);
  - RSS ~61.2 MB unchanged (transient peak reduction; retained snapshot
    unchanged);
  - single-run latency noisy under host load (no latency claim).
- Helper `context` + 4 alternating edits: HWM **91,960 → 92,144 KiB**
  (effectively unchanged/noise within run); all context+edit response JSON
  SHA-256 exact matches (4/4) including work counters.
- Helper protocol **47/47 PASS**.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  context/edit response hashes exact; canonical `tools/check.sh` PASS
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 107.40 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 63 — Single runtime-owned parsed outline artifact across Core backends and helper (2026-12-27)

### Problem / provenance split
For Core languages the helper already computed a legacy outline parse (one
parse per source revision) for declarations/workspace/relationship inputs, then
passed its `Arc<ParseResult>` into `ApplicationRuntime::open_with_bound_parsed_shared`
/`apply_edit_with_source_shared`. Core backends ignored that artifact: their
declaration cache stayed empty, so `ApplicationRuntime::declarations` reparsed
the full source with `parse_outline` on first use, and helper document state
kept a second parsed pointer/owner beside the runtime. This duplicated parse
ownership/provenance and recomputed ~45 ms / a full declaration allocation on
the runtime declarations path.

### Change
- `DocumentEntry.outline_cache` now stores `Option<Arc<ParseResult>>` instead
  of a deep-owned `ParseResult`. Bound opens (`open_with_bound_parsed_shared` /
  `apply_edit_with_source_shared` with parsed) store the caller's shared Arc in
  Core backend declaration cache; successful parsed edits replace it, failed/
  rollback revisions preserve the old cache, and unparsed edits clear it.
- `ApplicationRuntime::declarations` consumes the cached Arc and only parses
  when no artifact exists, caching the Arc on first materialization.
- Added `ApplicationRuntime::cached_outline_artifact` exposing the shared
  artifact for either backend without reparsing; existing `outline_artifact`
  outline-only contract unchanged.
- Helper `DocumentState` no longer owns `parsed`: context/outline/sync/incremental
  refresh and scale live checks read the runtime artifact (`cached_outline_artifact`),
  keeping one parsed-artifact owner across document, workspace/relationship and
  check consumers. Added regression test asserting Arc pointer reuse for open,
  declarations, edit artifact replacement and post-edit declarations.

### Measurements and parity (release, frozen large-5m)
- Micro runtime probe:
  - one legacy `parse_outline` on large-5m: **45.00 ms**, 104,694 declarations;
  - `runtime.declarations` via shared cached artifact: **9.43 ms**
    (pointer identity after open true), avoiding an additional **44.49 ms**
    legacy reparse;
  - post-edit cached declarations **7.07 ms** with pointer identity to the
    supplied replacement Arc (avoiding another ~44 ms reparse).
- Helper `context` c66→c67: HWM **69,560 → 69,528 KiB**, RSS
  **61,252 → 61,112 KiB** (unchanged/noise; parse count already one),
  latency 462.8 → 449.5 ms (single run/noisy); `outline` HWM 69,512 KiB.
  Integrated response JSON exact for context + 4 alternating edits (4/4
  SHA-256; work counters unchanged).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; new application regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  context/edit response hashes exact; new runtime artifact regression test
  PASS; canonical `tools/check.sh` PASS (rustfmt, architecture rules, full
  clippy matrix, default/analysis/application suites, release grammar
  qualification 7 tests in 100.68 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 64 — Reuse workspace cached parsed artifact and live-check result on helper Core open path (2026-12-27)

### Duplicate legacy/Core parse feasibility probe
Before landing changes, prototyped deriving legacy declarations from Core
`ParsePlan::FullSyntax` trees via `engine::facts::extract_syntax_facts` over
679 frozen JS/TS/Python files (79 fixtures + 600 corpus files):
- only **4/679** files matched legacy declaration kind/name/range exactly;
- 636 had matching counts but mismatched roles/spans (legacy includes nested
  members/properties, excludes some Core facts, and uses different range
  endpoints); legacy `ParseResult` also needs exact signature/documentation/
  parent/own scope IDs for workspace and relationship consumers.
- Conclusion: current Core syntax facts are not a safe drop-in for legacy
  declaration ownership; eliminating the remaining helper legacy parse requires
  language-owned declaration lowering with legacy-compatible signature/scope
  contracts. The temporary prototype was not retained; this is a recorded
  blocker/criterion for future work.

### Implemented duplicate elimination (integration retained)
1. **Workspace cached parsed artifact reuse**: added
   `SourceBackedWorkspaceIndex::cached_parsed_verified(path, VerifiedSource)`
   returning the bounded cached parsed `Arc<ParseResult>` only when the source
   identity matches the indexed file and cache entry. Helper
   `optional_parse_for_refresh` checks this verified cache before incremental/
   full legacy parsing, passing the already-computed `VerifiedSource` (no extra
   hash). Search/context of the same file now share one parsed Arc between the
   workspace index cache, helper runtime artifact cache and relationship/
   workspace consumers instead of allocating a second legacy parse.
2. **Single live-checks pass on open**: helper `context`/`outline` previously
   ran `live_checks_json` once inside `update_document` (open branch, result
   discarded) and again after indexing. They now reuse the open feedback
   `checks` JSON when the relationship state matched the verified source;
   unchanged/fallback paths still recompute.

### Measurements and parity (release, frozen corpora)
- Search→context flow on frozen large-5m (`search fn_26000` then `context`,
  repeated runs):
  - baseline c68: `context` after search **295.9 / 308.5 ms**; HWM/RSS
    **89,108 / 89,248 KiB**;
  - final c69: **255.4 / 254.5 ms** (−13.7% / −17.5%); HWM/RSS
    **83,620 / 83,676 KiB** (−5,488 / −5,572 KiB, ≈−6.2%);
  - search latency ~49–54 ms unchanged; search/context response JSON SHA-256
    identical in every run. Eliminated duplicate cached+helper parsed state
    (~5.5 MiB) plus one full legacy parse (~45 ms).
- Repeated `context` over 100 small frozen corpus Python files:
  - c67 (no live-check reuse) median ~119.4 ms / 100 files;
  - c68/c69 (dedup live checks): ~100.6–92.3 ms / 100 files (~15–23% faster
    by run); response payload hash identical.
- Fresh single large-5m `context` c68→c69: HWM 69,556→69,004 KiB, RSS
  61,328→61,116 KiB, latency ~462.8→460.2 ms (noise/unchanged); context+edit
  response JSON exact (4/4).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; new `cached_parsed_verified` identity
  assertions in `application_workspace_lazy` PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  search/context hashes exact; workspace lazy cached-parse assertions PASS;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 105.80 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 65 — Language-owned Python Core declaration lowering with bounded legacy fallback (2026-12-27)

### Design
The helper Core-language open path previously ran both a legacy `parse_outline`
(for declarations/workspace/relationship inputs) and the Core
`DiagnosticSession` item parse for diagnostics/lexical tokens. Implemented a
language-owned Core declaration lowering for **Python**:

- `engine::frontends::python::declarations` walks each already-parsed clean Core
  item tree (`item_declaration_facts`) and emits neutral `DeclarationFact`s
  (kind/name/range/signature/parent/own-scope/docstring) matching legacy Python
  outline projection without importing legacy modules. It reproduces legacy
  range trimming/trailing-comment inclusion and rejects the known same-line
  header-comment legacy quirk so callers can fall back.
- `DiagnosticSession` can optionally capture per-item declaration facts during
  `parse_clean_items` (`open_shared_collecting_declarations`); the summary
  stores per-item local facts so edits can drop them and `take_declaration_facts`
  flattens/remaps parent indices once. Default sessions do not collect facts
  (no extra retained state for non-consumers).
- `ApplicationRuntime::open_shared_with_declaration_lowering` +
  `lower_outline_artifact` adapt neutral facts into a legacy-shaped
  `ParseResult` and store the shared `Arc` in the runtime outline cache;
  `cache_outline_artifact_shared` stores explicit legacy fallback artifacts.
  Helper open defers Python legacy parsing for clean sources <=256 KiB, lowers
  from the Core open, and falls back to `parse_outline` for same-line header
  comments, non-clean/unhandleable summaries, >256 KiB files or edits. Helper
  workspace/relationship/context/outline/checks then consume the one runtime
  artifact. Docstring documentation is lowered; standalone leading-comment
  documentation is not reconstructed in lowered declarations (not consumed by
  helper/relationship/workspace contracts; reopened edit paths fall back when
  legacy documentation differs).

### Parity and measurements (release, frozen corpora)
- Declaration lowering probe over all Python files in tests/fixtures +
  corpus-50k (4,576 files): 4,574 exact field parity direct after
  inline-suite/trailing-indented-comment handling; 2 same-line header-comment
  quirk files take bounded legacy fallback; combined parity 4,576/4,576
  (validated end-to-end below).
- Helper end-to-end parity c69 (legacy parse) vs final c72:
  - all **4,545** frozen corpus-50k Python files `context`: 0 response diffs,
    identical aggregate payload hash; 31 fixture Python files `context` +
    `outline`: 0 diffs;
  - sync edit sequence on 136 KiB `typing.py` (docstrings/comments): exact
    response JSON match (3/3 operations).
- Performance (host noisy; alternating runs):
  - 4,545 Python corpus `context` run: c69 4,318.8 ms vs c72 4,163.4 ms
    (~−3.6%); repeated 500-file runs ~0.83–0.86 ms/file (statistically
    neutral: lowering walker/conversion offsets the tiny legacy parse for
    most small files; per-file integrated cost stays bounded).
  - 136 KiB `typing.py` context: ~15–17 ms both (neutral).
  - synthetic 4.8 MB/67,130-decl Python context (above 256 KiB bound; legacy
    fallback): ~409–438 ms, HWM ~75.7–76.1 MB, RSS ~71.4–71.7 MB both (no
    memory regression; bound intentionally excludes large files to avoid
    fact-to-declaration transient doubling of ~4 MB).
  - frozen large-5m JS context unchanged: HWM ~69.4 MB, response SHA-256
    unchanged.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- New regression test asserts Python lowered declarations match legacy
  kind/name/range/signature/parent/own-scope and header-comment quirk returns
  no lowering artifact (forces fallback).

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  context/outline/edit parity exact over frozen Python corpus/fixtures;
  Python lowering regression test PASS; canonical `tools/check.sh` PASS
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 93.26 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 66 — Bounded JavaScript/TypeScript Core declaration lowering (2026-12-27)

### Change
- Added schema-driven `engine::frontends::javascript::declarations` neutral
  lowering for the bounded clean top-level JS/TS subset: `function_declaration`
  and single simple `variable_declaration` statements, optionally wrapped by a
  single `export_statement`; import statements emit no facts. Legacy-compatible
  range/signature/name spans are produced; classes, interfaces, enums, type
  aliases, namespaces, destructuring/multi-declarator/type-annotated variables,
  arrow/function/class initializers, multiline initializers and multiline
  headers return `None` so the helper falls back to legacy `parse_outline`.
  Wired into both procedural and generated JS frontend `declaration_lowering`.
- Consolidated DiagnosticSession summary fact accumulation into one flat
  `Vec<DeclarationFact>` (parent indices remapped incrementally per item)
  instead of retaining one heap `Vec` per top-level item and reallocating on
  `take_declaration_facts`; this removed the large JS retained-RSS regression
  observed in the first prototype.
- Helper open lowering is enabled for JS/TS clean sources <=6 MiB (Python stays
  <=256 KiB); edits/unsupported forms use legacy parse and share the runtime
  artifact cache. Added JS lowering regression test (supported exports/vars
  exact; class shape returns None).

### Parity and measurements (release, frozen corpora)
- Direct lowering probe over all JS/TS files in tests/fixtures + corpus-50k
  (9,138 files): **9,091 lowered with 0 mismatches** (exact kind/name/range/
  signature/parent/own-scope vs legacy); 47 unsupported files fall back.
- Helper end-to-end c73 (legacy) vs c75:
  - **9,000** JS/TS corpus files `context`: **0 response diffs**, identical
    aggregate hash; latency **8,589.5 → 7,718.2 ms** (~−10.1%, 0.954→0.858 ms/page);
  - 48 JS/TS fixture files `context` + `outline`: **0 diffs**;
  - frozen large-5m JS `context`: response SHA-256 identical; latency
    **404.1 → 376.1 ms** (~−6.9%); HWM **68,288 → 66,920 KiB** (−1.4 MiB),
    RSS 59,868→62,168 KiB (+2.3 MiB retained declarations/allocator nuance);
  - large-5m `context` + 4 edit responses: all SHA-256 exact (4/4), including
    work counters; edit-stream HWM ~95.4 MB vs 92.2 MB baseline (allocation
    order; edit latency neutral ~26–31 ms).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; JS lowering regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  JS/TS context/outline/edit parity exact over frozen corpus/fixtures; JS
  lowering regression test PASS; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application
  suites, release grammar qualification 7 tests in 93.47 s, package-list
  hygiene). M32 remains OPEN.

## Checkpoint 67 — Python Core declaration documentation parity (2026-12-27)

### Change
Closed the documentation-field gap in Python Core declaration lowering:
- Fixed docstring span calculation to use the Core body block's actual base
  offset (previously relative offset shifted docstring spans toward the
  declaration header).
- Added leading-comment documentation extraction matching legacy Python
  pending-doc behavior: contiguous preceding `#` comment lines at indentation
  >= declaration indentation form one documentation span; docstrings override
  them; decorated definitions check comments before the decorator start; blank
  lines/comments accumulate as legacy lexer trivia does.
- Expanded the Python lowering regression test to assert declaration
  documentation parity including multi-line leading comments and docstrings.

### Parity and measurements (release, frozen corpora)
- Full ParseResult field probe over all Python files in tests/fixtures +
  corpus-50k (4,576 files): **4,574 lowered exact** on kind/name/range/
  signature/parent/own-scope/documentation plus empty diagnostics and
  documentation_fragments; 2 same-line header-comment quirk files use bounded
  legacy fallback; **docdiff=0, diagdiff=0**.
- Helper end-to-end c75→c76: 500 frozen Python corpus `context` responses
  0 diffs (identical hash); 31 fixture Python `context`+`outline` 0 diffs.
  Integrated latency/memory unchanged within run noise (~6.1 MB HWM for the
  500-file sequential workload; no performance claim for documentation-only
  parity).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  Python corpus/fixture response parity exact; full Python lowered ParseResult
  probe docdiff=0/diagdiff=0; regression test PASS; canonical `tools/check.sh`
  PASS (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 95.86 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 68 — JS/TS variable lowering: multiple declarators, destructuring, arrow initializers (2026-12-27)

### Change
Extended bounded JS/TS Core declaration lowering (`javascript::declarations`):
- Multiple variable declarators in one statement (each declaration keeps the
  declaration start; non-last ranges end at their declarator end and the last
  includes the statement semicolon, matching legacy).
- Simple object/array destructuring patterns (shorthand/renamed/nested
  patterns, spread/rest, defaults with skipped initializers) emitting all bound
  identifier spans in source order with legacy pattern signature/range spans.
- Arrow-function variable initializers lower as Function with signature ending
  at `=>`; class expressions remain Value; function expressions remain
  unsupported fallback.
- Non-declaration top-level statements that legacy outline skips are ignored,
  while module/namespace-head statement quirks (`module.exports = ...`) are
  explicitly rejected to preserve legacy Module/nested-declaration behavior.
- Expanded JS lowering regression test with destructuring, multi-declarators,
  exported arrow and module.exports fallback.

### Parity and measurements (release, frozen corpora)
- Direct lowering probe over all JS/TS files in tests/fixtures + corpus-50k
  (9,138 files): **9,098 lowered exact with 0 mismatches** (was 9,091 at
  checkpoint 66; fallback reduced 47→40), all supported declarations match
  legacy kind/name/range/signature/parent/own-scope/documentation;
  40 unsupported files fall back.
- Helper end-to-end c76→c77:
  - **9,000** JS/TS corpus `context` responses: **0 diffs**, identical hash;
  - 48 fixture JS/TS `context`+`outline`: **0 diffs**;
  - frozen large-5m `context` + 4 edits: **4/4 JSON SHA-256 exact**;
  - sequential 9,000-file corpus timing noise-dominated (c76 9,718.6 ms vs
    c77 9,962.0 ms; HWM 22.7 vs 24.3 MB), no performance claim for this
    coverage-only extension.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; JS regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  JS/TS corpus/fixture/context-edit response parity exact; JS lowering
  regression test PASS; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application
  suites, release grammar qualification 7 tests in 104.00 s, package-list
  hygiene). M32 remains OPEN.

## Checkpoint 69 — JS/TS class/interface/enum/alias/namespace lowering and neutral leading documentation (2026-12-27)

### Change
Extended bounded JS/TS Core declaration lowering and split it by
responsibility (`declarations.rs` root/variables/patterns, `declarations_classes.rs`
class/interface, `declarations_stream.rs` shared flattened token-stream/header
helpers, `declarations_types.rs` function/enum/alias/namespace):
- Class declarations and methods/fields: legacy-compatible class range/signature,
  class parent scope, constructor/method bodies, bodyless/abstract methods,
  computed/string-literal/`get` direct-token method names, field initializers,
  TypeScript field type annotations and Core's arrow-type field
  misclassification handled as Value.
- Interface declarations and members over the flat Core interface body token
  stream: property/method signatures, optional markers, modifiers, doc
  comments, computed/index-signature skip behavior and legacy range/signature
  spans.
- Enum declarations/members, type aliases, namespace bodies, recursive
  `declare` wrapper lowering (including `declare class`/`const`), and
  TypeScript-annotated variable declarations.
- Function declarations now scan flattened green tokens with a
  legacy-compatible header scanner, covering bodyless/ambient declarations
  and legacy generic-constraint truncation behavior instead of rejecting.
- Neutral `DeclarationLowering::item_declaration_facts` now receives the
  pending leading-documentation span from the shared item driver (doc-comment
  accumulation/reset over preceding trivia); JS lowering attaches it to the
  first declared fact and tracks doc comments inside class/interface/enum/
  namespace bodies. Python keeps its frontend-owned documentation derivation.
- Regression test expanded with JSDoc class/interface members, interface index
  signature, type alias, enum, class and `declare class` TypeScript parity plus
  function-expression and module.exports fallback assertions.

### Parity and measurements (release, frozen corpora)
- Full ParseResult probe over all JS/TS files in tests/fixtures + corpus-50k
  (9,138 files), now including documentation equality: **9,111 lowered exact,
  0 mismatches** (was 9,098 exact at checkpoint 68; fallback reduced 40→27).
  Remaining 27 fallbacks: 23 JS fixtures using module.exports/function-expression/
  module-head quirks (or JSX document regions) and 2 TypeScript `.d.ts` files
  (`env-var.d.ts`, `hf-jinja-ast.d.ts`) whose Core top-level item parse is
  recovered/non-clean; all still serve exact legacy artifacts.
- Python release probe unchanged: 4,574/4,576 lowered exact (docdiff=0,
  diagdiff=0).
- Helper end-to-end c77→c78:
  - **9,000** JS/TS corpus `context` responses: **0 diffs**, identical hash;
  - 48 fixture JS/TS `context`+`outline`: **0 diffs**;
  - 18 TypeScript fixture files ×25 sequential `context` requests: response
    hashes identical; tiny IPC-dominated workload (450 requests 175.9→165.5 ms,
    HWM ~5.0→6.2 MB run-order noise), no performance claim for coverage.
  - frozen large-5m `context` + 4 edits: **4/4 JSON SHA-256 exact**.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; JS/TS lowering regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  JS/TS corpus/fixture/context-edit response parity exact; Python lowering
  probe unchanged exact; JS/TS lowering regression test PASS; canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 102.74 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 70 — First-principles fallback-elimination experiment: Core-owned module/class/function-expression lowering (2026-12-27)

### Hypothesis / experiment
Question: were the remaining 27 JS/TS legacy fallbacks a missing bounded
lowering gap, or a Core-owned parser/tree boundary? Competing alternatives:
(A) keep adding per-shape legacy heuristics and retain the fallback `parse_outline`
artifact cache; (B) let the frontend lower simple module/module.exports
statements, multiline class fields/inline comments and function-expression
initializers directly from flattened Core green tokens, eliminating fallback
parses without importing legacy code, caches, or duplicated state; (C) replace
the legacy outline artifact contract outright (not pursued because it changes
observable helper/declaration responses and would need owner direction).
Prototype B against the frozen oracle and the 9,138-file probe.

### Change
- Added frontend-owned module statement lowering over flattened Core tokens for
  simple `module`/`namespace` heads: reproduces legacy Module name span,
  range/signature, and open-scope behavior for identifier/object-literal
  `module.exports` assignments ending at `;`/EOF/`}`. Explicitly rejects
  arrow/function block bodies and when the Core item does not cover the
  remaining non-whitespace source (chained semicolon-less module assignments),
  preserving fallback parity.
- Removed the multiline class-field restriction; class fields now lower
  multiline array/object/arrow initializers and extend ranges through trailing
  same-line `//`/`/* */` comments to match legacy field scanning.
- Function-expression variable/field initializers now lower as Function with
  legacy signature span (`const name` / field name end) instead of falling
  back; class expression initializers remain Value.
- Regression test expanded with multiline static array field, inline comment
  field, function-expression initializer, simple module.exports assignment and
  explicit fallback assertions for arrow-body module blocks and chained module
  statements.

### Result / evidence
- Direct ParseResult probe over all JS/TS in tests/fixtures + corpus-50k
  (9,138 files), including documentation: **9,130 lowered exact, 0 mismatches**
  (was 9,111 exact at checkpoint 69); fallback reduced **27 → 8**. Nineteen
  files moved from legacy fallback to Core-owned lowering with zero field
  divergence.
- Remaining 8 fallbacks are no longer lowering-form gaps:
  - `entry.js`, `update-notifier.js`, `validate-engines.js`: Core top-level item
    parsing splits `module.exports = async ... => {` before the arrow body,
    while legacy module parsing treats the body as a namespace block and emits
    direct nested declarations;
  - `validate-lockfile.js`: three consecutive semicolon-less `module.exports`
    lines are one legacy Module span but separate Core top-level items;
  - `base-cmd.js`, `env-var.d.ts`, `hf-jinja-ast.d.ts`: Core top-level item
    parse is Recovered/non-clean, so the shared clean-summary driver rejects
    before lowering;
  - `javascript_remaining_gap.js`: JSX produces document regions, so the
    clean-summary driver rejects before lowering.
  This identifies the next frontier as Core parser clean-tree/statement-boundary
  ownership rather than more lowering quirks or legacy-parser replication.
- Python release probe unchanged: 4,574/4,576 lowered exact (docdiff=0,
  diagdiff=0).
- Helper end-to-end c78→c79:
  - **9,000** JS/TS corpus `context`: **0 diffs**, identical hash;
  - 48 fixture JS/TS `context`+`outline`: **0 diffs**;
  - 19 affected fixture files ×10 repeated `context`: **0 diffs**, identical
    hash (cache-warm, no timing claim);
  - cold 380-file copied absence workload (19 affected files ×20 unique paths,
    three fresh-helper runs): identical response hash every run; per-file
    context **5.61/5.66/6.16 ms (c78) → 5.04/5.62/5.87 ms (c79)**, HWM
    ~6.81–6.95 MB → ~6.80–6.85 MB (modest cold-open improvement, small
    workload, no broad performance claim);
  - frozen large-5m `context` + 4 edits: **4/4 JSON SHA-256 exact**.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; JS/TS lowering regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  JS/TS corpus/fixture/affected-workload/context-edit response parity exact;
  Python lowering probe unchanged exact; JS/TS lowering regression test PASS;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 120.96 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 71 — Core parser/tree ownership experiment: JS/TS statement boundaries, ambient declarations and heritage types (2026-12-27)

### Hypothesis / experiment
Checkpoint 70's 8 remaining fallbacks exposed Core clean-tree ownership gaps
rather than missing lowering shapes. Hypothesis: fixing procedural JS/TS
parser/tree boundaries removes legacy fallback without adding lowering quirks
or changing the artifact contract; JSX remains intentionally explicit under
T8 rather than silently marked complete.

### Change
- **JS postfix/tree boundary:** arrow functions are not valid member/call
  bases. The direct expression builder no longer applies postfix `[`/`.`/`(`
  to an `ARROW_FUNCTION` node, fixing `const f = () => {}\n[...].forEach(...)`
  where the next line was swallowed as a subscript on the arrow and broke all
  subsequent statements (base-cmd.js false recovery).
- **Async identifier arrows:** added `async ident => body` parsing alongside
  existing `async (...)=>` and identifier arrows; update-notifier item
  boundary now stays one owner item instead of splitting `module.exports =
  async` / `npm => {...}`.
- **TypeScript bodyless/ambient functions:** `JsParser` now carries explicit
  frontend `typescript` identity; TypeScript function declarations may end
  cleanly at line break/EOF/`}` when no body/semicolon is present (env-var
  ambient `export function ...: void` no longer emits a spurious missing-token
  recovery).
- **TypeScript class heritage:** `extends` is a LeftHandSideExpression plus
  optional type arguments, not a full binary expression; `extends
  Literal<number>` / `Literal<Map<Expression, Expression>>` are parsed as
  superclass + `TYPE_PARAMETERS` instead of relational `<` plus object literal
  recovery (hf-jinja-ast.d.ts clean parse).
- **JSX explicit gap preserved:** procedural JSX token remains OPAQUE so
  snapshots continue to report `partial/opaque_unsupported_syntax` and
  `opaque_regions` instead of silently claiming complete JSX support.
- Added parser regressions in `tests/core_language_regressions.rs` for async
  identifier arrows + statement boundary after arrow, generic `extends` +
  bodyless TypeScript function, and explicit JSX opacity.

### Result / evidence
- Direct ParseResult probe over all JS/TS in tests/fixtures + corpus-50k
  (9,138 files), including documentation: **9,132 lowered exact, 0 mismatches**
  (was 9,130 at checkpoint 70); fallback reduced **8 → 6**. Newly lowered exact:
  `base-cmd.js`, `hf-jinja-ast.d.ts`.
- Helper c79→c80b: **9,000 corpus `context` 0 diffs**; large-5m `context` + 4
  edits **4/4 exact**. 48 fixture responses differ only on 3 files (6
  context/outline responses) and only in `status`/`diagnostics` keys:
  - `base-cmd.js`: recovered/5 spurious diagnostics → complete/0;
  - `env-var.d.ts`: recovered/1 spurious diagnostic → complete/0 (lowering
    still falls back because legacy function header spans to EOF across
    subsequent items);
  - `hf-jinja-ast.d.ts`: recovered/16 spurious diagnostics → complete/0;
  declarations/ranges/documentation and all other files unchanged.
- Remaining 6 fallbacks are legacy-compatibility contract boundaries:
  3 module arrow-body block quirks (`entry.js`, `update-notifier.js`,
  `validate-engines.js`), 1 chained semicolon-less module exports
  (`validate-lockfile.js`), 1 cross-item legacy function header span
  (`env-var.d.ts`), and 1 intentionally explicit JSX opaque region
  (`javascript_remaining_gap.js`).
- Cold 150-file copied workload (base-cmd/hf-jinja/env-var ×50 unique paths,
  3 fresh-helper runs): per-file context tokens **6.57/6.49/6.97 ms (c79) →
  6.93/7.29/7.22 ms (c80b)**, HWM ~6.14–6.20 MB → ~6.66–6.71 MB — small
  workload shows modest cold overhead for the cleaner parser/lowering path,
  no broad performance claim; 9,000-file corpus hash unchanged.
- Python probe unchanged: 4,574/4,576 exact (docdiff=0, diagdiff=0).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; parser regressions **7/7 PASS**.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  9,000 corpus/large-5m response parity exact; documented 3-file fixture
  diagnostics/status improvements only; Python lowering probe unchanged exact;
  parser regressions 7/7 PASS; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application
  suites, release grammar qualification 7 tests in 95.90 s, package-list
  hygiene). M32 remains OPEN.

## Checkpoint 72 — Comparative artifact-source experiment and Core-tree declaration lowering (2026-12-27)

### Hypothesis / comparative experiment
First-principles question: should declaration-only workspace/relationship and
runtime paths eliminate legacy `parse_outline` and use Core-derived artifacts
everywhere? Two measurements over all 13,714 Core-language files in
`tests/fixtures` + `corpus-50k`:
- Legacy lightweight outline parse total: **~442–496 ms** (probe-order variance).
- Full-syntax Core diagnostic summary + declaration facts: **3,659.4 ms**
  (13,706/13,714 eligible), ~7.4× slower.
- Selective Core `ParsePlan::Outline` / `Surface` top-item parsing:
  **2,494.3 / 2,489.5 ms**, ~5.6× slower than legacy.
Conclusion: Core summary/selective parsing cannot replace the legacy outline
scanner for declaration-only workspace/relationship indexing without a large
latency regression. However, when a retained Core tree is *already* materialized
by `ApplicationRuntime::new`, parsing the same source again with the legacy
outline parser is pure duplicated computation.

### Change
- Added neutral `engine::facts::declaration_facts_from_tree` and
  `IncrementalSession::declaration_facts`: walk top-level Core tree children
  with root trivia/doc accumulation, invoke frontend-owned lowering per item,
  shift parent scopes, and return `None` for dirty/opaque/unlowered trees so
  callers preserve legacy fallback.
- `ApplicationRuntime::declarations` for retained Core sessions now lowers facts
  from the existing Core tree and caches the adapted `ParseResult`; legacy
  `parse_outline` runs only when tree lowering declines (same 6 JS + 2 Python
  known fallback files). `CoreDiagnostics`/outline-only paths unchanged.
- Added a structured fast path for simple body-bearing function declarations in
  JS/TS lowering to avoid flattening the whole function body token stream per
  item on large generated files; complex/generic forms still use the shared
  header scanner.
- Added runtime regression test covering JS/TS/Python tree-lowered declaration
  parity (including documentation through cached artifact), edit recomputation,
  and legacy fallback for module-arrow quirks.

### Result / evidence
- Tree-facts parity probe over all Core-language fixtures + corpus-50k
  (13,714 files, including documentation): **13,706 lowered exact, 0
  mismatches**; remaining 8 are the known 6 JS + 2 Python fallbacks.
- Direct JS/TS probe unchanged **9,132/9,138 exact**; Python probe unchanged
  **4,574/4,576 exact**.
- Integrated `ApplicationRuntime::declarations` measurements (release,
  alternating baseline/new, 3 runs, exact declaration hashes):
  - 500 corpus JS/TS files open + declarations: aggregate declaration time
    **22.4 / 28.7 / 26.4 ms → 8.0 / 7.9 / 7.0 ms** (~3.2× faster; hash
    `aec5c2e04601afc3` exact both); open timing noise unchanged.
  - large-5m JS (104,694 declarations): **50.3 / 57.2 / 54.8 ms → 53.6 / 57.8 /
    51.0 ms** (~equal within noise; hash `36c364b86903ade5` exact both);
    process HWM ~154,104–154,184 kB both (retained tree dominates).
  - Helper c80b→c81: **9,000 corpus context 0 diffs**; 48 fixture 0 diffs;
    large-5m `context` + 4 edits **4/4 JSON SHA-256 exact** (helper uses
    diagnostics-only path so unchanged; 9,000 run timing noisy, no claim).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; runtime regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  helper 9,000 corpus/fixture/large-5m response parity exact; direct JS/TS and
  Python lowering probes unchanged exact; tree-facts parity 13,706 exact;
  runtime regression test PASS; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application suites,
  release grammar qualification 7 tests in 90.31 s, package-list hygiene).
  M32 remains OPEN.

## Checkpoint 73 — Selective Core declaration-cost breakdown and single-parse helper sync artifact reuse (2026-12-27)

### Comparative experiments
1. **Can selective declaration-only Core parsing over shared tokens close the
   legacy-vs-Core workspace indexing gap?** Measured on 13,714 Core-language
   files (fixtures + corpus-50k), release build:
   - JavaScript (4,575 files): legacy `parse_outline` 172.0 ms; Core plain
     `tokenize` 155.9 ms; `tokenize_document` 204.2 ms; Outline-plan item parse
     526.2 ms.
   - TypeScript (4,563 files): legacy 175.1 ms; tokenize 160.1 ms;
     tokenize_document 282.1 ms; Outline items 547.5 ms.
   - Python (4,576 files): legacy 93.8 ms; tokenize 197.1 ms;
     tokenize_document 322.3 ms; Outline items 642.7 ms.
   Earlier checkpoint-72 totals: full Core summary+facts 3,659.4 ms; selective
   Outline/Surface 2,494.3/2,489.5 ms vs legacy 442–496 ms. Result: JS/TS Core
   lexing alone is near the legacy whole-parse cost, but tree/selective parsing
   adds ~3×; Python Core lexing alone is already ~2.1× legacy total. A token-only
   Core projection could only compete for JS/TS and would effectively require
   another parser (duplicating legacy outline knowledge) plus Python lexer work;
   not retained. The lightweight legacy outline scanner remains justified for
   declaration-only workspace/relationship indexing.
2. **Artifact-provenance/computation duplication inside helper sync:** helper
   `index_source_parsed_with_before_verified` with no supplied parsed artifact
   parsed the same source twice — once inside the workspace index and again
   inside the relationship index. Prototype parses once in helper workflow and
   binds the resulting `ParseResult` to both workspace and relationship updates.

### Change
- Helper workspace refresh (`index_source_parsed_with_before_verified`, used by
  `sync`, `sync_paths`, `register_paths`, stale-search refresh) now parses once
  when no bound artifact is supplied and reuses that artifact for both the
  workspace index and relationship snapshot. Existing bound-artifact callers
  (runtime open/context/edit) are unchanged.

### Result / evidence
- Sync-path integrated benchmark (scale helper, fresh process, single
  `sync_paths` request):
  - 189 corpus JS files (~2 MB): first run **52.7 → 28.2 ms**; alternating runs
    **34.6/34.9/39.7 ms → 30.5/31.2/35.7 ms** (~10–15% faster), response JSON
    exactly equal (hash `edb249d8a3958a01`).
  - 800 corpus JS files (~8.4 MB): **152.6/150.4/150.2 ms → 116.7/115.1/115.4
    ms** (~1.3× faster, 0.188 → 0.144 ms/file); response JSON exactly equal
    (hash `3f0deb42ed915533`) across all runs.
  - HWM tradeoff observed: 189-file ~3.63–3.64 MB → ~5.36–5.44 MB; 800-file
    ~4.78–4.79 MB → ~6.33–6.45 MB (~+1.6 MB peak, allocator/live-artifact
    overlap); reported explicitly, not hidden by the speed gain.
- Helper c81→c82: **9,000 corpus `context` 0 diffs**; 48 fixture 0 diffs;
  large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  helper 9,000 corpus/fixture/large-5m and sync_paths response parity exact;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 95.92 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 74 — Cross-capability artifact-provenance unification: seed lazy workspace cache from runtime artifacts (2026-12-27)

### Hypothesis / experiment
Runtime (`ApplicationRuntime` outline cache), helper documents, lazy workspace
source+parsed cache, and relationship snapshots each owned different parsed
artifacts for the same verified source. After helper `context` opened a Core
document and lowered/reused one `Arc<ParseResult>`, a later `search` in the lazy
workspace index still missed its cache, re-read the source, and parsed a second
legacy outline artifact. Prototype: seed the bounded lazy workspace cache with
the already-shared runtime source/parsed allocations keyed by verified source
identity, and validate/track cache state correctly.

### Change
- Added `SourceBackedWorkspaceIndex::seed_parsed_verified`: validates matching
  source text, language, and `VerifiedSource` identity against the indexed
  file, captures the provider stamp, and inserts shared `Arc<str>` source +
  `Arc<ParseResult>` into the bounded cache without cloning either allocation.
- Refactored lazy cache insertion into `insert_cache`: replacing an existing
  entry now removes its old bytes/order entry before insertion (fixing byte
  accounting leak) and evicts deterministically under the cache byte limit.
- Exposed helper `WorkspaceIndexStore::seed_parsed_verified` (eager index no-op;
  lazy index seeds) and `Service::seed_workspace_parsed`; helper
  `context`/`outline`/`sync` seed after successful index update when the runtime
  already holds the parsed `Arc` and shared source Arc.
- Prototyped and rejected seeding transient standalone `sync_paths` local parses:
  it changed stats and raised 800-file sync HWM (~6.3 → ~22.4 MB) for no
  runtime-shared allocation benefit; only runtime-owned shared artifacts are
  seeded.
- Added lazy-index regression test for identity validation, `Arc` reuse
  (`Arc::ptr_eq`), missing/mismatched rejection, and bounded byte accounting
  across repeated replacements.

### Result / evidence
- Integrated scale-helper workflow on frozen large-5m copy: `context
  src/large.js` then `search name=fn_40000 path=src/large.js`, 3 alternating
  fresh-helper runs:
  - search latency **51.0 / 57.4 / 57.7 ms → 8.9 / 7.7 / 10.6 ms** (~5.5–7×
    faster); response JSON exact (hash `87e4dd68ea759991`);
  - process HWM **73.2–73.3 MB → 67.0–67.3 MB**; RSS after search **~73.2 MB →
    ~62.5 MB** (sharing runtime parsed artifact removes the duplicate lazily
    parsed legacy artifact);
  - context latency ~434–495 ms → ~472–496 ms (within noise), responses exact.
- Helper c82→c85: **9,000 corpus `context` 0 diffs**; 48 fixture 0 diffs;
  large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**; 800-file `sync_paths`
  response exact (hash `3f0deb42ed915533`; timing within noise).
- Lazy-index regression tests 2/2 PASS.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  helper 9,000 corpus/fixture/large-5m/workflow response parity exact;
  lazy-index regression tests 2/2 PASS; canonical `tools/check.sh` PASS
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 98.96 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 75 — Scale-check target artifact reuse through verified lazy workspace cache (2026-12-27)

### Hypothesis / experiment
Helper `--scale` live checks build target snapshots on demand and deliberately do
not retain full target snapshots (bounded memory contract). Each repeated
`context` request on an importing file previously re-read every resolved target
source and ran legacy `parse_outline` again for the same verified target. Test:
share the bounded lazy workspace source+parsed cache (keyed by verified source
identity) between checks target extraction and workspace lookup, seeding it on
first target parse and reusing the shared parsed artifact on later requests
while still verifying current source freshness.

### Change
- `ScaleSnapshots` receives the helper workspace index store; for target files
  outside open documents it verifies source identity and consults
  `cached_parsed_verified`, falling back to one legacy parse and seeding the
  bounded lazy workspace cache via `seed_parsed_verified`. Primary/open
  documents continue reusing their runtime shared outline artifact; full target
  relationship snapshots remain request-local.
- Kept `seed_parsed_verified` source equality fast path (`ptr::eq` when caller
  shares the same source allocation, fallback string equality otherwise).

### Result / evidence
- Scale helper checks workload: 8 imported targets (~500 KiB each, ~4 MiB
  total) + importing `main.js`, 4 repeated `context` requests after
  `sync_paths`, 3 runs:
  - `helper-c85` times ~159–179 ms first then ~160–166 ms subsequent; totals
    **639.6 / 674.4 / 674.0 ms**.
  - `helper-c87` ~171–179 ms first (initial parse+seed) then ~130–138 ms
    subsequent; totals **574.6 / 582.1 / 575.8 ms** (~15–18% lower total,
    ~18–20% lower repeated requests).
  - Context response hashes **exact** (`adcbb7daf8870004`) across all runs.
  - HWM tradeoff: **~28.9–29.0 MB → ~35.9–36.1 MB** (~+6–7 MB) from the bounded
    16 MiB workspace source+parsed cache retaining target artifacts; no full
    target snapshots are retained and cache remains bounded.
- Smaller 8×~123 KiB target workload (5 repeats): totals 236.6/249.4/240.7 ms →
  207.3–212.9 ms (~13% lower), exact hashes, HWM ~14.8–15.2 → ~16.7–16.8 MB.
- Helper c85→c87: **9,000 corpus `context` 0 diffs**; 48 fixture 0 diffs;
  large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; lazy workspace regression tests 2/2 PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  helper 9,000 corpus/fixture/large-5m/check-workflow response parity exact;
  lazy workspace regression tests 2/2 PASS; canonical `tools/check.sh` PASS
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 93.75 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 76 — Frontend-owned JS/TS streaming declaration projection (2026-12-27)

### Hypothesis / architecture question
The JS/TS declaration-only artifact used by `parse_outline`, workspace index,
relationship extraction, helper sync and incremental edit reuse was implemented
by a ~1,500-line streaming parser under `frontends/js_ts/outline/`, separate
from the engine frontend that already owns the Core tree parser and shared
canonical `engine::js_lex::Scanner`. Move that streaming parser implementation
into the engine JS/TS frontend over the same shared scanner, emitting neutral
`DeclarationFact`/`Span`s, leaving the legacy outline module as a thin result
adapter. Goal: one language-knowledge owner for JS/TS declaration extraction
without changing speed, outputs or artifact consumers.

### Change
- Added `engine::frontends::javascript::outline_projection`:
  - `stream` adapter over canonical `engine::js_lex::Scanner` (streaming,
    token-vector-free, preserves grouped-operator splitting and lexical
    semantics);
  - `members`/`decl` streaming walker emitting neutral `DeclarationFact`s and
    unclosed-delimiter spans directly (no intermediate mirror declarations);
  - `types` with JS/TS modifier/statement-starter vocabulary moved from legacy
    `grammar.rs`; module size allowlist entry moved with the reviewed member
    scanner file.
- Replaced `src/frontends/js_ts/outline/mod.rs` with a 63-line adapter mapping
  `DeclarationFact`/spans to legacy `ParseResult`; deleted legacy
  `outline/decl.rs` and `outline/members.rs` (~1,100 duplicated lines).
- Kept old streaming token adapter only under `cfg(all(test, feature =
  "analysis"))` for its legacy lexer-equivalence test; gated now-analysis-only
  grammar helper accordingly.

### Result / evidence
- `parse_outline` output hash exact over all **9,138** JS/TS files in
  `tests/fixtures` + `corpus-50k` (declaration kind/name/range/signature/parent/
  own-scope/documentation, diagnostics, documentation fragments all identical).
- Helper c87→c88: **9,000 corpus `context` 0 diffs**; 48 fixture 0 diffs;
  large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**.
- 800-file `sync_paths` responses exact (hash `3f0deb42ed915533`); timing/HWM
  unchanged within noise: c87 122.6/134.2/129.0 ms HWM ~6.4–6.5 MB; c88
  124.3/128.7/120.9 ms HWM ~6.2–6.3 MB.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; architecture rules and featureless/default/
  analysis/application checks clean.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  9,000 corpus/fixture/large-5m/sync_paths response parity exact; 9,138-file
  `parse_outline` hash exact; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application suites,
  release grammar qualification 7 tests in 92.93 s, package-list hygiene).
  M32 remains OPEN.

## Checkpoint 77 — Python streaming declaration projection and shared frontend outline ABI (2026-12-27)

### Hypothesis / architecture question
Extend frontend-owned declaration extraction to Python and remove the remaining
duplicated legacy Python lexer/parser implementation. Also unify the streaming
token/cursor ABI shared by JS/TS and Python declaration-only projections so
frontends own language parsing while generic lookahead/containers live once in
`engine::frontends::shared::outline_stream`.

### Change
- Added generic `engine::frontends::shared::outline_stream` (TokenKind/Token/
  TokenSource/Cursor + neutral `DeclarationProjection` container); JS/TS
  projection now reuses it instead of owning duplicate cursor types.
- Added `engine::frontends::python::outline_projection`:
  - `lexer` moved from legacy `src/lexer/python.rs` over shared token ABI;
  - `mod` streaming Python declaration walker emitting neutral
    `DeclarationFact`/spans directly (docstrings, leading comments, decorators,
    async def/class/indent rules preserved).
- Replaced `src/python/mod.rs` with a 59-line adapter mapping neutral facts to
  legacy `ParseResult`; deleted `src/lexer/python.rs` and removed its legacy
  lexer module registration.

### Result / evidence
- `parse_outline` output hash **exact** over all **4,576** Python fixtures +
  corpus-50k files; JS/TS 9,138-file hash rechecked exact after shared token ABI
  extraction.
- Helper c88→c89:
  - **9,000 corpus `context` 0 diffs**; 48 JS/TS fixture 0 diffs;
    large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**;
  - Python 500-file corpus `context` **0 diffs** (same hash
    `5ee47fbf0acf94ac`), 31 Python fixtures `context`+`outline` **0 diffs**;
  - Python 500-file timing/HWM within noise (~0.83 ms/request; no claim).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; architecture rules and featureless/default/
  analysis/application checks clean.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  JS/TS 9,000 corpus/fixture/large-5m and Python 500 corpus/31 fixture response
  parity exact; 9,138 JS/TS + 4,576 Python `parse_outline` hashes exact;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 97.70 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 78 — Negative comparative experiments: Core lexical reuse in relationship extraction and removing Core-tree declaration lowering (2026-12-27)

### Experiment 1 — Engine-frontend tokenization for passive relationship extraction
Hypothesis: since engine frontends now own JS/TS/Python lexical scanners, passive
relationship extraction (`relationship_snapshot` / workspace sync / checks)
could tokenize Core-language sources through `Frontend::tokenize` + borrowed
lossless-token view instead of application's own lexical scanner.
Prototype: for JS/TS/Python, call engine frontend tokenize, construct
`BorrowedTokenView`, materialize the application token stream, with existing
scanner fallback for embedded syntax constructs.
Result over all 13,714 fixture + corpus files:
- Relationship snapshot hash: **exact** (`ORACLE_EXACT`), proving lexical parity.
- Runtime: **5.63 s → 8.72 s** (+55%), peak RSS **6.70 MB → 6.84 MB**.
The added lossless token vector + view-to-token materialization dominates this
latency-sensitive path; the prototype was reverted. Application's single-pass
relationship scanner remains only for this cross-capability tier, while the
active path keeps sharing borrowed runtime lossless tokens (checkpoint 64).
A future unification requires a zero-copy borrowed frontend-token slice (no
second owned token vector) rather than materialization.

### Experiment 2 — Removing Core-tree declaration lowering in favor of streaming projections
Hypothesis: now that JS/TS/Python streaming declaration projections are
engine-owned and exact for every file, runtime/helper summary opening could stop
collecting declaration facts during Core item parsing and instead call the
streaming projection. Measured over 13,714 files:
- Plain Core diagnostic summary: **3,558.1 ms**.
- Summary collecting declaration facts during item parse: **3,619.4 ms**
  (+61.3 ms, ~1.7% over plain summary).
- Streaming `parse_outline` projection: **533.6 ms**.
On large-5m JS (104,694 declarations): plain summary ~231–281 ms, collecting
summary ~235–273 ms (within noise), streaming projection **36–40 ms**.
Result: collecting facts during the Core parse already paid for diagnostics is
an order of magnitude cheaper than a second streaming parse on corpus files and
comparable on large declaration-heavy files; Core-tree lowering remains the
fast primary runtime/helper path, while engine-owned streaming projection is
the exact fallback for the 8 known shapes.

### Outcome
- No production change retained this checkpoint; both comparative experiments
  are negative and preserve the frozen oracle and helper parity.
- Frozen 13,714-file relationship snapshot oracle and 9,138 JS/TS + 4,576
  Python `parse_outline` hashes remain exact.

### Verification
- Docs-only checkpoint; frozen relationship snapshot oracle and declaration
  hashes unchanged (no production source modified). Canonical `tools/check.sh`
  PASS (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 106.85 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 79 — Zero-copy borrowed frontend-token passive extraction experiment and view fast path (2026-12-27)

### Experiment — zero-copy borrowed frontend token slice for passive extraction
Hypothesis: avoid materializing a second owned token vector by borrowing engine
frontend `LexedSource` tokens directly through an optimized `BorrowedTokenView`
for passive relationship extraction (JS/TS/Python), retaining custom scanner
fallback for embedded constructs.
Result on 13,714 fixture + corpus files:
- Relationship snapshot hash **exact** (`ORACLE_EXACT`).
- Runtime after fusing BorrowedTokenView validation/classification into one
  table-driven pass: **5.8–6.0 s** vs custom single-pass scanner baseline
  **4.8–5.0 s** (~+20%), peak RSS ~6.9–7.3 MB vs ~6.5–6.7 MB.
- Even zero-copy, engine lossless token vector production plus borrowed-view
  index construction exceeds the cost of the lightweight relationship scanner
  on this passive path; extraction unification prototype was reverted.

### Retained change
- Optimized `BorrowedTokenView::new`: instead of rescanning token specs per
  token (`kind_name` linear spec search in JS/Python checks), precompute
  `kind_map`, embedded-token rejection and string-kind lookup tables once per
  language and fuse validation/mapping into the single token pass. This
  accelerates the active runtime-token relationship path without changing
  lexical semantics.

### Result / evidence
- Helper c89→c90 active large-5m `context`: **555.2/524.2/517.7 ms →
  519.8/504.1/503.5 ms** (~2–5% faster; responses exact hash
  `87e4dd68ea759991`; HWM ~65.6–65.9 → ~67.2 MB within run/allocator noise).
- Helper c89→c90: **9,000 corpus `context` 0 diffs**; 48 JS/TS fixture 0 diffs;
  Python 500 corpus `context` 0 diffs (same hash `5ee47fbf0acf94ac`);
  large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  9,000 corpus/fixture/Python/large-5m response parity exact; canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 97.02 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 80 — Incremental declaration-fact ownership across DiagnosticSession edits (2026-12-27)

### Hypothesis / architecture question
`DiagnosticSession` summary edits previously discarded collected declaration
facts (`declaration_facts = None`) after every incremental reparse, forcing
callers that still hold a fact-collecting diagnostics session to re-run legacy
outline extraction after edits. Extend the existing summary edit machinery to
own and update neutral declaration facts incrementally using per-item fact
counts, prefix reuse, middle item lowering during the already-required reparse,
and validated suffix shifts; invalidate conservatively when any span touches
the edit or parent/source mapping is uncertain.

### Change
- `parse_clean_items`/`SummaryState` track per-item fact counts while facts are
  collected; `take_declaration_facts` clears counts with consumed facts.
- Summary edit path lowers only middle items when facts are retained, then
  merges facts in `summary::merge_edit_declaration_facts`:
  - prefix facts reused unchanged;
  - middle facts parent indices rebased by prefix fact count;
  - suffix facts accepted only when every name/range/signature/documentation
    span starts at/after old edit end, then shifted by byte delta with parent
    indices remapped; otherwise `None` fallback.
- Added regression test covering multiple sequential edits on JavaScript,
  TypeScript and Python sources with final lowered artifact exact against
  `parse_outline` (declarations, scopes, documentation, diagnostics).

### Result / evidence
- Library `ApplicationRuntime::diagnostics_only` large-5m workflow: open
  collecting facts, apply 10 edits, then retrieve artifact (`lower_outline_artifact`
  after edits vs baseline consuming facts at open + legacy `parse_outline` at end):
  - Baseline total **87.8 / 94.3 / 102.7 ms** (artifact fallback 36.1 / 39.0 /
    45.2 ms) vs incremental **75.1 / 61.7 / 76.2 ms** (artifact retrieval
    1.0 / 0.9 / 1.1 ms), ~25–30% lower total latency; artifact hash exact
    `70723e64ac54ed0f` with 104,694 declarations.
  - HWM tradeoff: **~74–75 MB → ~77–79 MB** (+~4–5 MB) while facts remain
    retained in summary memory; exactness preserved only while facts unconsumed;
    helper open path consumes facts on first lowering and therefore pays no
    edit-time fact-maintenance overhead.
- Helper c90→c91: **9,000 corpus `context` 0 diffs**; 48 fixture 0 diffs;
  large-5m `context` + 4 edits **4/4 JSON SHA-256 exact**.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol **47/47 PASS**; new regression test PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper protocol 47/47;
  helper 9,000 corpus/fixture/large-5m response parity exact; incremental edit
  regression test PASS; canonical `tools/check.sh` PASS (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 95.18 s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 81 — Certified incremental updates for local numeric edits and lazy-index name stability (2026-12-27)

### Problem / architecture question
Helper scale edit refresh on the 5 MB / 104,694-declaration corpus file took
~270 ms for a one-character edit inside a function body numeric literal. Two
capabilities independently fell off their incremental paths and recomputed
whole-file state:

1. Relationship `RelationshipIndex` numeric fast path required `minimal_edit`
   to cover an entire identifier-boundary token (`isolated_digits`).
   Changing one digit of `26000` yields a one-character minimal edit, so the
   certificate failed and the update rebuilt a full lexical snapshot /
   `remote_name_index` (~250 ms and ~160 MB transient peak).
2. `SourceBackedWorkspaceIndex` had no incremental lazy update; every edit
   rebuilt all front-coded declaration names, hash refs and qualified refs
   (~12 ms for 104k declarations) even when declaration names and scopes were
   unchanged.

### Change
- Relationship incremental certificate (`isolated_digits`) now accepts edits
  inside a numeric token when the maximal identifier-byte run around the edit
  consists only of digits/dots and is not adjacent to quote/backtick
  boundaries; quoted digits and identifier-embedded digits still fall back.
  The shared `patch_snapshot` numeric-literal path uses the same certificate.
- Lazy workspace index implements `upsert_bound_parsed_incremental_verified`:
  when ordered declaration names and parent-scope indices match pairwise, the
  compact front-coded name table, hash refs and qualified refs stay identical;
  only source identity/revision advance and the stale parsed cache entry is
  dropped for reseeding. Any name/parent change returns `Ok(None)` to full
  replacement.
- Tests: lazy index body-edit incremental update + rename fallback parity, and
  relationship partial numeric literal patch matching a fresh snapshot with
  quoted/identifier boundary negatives.

### Rejected exploratory prototype
Retaining DiagnosticSession declaration facts across helper edits (so helper
`sync` lowers facts after runtime edit instead of `incremental_outline_parse`)
was measured and reverted: sequentializing runtime apply before
structural/relationship work plus fact lowering/artifact rebuild slowed 5 MB
body/rename sync ~31–32 ms → ~34–35 ms and open ~380 → ~412 ms; the dominant
cost was relationship/index recomputation, addressed above. Library-only
retained-fact edit workflows keep the earlier checkpoint 80 result.

### Result / evidence
- Helper c91→c94 on 5 MB corpus file, body numeric literal edit
  (`return x + shared_2 + 26000` ↔ `26001`, 10 sequential edits):
  - c91 baseline median **265.9 / 269.7 ms** (min ~146 ms), HWM
    **250–260 MB**.
  - c94 median **15.7 / 14.2 ms** (min **10.6–10.8 ms**), HWM
    **88.2 MB** (~18× lower edit latency, ~65% lower peak RSS).
  - Large-file responses differ only in
    `relationship_delta.coverage_uncertain` false→true for the existing
    truncated-active-snapshot fast path (more conservative; all other fields
    exact). On a 200-function fixture, all context/edit responses are exact.
- Rename edit parity (`compare_context_edit` 4/4 JSON SHA-256 exact):
  `73171f6e052b`, `1b7273640029`, `503448429524`, `85fc8a5c1984`.
- Helper c91→c94: **9,000 corpus `context` 0 diffs**; **48 JS/TS fixture
  0 diffs**; Python 500 corpus same hash `5ee47fbf0acf94ac`.
- Frozen **13,714-file relationship snapshot oracle: exact**.
- Helper protocol **47/47 PASS**; new lazy-index/relationship tests PASS.

### Verification
- Frozen 13,714-file relationship oracle exact; helper parity suites exact;
  protocol 47/47; new lazy-index/relationship tests PASS; canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 94.82 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 82 — Incremental lazy-index single top-level declaration rename (2026-12-27)

### Problem / architecture question
After checkpoint 81, a body literal edit on the 5 MB / 104,694-declaration file
dropped to ~13–15 ms, but renaming one declaration (`fn_26000` ↔ `gn_26000`)
still took ~30–34 ms. Profiling the lazy workspace index showed the full rename
rebuild spent ~8–12 ms sorting ~104k declaration names, plus ~1 ms FrontNames
build, ~0.5 ms hash refs and ~0.5–0.8 ms qualified refs. The lazy index stored
sorted front-coded names with position-encoded name ids, so the previous
unchanged-set fast path did not cover a rename that changes the sorted name
set.

### Change
- Added a streaming `FrontNamesBuilder` + `FrontNames::for_each_name` and a
  single-rename classifier/patch in `workspace/lazy/rename.rs`:
  - classify requires unchanged declaration count, pairwise-equal parent scopes,
    and exactly one changed declaration name; nested scopes fall back because
    qualified chains may change.
  - removal/insertion/replacement of one unique name (and the set-unchanged
    rename case) is merged in sorted order directly from the old front-coded
    table, rebuilding FrontNames + normal/wide hash refs in one O(names) scan
    without re-sorting or materializing `Vec<String>`.
  - cache invalidation, revision/identity advance, pending-ref handling and
    retained-byte bounds match full replacement; limit-crossing, nested or
    multi-declaration renames return `Ok(None)` for the full-replacement path.
- Full lazy-index rebuilds now sort `Vec<&str>` borrowed from source/parsed
  spans instead of allocating an owned `Vec<String>`.
- Tests cover same-name body edits, all single-rename set cases against fresh
  full rebuilds, wide-ref (>65,535 unique names) rename, and conservative
  fallback for nested/multi-declaration renames.

### Result / evidence
- Helper c94→c96 on 5 MB corpus file, rename `fn_26000` ↔ `gn_26000`
  (10 sequential edits):
  - c94 median **30.4–34.3 ms** (min 27.2–29.4 ms) vs c96 median
    **19.6–23.4 ms** (min **18.5–21.6 ms**), ~30–43% lower edit latency.
  - HWM ~103–107 MB vs ~103–105 MB (unchanged within noise).
  - Rename response parity (`compare_context_edit` 4/4 JSON SHA-256 exact):
    `73171f6e052b`, `1b7273640029`, `503448429524`, `85fc8a5c1984`.
- Numeric body-edit latency remains ~13–18 ms; small fixture context/edit
  responses exact.
- Helper c94→c96: **9,000 corpus `context` 0 diffs**; **48 JS/TS fixture
  0 diffs**; Python 500 corpus same hash `5ee47fbf0acf94ac`.
- Frozen **13,714-file relationship snapshot oracle: exact**.
- Helper protocol **47/47 PASS**; lazy-index tests **5/5 PASS** (including wide
  refs and incremental-vs-fresh parity).

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper parity suites
  exact; protocol 47/47; lazy-index tests 5/5 (including wide refs and
  incremental-vs-fresh parity); canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application suites,
  release grammar qualification 7 tests in 85.68 s, package-list hygiene).
  M32 remains OPEN.

## Checkpoint 83 — Monotonic linear parameter setup in relationship analyzer (2026-12-27)

### Problem / architecture question
Profiling first helper `context` open on the 5 MB / 104,694-declaration file
(~405–420 ms) showed the runtime summary parse dominated (~255–271 ms), with
relationship active extraction next (~140–152 ms). Inside active extraction:
stream/borrowed-token setup ~10.5 ms, declaration compaction ~7.4 ms, analyze
~130 ms. Splitting `Analyzer::new` setup (~58 ms) showed parameter extraction
~42 ms, nested-binding scan ~8.3 ms, parameter-token skip scan ~5.5 ms, sort
~1.9 ms. Parameter extraction ran two full-stream `partition_point` binary
searches and token slicing for **every** declaration—including value/class
declarations whose signatures contain no `(`—costing repeated O(log tokens)
lookups across 104k declarations already in source order.

### Change
- Added `parameter_names_for_declaration_in_range_into` and, in analyzer setup,
  use one monotonic token cursor over declaration signature ranges when all
  declaration signature starts are nondecreasing; non-monotonic declaration
  orders fall back to the original binary-search helper.
- Added byte-level `(` precheck in `parameter_bounds_in_signature` and both
  declaration parameter-name helpers so signatures with no parameter-list
  opening byte return before token slicing/searching.
- Added unit test comparing monotonic range extraction against the original
  binary-search helper on JavaScript/TypeScript/Python declarations (including
  functions, typed functions, values and classes).

### Result / evidence
- Helper c96→c98 5 sequential fresh-process `context` opens on 5 MB corpus:
  - c96 **394.7–412.4 ms** (median ~405.9 ms) vs c98 **371.3–389.0 ms**
    (median ~375.2 ms), ~**7.5% faster** (~30 ms saved on first open).
- Helper c96→c98: **9,000 corpus `context` 0 diffs**; **48 JS/TS fixture
  0 diffs**; Python 500 corpus same hash `5ee47fbf0acf94ac`.
- Rename response parity (`compare_context_edit`, 4/4 JSON SHA-256 exact):
  `73171f6e052b`, `1b7273640029`, `503448429524`, `85fc8a5c1984`; small
  numeric-edit fixture responses exact.
- Frozen **13,714-file relationship snapshot oracle: exact**.
- Helper protocol **47/47 PASS**; relationship unit tests **7/7 PASS**.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper parity suites
  exact; protocol 47/47; relationship unit tests 7/7; canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 100.73 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 84 — Fuse remaining relationship analyzer prepasses and lazy nested range index (2026-12-27)

### Problem / architecture question
After checkpoint 83, relationship active extraction on the 5 MB /
104,694-declaration corpus still performed three redundant passes/maps in
analyzer setup:
- parameter-name tokens were collected during signature extraction, then a
  separate full token-stream scan (~5.5 ms) marked skipped bits;
- JS/TS nested-binding setup eagerly cloned/sorted all 104k declaration ranges
  into a `RangeIndex` (~1 ms+) even when no nested binding existed;
- nested-binding scanning binary-searched the 104k-entry declaration-name table
  for every top-level `function` keyword (52k times).

### Change
- In monotonic signature setup, mark parameter-name tokens as skipped during
  the same signature token-range pass (using the sorted parameter ranges) and
  skip the separate full-token skip scan; non-monotonic declaration order keeps
  the conservative full scan.
- Build `RangeIndex` lazily in `collect_nested_bindings` on first actual nested
  binding/scope lookup.
- Track declaration-name membership during nested scanning with a monotonic
  cursor over sorted declaration name ranges instead of per-keyword binary
  search.

### Result / evidence
- Library `RelationshipIndex::upsert_active_parsed_verified` probe on 5 MB
  corpus source with runtime tokens (20 fresh-index runs, interleaved baseline/
  optimized):
  - Baseline median **127.56 ms** (min 102.69, max 144.79).
  - Optimized median **104.23 ms** (min 91.19, max 137.32), ~**18.3% faster**
    (~23 ms saved per full active extraction).
- Integrated helper first `context` open on the same file (5 alternating
  fresh-process pairs): baseline median **372.1 ms** vs optimized median
  **352.1 ms** (~5.4% faster, ~20 ms saved).
- Helper c100 parity: **9,000 corpus `context` 0 diffs**; **48 JS/TS fixture
  0 diffs**; Python 500 corpus same hash `5ee47fbf0acf94ac`; rename edit 4/4
  JSON SHA-256 exact (`73171f6e052b`, `1b7273640029`, `503448429524`,
  `85fc8a5c1984`); small numeric-edit fixture exact.
- Frozen **13,714-file relationship snapshot oracle: exact**.
- Helper protocol **47/47 PASS**; relationship unit tests 7/7 and application
  relationship tests 14/14 PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper parity suites
  exact; protocol 47/47; relationship/application tests PASS; canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 103.61 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 85 — Token-certified opaque check in Core summary parse (2026-12-27)

### Problem / architecture question
On the 5 MB / 104,694-declaration corpus, Core full-syntax summary parse still
cost ~230–250 ms (collecting facts) while the engine streaming declaration
projection costs ~35–40 ms. Instrumentation of `parse_clean_items` showed:
- `parse_top_item` ~125 ms (JS event parse ~87 ms + event-to-green ~27 ms +
  item setup);
- `collect_opaque_regions` full-tree walk **~25.5 ms per file** even when the
  item contains no opaque node/token;
- fact lowering only ~10 ms incremental over plain summary.

The streaming declaration projection intentionally skips function bodies and
cannot certify body syntax diagnostics, so replacing full syntax with it would
lose malformed-source diagnostics and is not a valid unification. The
full-syntax path itself, however, can certify opaque absence without walking
every tree: for the procedural JS/TS full-syntax parser, opaque projection
nodes are only created under non-full plans and opaque tokens come only from
opaque lexer tokens (template/JSX; template is conservatively treated as
possibly opaque).

### Change
- Added token-aware frontend contract
  `Frontend::may_produce_opaque_regions_with_tokens(plan, tokens)` defaulting to
  `may_produce_opaque_regions(plan)`. The procedural JS/TS frontend overrides it
  for `FullSyntax` to test whether the token range contains `TokenFlags::OPAQUE`.
- Applied the contract in both the module parse driver and diagnostic summary
  `clean_item`, so clean JS/TS items with no opaque tokens skip the full
  `collect_opaque_regions` tree walk; Python/generated/other frontends keep the
  conservative walk and JSX opaque regions remain explicit.
- Scoped summary item parsing with the existing `EventBufferPoolGuard` so
  per-item parser event buffers recycle across items.
- Moved one-shot parse entry points to `engine/frontend/frontend_api.rs`
  (re-exported from `engine::frontend`) to keep `frontend.rs` within the
  production source-size budget after extending the contract.
- Added test asserting token-aware opaque certification for plain JS vs JSX
  and preserving `may_produce_opaque_regions` compatibility.

### Result / evidence
- `DiagnosticSession::open_shared` on 5 MB corpus (`summary_breakdown` probe,
  12 interleaved runs each; host load caused absolute drift, so medians are
  paired):
  - Plain summary baseline median **324.9 ms** → optimized **287.5 ms**
    (~37 ms / ~11.5% lower).
  - Collecting summary baseline median **343.9 ms** → optimized **300.3 ms**
    (~44 ms / ~12.7% lower).
  - Earlier unloaded runs showed plain **230–240 ms → 196–210 ms** and
    collecting **235–249 ms → 211–228 ms**.
- Selective-execution conclusion recorded: Core full-syntax summary (~200–215
  ms) remains ~5–6× streaming declaration projection (~35–40 ms) because it
  validates full bodies/diagnostics; the split is intentional and cannot be
  collapsed by removing full syntax without losing diagnostics.
- Integrated helper first `context` open on 5 MB (6 alternating pairs under
  varying load): baseline median **457.2 ms** → optimized **440.1 ms**; every
  pair was ~17–19 ms faster (healthy-load pair 359.1 → 340.6 ms).
- Helper c101 parity: **9,000 corpus `context` 0 diffs**; **48 JS/TS fixture
  0 diffs**; Python 500 corpus same hash `5ee47fbf0acf94ac`; rename edit 4/4
  JSON SHA-256 exact; small numeric-edit fixture exact.
- Frozen **13,714-file relationship snapshot oracle: exact**.
- Helper protocol **47/47 PASS**; JS/diagnostic regression tests PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper parity suites
  exact; protocol 47/47; JS/diagnostic tests PASS; canonical `tools/check.sh`
  PASS (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 90.10 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 86 — Negative prototype: GreenNode-free summary parser vs streaming projection (2026-12-27)

### Question / prototype hypothesis
After checkpoint 85, Core full-syntax summary parsing on the 5 MB /
104,694-declaration JS corpus is ~200–220 ms (plain) / ~215–260 ms
(collecting), while streaming declaration projection is ~40–48 ms. Could a
summary-only parser path avoid building/retaining the full GreenNode tree while
preserving diagnostics, opaque-region semantics and declaration facts?

### Findings (comparative measures)
- Current summary breakdown (instrumented earlier): JS event parse
  (`parse_top_level` + direct builders) ~87 ms, `event_buffer_to_green` ~27 ms,
  lexing ~54–62 ms; declaration-fact lowering from the Core tree adds only
  ~10 ms. Removing the checkpoint-85 opaque walk already eliminated ~25 ms.
- A prototype pooling the three scratch vectors used by `event_buffer_to_green`
  was measured and reverted: summary medians were unchanged/noisy (plain
  217.9 → 222.1 ms, collecting 236.3 → 234.5 ms), because the remaining cost is
  GreenNode allocation/tree construction, not scratch Vec growth.
- Skipping only the event-to-green wrapper would still leave JS direct
  `make_node`/`BuiltNode` construction inside `parse_top_level` and cannot feed
  `DeclarationLowering::item_declaration_facts(&GreenNode)` (lowering consumes
  normalized GreenNode children); the theoretical lower bound (~62 ms lex +
  ~87 ms parse = ~149 ms) remains ~3× streaming projection and still requires
  substantial parser representation work (validating event sink + fact
  extraction without GreenNode) to actually eliminate the tree.
- Replacing summary with the existing streaming declaration projection is not
  semantically valid while diagnostics are required. On the clean 5 MB corpus
  streaming projection is 47.65 ms and yields 104,694 declarations matching
  Core lowering, but on malformed-body probes Core reports diagnostics while
  streaming reports none:
  - `return (1 + ;` → Core 2 diagnostics vs streaming 0;
  - `if ( ) { }` → Core 2 vs streaming 0;
  - `const = ;` → Core 1 vs streaming 0;
  - `let 123 = ;` → Core 2 vs streaming 0;
  - `() => ;` → Core 1 vs streaming 0.
  The streaming projection intentionally skips function bodies and retains its
  six JS/TS legacy lowering fallback shapes; using it as the diagnostic summary
  would silently drop malformed-body diagnostics.

### Outcome / selective-execution split
- No production change retained this checkpoint (negative parser-unification
  prototype). The existing split is intentional: Core full-syntax summary owns
  diagnostics/recovery/opaque validation; streaming declaration projection is
  the fast declaration-only fallback/fact path. Closing the gap requires an
  engine-level parser mode that validates full syntax and emits neutral
  declaration facts without materializing GreenNodes—recorded as an open
  architectural frontier, not a local optimization.
- Frozen 13,714-file relationship snapshot oracle: exact.
- Helper c101 parity rechecks: 9,000 corpus hash `2938e90394f9b615`; 48 JS/TS
  fixture `b250967a5aaa3e00`; Python 500 corpus hash `5ee47fbf0acf94ac`;
  protocol 47/47 PASS.

### Verification
- Docs-only checkpoint (no production source changed). Canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 97.32 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 87 — Negative prototype: engine-streamed relationship tokens for passive extraction (2026-12-27)

### Question / prototype hypothesis
Remaining duplication frontier: application owns a lightweight relationship
scanner for passive extraction while engine frontends own JS/TS/Python lexers.
Prototype: add `Frontend::visit_tokens(source, &mut dyn FnMut(LosslessToken)
-> bool)` (JS/TS overrides it to stream `JsLexer::next_token_step` directly
without collecting a `LosslessToken` vector), and in passive relationship
extraction map that stream directly into the relationship `Token` vector
(splitting `#private` and multi-char punct exactly as `BorrowedTokenView`),
falling back to the application scanner for embedded syntax/errors and
non-core languages.

### Result / evidence
- Frozen 13,714-file relationship snapshot oracle: **exact**
  (`ORACLE_EXACT`) for the engine-streamed tokens.
- Snapshot probe runtime over all 13,714 fixture+corpus files (two paired
  runs):
  - Baseline application single-pass scanner: **4.36 s / 4.40 s**, maxrss
    **6.31 MB / 6.26 MB**.
  - Engine-streamed token prototype: **4.96 s / 5.14 s** (+14–17%), maxrss
    **6.68 MB / 6.90 MB** (+6–9%).
- Combined with checkpoint 79's borrowed engine-token slice prototype
  (4.8–5.0 s → 5.8–6.0 s, +20%), both engine-token unification strategies are
  slower on the passive extraction path: engine lexer state/lossless-fidelity
  scanning plus relationship token mapping costs more than the application's
  single-pass byte scanner, even without a second owned lossless token vector.
- Helper c101 parity rechecks: 9,000 corpus hash `2938e90394f9b615`; 48 JS/TS
  fixture `b250967a5aaa3e00`; Python 500 corpus hash `5ee47fbf0acf94ac`;
  protocol 47/47 PASS.

### Outcome
- Prototype reverted; no production change retained. Passive relationship
  extraction keeps the application single-pass scanner, while active updates
  keep borrowing runtime lossless tokens. Removing the scanner would require
  an engine-owned lightweight relationship-token projection directly from the
  core scanner (without lossless/state-machine overhead) or changing the
  analyzer to avoid per-token adapter decoding; recorded as an open frontier.

### Verification
- Docs-only checkpoint after revert (no production source changed). Canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 99.30 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 88 — Validating-sink feasibility measurement and active analyzer scan gating (2026-12-27)

### Parser frontier experiment — GreenNode-free direct expression nodes
To measure the remaining opportunity inside JS full-syntax summary parsing,
prototype-dropped child storage from direct-built nodes in
`finish_direct_node_inner` (keeping kind/width/token_count/flags so parsing,
diagnostics and item ranges still worked). On the 5 MB corpus plain summary
dropped from ~200 ms to ~183.5–184.8 ms (~16 ms saved), but declaration-fact
lowering cannot consume these nodes (it requires normalized child trees/header
tokens). Direct parser paths still allocate an Arc per node and pass
`Arc<GreenNode>` through `BuiltNode`/`EventBuffer::ReuseNode`; a real
validating summary sink therefore requires changing the parser child
representation across ~189 `GreenChild`/`BuiltNode`/`make_node` references in
the JS frontend and emitting neutral declaration facts without a GreenNode
tree. Prototype reverted; recorded as requiring a larger parser representation
change rather than a local summary optimization.

### Retained incremental change — relationship active extraction
- `scan_imports` now checks token kind once (identifier/directive) and selects
  the language scanner function pointer once per file instead of running
  per-token language dispatch; `scan_js` rejects identifiers whose word is
  neither `import` nor `export` before entering its two statement scanners.
- `Analyzer::new` checks whether declaration-name and declaration-range tables
  are already source-ordered and skips unstable sorting in that case.

### Result / evidence
- `RelationshipIndex::upsert_active_parsed_verified` probe on 5 MB corpus
  (paired interleaved runs): baseline medians **~99.5–105.5 ms** (min ~92.5 ms)
  → optimized **~94.5–98.5 ms** (min ~89.1 ms), ~4–7% lower active extraction
  latency. Integrated helper first-open medians were within host-load noise
  (348.6 vs 357.6 ms under drifting load) as this path is a small slice of
  open; no integrated speedup is claimed from that noisy sample.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper c102 parity: 9,000 corpus hash `2938e90394f9b615`; 48 JS/TS fixture
  `b250967a5aaa3e00`; Python 500 corpus hash `5ee47fbf0acf94ac`; rename edit
  4/4 JSON SHA-256 exact; small numeric-edit fixture exact.
- Helper protocol 47/47 PASS; relationship unit tests 7/7 and application
  relationship tests 14/14 PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper parity suites
  exact; protocol 47/47; relationship/application tests PASS; canonical
  `tools/check.sh` PASS (rustfmt, architecture rules, full clippy matrix,
  default/analysis/application suites, release grammar qualification 7 tests
  in 100.87 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 89 — Engine summary-mode trimmed direct-node child storage (2026-12-27)

### Prototype — validating summary sink representation step
Added `Frontend::parse_top_item_summary` (default delegates to
`parse_top_item`). The procedural JS frontend overrides it for JavaScript
(TypeScript keeps full-node storage) and routes `make_node` through
`finish_direct_node_summary_with_budget`, which omits child storage for
multi-child direct expression nodes that declaration lowering does not read.
The summary mode preserves:
- leaf/single-token nodes and the shared leaf cache (avoids trimming cached
  leaf tokens needed by later items);
- arrow/function/class expressions and destructuring pattern nodes (used by
  declaration fact lowering);
- top-level expression statements (so `module`/`namespace` lowering sees the
  complete token stream and preserves conservative fallback);
- all event-buffer tokens, diagnostics, item ranges and opaque-contract checks.

Critically, this is an engine-owned summary representation change rather than
dropping nodes globally: full-syntax tree parsing, module driver and
TypeScript remain byte-for-byte on the full-node path.

### Result / evidence
- On 5 MB / 104,694-declaration corpus, paired summary probes:
  - Plain summary medians **209.5 → 204.2 ms** (~2.5% lower; another paired run
    showed 207.3 → 198.8 ms); collecting summary **217.0 → 213.3 ms** (~1.7%
    lower; earlier paired run 224.3 → 210.3 ms).
  - Collecting summary still yields exactly **104,694** declaration facts.
  - Malformed-body diagnostics preserved: 5 probes still report Core
    diagnostics (2, 2, 1, 2, 1) with no zero-diagnostic regressions; module
    fallback and class/interface/type-alias lowering tests pass.
- Integrated helper first-open medians were within noise (388.9 vs 390.0 ms
  under host load); summary savings are a small slice of open latency.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper c103 parity: 9,000 corpus 0 diffs (hash `2938e90394f9b615`); 48 JS/TS
  fixture 0 diffs (`b250967a5aaa3e00`); Python 500 corpus hash
  `5ee47fbf0acf94ac`; rename edit 4/4 JSON SHA-256 exact; small numeric-edit
  fixture exact.
- Helper protocol 47/47 PASS; application research regressions 25/25 and
  diagnostic session tests 9/9 PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper c103 parity
  suites exact; helper protocol 47/47; application/diagnostic tests PASS;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 86.54 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 90 — Packed borrow-view token encoding and kind-only import prefilter (2026-12-27)

### Negative aside — summary-node Arc interning
Trialed interning childless summary direct nodes by `(kind, width,
token_count, flags)` in `LeafCache` to eliminate repeated `Arc<GreenNode>`
allocation in the checkpoint-89 summary trim path. Paired 5 MB summary
timings were unchanged (plain ~188.7 → 189.7 ms, collecting ~198.5 →
200.7 ms); allocation of those nodes is not the dominant remaining cost, so
the interning prototype was reverted.

### Retained change — packed borrowed relationship-token view
- `BorrowedTokenView` now packs kind code, variant, line-break flag and
  runtime-token index into one `u32` per relationship token, removing the
  separate `kind_map` and `line_break_bits` decoding paths from `get`.
  Fallback to the application scanner occurs if runtime index or variant
  counts exceed packed bounds.
- Added `TokenSlice::kind_at` so import/export prefiltering reads only the
  packed kind bits for non-identifier tokens without decoding spans/flags or
  touching the lossless token slice; `scan_imports` uses it for directive and
  identifier gating.

### Result / evidence
- `RelationshipIndex::upsert_active_parsed_verified` probe on 5 MB corpus
  (25 interleaved fresh-index runs each):
  - Baseline median **89.24 ms** (min 86.50, max 99.00).
  - Optimized median **81.36 ms** (min 78.29, max 87.39), ~**8.8% lower**
    active extraction latency.
- Integrated helper first `context` open (5 alternating fresh-process pairs):
  baseline median **314.5 ms** → optimized **307.2 ms** (~2.3% lower, ~7 ms),
  matching the active-extraction saving.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper c104 parity: 9,000 corpus 0 diffs (`2938e90394f9b615`); 48 JS/TS
  fixture 0 diffs (`b250967a5aaa3e00`); Python 500 corpus hash
  `5ee47fbf0acf94ac`; rename edit 4/4 JSON SHA-256 exact; small numeric-edit
  fixture exact.
- Helper protocol 47/47 PASS; relationship unit tests 7/7 and application
  relationship tests 14/14 PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper c104 parity
  suites exact; helper protocol 47/47; relationship/application tests PASS;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 86.85 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 91 — Collapse function-body event subtrees in JS summary item tree (2026-12-27)

### Negative aside — leaf+summary Arc interning
Trialed routing trimmed summary leaf nodes through a structural summary-node
cache instead of full leaf-cache nodes to avoid leaf Arc allocation; paired
5 MB summary medians regressed/noised (plain 188.8 → 192.2 ms, collecting
194.8 → 200.6 ms), so the prototype was reverted.

### Retained change — summary event-tree body collapse
- Added `event_buffer_to_green_summary` (owned in `engine/events/summary.rs`)
  with a collapse predicate over `(node_kind, parent_kind)`.
- JS `parse_top_item_summary` collapses `statement_block` subtrees whose
  parent is a function/method/function-expression/arrow declaration: body node
  retains its kind/width/token_count/flags for declaration span lowering, while
  descendant event tokens/nodes are not stored and nested collapsed frames
  allocate no GreenNodes. TypeScript keeps full event trees.
- Diagnostics, top-level item ranges, declaration-fact lowering and opaque
  contract checks remain unchanged; complex declaration-header fallback
  behavior is preserved conservatively.

### Result / evidence
- `DiagnosticSession` summary on 5 MB corpus (5 paired runs):
  - Plain summary median **194.6 → 181.2 ms** (~7% lower).
  - Collecting summary median **208.0 → 189.4 ms** (~9% lower).
  - Facts still exactly **104,694**; malformed-body probes still report
    Core diagnostics 2/2/1/2/1 with no zero-diagnostic regressions.
- Integrated helper first `context` open median **295.5 → 291.1 ms** (~1.5%,
  within host-load noise as summary is part of the open path).
- `js_core_decl_probe` (fixtures + 500 corpus JS/TS): lowered 542/548,
  exact 542/542, 0 mismatches (same 6 known fallback shapes).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper c105 parity: 9,000 corpus 0 diffs (`2938e90394f9b615`); 48 JS/TS
  fixture 0 diffs (`b250967a5aaa3e00`); Python 500 corpus hash
  `5ee47fbf0acf94ac`; rename edit 4/4 JSON SHA-256 exact; small numeric-edit
  fixture exact.
- Helper protocol 47/47 PASS; application research regressions 25/25 and
  diagnostic session tests 9/9 PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper c105 parity
  suites exact; helper protocol 47/47; application/diagnostic tests PASS;
  canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 87.91 s, package-list hygiene). M32 remains OPEN.

## Checkpoint 92 — Unify helper workspace and relationship stores on source-backed compact indexes (2026-12-27)

### Hypothesis / architecture question
The Pi helper still maintained two parallel representations/adapters for the
same workspace and relationship capabilities:
- default profile: eager `WorkspaceIndex` + full `RelationshipWorkspace` with
  retained full snapshots;
- `--scale` profile: lazy `SourceBackedWorkspaceIndex` + compact
  `RelationshipIndex`.
The compact/source-backed pair already passes bounded checks, live-check,
incremental edit and cross-file semantics tests; the helper routing enum and
two state models are unnecessary synchronization/duplication boundaries.

### Change
- Collapsed `WorkspaceIndexStore` to a single wrapper over
  `SourceBackedWorkspaceIndex`; removed eager construction/matches and
  `WorkspaceRoot`/eager imports from helper workspace.
- Collapsed `RelationshipStore` to a single wrapper over `RelationshipIndex`;
  removed `RelationshipWorkspace` and the bounded `live_checks_json` /
  dependent-path branches. Both default and scale profiles now use
  `checks::scale_checks` on-demand bounded snapshot reconstruction.
- Library public `WorkspaceIndex`/`RelationshipWorkspace` APIs stay intact;
  the unification is at helper integration ownership.

### Result / evidence
- Helper protocol tests **47/47 PASS**, including bounded live checks,
  cross-file imports, m14 frozen 148-source corpus, eviction and scale profile.
- Default helper parity vs old c105: 79 fixture files × context/outline + 5
  searches = **163/163 JSON responses exact** (hash `30afc852fcfc6f2e`).
- Default helper benchmark (200 corpus JS/TS context requests, 3 paired runs):
  - Latency median **144.2 → 134.6 ms** (~7% faster; hash exact
    `5e1f5e27744ef254`).
  - Peak RSS/HWM **18.57–18.71 MB → 9.36–9.53 MB** (~49% lower) by removing
    eager index/full-snapshot duplication.
- Scale helper c105→c106 parity: 9,000 corpus 0 diffs
  (`2938e90394f9b615`); 48 JS/TS fixture 0 diffs (`b250967a5aaa3e00`);
  Python 500 corpus hash `5ee47fbf0acf94ac`; rename edit 4/4 SHA exact;
  small numeric-edit fixture exact.
- Frozen 13,714-file relationship snapshot oracle: **exact**.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper protocol 47/47;
  default and scale helper parity exact; canonical `tools/check.sh` PASS
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application suites, release grammar qualification 7 tests in 87.20 s,
  package-list hygiene). M32 remains OPEN.

## Checkpoint 93 — Selective overlap of Core validation and relationship preparation on large JS/TS open (2026-12-27)

### Hypothesis / architecture question
For newly opened large JS/TS documents the helper serializes Core summary
validation/lowering (~180–200 ms) before active relationship extraction
(~80–100 ms), although the relationship path only needs parsed declarations
and tokens and can run concurrently. Prototype selective execution: for new
JS/TS docs >=512 KiB, run Core summary open/lowering on the main thread while a
worker runs streaming declaration projection (`parse_outline`) and compact
relationship snapshot preparation (`RelationshipIndex::upsert_active_parsed_verified`
with scanner fallback); reuse worker parsed artifact only if Core lowering
falls back. Small files keep the sequential path to avoid thread/duplicate
projection overhead.

### Result / evidence
- Large 5 MB corpus helper `context` open (paired runs, both orders):
  - Baseline c106: **348–391 ms** (median ~356.7 ms), HWM **~66.4 MB**,
    RSS after open ~62 MB.
  - Overlapped c107: **250–280 ms** (median ~258–264 ms), ~**27% lower wall
    latency**; HWM **~80.0 MB** (+~13.4 MB transient), RSS ~69 MB.
  - Tradeoff recorded: +~13 MB transient duplicate worker tokens/parsed and
    extra CPU work are bounded to this large-open fast path; threshold 512 KiB.
- Response parity: large `context` + 3 rename edits **4/4 JSON SHA-256 exact**
  (`73171f6e052b`, `1b7273640029`, `503448429524`, `85fc8a5c1984`); small
  numeric-edit fixture exact; 9,000 corpus 0 diffs
  (`2938e90394f9b615`); 48 JS/TS fixture 0 diffs (`b250967a5aaa3e00`);
  Python 500 corpus 0 diffs (`5ee47fbf0acf94ac`).
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper protocol tests 47/47 PASS.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper protocol 47/47;
  default/scale helper parity exact; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application
  suites, release grammar qualification 7 tests in 97.99 s, package-list
  hygiene). M32 remains OPEN.

## Checkpoint 94 — Extend summary body collapse to TypeScript and remove helper store wrappers (2026-12-27)

### Change
- Summary event-tree body `statement_block` collapse now applies to both
  JavaScript and TypeScript in `parse_top_item_summary`; direct-node child
  trimming remains JavaScript-only (TypeScript type-annotation lowering needs
  those children). TypeScript keeps its full declaration-lowering facts.
- Removed the now single-variant helper wrappers `WorkspaceIndexStore` and
  `RelationshipStore` after checkpoint 92: `Service` fields are directly
  `SourceBackedWorkspaceIndex` and `Box<RelationshipIndex>`, checks take the
  concrete source-backed index, and ~230 lines of forwarding/dead wrapper code
  were deleted.

### Result / evidence
- TypeScript full-syntax summary on 5 MB corpus source (5 paired runs):
  - Plain summary median **232.5 → 224.4 ms** (~3.5% lower).
  - Collecting summary median **243.1 → 232.6 ms** (~4.3% lower); facts still
    **104,694**.
- `js_core_decl_probe` (fixtures + 500 corpus JS/TS): lowered 542/548, exact
  542/542, 0 mismatches.
- Helper protocol 47/47 PASS; default helper parity 163/163 responses exact
  (`30afc852fcfc6f2e`); scale helper c107→c108 parity: 9,000 corpus 0 diffs
  (`2938e90394f9b615`), 48 JS/TS fixture 0 diffs (`b250967a5aaa3e00`), Python
  500 corpus 0 diffs (`5ee47fbf0acf94ac`), rename edit 4/4 SHA-256 exact;
  small numeric-edit fixture exact.
- Frozen 13,714-file relationship snapshot oracle: **exact**.

### Verification
- Frozen 13,714-file relationship snapshot oracle exact; helper protocol 47/47;
  default/scale helper parity exact; canonical `tools/check.sh` PASS (rustfmt,
  architecture rules, full clippy matrix, default/analysis/application
  suites, release grammar qualification 7 tests in 101.30 s, package-list
  hygiene). M32 remains OPEN.

## Checkpoint 95 — Share one lexed document between helper summary and relationship preparation (2026-12-27)

### Change
- `SummaryState.lex` is now `Arc<LexDocument>`; summary edits use
  `Arc::make_mut` (in-place with no clone after the helper worker drops its
  reference).
- Added engine/runtime pre-tokenized summary open APIs
  (`DiagnosticSession::open_shared_collecting_declarations_with_lex`,
  `ApplicationRuntime::open_shared_with_declaration_lowering_with_lex`);
  normal opens still tokenize internally.
- Large JS/TS helper open now tokenizes once before the parallel scope and
  shares `lex.lexed.tokens` with both Core summary open and the relationship
  worker (`upsert_active_parsed_verified` borrowed-token path), eliminating the
  worker's duplicate custom scanner tokenization/token vector. The worker's
  borrowed runtime-token path uses the packed direct view from checkpoint 90.

### Result / evidence
- Large 5 MB helper `context` open (paired runs):
  - Baseline c108: **215.8 / 217.3 / 217.7 ms**, HWM **~80.0–80.2 MB**,
    RSS ~69.3 MB.
  - Shared-lex c109: **223.6 / 214.7 / 222.9 ms** (latency within noise),
    HWM **~73.9–74.2 MB** (~**7.6% lower**), RSS ~68.9–69.3 MB.
  - Duplicate worker token vector (~custom scanner tokens) is removed; no
    per-open duplicate lexer work remains on the large-open path.
- Frozen 13,714-file relationship snapshot oracle: **exact**.
- Helper parity c108→c109: 9,000 corpus 0 diffs (`2938e90394f9b615`); 48
  JS/TS fixture 0 diffs (`b250967a5aaa3e00`); Python 500 corpus 0 diffs
  (`5ee47fbf0acf94ac`); default helper 163/163 responses exact
  (`30afc852fcfc6f2e`); rename edit 4/4 SHA-256 exact; small numeric-edit
  fixture exact; protocol 47/47 PASS; application/diagnostic tests PASS.

### Verification
- Shared-lex c109 oracle recheck: exact; default/scale helper parity exact;
  protocol 47/47; canonical `tools/check.sh` PASS (rustfmt, architecture
  rules, full clippy matrix, default/analysis/application suites, release
  grammar qualification 7 tests in 81.59 s, package-list hygiene). M32 remains
  OPEN.

## Checkpoint 96 — Validation-only discard parse for summary function/method bodies (2026-12-28)

### Hypothesis / architecture question
Checkpoint 86 showed the remaining Core summary cost was parser tree/event
construction (~95 ms parse + ~25 ms green build on the 5 MB JS corpus) while
the summary event-tree builder already collapses function/method body
`statement_block` subtrees. Building expression/statement GreenNodes, Arcs and
events inside those bodies only to discard them is duplicated representation
work. Can the JS/TS summary parser validate those bodies with the same grammar
and diagnostics while allocating no expression GreenNodes/Arc events?

### Change
- Added an engine summary `SyntaxEvent::CollapsedNode { kind, field, flags,
  width, token_count }` and `EventBuffer` summary suppression/collapse helpers.
- Added `TokenCursor::consume_discard` (advances trivia+syntax without building
  green child values) and JS parser `discard_nodes` mode: `make_node`/direct
  node builders return `BuiltNode::Discard` placeholders, direct raw-balanced
  scans avoid child vectors, and `next_green_trivia`/`next_green_parts` avoid
  child sink construction. `parse_function_body` in summary mode suppresses
  events, runs the existing `parse_block` grammar/diagnostics, then emits one
  collapsed `statement_block` placeholder with exact width/token count.
- Single-statement body wrappers skip local sub-buffers while discarding.
  Diagnostics/recovery control flow is unchanged; clean declaration facts and
  item width validation stay exact. This removes GreenNode/Arc allocation for
  expression nodes inside collapsed bodies, not yet for all top-level
  expression nodes or the event-tree green build (frontier remains open).
- Added regression test covering malformed body diagnostics parity and clean
  function/class method declaration facts.

### Result / evidence
- Large 5 MB JS corpus summary (release, 7 runs):
  - Plain summary median **180.3 → 157.2 ms** (~12.8% lower).
  - Collecting summary median **191.2 → 175.2 ms** (~8.4% lower); facts still
    **104,694**, diagnostics 0.
  - Under later host variance, alternating paired runs kept the same direction
    (~13% plain / ~7% collect JS; TS ~15% plain / ~11% collect), so only the
    quieter medians are cited.
- Diagnostics/facts parity probe over all **9,138** JS/TS fixtures +
  corpus-50k files (diagnostics spans/kinds, item count, full declaration-fact
  hash): **exact** (`SUMMARY_PARITY_EXACT`).
- `js_core_decl_probe` (fixtures + 500 corpus JS/TS): lowered **542/548**,
  exact **542/542**, 0 mismatches.
- Helper c109→c110 large 5 MB `context` open (6 paired fresh-process runs):
  - c109: 490.0 / 392.9 / 387.7 / 369.8 / 330.5 / 358.1 ms (median ~379 ms),
    HWM ~72.6–74.3 MB.
  - c110: 372.4 / 360.3 / 333.1 / 341.7 / 301.6 / 319.2 ms (median ~337 ms,
    ~11% lower), HWM ~75.2–76.9 MB (+~2 MB; allocator/overlap variance,
    reported explicitly).
- Helper parity c109→c110: **9,000 corpus 0 diffs** (`2938e90394f9b615`);
  **48 JS/TS fixtures 0 diffs** (`b250967a5aaa3e00`); Python 500 corpus
  **0 diffs** (`5ee47fbf0acf94ac`); default helper **163/163 exact**
  (`30afc852fcfc6f2e`); rename edit **4/4 SHA-256 exact**; small numeric-edit
  fixture exact; protocol **47/47 PASS**.
- Frozen **13,714-file relationship snapshot oracle: exact**.
- Core diagnostic/language/application tests PASS including new regression.

### Verification
- Canonical `tools/check.sh` PASS (rustfmt, architecture rules, full clippy
  matrix, default/analysis/application suites, release grammar qualification
  7 tests in 115.16 s, package-list hygiene). M32 remains OPEN.

## Development campaign — language breadth (2026-12-28, post-checkpoint 96)

New development session rather than continuation of the optimization frontier.
Global reassessment found evidence concentrated in JS/TS/Python despite
cross-language generated subsets; campaign scope targeted grammar correctness
across Go/Python/C++ and shared schema-driven declaration lowering for Go/Rust
plus Core runtime, plus baseline incremental-lex convergence correctness.
Detailed changes, hypotheses, baseline discrepancies and evidence:
[CAMPAIGN-LANGUAGE-BREADTH-20261228.md](CAMPAIGN-LANGUAGE-BREADTH-20261228.md).
Frozen corpus completeness: Go 20/20, Python-generated 20/20, C++ 12/12; all
temporary probe artifacts removed; canonical `tools/check.sh` exit 0. No
product gate or historical qualification verdict changed; M32 OPEN.

## Wave 0 — Conformance baseline (2026-12-28)

Applied the owner-approved contract-first horizontal-wave strategy with a
Wave 0 baseline across all 11 languages; no Wave 1 or optimization performed.
See [WAVE0-CONFORMANCE-BASELINE-20261228.md](WAVE0-CONFORMANCE-BASELINE-20261228.md).
Actual conformance matrix separates build configuration, frontend/backend,
capability availability, runtime integration, correctness evidence and formal
qualification. Key findings: Core corpus parses are clean for all 11 under
`application,grammar-dev` (JS-generated 17/3); declaration lowering/runtime
Core remain restricted to JS/TS/Python/Go/Rust with JS-generated lowering
returning None on its fixture; C/C++/Java/C#/Vue/Svelte runtime is legacy
outline/query-unsupported; canonical `tools/check.sh` omits grammar-dev
frontend suites. Formal qualification unchanged; M32 OPEN.

## Wave 1 — Uniform Core L1/L2 foundation (2026-12-28)

Implemented finite Wave 1 on top of Wave 0 (`0cc9dc5`): declaration lowering
for all 11 primary frontends (language-owned token-header lowerer for
C/C++/Java/C# validated via shared `decl_tokens`; Vue/Svelte script-region
delegation; Rust bogus-token-name bug fixed; TS generic header fix; Go
method-name grammar fix; C struct/union member parsing), Core runtime
integration for all 11 under `grammar-dev`, common expected-facts conformance
tests, and canonical gate coverage of existing grammar-dev frontend suites.
Details, conformance delta, trade-offs, remaining gaps and verification:
[WAVE1-CORE-L1-L2-FOUNDATION-20261228.md](WAVE1-CORE-L1-L2-FOUNDATION-20261228.md).
Alternatives assessed; no product gate/milestone change; M32 OPEN.

## Wave 2 — Vertical role validation and targeted ownership fixes (2026-12-28)

Validated L2 declaration facts through Core artifact → L3 scopes/bindings/usages
→ L4 import/export/cross-file relationships across the primary frontends and
compared with the legacy outline path. Committed vertical conformance coverage
(`tests/wave2_vertical_roles.rs`, 11 tests) plus targeted fixes from evidence:
language-owned cross-item finalization for Go receiver methods (plus trailing
range trim) and C# file-scoped namespace members; shared declaration-fact and
declarator helpers in `shared/decl_tokens.rs`; summary finalization/merge
parent safety. TS/Vue/Svelte retain generic-constrained parameter bindings under
Core; Go relationship roles match legacy; Java/C/C++ token-header roles survive
to relationships. Remaining representation gaps (Rust impl ownership/fields/
variants, C/C++/Java/C# enum and Java record members, generated incremental
summary edits) are recorded; no product gate or milestone change, M32 OPEN.
Details: [WAVE2-VERTICAL-ROLES-20261228.md](WAVE2-VERTICAL-ROLES-20261228.md).

## Wave 3 — Member ownership, typed cross-file L4, Go incremental parity (2026-12-28)

Closed remaining L2 member/field gaps (Rust fields/variants/impl ownership,
C/C++/Java/C# enum constants, Java/C# record components, Python direct
module/class assignments; Java enum grammar separates constants from members).
Extended L3/L4 typed receiver binding extraction, same-package/import/include
type visibility, and cross-file member impact across Go/C#/Java/C++/Rust/C;
M32 Gate C pilot Java cross-file gap now 96/96. Fixed Go session incremental
ambiguity resolver parity; frozen Gate B internal/lossless/schema and
incremental sequences/edits all 100%. Canonical `tools/check.sh` exit 0;
application integration suites 122 passed. Formal Gate C/D/E and error
recovery comparator remain open/NOT MEASURED; M32 OPEN. Details:
[WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md](WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md).


## Wave 4 — Error recovery and Gate E development measurement (2026-12-28)

Improved generated/JS/TS recovery across languages (structural item salvage,
synthetic closing-delimiter completion, Java/C# member wrappers, C/C++
preprocessor EOF validation, Go/JS synthetic-close ASI, truncated declaration
diagnostics) and ran a pinned Tree-sitter malformed-corpus comparator plus
current-source Gate E latency/memory development measurements. Lossless/schema/
coverage 60/60 all 13 frontend entries; declaration capture ratios exceed
baseline for most frontends, residual below-baseline cases recorded (Go 0.982,
legacy JS 0.845, generated Python 0.902; Vue query incomparable). Gate E
development ratios all <1 with query capture equality. Canonical
`tools/check.sh` exit 0. Formal Gate B error recovery and Gate E remain
OPEN/NOT PASS; M32 OPEN. Details:
[WAVE4-RECOVERY-AND-GATE-E-DEVELOPMENT-20261228.md](WAVE4-RECOVERY-AND-GATE-E-DEVELOPMENT-20261228.md).


## Wave 5 — Residual recovery closure (2026-12-28)

Closed remaining development recovery comparator deficits: legacy JS/TS
full-syntax method/arrow/function-expression bodies now structurally parse
nested declarations (summary/projected compact path retained), TypeScript
type-only exports parse cleanly, Go failed functions retain recovered
declaration envelopes, and generated Python recursively salvages suite members
with declaration envelopes. Frozen malformed corpus lossless/schema/coverage
60/60 all 13 entries and all frontend capture totals ≥ baseline; Gate B frozen
corpus valid/lossless/schema/incremental 100% (C# 111/112 unchanged). Gate E
development remeasurement remains all ratios <1. Canonical `tools/check.sh`
exit 0. Formal Gate B error recovery and Gate E remain OPEN/NOT PASS; formal
Gate C/D remain owner-contract blocked; M32 OPEN. Details:
[WAVE5-RECOVERY-CLOSURE-20261228.md](WAVE5-RECOVERY-CLOSURE-20261228.md).


## Wave 6 — Gate F consolidation, Gate G regression and resource check (2026-12-28)

Shared recovery finalization now covers fresh/session paths for Go and
generated Python; external out-of-tree frontend registration/validation tested;
snapshot/reparse tests aligned with structural tree reuse. Full serial
grammar-dev surfaced and fixed two session parity bugs and two test contract
mismatches; targeted serial batches pass, but one complete full serial run
remains incomplete due >30 min debug table-build cost. Current-source Gate G
resource remeasurement still **FAILS** the 5 MiB helper general-edit p95 gate
(554.37 ms >50; noisy host load 8.22) while all other memory/edit/component
metrics pass. Gate B frozen regression remains 100% lossless/schema/incremental
(C# incremental 112/112, 336/336). Gate E development ratios remain <1. No
formal gate PASS; M32 OPEN. Details:
[WAVE6-CONSOLIDATION-AND-GATE-G-20261228.md](WAVE6-CONSOLIDATION-AND-GATE-G-20261228.md).


## Wave 7 — Gate G resource fix and integrated qualification (2026-12-28)

Profile of 5 MiB helper sync spikes traced stale path to rejected line
insert/delete/token edits on the compact scale index: restored a sound
top-level-boundary line insertion/deletion certificate, added compact active
snapshot line patching, preserved NONE sentinel indices, restored active state
on unsupported patch, and adopted consistent repeated-name usage rename state.
Gate G resource remeasurement now PASSES on current source: 5 MiB helper p95
31.80 ms ≤50 (HWM 193,900 KiB), 50k helper/app HWM 87,244/115,732 KiB, 10k
edit/cross 0.69/6.02 ms, idle/1k/10k memory and 100k growth pass. Full serial
release grammar-dev and application+grammar-dev suites exit 0 complete;
pi-helper tests exit 0, pi extension tests 17/17 pass; canonical
`tools/check.sh` exit 0. Gate G **PASS on current measured source**; M32 remains
OPEN for Gate B error-recovery formal rubric and owner-frozen Gate C/D/E/F
contracts. Details:
[WAVE7-GATE-G-RESOURCE-FIX-AND-QUALIFICATION-20261228.md](WAVE7-GATE-G-RESOURCE-FIX-AND-QUALIFICATION-20261228.md).

## Wave 8 — Independent review correctness remediation and contract freeze (2026-12-28)

Converted Astra review `REVIEW-20261228.md` counterexamples into locked
regressions; removed unsound core token-substitution/direct-trivia reuse fast
paths; tied outline/relationship line certificates to layer-owned lexical token
equality and documentation/parse/budget validation; disabled identifier rename
patching (fresh re-extraction owns dependency closure); fixed after-source
delta names, quota truncation, declaration/parse uncertainty proofs and
revision metadata; added shared generated trailing-operator validation for
C/C++/Java/C#/Rust without frozen-corpus regressions. Froze owner-approved
B/C/D/E/F/G qualification methodology before formal holdout. Historical Gate G
PASS retained as history only; current source requires remeasurement (canonical
`tools/check.sh` exit 0 on current source; development 5 MiB helper preflight
p95 29.30 ms). M32 OPEN; formal qualification NOT MEASURED. Details:
[WAVE8-CORRECTNESS-REMEDIATION-20261228.md](WAVE8-CORRECTNESS-REMEDIATION-20261228.md)
and [WAVE8-QUALIFICATION-CONTRACT-20261228.md](WAVE8-QUALIFICATION-CONTRACT-20261228.md).

## Wave 8 next step — holdout acquisition lock and oracle pins (2026-12-28)

Froze 44 independent projects (11 languages × 4) with commits/license hashes in
`tools/qualification/HOLDOUT-SOURCES.json` (sha256 `3319ed4a7df45e3983759295e53f70188e9d89ca53b7a68dfa54e766826c398f`) and external
oracle command/grammar/implementation pins in `tools/qualification/ORACLE-PINS.json`
(sha256 `1ced78c0b608459da46b814a5f11ca04e60fe30b7a83382bdce16575e90531bd`); implemented independent syntax-oracle adapters with valid/
invalid smoke checks (C# explicit abstain pending frozen project refs). Validation
passes; file-level holdout manifests/labels, locked B/C/D/E runs and final Gate G
remeasurement remain pending. No formal PASS claimed.

### Wave 8 holdout B incremental closure (2026-12-28)

Frozen holdout B incremental probe now passes 600/600 edits fresh-equivalent
for all 11 languages after whole-document validation hook, canonical fresh
fallback for recovered/diagnostic results, and disabling unproven stateful
checkpoints for shared generated frontends. Remaining B gaps: valid coverage
below 99% for 10/11 languages and malformed detection recall gaps. Receipt
b-incremental.json sha256 `36c6597abca89379361e3f4ea60749892d318498c9bd89f186aa0309489a18c6`. No B/C/D/E/G PASS claimed.

### Wave 8 holdout B malformed closure (2026-12-28)

Fixed Vue oracle path and mixed-aware Vue/Svelte probing, added C/C++ standalone
`@` and invalid preprocessor directive validation, Go package-clause validation
and Python f-string single-brace rejection. Frozen malformed manifest regenerated
(sha256 `c54af9f6c8bf4f72496b7826c72318d45cd38c292a7d563abb8489c4fe60598e`); malformed detection is 60/60 all 11 languages (660/660),
lossless/schema 100%. Valid coverage remains below 99% for 10/11 languages
(Vue/Svelte mixed style regions unqualified; TS 79/120). No B/C/D/E/G PASS.

### Wave 8 holdout manifest refresh and selected-state cleanup (2026-12-28)

Valid holdout selection now rejects oracle-invalid fixtures (except C/C++ standalone
include-config abstain); malformed/incremental manifests regenerated. Go stateful
session checkpoints removed as unproven; incremental holdout again 600/600 all 11.
Malformed detection 659/660 (remaining TS truncation miss), valid coverage remains
below 99% for 10/11 languages (Vue/Svelte mixed style unqualified; TS 80/120).
No B/C/D/E/G PASS.

### Wave 8 TypeScript BOM/conditional validation (2026-12-28)

Added TS/JS BOM trivia handling and conditional-type `extends` missing-`?`
validation; frozen malformed detection is now 660/660 all 11 languages (TS
60/60) and TS valid clean rises to 81/120. Incremental remains 600/600 all 11;
valid coverage gaps remain OPEN. No B/C/D/E/G PASS.

### Wave 8 TypeScript parser coverage step (2026-12-28)

Added `export import` and object-literal accessor/method return-type token
support; TS valid clean rises to 84/120 (16 partial/14 opaque remain).
Malformed detection 660/660 and incremental 600/600 all 11 unchanged. No B PASS.

### Wave 8 TypeScript syntax coverage step (2026-12-28)

Added TypeScript definite-assignment assertions, labels and `<T>expr` type
assertions; TS valid holdout clean rises to 92/120. Malformed 660/660 and
incremental 600/600 per language unchanged. No B PASS.

### Wave 8 TypeScript generic-call coverage step (2026-12-28)

Fixed nested generic `>>`/`>>>` and object-type type arguments in call/type-
argument scanning; TS valid clean rises to 101/120. Malformed 660/660 and
incremental 600/600 unchanged. No B PASS.

### Wave 8 TypeScript function-expression/decorator step (2026-12-28)

Fixed dropped colon token in function-expression return annotations and class-
member decorator parsing; TS valid clean rises to 104/120. Malformed 660/660
and incremental 600/600 unchanged. No B PASS.

### Wave 8 TypeScript object generic-method step (2026-12-28)

Added generic type parameters on object-literal method shorthand; TS valid
clean rises 105/120. Malformed 660/660 and incremental 600/600 unchanged.
No B PASS.

### Wave 8 C# record declarations step (2026-12-28)

Added C# `record struct` and `record class` grammar forms (with/without body);
C# valid clean rises 85→87/120; malformed 660/660 and incremental 600/600
unchanged. No B PASS.

### Wave 8 Go item validation and canonical gate step (2026-12-28)

Fixed Go per-item validation incorrectly requiring a package clause on item
slices after byte 0; Go valid clean rises 99→107/120. Split JS parser helpers
to satisfy the file-size budget and aligned Go tests with disabled stateful
checkpoints. Canonical `tools/check.sh` exits 0 (log sha256 `6ffd2c94cdcec6a627c0737c55ec926d012346f3ceb63678aff86315a308b2cb`). Frozen B
valid Go 107/120, C# 87/120, TS 105/120; malformed 660/660; incremental 600/600
per language. No B/C/D/E/G PASS.

### Wave 8 JavaScript empty statement step (2026-12-28)

Top-level leading `;` statements now parse clean rather than as recovery;
JavaScript valid clean rises 110→120/120. Malformed 660/660 and incremental
600/600 changes unchanged; receipts updated. No B/C/D/E/G PASS.

### Wave 8 C++ operator and return-type step (2026-12-28)

Folded spaced operator symbols, added qualified trailing return types with a
clean constructor-list split, and accepted repeated parameter groups for macro
function headers; C++ valid clean rises 94→104/120. Malformed 660/660 and
incremental 600/600 unchanged; receipts updated. No B/C/D/E/G PASS.

### Wave 8 Java annotation-type and initializer step (2026-12-28)

Recognized `@interface` annotation type declarations and standalone `>` in
field initializers; Java valid clean rises 112→120/120. Malformed 660/660 and
incremental 600/600 unchanged; receipts updated. No B/C/D/E/G PASS.

### Wave 8 C attribute/bracket and C++/Java closure step (2026-12-28)

Extended C headers for function-pointer declarators, folded attribute groups and
multiline directive comments, and diagnosed unbalanced brackets; C valid clean
rises 108→114/120 with malformed 660/660 preserved. Alongside earlier C++, Java
and C# parser fixes, frozen valid clean is now 120/120 for Python, JavaScript
and Java, C 114/120, Go 107/120, C++ 104/120, C# 87/120, TS 105/120.
Incremental 600/600 per language unchanged. No B/C/D/E/G PASS.

### Wave 8 Rust raw-string, union and unsafe-trait step (2026-12-28)

Fixed raw-string hash counting and byte raw strings, contextual `union`
tokens, and unsafe trait/fn signatures; Rust valid clean rises 115→120/120.
Malformed 660/660 and incremental 600/600 unchanged; receipts updated. No
B/C/D/E/G PASS.

### Wave 8 C# BOM/directive/property/tuple step (2026-12-28)

Fixed BOM-preceded directives, preprocessor alternate-branch skipping,
property initializers and tuple return types; C# valid clean rises 87→119/120.
Malformed 660/660 and incremental 600/600 unchanged; receipts updated. No
B/C/D/E/G PASS.

### Wave 8 TSX/JSX and Vue/Svelte mixed-region step (2026-12-28)

Implemented structured TSX/JSX elements/attributes/text/expression containers
without opaque regions, structured CSS/SCSS/LESS and indented-Sass style parsing
for Vue/Svelte with template attribute/void/comment handling and bare-decorator
recovery, and TypeScript object-method return-type brace handling. Frozen B valid
clean: 120/120 for Python, JavaScript, Java, Rust, TypeScript and Vue; C# and
Svelte 119/120; C 114/120; Go 107/120; C++ 104/120. Malformed 660/660 and
incremental 600/600 per language preserved. Canonical `tools/check.sh` exits 0
(receipt sha256 `1b3296a3267f2c77522f1195fb9af36d8a32f6d5cb4f4f35285c57423dbf08e9`). No B/C/D/E/F/G PASS.

### Wave 8 C/Go coverage step (2026-12-28)

C added macro-decorated aggregate function headers and function-pointer array
initializers (valid clean 114→116/120); Go added grouped generic parameters,
generic type atoms under GLR and trailing commas (valid clean 107→110/120).
Malformed 660/660 and incremental 600/600 per language preserved; canonical
`tools/check.sh` exits 0 (receipt sha256 `bce8239615897f91bbfb01377f25adc5ed2b04eff77af434cc8c743215f880e2`). No B/C/D/E/F/G PASS.

### Wave 8 Go block statement step (2026-12-28)

Go grammar now accepts standalone block statements inside bodies; valid clean
rises 110→111/120. Malformed 660/660 and incremental 600/600 unchanged;
canonical check exits 0 (receipt sha256 `b25f7df85164b24748dab2b984f4ec12b1f4313e6d762b99477f2853d48fab6f`). No B/C/D/E/F/G PASS.

### Wave 8 Go/C++ coverage step (2026-12-28)

Go gains literal `new`, slice-generic calls, parenthesized conversions and
elided composite keys (valid clean 111→119/120); C++ gains macro-line trivia,
`[[...]]` attributes, linkage blocks and modifier-aware operator validation
(104→119/120). Both meet the >=99% valid threshold; C remains 116/120. Malformed
660/660 and incremental 600/600 per language preserved; canonical check exits 0
(receipt sha256 `a1d99dbdff0c12b3a6b0585f830bfb7b1deb8b0e41b350e39dbf5fb6991fdd11`). No B/C/D/E/F/G PASS.

### Wave 8 structural body-depth step (2026-12-28)

Focused development on structural parsing depth: shared post-pass adds structured
statements/expressions to clean C/C++/Java/C#/Rust bodies with language-owned
keyword/schema roles and lossless fallback for unsupported shapes. Exposed
preflight files with structured nodes: c 114/120, cpp 108/120, java 107/120,
csharp 92/120, rust 87/120. Frozen preflight invariant counts unchanged;
canonical `tools/check.sh` exits 0 (receipt sha256 `3604b323643b159281c4e109f4a20d2300d59855866c9aaf3e9959d4f458dc3e`). No formal holdout
consumed; no B/C/D/E/F/G PASS.


### Wave 8 structural depth second step and post-pass profiling (2026-12-29)

Language-owned structural keyword/schema role modules now live with each of
C/C++/Java/C#/Rust; the shared parser adds do/switch/case, try/catch/finally,
Rust loop/match/arms, raw-header/unparsed-expression lossless fallback inside
structured statements, and schema kinds only where used. Profiling exposed
redundant nested-block re-transformation, allocation in operator joining and
per-occurrence leaf allocation; fixes (outer-block single transform,
allocation-free operator matching, Vec green children, parse-scoped LeafCache
with reused_leaves accounting) brought dev timings close to the pre-structural
baseline (noisy host, min-of-8). Exposed frozen B valid structured files: c
115/120, cpp 116/120, java 108/120, csharp 108/120, rust 116/120. Frozen B
preflight valid/malformed/incremental receipts and invariants unchanged
(06f886ee..., 1f4edb73..., 5aadd6c3...). Canonical `tools/check.sh` exits 0
(receipt `.cache/wave8/tools-check-structural-depth.log` sha256
`f2fd2ec72e9b28b1a9f93681e82619ed1a1e358c8abfe6a4658e762a63abea5f`). No formal
B/C/D/E/F/G PASS; no holdout reserve consumed.


### Wave 8 C macro-line/macro-argument fixes and Gate B contract decision (2026-12-29)

C bare uppercase macro lines become lossless trivia; C/C++ trailing-operator
validation skips arbitrary call-like macro argument token lists while
control-flow/non-macro code stays strict; preprocessor continuation lines
starting with `#` are not treated as new directives. Exposed frozen B C valid
clean rises 116→118/120 (C++/C#/Go/Svelte 119, others 120; lossless/schema
120/120), malformed 660/660 and incremental 600/600 unchanged (valid receipt
`af2acdae...`, malformed `1f4edb73...`, incremental `7ceeb209...`). The two
remaining C files are recorded contract decisions in the remediation record:
invalid oracle-abstain `VisualPng.c` and `#ifdef THIS_IS_THE_PROFORMA` `@`
template text in `pngvalid.c`; both stay in the denominator, no fixture
special-casing, Gate B remains OPEN/NOT PASS. Canonical `tools/check.sh` exits
0 (receipt `.cache/wave8/tools-check-c-macro.log` sha256
`770637c8d84d7340b45295191c54a41fc9224d0a50fc57d3b2b1fbc2f277a238`).


### Wave 8 L2 summary lowering parity (2026-12-29)

TypeScript generic function declarations in the diagnostics-only summary path
now reuse the simple function header lowering and match full runtime fact
name/range/signature parity, closing the Wave 1 summary-lowering gap without
new heuristics. Regression added in `tests/review_20261228_regressions.rs`;
frozen B receipts unchanged (valid `af2acdae...`, malformed `1f4edb73...`,
incremental `7ceeb209...`). Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-l2-summary.log` sha256
`95def19a3bf6a43e3b97390e4a515c306971e3b08726a926616ed2432f6f2d4d`). No formal
B/C/D/E/F/G PASS.


### Wave 8 Rust structural macro/try roles (2026-12-29)

Structural syntax atoms carry lexical token kind; Rust language policy now maps
existing schema nodes `macro_invocation` (macro lexer tokens) and
`try_expression` (postfix `?`), avoiding misclassification as local declarations
or generic unary expressions. Regression updated; frozen B receipts unchanged
(valid `af2acdae...`, malformed `1f4edb73...`, incremental `7ceeb209...`).
Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-rust-structural.log` sha256
`beac2c3c6493e401b7d158249e36c5ce765b674d4bb0d5469f662f9f08a455bc`). No formal
B/C/D/E/F/G PASS.


### Wave 8 Python assignment ownership consolidation (2026-12-29)

Python module/class lowering now produces L2 Value facts for chained assignment
targets, tuple/list destructuring (including nested targets and starred
remaining names) and control-flow-nested assignments; attribute/subscript
targets and augmented assignments declare nothing, and function-local targets
remain L3 bindings. Full/summary parity and L4 relationship propagation
regressions added in `tests/review_20261228_regressions.rs` and
`tests/wave2_vertical_roles.rs`. Frozen B receipts unchanged (valid
`af2acdae...`, malformed `1f4edb73...`, incremental `7ceeb209...`). Canonical
`tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-python-assign.log`
sha256 `716bd0621ba760d48795cfc89b3603cac89b8a617f82490d2e20c457c077296e`). No
formal B/C/D/E/F/G PASS.


### Wave 8 C conditional `@` validation closes exposed valid threshold (2026-12-29)

C `@` invalid-token validation is now conditional-depth aware: active code still
rejects `@`, conditional branches may contain macro-template spellings, and
lexer alternate-branch directives close depth through `#endif`. Exposed frozen
B C valid clean rises 118→119/120 (99.2%), so all 11 languages meet the exposed
≥99% valid threshold; malformed 660/660 and incremental 600/600 per language
remain (valid receipt `463b94d8...`, malformed `1f4edb73...`, incremental
`814f1249...`). Formal Gate B remains NOT MEASURED/OPEN pending independent
reserve, labels/oracle config and owner decision on invalid oracle-abstain
`VisualPng.c`; no reserve consumed. Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-c-conditional-at.log` sha256
`b7233f73ea914ddbf3e9e05b498c5ebdc59d450c039aa515b189547149c20a3e`).


### Wave 8 C-family declaration name-node consolidation (2026-12-29)

Shared structural pass now wraps clean C/C++/Java/C# declaration names into
schema identifier nodes with the name field using language-owned name spans;
callable_name handles C/C++ function-pointer declarators (`ret (*name)(...)`).
Existing token-header lowering stays authoritative for fact kinds/ranges/
signatures; full/summary and L4 relationship suites retain parity. Frozen B
receipts unchanged (valid `463b94d8...`, malformed `1f4edb73...`, incremental
`814f1249...`). Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-c-family-name-nodes.log` sha256
`f5c2e74955abac28bb12038395fc49858b90b75fb5adc0734d5006c258904fdd`). No formal
B/C/D/E/F/G PASS.


### Wave 8 Gate B labels harness and owner decision packet (2026-12-29)

Added deterministic `tools/qualification/gate_b_labels.py` (`freeze`/`verify`)
for construct inventory and recovery labels derived only from frozen manifests,
source bytes and pinned oracle diagnostics; exposed run output under
`.cache/wave8/labels/` sha256
`5a76f942fdbddf3ef1df88b0f6d4c0fa035799ee05afee7120968791b0e2a0c8`, reserve
untouched. Intact-declaration labels explicitly `NOT_MEASURED` pending owner
extractor decision. Owner decision packet recorded at
`docs/research/WAVE8-OWNER-DECISIONS-20261229.md` (C oracle abstain, Gate F
package format, Gate B/C labels/reserve, Gate D/E/G contracts). No formal
B/C/D/E/F/G PASS.


### Wave 8 frozen Tree-sitter declaration extractor for Gate B/C (2026-12-29)

`tools/qualification/tree_sitter_declarations.py` loads pinned Tree-sitter
runtime/grammar libraries, verifies hashes against ORACLE-PINS, and extracts
declaration labels independently (all 11 languages, Vue/Svelte script regions
mapped). Gate B label harness now freezes per-valid declaration inventories and
intact-declaration labels mapped through byte diffs (status FROZEN); exposed
labels output sha256
`ed72bfda7d612bb5775313910bdbadf8930ddd859619b6c6fe5565051791aeeb`, verify
matches. Reserve remains absent/untouched; owner must accept extractor/matching
rule and authorize a reserve split before formal Gate B/C. No formal
B/C/D/E/F/G PASS.


### Wave 8 C-family enum/record member name nodes (2026-12-29)

C/C++/Java/C# enum member names and Java/C# record component names now receive
schema identifier/name nodes through the shared structural name pass; record
component token slicing is one shared helper within the 600-line budget.
Regression extended; frozen B receipts unchanged (valid `463b94d8...`,
malformed `1f4edb73...`, incremental `814f1249...`). Canonical `tools/check.sh`
exits 0 (receipt `.cache/wave8/tools-check-c-family-member-names.log` sha256
`624cb05a9dae6841641fd15b0e6a79b3e8334e0f28652182d6dc67b5907580b6`). No formal
B/C/D/E/F/G PASS; reserve untouched.


### Wave 8 C# delegate L2 parity (2026-12-29)

C# delegate declarations now lower to Class facts with callable-name
extraction, range/signature and queryable name nodes; full/summary parity
regression added. Frozen B receipts unchanged (valid `463b94d8...`, malformed
`1f4edb73...`, incremental `814f1249...`). Canonical `tools/check.sh` exits 0
(receipt `.cache/wave8/tools-check-csharp-delegate.log` sha256
`7787f63e359987d6c8e1513c8faa5de9b1f5fa7e39e91dfd2b1aa568dbf7086f`). No formal
B/C/D/E/F/G PASS; reserve untouched.


### Wave 8 Gate C L2 seed-label harness (2026-12-29)

`tools/qualification/gate_c_labels.py` seeds deterministic unreviewed L2
declaration/identifier cases from pinned Tree-sitter ASTs (150 positive + 150
negative per language), validates schema/counts and enforces
`formal_status=NOT_MEASURED`; L3/L4 tiers remain NOT_MEASURED. Exposed output
`.cache/wave8/labels/gate-c-l2-seed.json` sha256
`282634d9ebe9ee079a30a029d5a27ec04472081819dad61edb25abbad8c2bcf4` (repeat
identical), reserve untouched. No formal B/C/D/E/F/G PASS.

### Wave 8 owner-delegated decisions, reserve materialization, and reservation preflight fixes (2026-12-29)

Owner delegated all pending decisions; decision record
`CORE-0.1-DECISION-RECORD-20261229.md` fixes C/C++ oracle fallback to pinned
Tree-sitter cleanliness when clang abstains on project includes, accepts the
pinned Tree-sitter declaration extractor/matching rules, materializes disjoint
validation and `reserve-final` splits from frozen independent projects plus
pinned reserve sources, selects a bounded versioned Gate F package loader
contract, keeps Rust tuple-struct positional fields outside synthetic L2 spans,
and preserves all gate thresholds. `reserve` and `reserve-final` labels were
frozen before parser runs. Reserve-driven general fixes closed JS/TS/Python/
Java/C#/C++/Go/Vue/Rust parser gaps listed in the remediation record; validation
split after fixes: C117 (invalid abstains), C++120, Go119, others120; malformed
660/660; incremental 600/600 all. `reserve-final` preflight exposes remaining
to-close gaps (valid C++118, Go112, TS119; malformed Svelte57/TS59/Vue59;
incremental C#598/Go597/Rust599); no formal PASS claimed.

### Wave 8 reserve-final closure fixes and materialization correction (2026-12-29)

Root-cause fixes closed all reserve-final preflight gaps: Go generic/parameter
grammar ambiguity and exponential GLR branch explosion (pointer conversions,
generic calls/composites, left-recursive lists, contextual builtins/new(expr));
Java module declarations; Rust left-recursive token lists for large functions;
C++ shift/relational operators in declarations/namespaces; C# incremental lexer
line-start state for attribute context; JS/TS contiguous `@@` lexical
diagnostics with fresh/session parity, decorator-before-import-equals and
namespace-body diagnostics; Vue `v-else` adjacency validation. Qualification
materialization now reads source with `newline=""` to preserve CRLF offsets.
Reserve-final (exposed tuning split) reaches 120/120 valid, 60/60 malformed and
600/600 incremental edits per language; canonical `tools/check.sh` exits 0.
A fresh disjoint reserve must still confirm formal Gate B; no formal gate PASS
is claimed.

### Wave 8 reserve-qual validation closure and AGENTS process update (2026-12-29)

Additional disjoint validation split `reserve-qual` exposed C/Rust/Java/TS/
Python/Go parser and reuse gap fixes (including Go grammar conflict reduction
that removes branch-cap dependence on exposed files). After fixes, reserve-qual
(validation, not formal reserve) is 120/120 valid, 60/60 malformed, 600/600
incremental per language with lossless/schema 120/120; receipts and manifest/
label hashes are in `CORE-0.1-DECISION-RECORD-20261229.md` §5. `AGENTS.md` was
condensed/updated for verification tiers, holdout independence, tooling
reliability, output efficiency, build-resource hygiene, autonomy, and
system-wide root-cause reasoning without changing contracts or gates. A fresh
disjoint reserve remains required for formal Gate B. Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-reserve-qual-closure-3.log` sha256
`5867c484d31812a30fcfdf84ff679ee7f3e04006d837f014b7c2c3bead721827`).

### Wave 8 Gate B probe/evaluator and locked formal reserve (2026-12-29)

Extended `holdout_probe` with compact previews, per-file clean paths, malformed
diagnostic/declaration inventories (including mapped Vue/Svelte embedded
diagnostics), and incremental query/declaration-fact parity; added
`gate_b_evaluate.py` and tooling self-tests. Exposed reserve-qual remains
120/120 valid, 60/60 malformed, 600/600 incremental, but strict recovery
metrics expose Gate B declaration/localization gaps, so no formal PASS is
claimed. A disjoint `reserve-formal` split was materialized from the extended
`RESERVE-FORMAL-SOURCES.json` lock and labels frozen before parser execution;
it remains unconsumed pending Gate B recovery/tooling closure. Full hashes and
receipts are recorded in `CORE-0.1-DECISION-RECORD-20261229.md` §6.

### Wave 8 Gate B recovery facts and label-scope refinement (2026-12-29)

Added recovery-only declaration facts over top-level items
(`declaration_facts_from_recovered_tree`) and switched the malformed probe to
record those facts. Refined the pinned Tree-sitter declaration extractor to
exclude declarations nested inside callable bodies, and re-froze reserve-formal
labels before any parser run (old label hash superseded). Added qualified-name/
modifier-tolerant 1-1 declaration matching to `gate_b_evaluate.py`; exposed
reserve-qual recovery recall/precision and localization improved materially but
still leave Gate B OPEN (C/C++/Svelte/Vue localization and C/C++/JS/TS/Svelte
declaration dimensions). `reserve-formal` remains unconsumed. Detailed metrics
and label hashes are in `CORE-0.1-DECISION-RECORD-20261229.md` §7.

### Wave 8 C broken-header recovery salvage (2026-12-29)

Fixed recovered-item body salvage when `{` follows an unmatched paren/bracket,
with synthetic-close precedence preserved for balanced headers. Added
regression for C prepended broken header localization and recovered body
declarations. Exposed reserve-qual now reaches localization 60/60 for all 11
languages; C declaration recall rises 422→460/751 (precision 0.88→0.90) with
no other-language metric regression. Gate B remains OPEN on declaration
recovery/precision; reserve-formal untouched. Canonical `tools/check.sh` exits
0 (receipt `.cache/wave8/tools-check-c-salvage.log` sha256
`9c7a05cd0e4c6883dc289524d795dd936c8b197df5f86ebc8f5a345893bc78d6`).

### Wave 8 Gate B member-declaration label completion (2026-12-29)

Completed member declaration node kinds in the independent label extractor for
Go, Rust, JavaScript and TypeScript; re-froze reserve-formal labels before any
parser run (superseded `c59f9ac7...`; new sha256 `310a2f3d...`). Exposed
reserve-qual member-aware evaluation raises Go/Rust/TypeScript/Vue declaration
recovery/precision substantially (Go 1505/1505 recall 0.99, Rust 1081/1084
0.99, TypeScript 448/604 0.94, Vue 123/161 0.91) while valid/detection/
incremental/localization remain 100%; Gate B stays OPEN on remaining C/C++/JS/
Python/Svelte declaration metrics and reserve-formal remains unconsumed.

### Wave 8 member labels and embedded Vue/Svelte declarations (2026-12-29)

Added independent labels for Python assignments, JS class fields and C# fields,
and mapped routed Vue/Svelte script-region declaration facts in the malformed
probe; re-froze reserve-formal labels before parser execution (new sha256
`62db09a4...`). Exposed reserve-qual improves C#/Python/Svelte/Vue declaration
recovery/precision while all other dimensions remain 100%; Gate B remains OPEN
on residual C/C++/JavaScript/Svelte declaration gaps and reserve-formal stays
unconsumed.

### Wave 8 C/C++ label normalization (2026-12-29)

Excluded bodyless aggregate type references from independent declaration
labels and added `::` qualified-name matching; re-froze reserve-formal labels
before execution (new sha256 `946a5ad4...`). Exposed reserve-qual C recall
rises to 460/520 (precision 0.90) and C++ recall to 546/571 (precision 0.83),
with valid/detection/incremental/localization still 100%; Gate B remains OPEN
on residual declaration precision/recall gaps and reserve-formal is unconsumed.

### Wave 8 JS/TS destructuring declaration labels (2026-12-29)

Emit per-binding declaration labels for JS/TS object/array destructuring
patterns and add extractor scope self-tests; re-froze reserve-formal labels
before execution (new sha256 `8089ad52...`). Exposed reserve-qual now gives
Svelte 220/241 recall precision 0.97, Vue 166/173 precision 0.95 and JS 261/339
precision 0.77 with C/C++/C#/Go/Java/Python/Rust/TS unchanged or slightly
better; valid/detection/incremental/localization remain 100%. Gate B remains
OPEN on residual declaration dimensions; reserve-formal is unconsumed.

### Strategy-driven development kickoff and structural postfix slice (2026-12-29)

Added living strategy record `CORE-0.1-DEVELOPMENT-STRATEGY-20261229.md`
(maturity snapshot, bottlenecks, leverage order, review triggers) and recorded
the strategy-maintenance rule in AGENTS.md; gates still confirm results,
not prescribe roadmap order. First implementation slice fixed shared structural
postfix parsing to use the operator reader for split multi-token postfix
operators (`::`, `->`, `?.`, `++`, `--`), improving exposed structured/raw
statement counts for C/C++/Java with a generalized cross-language regression.
Next strategy candidates: casts/type arguments, lambdas/closures, initializer/
struct literals, expression-bodied members, and vertical consolidation.

### Structural depth slice 2: casts and type argument groups (2026-12-29)

Shared structural expression parser now recognizes C-family prefix casts and
C++/Java/C#/Rust generic/template argument groups using language-owned roles and
optional schema kinds, with cross-language query/lossless regressions. Exposed
raw-statement audit drops further (C 1509→1343, C++ 1673→1357, Java 314→283,
C# 748→528, Rust 889→839). Development evidence only; architecture note updated;
no formal PASS claimed.

### Structural depth slice 3: lambdas and closures (2026-12-29)

Shared structural parser now structures Java/C# arrow lambdas, C++ capture
lambdas and Rust closures using language-owned `LambdaSyntax` policy and
optional schema kinds, with lossless/schema/query and incremental-fresh parity
regression across C++/Java/C#/Rust. Development evidence only; no formal PASS.

### Review-driven strategy re-prioritization (2026-12-29)

Independent architecture review evaluated; central findings on unproven L1-L4
vertical flow, duplicated declaration computation and consumptive summary fact
state accepted with source evidence, while preserving proven canonical/reuse
contracts and avoiding rewrite-by-default. Broad structural expansion is paused
in favor of a vertical L1-L4 implementation/measurement slice (Core summary ->
non-destructive facts -> outline artifact -> workspace/relationship/helper),
controlled simplification comparisons, then structural depth with named
consumers and qualification. Updated living strategy record accordingly.

### Vertical slice 1: non-destructive summary facts and Core-driven helper updates (2026-12-30)

Summary declaration facts now survive lowering via non-destructive snapshots,
so runtime artifact lowering stays valid across summary edits; Pi-helper active
document updates consume runtime Core-derived artifacts before any legacy
parse fallback. Added lower->edit->lower regression; helper protocol 47/47
passes. Exposed 66-file JS/TS/Python development probe: edit-path 79,695 µs
(legacy) -> 41,767 µs (Core artifact), 0 new fallbacks; declaration parity JS
0/74 and Python 0/612 mismatches ignoring scope indices, TypeScript 2/86
(Value vs legacy Function classification) recorded for consumer review. No
formal gate PASS claimed.

### Vertical slice 1b: borrowed facts, coverage metadata, generated/mixed artifacts (2026-12-29)

Borrowed declaration-fact lowering removes clone on artifact materialization;
`ParseResult.coverage_uncertain` now propagates through relationship coverage and
helper fallback marking. Runtime artifact lowering handles retained Core trees
and recovered-then-repaired sessions; helper attempts runtime artifacts for all
languages including generated and mixed Vue/Svelte before legacy fallback. Three
new regressions pass; helper default protocol 47/47. Canonical verification
pending; remaining memory/grammar-dev-profile/TS classification gaps recorded.

### Retained-memory accounting for summary declaration facts (2026-12-29)

Diagnostic summary memory stats now report retained declaration facts count
and bytes and runtime stats include them in total retained estimates; split
memory accounting into its own submodule. Added memory/churn regressions; exposed
logical probe shows facts are a modest fraction of retained summary storage
(avg ~0.3–1.6 KiB/file, max 12.5 KiB) and remain stable in order after valid
edits. Development logical evidence only; no formal gate PASS.

### TS generic-arrow Core lowering fix (2026-12-30)

TypeScript prefix `<...>` arrow detection now routes directly to generic arrow
construction, fixing class-field/initializer generic arrows lowering as
`Function` instead of `Value` (`TYPE_ANNOTATION` wrapper). Added regression;
cast-arrow classification remains Core-authoritative Value policy.

### Workspace/index coverage uncertainty propagation (2026-12-30)

Propagated artifact uncertainty through SymbolCandidate, LookupCoverage and
lazy/eager workspace counters with shared ParseResult predicate; added eager and
source-backed lazy transition/removal regressions. Development evidence only;
no formal gate PASS.

### TypeScript decorated/ambient declaration recovery (2026-12-30)

Fixed Core parser/lowering gaps for decorated classes/members and ambient
module/global declarations; exposed reserve-qual malformed declaration recall
TS rose 455/608→553/608 with detection 60/60, valid 120/120 and incremental
600/600 preserved. Development evidence only; remaining nested type-literal
members and formal gates C/D/E/F/G stay open; reserve-formal unconsumed.
