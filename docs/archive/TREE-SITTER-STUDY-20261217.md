# Tree-sitter Architecture Study — Phase 12 Consolidation Comparison (2026-12-17)

Scope: direct source comparison of the pinned Tree-sitter clone
(`.cache/code-parser-20261215/phase12-20261217/tree-sitter-src`, commit
`e1cd46a8f2b029821a8bbd049b56d436bf37ce37`, 2026-12-15; "TS" below, paths
relative to that clone) and the current `code-outline` engine ("OUR", paths
relative to this repository). Path convention: TS shorthand names (`parser.c`,
`subtree.h`, `query.c`, etc.) abbreviate `lib/src/...`; OUR shorthand
(`frontend.rs`, `query.rs`, `grammar/...`, `frontends/...`, `tree/...`, etc.)
abbreviate `src/engine/...`; test shorthand abbreviates `tests/...` and
workflow shorthand `.github/workflows/...`. Static inspection only: no tests or benchmarks
were run for either codebase. Citations use file paths and line ranges; short
snippets are quoted only when essential. Tree-sitter is MIT-licensed
(`Cargo.toml:22`), this repository Apache-2.0 (`Cargo.toml:6`). This is
architectural study, not permission to port code or long text.

---

## Executive summary

### Maturity assessment

The Phase 12 engine is **a well-structured foundation/prototype with contract-
level strengths that exceed Tree-sitter in specific product areas**—honest
status vocabulary, explicit budgets, projection plans, included-range yield
contracts, and explicit reuse descriptors. It is **not yet Tree-sitter-class
architecture**. The gaps concentrate in the production recognition path,
incremental granularity, recovery quality, query expressiveness, and verification
breadth:

- Production recognition is hand-written per-language event parsing over a
  whole-source token stream (`src/engine/frontend.rs:87-100, 329`;
  `src/engine/frontends/javascript/parser/decl.rs:4`;
  `src/engine/frontends/python/parser/decl.rs:4`). The generated LR/GLR backend
  and grammar tooling exist only behind `grammar-dev`
  (`src/engine/mod.rs:11-12`, `Cargo.toml:27`) and are not wired to tree,
  recovery, session, or query. Tree-sitter's runtime is table-driven and its
  toolchain generates the recognizer (`lib/src/parser.c`,
  `crates/generate/src/generate.rs`).
- Incremental reuse is coarse (top-level items and statements) with explicit
  descriptors and fresh-parse fallback (`src/engine/reuse.rs:13-56`,
  `src/engine/session.rs:194-263`). Tree-sitter reuses arbitrary subtrees at any
  stack position via byte offsets, old-tree edit invalidation, and
  state/fragility checks (`lib/src/parser.c:832-940`, `lib/src/subtree.c:710`).
- Recovery is site-specific and local (`src/engine/parser_support.rs:302-367`)
  with explicit statuses and losslessness, but no cost-ranked competing versions.
  Tree-sitter ranks stack versions by error cost/dynamic precedence and tries
  missing-token candidates (`lib/src/parser.c:285-327, 1403-1726`,
  `lib/src/error_costs.h:4-9`).
- Queries are typed structural patterns over the full tree, not compiled
  S-expressions with predicates, quantifiers, ranges, or selectivity analysis
  (`src/engine/query.rs:9-26, 284-318` vs `lib/src/query.c:310-352, 3957-4005`).
- Our engine uses safe Rust (no `unsafe` in `src/engine`/`src/analysis`), budgets,
  and differential tests. Tree-sitter has corpus/error corpora, in-repo edit
  fuzzing with allocation-leak recording, UBSAN/ASAN CI, cross-platform/Wasm
  matrices, and a versioned language ABI (`lib/include/tree_sitter/api.h:29-35`,
  `.github/workflows/sanitize.yml`, `crates/cli/src/fuzz/allocations.rs`).

### Top 10 findings

1. **Recognition architecture is the largest gap.** Tree-sitter's runtime reads
   generated dense/compressed LR tables (`lib/src/language.h:68-117`,
   `lib/src/language.c:162-196`) with multi-version GSS stacks
   (`lib/src/stack.c:24-72`, `lib/src/parser.c:1038-1160, 1977-2075`). Our
   canonical LR(1)/LALR(1)+bounded-GLR backend is real but dev-only and
   disconnected (`src/engine/grammar/lr/build.rs:192, 239, 474`;
   `src/engine/grammar/runtime.rs:35, 151`; `src/engine/mod.rs:11-12`).
2. **Lexing is parse-state driven in Tree-sitter, whole-source in ours.**
   Tree-sitter lexes on demand with per-state `TSLexerMode`, keyword re-lexing,
   and external scanner state stored on subtrees (`lib/src/language.c:182-214`,
   `lib/src/parser.c:570-781`, `lib/src/subtree.h:16-33`). Our frontends produce
   a full token stream first (`src/engine/frontend.rs:87-100, 329`), with context
   sensitivity embedded in each lexer (`frontends/javascript/lexer.rs`,
   `frontends/python/lexer.rs`) and no generic external-scanner contract.
3. **Incremental reach differs conceptually.** Tree-sitter edits the old tree
   in place (padding/size/has_changes/depends_on_column), computes changed
   included ranges, and reuses any eligible subtree encountered by byte offset
   (`lib/src/subtree.c:710`, `lib/src/reusable_node.h:1-97`,
   `lib/src/parser.c:832-940, 2317-2334`). We re-lex from restartable checkpoints
   and reuse top items/statements by raw token index
   (`src/engine/lex_incremental.rs:1-35`, `src/engine/reuse.rs:13-20, 26-56`,
   `src/engine/session.rs:265-310`).
4. **Our explicit reuse descriptor is a strength to preserve.** It records
   entry continuation, lexical state, accepted kind, exit state, included-range
   context, clean flags, and boundary/lookahead guards (`src/engine/reuse.rs:26-56`)—
   stronger evidence for multi-agent contracts than Tree-sitter's implicit
   internal checks—but is coupled to token-indexed procedural reuse.
5. **Recovery is locally ad hoc vs globally cost-ranked.** Tree-sitter uses
   fixed error costs, version comparison, missing-token insertion, and stack
   summary recovery (`error_costs.h:4-9`, `parser.c:285-327, 1403-1658`). Our
   frontends emit missing tokens/error leaves at anticipated sites
   (`parser_support.rs:302-367`; `frontends/python/parser/decl.rs:120-122`;
   `frontends/javascript/parser/decl.rs:151-164`).
6. **Status observability favors us; parse-quality observability favors
   Tree-sitter.** We expose six-value `ParseStatus` and `ParseLimits` for steps/
   tokens/nodes/diagnostics/depth/inspected/recovery/GLR branches
   (`src/engine/diagnostics.rs:81-89`, `src/engine/budget.rs:11-21`).
   Tree-sitter exposes `has_error`, logging/dot-graph hooks, and progress
   callbacks (`parser.c:136-205, 1726-1745, 2227-2248`) plus internal costs.
7. **Queries: Tree-sitter is an analysis subsystem; ours is a tree filter.**
   Tree-sitter compiles S-expressions, analyzes rooted/non-local patterns,
   supports quantifiers/predicates/capture limits/byte-point ranges, and prunes
   non-matching subtrees (`query.c:310-352, 1657-2180, 3488-3616, 3957-4005`;
   `docs/src/using-parsers/queries/2-operators.md`). Ours is a typed Rust
   pattern with ordered-subsequence backtracking and depth cap 256
   (`src/engine/query.rs:9-26, 131-282`), explicitly not selective parsing
   (`query.rs:1-3`).
8. **Tree memory layout is compact and algorithmic; ours is simple and safe.**
   Tree-sitter has 8-byte inline leaves, contiguous child+header allocation,
   pools, atomic refcounts, and summary fields (`lib/src/subtree.h:41-170,
   248-257`, `lib/src/subtree.c:143-166, 518-546`). Ours is
   `Arc<GreenNode>`+`Box<[GreenChild]>` with `token_count`, iterative `Drop`,
   and lazy cursor path recomputation (`src/engine/tree/mod.rs:44-80, 131-174,
   176-178`; `src/engine/tree/walk.rs:251-305, 357-405`).
9. **Grammar tooling: Tree-sitter ships a full generator/ABI; ours has a
   promising mini-pipeline.** Tree-sitter goes `grammar.js`→QuickJS→
   `grammar.json`→validation→LR tables→C plus `node-types.json` and headers
   (`crates/generate/src/generate.rs:437-473`; `parse_grammar.rs:218`,
   `prepare_grammar.rs:176`, `build_tables.rs:113`, `render.rs:2000`,
   `node_types.rs:719`). Ours parses a text DSL, validates structure, builds
   compact Rust tables with provenance digests and freshness tests
   (`grammar/parse.rs:4-9, 11`; `grammar/validate.rs:5, 86, 142`;
   `grammar/codegen.rs:127-153`; `tests/core_grammar_qualification.rs:206-227`),
   but lacks grammar-driven lexing/regexes, generated node-types/accessors,
   production regeneration/manifests, and rich conflict suggestions.
10. **Verification intent is strong; breadth is narrower.** We have randomized
    edit equivalence, malformed/Unicode fuzzing, incremental-lex fuzz, and
    predeclared performance methodology (`tests/core_engine.rs:582`,
    `tests/core_fuzz_qualification.rs:83`, `tests/core_incremental_lex.rs:237`,
    `docs/CORE-PERF-METHODOLOGY-20261217.md`). Tree-sitter adds corpus/error
    corpora, edit fuzzing with changed-range and size invariants, allocation-
    leak recording, UBSAN/ASAN CI, and a platform/Wasm matrix
    (`crates/cli/src/fuzz.rs:209-271`, `crates/cli/src/fuzz/allocations.rs`,
    `.github/workflows/sanitize.yml`, `.github/workflows/build.yml:54`).

---

## 1. Architecture and module/runtime boundaries

Tree-sitter cleanly separates four layers:

| Layer | Location | Role |
|---|---|---|
| Core C runtime | `lib/src/*.c/.h`, ABI `lib/include/tree_sitter/api.h` | Parser, lexer, GSS stack, subtree/tree, cursor, changed ranges, queries, Wasm store. |
| Generated language tables | Per-grammar `parser.c` (`crates/generate/src/render.rs:2000`) implementing `TSLanguage` (`lib/src/parser.h:111-156`) | Parse/lex tables, metadata, aliases, external scanner callbacks. |
| Bindings/CLI/tools | `lib/binding_rust`, `crates/{cli,loader,language,highlight,tags,xtask}` | Embedding, loading, test/fuzz/bench/highlight/tags. |
| Grammar generator | `crates/generate` (`parse_grammar`, `prepare_grammar`, `build_tables`, `render`, `node_types`) | DSL/JSON→validated grammar→tables→C + node-types JSON. |

`TSLanguage` is a plain table/function struct with no language-specific logic
in core. Generated parsers are separate translation units with ABI versions
13–15 (`api.h:29-35`); query creation rejects unsupported versions
(`query.c:3034-3039`). **Incremental parsing is not feature-gated**:
`ts_parser_parse` accepts `old_tree` in the public API (`api.h:325`,
`parser.c:2288-2424`), and Rust binding features are only `std`, `js-loader`,
`wasm` (`lib/Cargo.toml:39-48`). `TSParser` owns lexer, stack, subtree pool,
token cache, reusable-node cursor, old tree, and included-range differences
(`parser.c:66-93`).

Our layout is conceptually similar but in-crate:

| Layer | Location | Role |
|---|---|---|
| Legacy outline/analysis | `src/lib.rs:7-26`, per-language modules, `src/frontends/js_ts`, `src/analysis` | Existing `parse_outline` (`src/lib.rs:50`) and facts pipeline (`src/analysis/mod.rs:28-100`), `analysis`-gated. |
| Engine core | `src/engine/{source,lex,lex_incremental,tree,query,schema,registry,reuse,session,frontend,facts,diagnostics,budget}.rs` | Shared source/lex/tree/query/session contracts (`src/engine/mod.rs:5-24`). |
| Built-in frontends | `src/engine/frontends/{javascript,python}` | Hand-written lexers and event/CST parsers, sorted registry (`src/engine/registry.rs:66-80`). |
| Grammar tooling | `src/engine/grammar/*` (`grammar-dev`) | Canonical LR(1)/LALR(1), bounded GLR, compact codegen, model grammars (`src/engine/mod.rs:11-12`; `grammar/mod.rs:1-15`). |

**Strengths:** backend-neutral `Frontend` trait (`src/engine/frontend.rs:81-178`);
lightweight default build (`Cargo.toml:23-27`); central `Engine`/`ParseRequest`
included-range and yield handling (`src/engine/mod.rs:48-134`); immutable
snapshots/sessions (`src/engine/session.rs:24-63`). **Gaps:** (a) three JS/TS
representations/syntax stacks coexist (legacy `src/frontends/js_ts`, legacy deep
analysis, engine `frontends/javascript`) plus legacy parsers for other
languages, duplicating syntax knowledge; (b) generated artifacts do not
participate in production; (c) node/field/token specs are manually maintained
arrays (`frontends/javascript/mod.rs:527-615`), not generated from grammar/
node-types.

---

## 2. Recognition backend and design

**Tree-sitter.** Large states use dense rows; small states use compressed
symbol-group tables (`lib/src/language.h:68-117`). Table entries reference
shared action lists with a reuse flag (`language.h:14-19`, `language.c:162-179`);
the generator writes tables, lex modes, and field/alias maps into `parser.c`
(`render.rs:744, 1210-1260, 1337-1500`; `parser.h:111-156`). Shift/reduce and
reduce/reduce conflicts are resolved at generation time using precedence and
associativity (`build_tables/build_parse_table.rs:863-938, 1115-1220`), with
counterexample suggestions for unresolved conflicts (`build_parse_table.rs:394-522`)
and warnings for unnecessary declared conflicts (`build_parse_table.rs:694-701`).
Lexical token conflicts are handled separately (`build_tables/build_lex_table.rs:472-600`).

The GSS stack is a shared node graph (up to `MAX_LINK_COUNT` links per node)
with multiple version heads (`stack.c:13-72`). Versions arise from ambiguity,
recovery, and stack splits; they merge when compatible (`stack.c:793`), are
pruned/ordered by error cost and dynamic precedence (`parser.c:1977-2045`), and
are hard-capped (`MAX_VERSION_COUNT = 6` plus bounded overflow,
`parser.c:47-48, 1072, 2040-2042`). Lexing is on demand per parse state with a
token cache keyed by state/position/external state (`parser.c:53-58, 782-818`);
competing reductions select trees by cost, dynamic precedence, then structural
comparison (`parser.c:943-1013`).

Lexical modes (`TSLexerMode`) carry internal lex state, external lex state, and
ABI-15 reserved-word set (`parser.h:87-96`, `language.c:182-214`). External
scanners run first when active; per-token scanner state is serialized into
subtrees (`parser.c:396-508, 623-690`; `subtree.h:16-33, 147-148`). Empty
external tokens are guarded against infinite loops (`parser.c:637-670`), and
contextual keywords are re-lexed and checked against actions/reserved words
(`parser.c:748-775`). No core feature flag gates incremental parsing; every
subtree carries `fragile_left/right` and `has_changes` bits
(`subtree.h:52-60, 120-130`).

**Our engine.** Production JS/Python recognition is procedural event parsing
(`frontends/javascript/parser/{decl,expr,primary,stmt}.rs`;
`frontends/python/parser/{decl,expr,stmt}.rs`) using `TokenCursor` over a
precomputed token slice and an `EventBuffer`→`GreenNode` pipeline
(`src/engine/parser_support.rs`, `src/engine/events.rs`). Generated LR/GLR is a
dev prototype: canonical/LALR graphs (`grammar/lr/build.rs:192, 239`), precedence
and bounded-GLR conflict resolution (`lr/build.rs:333-466`), explicit unresolved/
obsolete-GLR diagnostics (`lr/build.rs:439, 594`), compact tables
(`grammar/codegen.rs:127-153`, `generated_tables.rs`), and an explicit-stack
runtime with `LrStatus` and panic-mode recovery (`grammar/runtime.rs:1-195`).
It runs only on six model grammars (`grammars/*.gr`); no production frontend,
tree builder, recovery, session, or query consumes it.

**Strengths:** explicit depth/work budgets; safe Rust; procedural control is
effective for aggressive `Surface`/`Outline` body skipping with declared
projection cuts (`schema.rs:130-170`). **Gaps vs Tree-sitter:** no generic
parse-state lexical modes/external scanner state; no cached token sharing or
competing-parse selection in production; no production grammar conflict
expression; each language reimplements lookahead, recovery, and projections.

---

## 3. Grammar tooling and developer workflow

| Concern | Tree-sitter (verified) | `code-outline` (verified) |
|---|---|---|
| Grammar source | `grammar.js` via QuickJS (`crates/generate/src/quickjs.rs`, `generate.rs:711-760`), cached `grammar.json`; rich DSL (`seq/choice/repeat/token/prec` etc., `docs/src/creating-parsers/2-the-grammar-dsl.md`). | Line-based text DSL: header/token/precedence/rule with `glr`, `%empty`, `%prec` (`grammar/parse.rs:4-9, 11`). |
| Validation | Preparation errors, supertype cycles, conflict reports/warnings (`generate.rs:18-62`; `build_parse_table.rs:394-522, 694-701`; `node_types.rs:667-719`). | Undefined refs, unreachable rules, nullable cycles (`grammar/validate.rs:5, 86, 142`); unresolved/obsolete GLR errors (`lr/build.rs:439, 594`). |
| Artifacts | `parser.c`, `node-types.json`, `tree_sitter/{alloc,array,parser}.h`, `grammar.json` (`generate.rs:437-473`); node-types metadata (`node_types.rs:719-790`; `docs/src/using-parsers/6-static-node-types.md`). | Checked-in `grammar/generated_tables.rs` with provenance-digest Rust consts (`codegen.rs:127-153, 272-320`), freshness/round-trip tested (`core_grammar_qualification.rs:206-227`). |
| Lexer generation | NFA/DFA lex tables + token-conflict analysis from regex terminals (`crates/generate/src/nfa.rs`, `build_lex_table.rs`). | Hand-written lexers; model grammar terminals are bare table symbols. |
| Schema | Generated node-types (fields, children, supertypes, extras, aliases) and production-ID field maps (`render.rs:744, 1554`; `parser.h:128-133`). | Manual static `LanguageSpec` node/field/token specs and validation (`schema.rs:173-400`); no generated node-types/accessors/aliases/supertypes. |
| Extensibility | Separate generated C package per language with stable ABI; highlight/tags are query consumers outside the language. | In-crate modules in one sorted registry (`registry.rs:66-80`); owned registry validates unique IDs/specs (`registry.rs:31-59`); external package manifest/generation pipeline not implemented (`docs/CORE-IMPLEMENTATION-20261216.md:91`). |

Our pipeline proves deterministic generation, digests, freshness, and explicit
conflict/GLR declarations, but it is not a developer workflow: no grammar-driven
lexing/regexes, limited grammar expressiveness (choice/repeat/optional/inline/
extras/fields/aliases/supertypes), no generated schema/accessors, and weaker
conflict-error UX. Tree-sitter's diagnostic includes the conflicting symbol
sequence and precedence/associativity/conflict suggestions
(`build_parse_table.rs:426-522`; `docs/src/creating-parsers/3-writing-the-grammar.md:230-291`).

---

## 4. Syntax representation and memory model

**Tree-sitter.** A `Subtree` is a union of inline data and a heap pointer; the
low bit of the pointer aliases `is_inline` (`subtree.h:41-117, 155-165`). Inline
data stores parse-state/symbol/padding/size/lookahead and flags
(`subtree.h:52-98`). Heap data stores `volatile` refcount, padding/size,
lookahead, error cost, child count, symbol/state, flags, and a union of
nonterminal summaries (visible/named/descendant counts, dynamic precedence,
repeat depth, production ID, first-leaf symbol/state), external scanner state,
or error lookahead char (`subtree.h:110-153`). Children live immediately before
the heap header in one allocation (`subtree.h:248-257`, `subtree.c:518-546`);
pools recycle buffers/nodes (`subtree.h:170-173`, `subtree.c:143-166`). No
content hash was found; tie-breaking equality is structural via
`ts_subtree_compare` (`parser.c:979-988`, `subtree.h:221`).

Stored summaries let cursors skip hidden levels and resolve inherited fields/
aliases without scanning children (`tree_cursor.c:17-30, 84-105`;
`tree_cursor.h:10-30, 62-113`). Cursors keep a path stack with a borrowed
24-entry local buffer before heap growth (`tree_cursor.h:34-44`). Trees cheaply
copy roots (`tree.c:26-38`); `ts_tree_edit` mutates a tree in place
(`tree.c:100-110`); `TSNode` is a small value + context without red-node
allocation (`node.c:1-80`).

**Our engine.** `CoreTree { root: Arc<GreenNode> }` (`tree/mod.rs:176-178`).
`GreenNode` stores kind/width/`token_count`/flags/`Box<[GreenChild]>`
(`tree/mod.rs:71-80`); `GreenChild` is a node edge with `FieldId`+`Arc` or an
inline `GreenToken` (`tree/mod.rs:44-59`). No padding, lookahead, error cost,
production ID, alias, or parse-state metadata exists. `retained_bytes` dedupes
reachable pointers with a `HashSet` (`tree/mod.rs:131-153`); `Drop` is iterative
to survive deep trees (`tree/mod.rs:156-173`). Cursor navigation stores a
`Vec<usize>` path and recomputes spans by scanning preceding siblings on each
access (`tree/walk.rs:251-305, 357-405`); traversal yields depth/field/kind/
flags/span (`tree/mod.rs:439`; `tree/walk.rs:4-66`), and lossless yield validates
spans (`tree/walk.rs:423`).

**Strengths:** safe immutable snapshots, no lifetime hazards, explicit flags and
lossless validation. **Weaknesses vs Tree-sitter:** per-node boxed child slice
plus `Arc` atomics is heavier than inline leaves + contiguous children; cursor
access is O(depth × siblings) rather than summary/offset-backed; no leaf
inlining, parse-state/error-cost/first-leaf summaries, hidden/visible/alias/
supertype traversal model, or production-ID field maps. This directly limits
generic incremental validation and query pruning.

---

## 5. Incremental parsing

**Tree-sitter.** `ts_tree_edit` adjusts included ranges and walks the tree,
updating padding/size and marking `has_changes`; insertion/column changes
account for `depends_on_column` nodes (`tree.c:100-110`; `subtree.c:710-820`).
`ts_parser_parse` takes the edited old tree, computes included-range
differences (`parser.c:2317-2334`; `get_changed_ranges.c:44`), and initializes
`ReusableNode` over the old root (`reusable_node.h:1-97`). At each position,
`ts_parser__reuse_node` skips or rejects nodes that `has_changes`, are errors/
missing/fragile, intersect changed included ranges, have different last
external scanner state, have empty first leaf, or whose first-leaf symbol has no
valid action from the current state (`parser.c:832-940`;
`ts_parser__can_reuse_first_leaf`, `parser.c:509-570`). Reused subtrees are
retained and shared; the old tree remains valid. Reuse requires exact parse and
external/lexical state compatibility; otherwise the parser descends
(`parser.c:212-260, 889-899`). Fragility marks nodes whose validity depended on
recovery, competing versions, or counting (`parser.c:1130-1135`; `subtree.c:179,
216-218, 490-491`). `ts_tree_get_changed_ranges` compares old/new trees via two
cursors (`tree.c:114-141`; `get_changed_ranges.c:358`). `ts_parser_reset` clears
parse state (`parser.c:2261-2286`); cancellation/resume for balancing uses parse
options (`parser.c:2078-2142, 2288-2460`).

**Our engine.** `IncrementalSession` owns source/tree/diagnostics/lex document
and revision (`session.rs:63-120`). `apply_edit` validates/applies the edit,
attempts checkpoint-based incremental lexing, and falls back to full
tokenization on explicit failure (`session.rs:194-240`). Lexical incrementality
stores an offset-independent state plus examined-input `horizon`; relexing
restarts only when `horizon <= edit.start` and scans to convergence with a
byte-identical suffix (`lex_incremental.rs:1-35, 173-240`). Frontends opt in
(`frontend.rs:122-140`; `frontends/javascript/frontend.rs:11-45`;
`frontends/python/parser/mod.rs:9-45`).

Tree reuse is candidate-based: `collect_reuse_candidates` walks the old tree and
creates descriptors for clean top items/statements surviving span and token
mapping (`session.rs:265-310`; `frontend.rs:329-470`). Descriptors encode
language/plan/schema versions, old/new spans and token indexes, token count,
entry continuation, lexical state, accepted kind, exit state, included-range
context, clean flags, and boundary/lookahead guards (`reuse.rs:26-56`).
Candidates are consumed at raw token indexes (`reuse.rs:71-120`;
`frontends/javascript/core.rs:12-62`; `frontends/python/core.rs:12-62`). If the
old tree's token count differs from the old lexer stream (e.g. missing tokens),
collection returns immediately (`session.rs:276-283`). Snapshots stay immutable
(`session.rs:24-38`); 400/10,000-edit retention/reclaim traces are reported
(`docs/CORE-IMPLEMENTATION-20261216.md:86-87`).

**Strengths:** explicit reviewable descriptors, strict fresh-parse equivalence
tests (300 randomized edits per language, `tests/core_engine.rs:582`), bounded
work, and immutable snapshots. **Gaps:** no old-tree edit mapping (padding/
has_changes/changed ranges/depends_on_column), so old parse states cannot gate
reuse; reuse is limited to top items/statements and never edited items;
token-stream alignment disables all reuse on any leaf/token mismatch; no
public changed-ranges API or cancellation/resume; included ranges are stateless
in `Engine::parse` and not threaded through session reuse
(`docs/CORE-IMPLEMENTATION-20261216.md:82`); any unsupported case falls back to
fresh lex/parse with a reason but no partial regional reparse checkpoint.

---

## 6. Recovery, MISSING/ERROR semantics, and observability

**Tree-sitter.** Fixed cost constants cover recovery, missing tree, skipped
tree/line/char and maximum cost difference (`error_costs.h:4-9`,
`parser.c:47-51`); error node cost derives from skipped extent
(`subtree.c:358-365, 476-481`, missing override `subtree.h:331-337`). Lexing
failure retries in error mode, then skips characters into an error leaf
(`parser.c:688-732`). `ts_parser__handle_error` (`parser.c:1659-1726`) attempts
missing-token insertion (`parser.c:1579-1658`) and `ts_parser__recover`
(`parser.c:1403-1578`), which searches the recorded stack summary for a prior
state where lookahead is valid (`parser.c:1420-1465`), adds recovery cost,
pops/wraps subtrees in ERROR nodes, or wraps lookahead as error and continues.
Versions are compared by cost, node count, in-error state, and dynamic
precedence (`parser.c:285-327`) and condensed (`parser.c:1977-2075`). ERROR is
`ts_builtin_sym_error`; MISSING is a zero-width flagged leaf; both are query-
visible per metadata. Observability: `has_error`, logger/dot graphs, progress
callbacks, and recovered stack state (`parser.c:136-205, 1726-1745, 2227-2248`).
There is no rich completion-status enum.

**Our engine.** Explicit `ParseStatus::{Complete, Recovered, Partial,
Cancelled, ResourceExceeded, Unsupported}` with rank/combine
(`diagnostics.rs:81-123`); budgets cap steps/tokens/nodes/diagnostics/depth/
inspected bytes/recovery/GLR branches (`budget.rs:11-21`). Frontends use
`emit_missing`, `emit_diagnostic`, `consume_error_token`, and `mark_recovered`
(`parser_support.rs:302-367`); missing tokens are zero-width `MISSING` flags,
error nodes/leaves carry `ERROR` flags. Parsers call `recover_here` and
`emit_missing` at anticipated sites (Python `parser/decl.rs:120-122`, core
`core.rs:63`; JS `parser/decl.rs:151-164, 627-652`, `core.rs:89-129`). The
module driver detects non-progress/width mismatch and wraps tokens into an error
item, downgrading status (`frontend.rs:440-490`); the dev LR runtime has
panic-mode recovery capped by `max_recovery_attempts`
(`grammar/runtime.rs:20, 186-195`).

**Strengths:** honest statuses, lossless coverage, bounded work, diagnostic
caps. **Gaps:** no cost comparison of alternative repairs or competing
successful parses; insertion is only where procedural code anticipates it, not
derived from valid lookahead sets/table actions; recovery does not pop the
stack to a valid state via summary; no error cost on nodes; no parser stack
trace/logger hooks; recovery-quality corpus metrics absent
(`docs/CORE-IMPLEMENTATION-20261216.md:88`).

---

## 7. Query/traversal model and projection/selectivity

**Tree-sitter.** Queries are immutable compiled objects from S-expressions:
`TSQuery` holds symbol tables, compiled `QueryStep`s, pattern map, capture
quantifiers, predicates, negated fields, and rootless-repeat bookkeeping
(`query.c:310-327`). `ts_query_new` parses and analyzes patterns
(`query.c:3030-3220`), computing rooted/non-local/guaranteed metadata and
validating fields/supertypes (`query.c:1657-2180, 3337-3397`). Operators include
captures, `+/*/?`, grouping, alternation, fields, anchors, wildcards,
predicates/directives (`docs/src/using-parsers/queries/2-operators.md`,
`3-predicates-and-directives.md`). Execution uses a query cursor with active/
finished states, capture pool, heap-ordered captures, and match limits
(`query.c:329-352, 3470-3486, 4659-4880`), plus byte/point/containing ranges and
max start depth (`query.c:3552-3616, 4881`; `api.h:1141, 1226`).
`ts_query_cursor__should_descend` prunes subtrees where no in-progress step can
complete and avoids descending repetition subtrees without rootless patterns
(`query.c:3957-4005`). Tags/highlights build on queries (`crates/tags`,
`crates/highlight`); node-types JSON documents node structure for editors.

**Our engine.** `SyntaxQuery` is `Vec<Pattern>` of typed
`Pattern::{Node, Token}` with kind/field/flags/children/capture (`query.rs:9-26`).
Matching walks the whole tree, recursively matching children as ordered
subsequences with backtracking and failed-pair memoization (`query.rs:176-282`);
recursion is capped at depth 256 (`query.rs:139, 209`). Captures are collected
in traversal/source order (`query.rs:92-106, 284-318`). `CoreTree::walk` and
`Cursor` support traversal/navigation (`tree/mod.rs:439`;
`tree/walk.rs:4-125, 251-405`). The module explicitly states that filtering a
complete CST is not selective parsing (`query.rs:1-3`).

**Gaps:** no S-expression/string query syntax or pattern analysis; no
predicates/directives; no quantifiers/alternation/anchors/optional; no inherited
fields across hidden nodes, aliases, or supertypes; no streaming match/capture
cursor, match limit, or byte/point/containing ranges; no selectivity pruning
(whole-tree walk per pattern); backtracking allocates `Vec`/`HashSet`/capture
clones per attempt (`query.rs:186-273`); no tags/highlights layer; no generated
node-types. **Our differentiator:** `FullSyntax`/`Surface`/`Outline` plans,
declared projection cuts, opaque-region descriptors, and included-range yield
contracts (`frontend.rs:18-33, 180-199`; `schema.rs:130-170`;
`engine/mod.rs:89-180`) have no Tree-sitter core equivalent. Retain them as
explicit products while keeping output syntax-validated.

---

## 8. Correctness, verification, performance engineering, and safety

**Tree-sitter practices (verified).** Corpus and error corpora
(`test/fixtures/error_corpus`, `template_corpus`, `test_grammars`;
`docs/src/creating-parsers/5-writing-tests.md`); seeded edit fuzzing that checks
consistent sizes and changed ranges (`crates/cli/src/fuzz.rs:20-70, 209-271`);
scoped allocation recording to detect leaks
(`crates/cli/src/fuzz/allocations.rs:1-100`); UBSAN/ASAN CI
(`.github/workflows/sanitize.yml`); strict C flags and platform/Wasm matrix
(`build.yml:54, 218, 294-309`); pinned nightly fmt/clippy (`ci.yml:18-40`);
benchmark harness over grammars/examples/queries
(`crates/cli/benches/benchmark.rs`, default 5 repetitions); ABI 13–15 checks at
load/query time (`api.h:29-35`, `query.c:3034-3039`, `render.rs:2011-2013`);
binding features limited to `std`/`js-loader`/`wasm` (`lib/Cargo.toml:39-48`).
C safety constraints include atomic refcounts, pools, explicit stack ownership
docs (`stack.h:51-58`), contiguous child allocation, and allocator hooks
(`api.h` `ts_set_allocator`). Parser and query progress checks support
callbacks/cancellation (`parser.c:1726-1745`; `query.c:359-363`).

**Our practices (verified).** Qualification suites cover lossless/full parse,
queries, selective plans, included ranges, snapshot isolation, malformed-input
survival, randomized incremental edits, incremental-lex invariants, grammar
freshness, and fixtures (`tests/core_engine.rs:46-777`,
`tests/core_engine_advanced.rs`, `tests/core_fuzz_qualification.rs:83`,
`tests/core_incremental_lex.rs:237`, `tests/core_grammar_qualification.rs:18-227`,
`tests/core_fixture_qualification.rs:56-140`). Budgets/`ResourceExceeded` are
first-class and tested (`tests/core_engine_advanced.rs:550`). Performance
qualification is predeclared and host-state aware
(`docs/CORE-PERF-METHODOLOGY-20261217.md`), with probes/work counters; final
scorecards/thresholds remain open (`docs/CORE-IMPLEMENTATION-20261216.md:258-261`).

**Gaps:** no sanitizer policy for any future unsafe/FFI; no continuous CI fuzz
or allocation-leak harness; no error-recovery quality corpus/metrics; no cross-
platform/Wasm matrix; no public binary ABI (internal schema/frontend versions
exist, `schema.rs:173-190`); no cancellation/resume; no changed-ranges
differential fuzz; no long-duration adversarial performance suite beyond probes
(historical 1.5M fuzz evidence belongs to legacy outline systems, not the Phase
12 engine; `docs/CORE-DESIGN.md:68-110`).

---

## 9. Architectural opportunities and refactor implications

### Must-fix before contract freeze

1. **Resolve and wire the production recognition backend.** Do not freeze while
   `grammar-dev` is an isolated experiment and production contracts assume
   procedural frontends. Choose either (a) generated LR/GLR tables feeding a
   generic recognition engine (events/tree/recovery/reuse), or (b) procedural
   frontends as the contract with shared production ownership/validation/
   differential fixtures. Define the backend-neutral seam either way (lexical
   modes, error hooks, production IDs, schema generation). Evidence: generated
   tables exist (`grammar/codegen.rs`, `generated_tables.rs`), but `Frontend`
   has no table/runtime path (`frontend.rs:81-178`); the E1 backend decision is
   explicitly open (`docs/CORE-IMPLEMENTATION-20261216.md:195-196`).
2. **Unify recovery and error-cost semantics before freezing C7.** Define
   missing-insertion on valid lookahead, deletion/wrap-to-error, error node
   shape, competing-repair selection, cost accounting, and status escalation.
   Today recovery is ad hoc per parser site (`parser_support.rs:302-367`), and
   the only global cost logic is dev-only (`grammar/runtime.rs:149-195`).
3. **Generalize incremental reuse boundaries and state validation.**
   `ReuseUnitKind` hard-codes TopItem/Statement (`reuse.rs:13-20`), keyed by
   raw token index with a token-count guard (`session.rs:276-283`). Either
   generalize to arbitrary subtree reuse positions with parse-state/lexical/
   external-state fields, or explicitly commit to coarse regional reuse with
   quantified fallback limits. Decide whether edit/changed-ranges APIs are
   public. Tree-sitter reuse is position-generic with state/action checks
   (`parser.c:832-940`); our contract already warns reuse must not rely on top
   LR state/FOLLOW sets alone (`docs/CORE-CONTRACTS.md:229-236`).
4. **Decide lexical architecture: parse-state-driven vs whole-source
   tokenization.** The current trait requires full tokenization before parsing
   (`frontend.rs:87-100`). This constrains Python indentation, JS regex/
   template/JSX, embedded languages, and LR-mode lexing. Either add a streaming/
   lazy lexer protocol with parse-state goals and restartable checkpoints (keeping
   the whole-file fast path), or explicitly scope support to pre-tokenized
   languages and document limits. Freeze lexical decision ordering/precedence
   (Tree-sitter separates lexical and parse precedence,
   `docs/src/creating-parsers/3-writing-the-grammar.md:538-575`).
5. **Do not freeze tree layout or public node fields.** `GreenNode`/`GreenChild`
   fields are public (`tree/mod.rs:44-80`) despite CORE-DESIGN leaving layout
   unfrozen (`docs/CORE-DESIGN.md:284-309`). Hide layout behind accessors/
   versioned types; decide whether production IDs, aliases, padding/lookahead,
   and hidden/visible status will exist before publishing cursor/query APIs. Add
   a stable generated schema artifact so consumers do not hard-code kind IDs.
6. **Define the query contract and non-claims.** Decide typed Rust patterns vs
   a compiled query language; freeze capture order, ranges/limits, missing/
   error/opaque visibility, and failure behavior; do not let query imply
   selective parsing (`query.rs:1-3`). Add match/capture limits to bound result
   allocation.
7. **Enforce versioning and package gates.** `frontend_contract_version`,
   `grammar_schema_version`, `node_schema_version`, and projection versions
   exist (`schema.rs:173-190`); enforce compatibility at load/runtime (as
   Tree-sitter does for ABI, `query.c:3034-3039`) and add package include/
   provenance audits before freeze (`Cargo.toml:12-21` already includes engine
   paths but not external package manifests).

### Later enhancements

- Compiled S-expression-style queries with predicates, quantifiers, ranges,
  limits, and selectivity analysis; tags/highlights layers.
- External scanner protocol with state serialization, valid-symbol masks,
  error-mode scanning, and subtree-state equality.
- Compact tree representation (inline leaves, contiguous children, summaries,
  cursor offsets), measured against the current layout first.
- Edit mapping/changed-ranges differential API; cancellation/progress callbacks;
  resume/balancing protocol.
- Generated node-types/accessors and manifest/registry aggregation for
  independent language packages with freshness/provenance CI.
- Continuous fuzz/allocation-leak campaigns, error-recovery quality corpora,
  cross-platform/Wasm harnesses, final paired performance scorecards.

---

## 10. Recommended module boundaries and ownership seams

```text
src/engine/
  source/          # validated source, edits, included ranges, yield contracts
  lex/             # lossless tokens, checkpoints, lexical modes/scanner interface
  grammar/         # dev-time grammar spec + validation + table build + codegen
  recognition/     # backend-neutral driver: procedural trait OR table-driven LR/GLR
  tree/            # persistent lossless tree (private layout), cursor/walk, validation
  recovery/        # shared error model, missing/delete/cost hooks, diagnostics
  incremental/     # edit mapping, reuse descriptors/boundaries, equivalence
  query/           # compiled queries + cursor over tree (ranges/limits)
  schema/          # versioned node/field/token/caps/cuts + generated schema; registry
  session/         # facade composing source+lex+recognition+tree+incremental
  frontends/<id>/  # language-owned grammar/tables or parser, scanner, schema, cuts, fixtures
```

Ownership seams:

- **Core owns invariants; language packages own declarations.** Core must not
  contain language node tables/cuts; packages own grammar/parser, scanner,
  generated schema/tables, projection cuts, capabilities, fixtures, and version
  policy.
- **Recognition owns stack/lookahead/error-cost; language owns lexical decisions
  and grammar.** Tree construction receives events/nodes/flags, not parser
  internals. Incremental validation consults recognition state/mode/external
  context rather than assuming token indexes.
- **Tree layout stays private.** Public APIs expose spans, schema kinds, flags,
  iteration/cursor, and lossless yield; internals may adopt inline leaves/
  summaries without breaking contracts.
- **Schema generation is one-way and reproducible.** Grammar+metadata→generated
  tables/node-types/accessors→checked-in with provenance digest; runtime never
  re-parses grammar text; `grammar-dev` stays out of default builds.
- **Analysis remains a separate feature profile.** `src/analysis` should consume
  the engine tree/events or a documented projection, not maintain a second
  legacy parser stack; compatibility adapters preserve `parse_outline`.

### Developer knowledge-base topics

1. Grammar conflicts, precedence vs associativity, lexical vs parse precedence,
   reserved keywords, nullable/repeat rules, conflict counterexamples.
2. External scanners/lexical modes, serializable scanner state, error-mode
   scanning, indentation/layout tokens.
3. Lossless tree invariants, error/missing/opaque semantics, status and budget
   accounting, source mapping/lossless yield.
4. Incremental invariants: edit mapping, changed/included ranges, fragility,
   entry state/mode, boundary/lookahead guards, fallback reasons, fresh-parse
   equivalence, snapshot lifecycle.
5. Query semantics/performance: pattern analysis, capture order, ranges/limits,
   selectivity vs parsing, hidden/visible/alias traversal.
6. Generated artifact workflow: regeneration, provenance digests, freshness and
   compatibility/ABI rules, multi-agent package ownership/conflict resolution.
7. Frontend verification recipe: lossless/determinism, malformed/Unicode fuzz,
   randomized incremental equivalence, budget boundaries, recovery survival,
   corpus/fixture qualification, paired performance scorecards.
8. Licensing/porting rule: study architecture and reproduce behavior
   independently; never copy Tree-sitter source or long text into this
   Apache-2.0 repository.

---

## 11. Comparison summary matrix

| Area | Tree-sitter (pinned clone) | Current `code-outline` engine | Verdict |
|---|---|---|---|
| Runtime boundary | C core + generated parser per language + versioned ABI (`parser.h:111-156`) | Rust core + in-crate hand-written frontends; dev grammar (`engine/mod.rs:5-24`) | Core clean; language packaging/production recognition immature |
| Recognition | Generated LR(1), compressed tables, GSS versions (`language.h:68-117`, `stack.c:24-72`) | Procedural parsers in production; LR/GLR dev-only (`grammar/*`) | Biggest gap; E1 decision must be wired |
| Lexing | Parse-state lex modes + external scanners (`parser.c:570-781`, `subtree.h:16-33`) | Whole-source token streams; checkpoint incremental lexing | Context-sensitive strategy needs a contract decision |
| Incremental | Arbitrary subtree reuse by byte offset + state/action/external/range checks (`parser.c:832-940`) | Top-item/statement reuse via explicit descriptors + token guard (`reuse.rs:26-56`, `session.rs:265-310`) | Safer descriptors, coarser reach; generalize or commit |
| Recovery | Cost-ranked versions + missing-token candidates + error mode (`parser.c:1403-1726`, `error_costs.h`) | Local site-specific missing/error tokens + explicit statuses (`parser_support.rs:302-367`) | Our observability stronger; repair quality weaker |
| Tree layout | 8-byte inline leaves, contiguous children, summaries, pools, atomic refs | `Arc<GreenNode>` + boxed child enum + lazy cursor paths | Correct/safe; density/cursor/query performance gap |
| Queries | Compiled S-expr, predicates, quantifiers, ranges, limits, pruning (`query.c`) | Typed structural patterns, backtracking, no ranges/limits/pruning (`query.rs`) | Major feature gap |
| Projection/selectivity | No core projection-plan abstraction | `FullSyntax`/`Surface`/`Outline`, cuts, opaque regions, included-range yields (`frontend.rs`, `schema.rs`, `engine/mod.rs`) | Genuine differentiator if validated |
| Grammar tooling | Full DSL→QuickJS→JSON→prepare→LR→C + node-types (`crates/generate`) | Mini text DSL, validation, compact Rust tables + digests, freshness tests, dev-only | Promising but incomplete workflow |
| Versioning/features | ABI 13–15 (`api.h:29-35`); incremental always on; features std/js-loader/wasm | Internal schema/contract versions; `grammar-dev`; `outline`/`analysis` features | Add enforced compatibility + schema/provenance audit |
| Verification | Corpus/error corpora, edit fuzz + changed-range/size invariants, alloc-leak detection, UBSAN/ASAN, matrix | Rich differential/randomized/fixture qualification in-repo; no CI sanitizer/continuous-fuzz/scorecards | Good intent; breadth and evidence depth gap |

---

## 12. Exact files inspected

Tree-sitter clone:
`Cargo.toml`, `lib/Cargo.toml`, `lib/include/tree_sitter/api.h`,
`lib/src/{parser.h,parser.c,stack.h,stack.c,language.h,language.c,lexer.c,subtree.h,subtree.c,tree.c,tree_cursor.h,tree_cursor.c,node.c,reusable_node.h,get_changed_ranges.c,error_costs.h,query.c}`,
`crates/generate/src/{generate.rs,parse_grammar.rs,prepare_grammar.rs,build_tables.rs,render.rs,node_types.rs}`,
`crates/generate/src/build_tables/{build_parse_table.rs,build_lex_table.rs}`,
`crates/cli/src/fuzz.rs`, `crates/cli/src/fuzz/allocations.rs`,
`crates/cli/benches/benchmark.rs`, `crates/highlight/src/highlight.rs`,
`crates/tags/src/tags.rs`,
`docs/src/{index.md,SUMMARY.md,5-implementation.md,6-contributing.md}`,
`docs/src/using-parsers/{3-advanced-parsing.md,6-static-node-types.md,7-abi-versions.md}`,
`docs/src/using-parsers/queries/2-operators.md`,
`docs/src/creating-parsers/{2-the-grammar-dsl.md,3-writing-the-grammar.md,4-external-scanners.md,5-writing-tests.md}`,
`.github/workflows/{ci.yml,build.yml,sanitize.yml}`.

Repository:
`Cargo.toml`, `src/lib.rs`, `src/unified.rs`,
`src/engine/{mod.rs,frontend.rs,reuse.rs,session.rs,lex.rs,lex_incremental.rs,parser_support.rs,query.rs,schema.rs,registry.rs,diagnostics.rs,budget.rs,source.rs,events.rs,facts.rs}`,
`src/engine/tree/{mod.rs,walk.rs}`,
`src/engine/frontends/javascript/{mod.rs,core.rs,frontend.rs,lexer.rs}`,
`src/engine/frontends/javascript/parser/{decl.rs,expr.rs,primary.rs,stmt.rs}`,
`src/engine/frontends/python/{mod.rs,core.rs,lexer.rs}`,
`src/engine/frontends/python/parser/{mod.rs,decl.rs,expr.rs,stmt.rs,collection.rs}`,
`src/engine/grammar/{mod.rs,parse.rs,validate.rs,runtime.rs,codegen.rs,generated_tables.rs}`,
`src/engine/grammar/lr/{mod.rs,build.rs}`,
`src/analysis/{mod.rs,types.rs}`,
`docs/{CORE-DESIGN.md,CORE-CONTRACTS.md,CORE-IMPLEMENTATION-20261216.md,CORE-PERF-METHODOLOGY-20261217.md}`,
`tests/{core_engine.rs,core_engine_advanced.rs,core_fuzz_qualification.rs,core_incremental_lex.rs,core_grammar_qualification.rs,core_fixture_qualification.rs}`.

## 13. Study limitations

- Static inspection only; no compilation, tests, fuzzing, or benchmarks were run
  for either codebase. Performance/robustness claims rely on code and existing
  docs/tests; historical numbers in `docs/CORE-DESIGN.md` were not re-measured.
- The repository working tree was being reorganized during this study (large
  modules split into `tree/`, `grammar/lr/`, `grammar/parse.rs`/`validate.rs`,
  and per-language `parser/` directories). Citations were aligned to the layout
  observed at completion (2026-12-17); line numbers may shift with further
  refactoring.
- The pinned Tree-sitter clone has core/generator/CLI/fixtures but no external
  grammar repositories (e.g. tree-sitter-javascript), so generated production
  parsers were not inspected directly; artifact conclusions rely on
  `crates/generate` and the runtime `TSLanguage` struct.
- The Rust binding crate is `lib/Cargo.toml` with `[lib] path =
  "binding_rust/lib.rs"` (no `lib/binding_rust/` directory in this clone);
  binding internals were inspected only at feature/API level.
- `grammar/generated_tables.rs` was inspected structurally (headers, layout),
  not every generated numeric row.
- Existing working-tree modifications in unrelated files were observed via
  `git status`; only this study document was created for this task. No files
  were staged.
