# Post-Research Architecture Review and Stabilization Plan — 2026-12-19

Review checkpoint: `6d5fbb8be0d28f5f98dfbcb9e2380c52fd8336ca51b35becaec6ef7a9511df70`
(`structural-consolidation-and-nested-interpolation-20261219/current-source-checkpoint.tar.gz`).

This is a review and decision document, not a source change. No source, tests,
grammars, production defaults, or historical receipts were modified. The
current workspace was checked against the frozen receipt manifest (320 entries,
hash verification passed). Existing final verification evidence remains:
`tools/check.sh` PASS (389 passed / 4 ignored, qualification 7/7), complete
`grammar-dev` suite PASS (287 passed / 21 ignored), no-default check and
deslop PASS. Those suites qualify the current paths; they do not by themselves
settle architecture or broad performance claims. F2/F3 stable-host gates and
open qualification limitations are not waived by this review.

## 1. Executive verdict

The core foundation is worth keeping:

- immutable, reference-counted lossless `GreenNode`/`CoreTree` trees;
- ID-based node/field/token schema and typed plan/status/diagnostic contracts;
- explicit limits, work counters, source mapping, opaque-region descriptors,
  lossless token validation, and projection-cut contracts;
- immutable snapshots, shared source/subtrees, conservative incremental reuse,
  and explicit fallback reasons;
- strong automated contract, differential, qualification, and architecture-rule
  coverage.

The dominant architectural problem is **not** the tree representation or one
slow loop. It is that research iterations have accumulated **parallel ways to
describe and execute the same language**:

1. grammar text + hand-written production/node/field binding + hand-written
   boundary/cut scanners + per-language lexical wrappers;
2. several LR execution engines and semantic pipelines, some qualification-only
   and some production-selected with mid-parse fallback;
3. two document execution models (stateless whole-document fast paths versus
   stateful item/session paths) with duplicated fallback and recovery assembly;
4. separate product stacks: legacy default `parse_outline`, opt-in deep
   `analysis`, procedural engine frontends, and `grammar-dev` generated
   frontends.

Recommended disposition: **no structural-core rewrite and no big-bang grammar
redesign**. Adopt **consolidation plus selective subsystem replacement**:
keep the immutable tree/schema/request/contract foundation; reduce to one
canonical execution and document-orchestration path; demote/archive
qualification-only engines; then, behind explicit milestones, move lexical
context and grammar-to-tree metadata into a shared language-package contract.
A bounded stabilization scope is proposed in §8 and must be agreed before any
code change.

## 2. Current architecture map

### 2.1 Layers and product surfaces

Source is 62,662 lines across `src/**/*.rs` (185 files):

| Area | Files | Lines | Feature / status | Role |
|---|---:|---:|---|---|
| Legacy outline root + language parsers/component | 27 | 8,798 | default `outline` | Range-only declarations (`ParseResult`), independent procedural scanners |
| Legacy lexer modules | 7 | 1,895 | `outline` | Shared/legacy language tokenization |
| `src/frontends/js_ts/{lex,outline}` | 14 | 3,696 | `outline`/`analysis` helper | Legacy JS/TS outline + shared deep-lex adapters |
| `src/analysis/**` | 20 | 7,672 | `analysis` | Independent JS/TS facts parser, events, resolver, CFG/evidence |
| Engine core infrastructure | 19 | 6,479 | always in `engine` | Budget, diagnostics, schema, tree, query, frontend driver, session, facts, source |
| Engine tree | 7 | 1,951 | always | Persistent tree, traversal/cursor, pool, validation |
| Engine session/reuse | 3 | 722 | always | Session state, reuse collector/candidates |
| Engine procedural frontends/common | 20 | 7,523 | default/outline engine build | Event-buffer recursive-descent JS/Python frontends |
| Engine generated frontends | 17 | 4,364 | `grammar-dev` | JS/Python generated subset adapters, mapping, nested lexers, projection |
| Engine grammar core/DSL/LR | 8 | 3,357 | `grammar-dev` | Grammar DSL parse/validate, closure, LALR build, codegen, table |
| Generated tables | 1 | 2,333 | `grammar-dev` | Checked-in compact table data for JS/Python subsets |
| Grammar semantics | 15 | 5,398 | `grammar-dev` | CoreTree semantic executor/binding/checkpoint + qualification SemanticTree |
| Grammar runtime | 19 | 5,295 | `grammar-dev` | Reference/compact/kernel/fused/GLR stack runtimes |
| `e1_models`/`e1_procedural`/`e1_tooling` | 6 | 2,381 | `grammar-dev` | Qualification corpora and procedural reference parser |
| Engine `js_lex` scanner | 2 | 798 | always (`doc(hidden)`) | Shared dependency-free JS/TS scanner |

Public product entry points are currently three distinct contracts:

- `parse_outline(source, Language) -> ParseResult` (`src/lib.rs:50-64`): default
  feature; range declarations only.
- `engine::api` / `engine::registry` (`src/engine/mod.rs:36-...`): lossless
  `CoreTree` parse/query/session APIs. Built-in procedural frontends exist for
  JavaScript and Python (`engine/frontends/mod.rs:5-7`).
- `unified::analyze` + `analysis::analyze` (`src/unified.rs:44-63`,
  `src/analysis/mod.rs:25-95`): outline delegates to legacy; deep facts are
  JS/TS-only and run an independent parser.

`grammar-dev` is not compiled into default or analysis builds
(`Cargo.toml:23-27`, `src/engine/mod.rs:8-18`: grammar, projected document
support, and E1 tooling are gated). The generated JS/Python frontends are
therefore research-validated capabilities, not production-default backends.

### 2.2 End-to-end engine data flow

```
caller request (language_id, source, ParsePlan, ParseLimits,
                included_ranges, YieldContract)
        |
        v
registry/frontend lookup -> Frontend::spec / supports_plan
        |
        +-- stateless parse:
        |     tokenize/tokenize_document -> LexedSource (lossless tokens+diags)
        |     validate_lossless_tokens
        |     if clean & no session/candidates:
        |         try_fast_document(speculative budget)
        |           -> Frontend::parse_document
        |              -> generated full: parse_generated_document
        |              -> generated Surface/Outline:
        |                   parse_generated_projected_document
        |                   (cuts_for + fused LR + post-parse projection)
        |           else None: canonical item driver
        |     parse_lexed_module_with_state
        |       for each item: Frontend::parse_top_item[_with_reuse]
        |         procedural: Cursor + EventBuffer -> event_buffer_to_green
        |         generated: boundary/cut scan -> terminal mapping ->
        |                    prepared borrowed input -> semantic LR/GLR ->
        |                    optional projection rewrite
        |       assemble module root; hoist leading trivia
        |       validate_parse_invariants; collect opaque descriptors
        |
        +-- incremental session:
              source Arc + CoreTree + LexDocument + SessionParseState
              apply_edit:
                lex_incremental(old,edit) or full retokenize fallback
                collect reuse candidates from old tree
                state.note_edit(...)
                parse_lexed_module_with_state(...)
                replace immutable session fields; snapshots share Arc subtrees
```

Generated frontend artifacts are initialized lazily per process
(`OnceLock`): checked-in compact table -> `to_dense(&grammar)`, grammar text is
parsed at runtime, production schema is copied and extended, fused semantic
tables are built, bindings and terminal maps are constructed, and generated
schema slices/specs are `Box::leak`ed (`javascript/generated/binding.rs:19-90`,
`python/generated/binding.rs:49-120`). The process-global artifacts stay alive
for the process lifetime. Per-document/per-session state is otherwise owned by
the caller value, with shared immutable `Arc` nodes/source.

## 3. Representation and ownership inventory

| Representation | Owner / lifetime | Producers → consumers | Assessment |
|---|---|---|---|
| `ParseResult`, `Declaration`, `TextRange` | Caller; per legacy call | Legacy scanners → indexing consumers | Keep as compatibility product; separate from CoreTree |
| `LanguageSpec` (nodes, fields, tokens, cuts, capabilities, unsupported) | Static per frontend; generated specs leaked `'static` | Frontends → schema validation, projection, facts | Good contract; generated extension should not leak or copy base specs |
| `GreenNode` (`Arc`, kind/width/token_count/flags/children), `GreenToken`, `GreenTrivia`, `GreenChildren` | Immutable; shared by trees, sessions, snapshots | Every engine parser → queries/walkers/driver | Strong foundation; keep. `GreenChildren` inline/boxed layout and eager width/token_count are tuned but worth retaining pending evidence |
| `CoreTree` (`Arc<GreenNode>` + stats/validation/walk) | Immutable result value | Parse results, snapshots, queries, facts | Keep; expensive eager methods (`stats`, `retained_bytes`, validation) must stay off hot path or be opt-in |
| `EventBuffer` / nodes/tokens events; `TokenCursor`; `GreenChildSink`, `PooledChildren`, thread-local pool | Transient per item / worker thread | Procedural frontends → `event_buffer_to_green` → GreenNode | Double representation imposes build/convert passes; acceptable for current procedural frontend, not suitable for new grammar backends |
| `LosslessToken`, `LexedSource`, `LexDocument` (`checkpoints`, `states`) | Per lex call/session | Frontend tokenizers → validation → mappers/parsers; session retains | Good lossless contract; lex-checkpoint representation is separate from parser checkpoints and must be versioned/owned deliberately |
| `LexCheckpoint`, `IncrementalLex`, `ReusedTokenSegment`, `LexStep` | Per incremental lex call; new document owns copied checkpoints/states | `lex_incremental` → session update | Works; source/token/state copying and replay verification are complex and memory-visible |
| `PreparedInput` (owned) and `BorrowedMappedInput`/`PreparedView` | Per parse entry; borrowed view points into caller tokens/source | terminal mapping → semantic executor; collapsed projection view borrows raw tokens + cuts | Good zero-copy direction; two view implementations/trait branches increase surface |
| `Grammar`, `Production`, LR items/states/`ParseTable` | Build-time/research; `ParseTable` static artifacts cached in process | `parse_grammar`/build → codegen/compact/dense → semantic executor | `ParseTable` is the canonical runtime table; runtime grammar text parsing and dense reconstruction should disappear from production artifacts |
| `GeneratedTableData`, `CompactTable`, `FusedTables`, `FusedSemanticTables`, `PendingSemanticCell`, `FusedProgram` cursor | Static compact bytes → lazily converted process artifacts; fused operation cursor per state | Generated bindings → semantic executor | Multiple encodings (dense, compact, 64-bit fused) duplicate validation/conversion logic; only `FusedSemanticTables` is used by production generated CoreTree paths |
| `SemanticSpec`/`SemanticNode`/`SemanticTree` arena | Qualification-only per F3 parse | `parse_semantic*` → F3 measurements | Separate qualification representation; not a production tree and should not remain a public competing semantic model |
| `Branch`, `BoundChild`, `BoundValue`, `BoundEntryOutcome`, `AcceptedBranch` | Per semantic entry/GLR branch | `coretree_reduce`/`parser` → bound node/projection | Direct tree construction avoids event buffer; branch clones carry state/value/recovery vectors; needs explicit ownership policy for incremental reuse |
| `BoundInputToken`, token terminals, cuts, `Span`s | Per item/document; built or borrowed | frontend mapping → semantic parser | Mapping `LosslessToken -> terminal` is outside grammar and duplicated in `tokens.rs`/`binding.rs` |
| `EntryCheckpoint`, `PrefixEvidence`, `StoredCheckpoint`, `GeneratedEntrySessionState` | Per `IncrementalSession`; retained within byte cap | checkpoint recorder/resume → item parser | Valuable incremental capability; retains copied prefix source, raw token evidence, branch state, and metadata; lifecycle and ownership need consolidation |
| `ReuseDescriptor`/`ReuseCandidate`/`ReuseCandidates` | Per edit/session parse | `ReuseCollector` → frontend/item driver | Conservative and explicit; collection walks old tree and retains candidate nodes per edit |
| Projection cuts (`(start,end)` ranges), `Span`, `OpaqueRegion`, `ProjectionCutSpec`, `NodeFlags::OPAQUE`, `TokenFlags::OPAQUE` | Cuts computed per item/document; projected tree allocated; opaque regions in result | boundary/cut scanners → prepared view/projection → CoreParseResult | Strong explicit projection contract; cut discovery, collapse, and tree rewrite are currently three different mechanisms |
| `CoreParseResult` fields (`tree`, diagnostics, `ambiguity_forests`, `opaque_regions`, `source_map`, status, work) | Result value | All engine APIs | Well-specified; `DocumentParse`/`ItemParse` are intermediate partial results with similar shape and repeated validation/assembly |
| Analysis facts/events (`Event`, `Evidence`, `Facts`, `AnalysisResult`) | Per analysis call | Independent deep parser → resolver → facts | Separate consumer API is valid; independent parser/lexer is architectural duplication that should eventually consume shared syntax |
| `ParseBudget`/`WorkCounters` | Caller-owned mutable; cloned for speculative whole-doc attempts | Every parser/executor; embedded in result | Good accounting foundation; clone/discard semantics let work be spent on failed fast paths without visible counters |

### 3.1 Caches, pools, and invalidation

- `GREEN_CHILDREN_POOL` and `EventBufferPool` are bounded thread-local reuse
  buffers (`tree/mod.rs:581-593`, `events.rs` pool scope); they reduce transient
  allocation with no cross-thread ownership.
- Generated artifacts (`OnceLock`) and leaked generated `LanguageSpec`s live for
  the process lifetime; no eviction or artifact generation identity beyond
  versions/digests in the table type.
- `TransparentTailCache` is a fixed 128-slot direct-mapped cache embedded in
  the semantic entry stack (`coretree_dispatch.rs:93-146`); it is created lazily
  per entry parse and discarded, and only caches runs of ≤16 transparent
  productions while fused operations are empty.
- Lexer checkpoints are normalized state bytes + horizon + offset/boundary
  metadata (`lex_incremental.rs`); edits validate/map offsets and restart from a
  checkpoint, then re-lex until convergence and suffix equality.
- Parser checkpoints retain source prefix evidence, raw token evidence, branch
  state, and token/byte accounting under `MIN_CHECKPOINT_TERMINALS=32`,
  `MAX_CHECKPOINTS_PER_ENTRY=8`, `DEFAULT_SESSION_CHECKPOINT_BYTES=512 KiB`
  (`coretree_checkpoint_session.rs:38-44`); `note_edit` invalidates by prefix
  edit mapping/evidence equality and retention is recomputed on updates.
- Session snapshots share source/tree Arcs and clone diagnostics/maps
  (`session.rs:221-232`); `Clone` for `IncrementalSession` **does not clone the
  opaque parser state** — it opens a fresh state (`session.rs:83-103`), while
  lex checkpoints/tree are cloned. This is correctness-safe but makes clone
  performance/lifecycle asymmetric and surprising.

## 4. Execution paths

| Path | Entry and dispatch | Progress / fallback | Production today |
|---|---|---|---|
| Legacy outline | `parse_outline` → per-language module or `frontends::js_ts::outline` | Independent scanner/parser; no engine budget/tree | Yes, default |
| Deep analysis | `analysis::analyze` / `unified::analyze` → JS/TS deep parser + resolver | Independent lexer/parser; representation variants Direct/EventStream/SelectiveIr inside analysis | Yes, `analysis` feature |
| Procedural engine item parse | `Frontend::parse_top_item[_with_reuse]` → cursor/event buffer → GreenNode | Per-item recursive descent; recovery tokens/nodes; module driver hoists trivia | Yes, engine default for JS/Python |
| Generated clean full document | `try_fast_document` (only `state.is_none() && candidates.is_empty() && lexed.diagnostics.is_empty()`) → `parse_generated_document` → fused semantic entry | `parse_bound_entry_fused_clean` streams borrowed mapped input; on `CleanEntryOutcome::Prefix`, resumes canonical item driver; full recovered reconstruction in `document_fast` | `grammar-dev` only |
| Generated clean projected document | Same eligibility → `parse_generated_projected_document` | Collapses cuts, parses with fused semantic entry, rewrites tree; returns `None` on dirty/ambiguous/status/width mismatch; caller discards speculative work | `grammar-dev` only |
| Generated item parse | `parse_top_item` / `parse_item_selective` | Boundary/cut scan → terminal map → fused semantic LR (or reference fallback) → projection rewrite; unmapped tokens recover | `grammar-dev` only |
| Session incremental | `IncrementalSession::apply_edit` → `lex_incremental` or full tokenize → `ReuseCollector` → `note_edit` → item driver with state/candidates | Lex fallback explicit; reuse validates token spans/kinds; parser checkpoints resume on trusted suffix; `Frontend::parse_document` never used when session/candidates exist | Engine sessions; generated checkpoints `grammar-dev` |
| Semantic reference/GLR | `parse_bound_entry` / `_with_resolver` / `parse_prepared_entry` loop with `Branch` | Direct GreenNode reduction, bounded GLR, insertion/recovery attempts; `recover_entry` retries; final ambiguity resolution | Shared canonical semantic path for generated frontends |
| Generic runtime research | `parse_lr`, `parse_lr_compact`, `parse_lr_kernel`, `parse_lr_fused`, `StackStrategy`, contract/exactness | Reference state machine, compact 32-bit kernel, fused kernel, handoff; tested mainly by qualification/contracts; `parse_lr_fused` has no production caller in `src` | `grammar-dev` research; do not treat as product engines |
| F3 qualification semantic tree | `parse_semantic` / `parse_semantic_profiled` → arena `SemanticTree` | Independent semantic builder with profile/ownership validation; not used by CoreTree frontends | `grammar-dev` qualification |

Eligibility asymmetry is structural: clean stateless documents can take whole
document fast paths; any session state or reuse candidate forces per-item
parsing, even when the edit is small or the document is clean. Conversely the
session's parser checkpoints apply only on the item path. The two modes have
separate recovery/accounting and must be differentially maintained.

## 5. Findings

Classifications: **AL** = fundamental architectural limitation,
**DEBT** = accumulated implementation debt, **COV** = language coverage gap,
**PERF** = performance optimization opportunity. Severity is review priority for
Tree-sitter-replacement suitability, not a code-quality verdict.

### Fundamental architectural limitations

- **AL-1 (High) — Grammar does not own lexical context or tree-schema meaning.**
  `parse_grammar` accepts terminals, precedence, contextual fallback, and
  productions (`grammar/parse.rs:1-28`), but lexical states/transitions,
  indentation/nesting context, node kinds/fields, and wrapper/opaque rules are
  outside the grammar. A generated frontend therefore adds manual
  `production_binding.rs` mappings (JS 321 lines; Python 392), wrapper kinds,
  token terminal maps, Python layout adaptation, JS/Python nested-token wrappers,
  and boundary/cut scanners. `layout.rs:1-16` explicitly adapts a procedural
  lexer's trivia into grammar terminals; `nested.rs` recursively segments
  template/f-string tokens around expressions. This is the main gap to a
  Tree-sitter-class general language definition: adding a real language needs
  substantial sidecar code and can diverge from grammar semantics. Replacement
  direction: grammar-attached/scanner-protocol lexical modes and generated
  node/field/production metadata, keeping wrappers only as validated adapters.

- **AL-2 (High) — Two incompatible document execution models.**
  Stateless clean documents select whole-document fast paths only when there is
  no session and no reuse candidate (`frontend.rs:389-393`); stateful sessions
  always use the item driver plus optional entry checkpoints. Generated
  documents implement a separate `parse_document` hook and per-plan document
  builders; item parsing implements a second road with boundary scans and
  projection variants. Fresh/session parity is maintained by tests and repeated
  validation, not by one execution model. A replacement for Tree-sitter's
  incremental API needs one stateful document engine whose clean fast path is a
  plan/derived path of the same engine, not a sibling parser.

- **AL-3 (High) — Recovery is an outer retry/salvage layer, not an integrated
  parse state.** The semantic entry loop handles local error insertions and
  bounded GLR, but if no branch accepts it calls `recover_entry(...)` again on
  the full entry (`coretree_parser.rs:594-596`), discarding/re-accounting prior
  work; whole-document paths then reconstruct recovered/parker prefixes from
  completed children (`document_fast.rs:240-395`) and resume the item driver.
  Projected clean fast paths always parse first and reject dirty outcomes
  afterward (`document_projected.rs:49-93`), so dirty sources can pay for both
  a speculative parse and canonical reparse. Recovery correctness is well
  tested, but recovery architecture limits incremental reuse and creates
  high-amplification failure paths.

- **AL-4 (High) — Product architecture is split across four stacks.** Default
  production is legacy range-only outline; facts are a separate deep JS/TS
  parser; CoreTree engine frontends are JS/Python procedural; generated grammar
  frontends are `grammar-dev` only. The generated capabilities cannot replace
  the default for existing consumers until they leave the research feature and
  feed the same API/fact layer. This is a strategic architecture boundary and
  explains duplicate lexers/parsers, not a reason to rewrite the tree core.

### Accumulated implementation debt

- **DEBT-1 (High) — Parallel runtime engines and semantic prototypes.**
  `grammar/runtime` contains scalar stateful reference, compact 32-bit tables,
  kernel v0, fused 64-bit kernel, handoff, stack strategies, and GLR variants;
  `compact_fused/kernel.rs` plus `compact_fused/semantic_program.rs` implement
  another fused decode/operation layer, while `coretree_parser.rs` has its own
  reference/fused reduction loop. Qualification-only `parse_semantic*` adds a
  third semantic tree representation. Fixed encodings impose hard caps
  (`production_count > 255` disables unary/step chain fusion at
  `runtime/compact_fused/build.rs:110,205`; contextual/conflict/unsupported
  cells return fallback), and calls can fall back mid-entry to scalar actions. The
  reference path is the right correctness anchor, but three complete engines
  plus two fused decoders multiply invariant, recovery, and maintenance surface.

- **DEBT-2 (High) — Document orchestration is fragmented and speculative.**
  `document_fast.rs` (recovered reconstruction, prefix accounting),
  `document_projected.rs` (cut/collapse/projection/validation),
  inline `coretree_clean` in `semantics/mod.rs:406-529` (two clean entry
  functions), JS `document.rs` (55-line adapter), Python `parse_document`, and
  the module driver each encode stages of the same lifecycle. Eligibility,
  status/diagnostic validation, width roots, token accounting, and fallback
  ownership are repeated across them; fallback after a long speculative parse
  discards the allocation and budget only via `try_fast_document`'s cloned
  budget. Collapsing orchestration is bounded consolidation with high leverage.

- **DEBT-3 (High) — Static artifacts are initialized and checked repeatedly on
  runtime hot paths.** Generated artifacts parse the checked-in grammar text at
  first use, convert compact table to dense `ParseTable`, build fused tables,
  copy/extend schema, and leak static specs (`javascript/generated/binding.rs:
  19-90`, `python/generated/binding.rs:49-120`). `validate_entry_binding` runs
  at every semantic entry/clean entry (`coretree_parser.rs:158,439,491`) and
  walks records/checks schema lookups; the same compatibility data is immutable
  process-wide. Tables already have offline codegen/digests; production
  artifact construction should not include grammar parsing/dense rebuild and
  repeat validation per item. This is both build/package and runtime debt.

- **DEBT-4 (Medium) — Language structural knowledge is still duplicated in
  hand scanners.** After the structural consolidation, `boundary.rs` (349)
  still encodes JS item/brace/control-flow scanning and cut depth, `structure.rs`
  (430) encodes Python definition/block/cut scanning, and `nested.rs`/layout
  encode context segmentation; these partly mirror grammar productions and
  `production_binding.rs`. Consolidation removed intra-language duplication,
  but each scanner remains a second source of truth. Moving cut/item boundary
  metadata into the grammar/language-package contract is a later selective
  replacement, not an immediate cleanup.

- **DEBT-5 (Medium) — Validation and eager tree work run per parse.** The
  always-compiled module driver calls `CoreTree::validate_parse_invariants` on
  every parse (`frontend.rs:627-694`), which allocates schema declared arrays,
  walks every node/token, checks schema/width/lossless/span invariants, and
  collects opaque regions in release builds (`tree/validate.rs:115-230`).
  `GreenNode::new` also recomputes width/token_count eagerly and traversal APIs
  (`Cursor`, `stats`, `retained_bytes`) resolve spans/stats from the root on
  demand. Validation is valuable for tests/fuzz/qualified imports, but repeating
  full O(tree) validation on trusted parser output is avoidable computation.

- **DEBT-6 (Medium) — Incremental state/cache lifecycle is fragmented.**
  Session `Clone` resets parser state while keeping lex checkpoints/tree
  (`session.rs:83-103`); lexer checkpoints (`lex_incremental.rs`) and parser
  checkpoints (`coretree_checkpoint_session.rs`) are separate stores with
  different retention/invalidation rules; parser checkpoints copy prefix
  source/token evidence per entry; `ReuseCollector` scans old tree on every edit
  (`session.rs:332-374`); `TransparentTailCache` is recreated per entry. Each
  piece is individually guarded, but there is no single documented lifecycle
  for "what is retained, who invalidates it, and what is cloned/shared".

- **DEBT-7 (Medium) — Broad public surface and stale documentation.**
  `engine/mod.rs` exports 24 public modules (`budget`, `events`,
  `parser_support`, `source`, grammar internals, etc.) while many are internal
  mechanics; hidden JS scanner and research grammar modules share the same
  namespace. `docs/ARCHITECTURE.md` still describes an older module map and
  table size (e.g. generated tables listed as 849 lines; actual 2,333), while
  README verification counts/claims predate the final checkpoint. The
  architecture-rule allowlist and `.deslop-allow` correctly keep debt visible,
  but documentation and API exposure have not been consolidated with the
  implementation.

- **DEBT-8 (Medium) — Test/build qualification sprawl.** There are 44
  integration test files (~15.8k lines), 26 examples, a separate
  `grammar-dev` qualification module tree, and mixed inline test fixtures in
  several feature files. Coverage is a strength (contract/differential/session/
  recovery/core invariants are unusually explicit), but several research
  probes and alternate engines are compiled and maintained together; a
  stabilization split between contract suites, research qualification, and
  archived evidence will reduce maintenance drag.

### Language coverage gaps

- **COV-1 (High).** Default `parse_outline` supports more languages
  (Rust/C/C++/C#/Go/Java/Python/JS/TS/Vue/Svelte) whereas CoreTree engine
  frontends cover only JS/TS-family and Python; deep facts cover only JS/TS.
  Thus "framework language generality" is currently validated in generated
  subsets for two languages plus small tests, not across the product's declared
  languages.
- **COV-2 (High).** Generated JS/Python are subsets with explicit
  `unsupported` reasons (`javascript/generated/binding.rs:57-62`): generated
  grammar-only, no ASI, JSX, TypeScript. Current real-world fixtures show
  explicit gaps for JS optional chaining/nullish/destructuring/default params
  and Python `match`/`case`, walrus, deeper f-string formats; unsupported
  syntax is lossless/recovered/partial by contract, not silently accepted.
- **COV-3 (Medium).** The grammar/runtime generality obligation is currently
  demonstrated by the JS/Python generated frontends and small second-language
  test fixtures (`tests/support/tiny_second_language.rs`,
  `tests/runtime_generality_second_language.rs`); there is no mature third
  language on the grammar path to prove the language-package contract beyond
  those two wrappers.

### Performance optimization opportunities

These are candidates after stabilization, not open campaigns now:

- **PERF-1 — Per-parse validation and schema setup** (`frontend.rs:627-694`,
  `tree/validate.rs:115-230`): cache immutable schema bitsets, gate full
  validation to debug/opt-in qualified boundary, preserve invariant tests.
  Requires matched evidence; current evidence is structural, not a measured win.
- **PERF-2 — Speculative fast-path discard** (`document_fast.rs:32-76`,
  `document_projected.rs:49-93`): avoid full parse followed by None/reparse for
  dirty/ambiguous inputs by checking cheap eligibility or reusing/salvaging the
  partial result; needs correctness differential per status.
- **PERF-3 — Duplicate structural scan and projection rewrite**
  (`boundary.rs`/`structure.rs`, `projection.rs:118-400`): parser already
  discovers item/cut structure; computing boundary/cuts first duplicates work
  and forces a post-parse path-copy for projected plans. Candidate: parse-time
  cut handling or a reusable structural descriptor; must preserve opaque/zero-
  width token ownership.
- **PERF-4 — Transient allocation/cache lifecycle** (`coretree_dispatch.rs:
  93-146`, `events.rs`, `session.rs:332-374`): avoid per-entry `TransparentTail-
  Cache` initialization, reduce EventBuffer→GreenNode double pass for
  procedural frontends, and consider indexed invalidation instead of full old
  tree reuse collection only after matched traces.
- **PERF-5 — Artifact footprint/init** (`generated_tables.rs:5-1176`,
  generated bindings): removing runtime grammar/dense/fused rebuild and
  duplicate static/dense storage reduces startup, memory, and binary content;
  measure process footprint on cold start across both generated languages.

## 6. Architecture decisions and trade-offs

### 6.1 Three levels

| Level | Decision | Rationale / trade-off |
|---|---|---|
| **Consolidation** | Adopt now as stabilization scope: unify document/recovery/projection orchestration; build/validate immutable grammar artifacts once and outside hot parse; narrow public mechanics; remove/relegate qualification-only engines from the canonical path; update docs to match source. | Highest leverage with no new syntax/grammar; preserves observable contracts and existing immutable tree/schema core. Risk: touching fallback paths can change counters/statuses; guarded by existing differential/session/qualification suites. |
| **Selective subsystem replacement** | Adopt as target direction after stabilization gates: replace sidecar lexical/structural glue with a grammar-attached language-package contract (scanner/mode protocol + node/field/production metadata); replace multi-engine fallback execution with one canonical LR/GLR semantic executor plus derived optional acceleration; unify document/incremental execution and recovery state. | Directly addresses AL-1..AL-4 and removes duplicate language knowledge without rewriting tree/schema/API contracts. Risk/effort: medium-high; requires artifact format/versioning and migration of JS/Python first, then a third language. Do not start before agreed milestones. |
| **Structural core redesign** | Reject for now: replacing `GreenNode`/CoreTree/schema/request/projection contracts or building a new grammar/Runtime from scratch. | No evidence that the core tree/schema/request/budget/lossless contracts are the limiting defect; they are well-qualified and reused by sessions/projections/tests. A rewrite would discard validated semantics and create qualification debt. Revisit only if a specific target-language contract cannot be represented (e.g. truly new incremental/lexical requirement) with benchmark and source evidence. |

### 6.2 Decision records

- **ADR-1 — Keep the immutable lossless tree + schema/request contracts.** They
  provide the lossless, queryable, snapshot-sharing substrate needed for
  Tree-sitter-class consumers. Do not change them during stabilization; treat
  tree-layout/eager-stat/eager-validation optimizations as later measured
  changes.
- **ADR-2 — Keep legacy `parse_outline` and `analysis` behavior stable but mark
  them as compatibility/product adapters, not the target architecture.** During
  stabilization they remain untouched production surfaces (default must stay
  independent of Serde). Generated/engine output cannot silently alter their
  semantics; future unification happens through an explicit adapter boundary.
- **ADR-3 — One canonical grammar execution semantics.** Choose the CoreTree
  semantic executor over the generic recognition-only kernels as the canonical
  generative path; keep one reference scalar loop as correctness oracle;
  optional fused/cell acceleration must be derived and must not duplicate
  recovery/semantic policy. Qualification-only `SemanticTree` and old compact/
  kernel prototypes are research artifacts to archive/demote, not competing
  production engines.
- **ADR-4 — Language-specific scanners must shrink, not multiply.** Do not add
  new hand-written grammar-side wrappers as the long-term answer to context-
  sensitive syntax. Stabilization preserves existing wrappers; target work
  defines a shared lexical-mode/scanner protocol and grammar metadata contract,
  validated first on JS/Python and a third language.
- **ADR-5 — Single document/incremental execution model.** Whole-document fast
  paths may exist only as derived plans sharing token mapping, recovery,
  accounting, validation, and tree assembly with the item/session engine. A
  failed speculative path must not silently pay a second full parse without
  explicit work/fallback accounting.
- **ADR-6 — Keep `grammar-dev` gate during stabilization.** Promotion of
  generated frontends toward production default is a separate decision after
  contract consolidation and qualification; do not flip feature defaults in this
  review.

## 7. Proposed target architecture (directional, not immediate work)

```
Language package (per language, compiled/validated artifact)
  schema + field/node metadata + compiled LR/LALR + grammar->tree descriptors
  lexical state/mode program + external-scanner hooks + incremental state ABI
  (generated from one declarative source; no runtime parse_grammar/dense rebuild)

Core engine
  source/limits/request/plan contracts
  lossless lexer driver + unified lex checkpoints
  canonical LR/GLR semantic executor (reference semantics)
  optional derived accel/cache behind the same action/state interface
  recovery integrated with branch state/salvage/prefix resume
  one document/session engine: edit -> invalidation -> incremental relex/parse
  -> assembly/validation policy -> CoreParseResult/snapshot

Derived services
  projection views/descriptors from parse-time cuts or immutable tree views
  queries/facts over CoreTree+schema; language adapters for legacy outline/analysis
```

Key ownership rules for target: (1) a language package owns all language
syntax/schema/mapping/lexical-context knowledge and artifacts; (2) core owns
execution, recovery, incremental state, budget, tree, and result contracts; (3)
derived accelerators/queries/projections own caches only, never independent
semantic rules; (4) compatibility adapters own translation only. This preserves
the strongest current invariants while replacing the weakest glue.

## 8. Bounded stabilization plan (proposal — approval required before code)

Scope is **consolidation, artifact/validation cleanup, backend demotion, and
documentation sync**. Non-goals: new language/syntax coverage, new performance
campaign, grammar DSL expansion, public API v1 promise, or changing production
default/features.

**S0 — Freeze and agree (no code).** Record checkpoint hash/manifest, this
review, and exact allowed file scopes per step; no source/tests/grammars/receipts
modified during review. Completion: maintainers agree S1–S3 scope and acceptance
criteria; existing evidence baseline accepted as-is.

**S1 — Consolidate document orchestration (bounded code).** Scope:
`src/engine/document_fast.rs`, `document_projected.rs`, `frontend.rs`
document hook region, inline `coretree_clean` in `grammar/semantics/mod.rs`,
and generated JS/Python document adapters. Deliver one internal document
execution/orchestration API that owns clean/recovered/prefix/projected planning
and assembly; remove duplicate stage checks and the JS/Python wrapper split.
No grammar, tree, lexer, or schema-format changes. Completion: all existing
differential/recovery/projection/session tests pass unchanged; fresh/session
parity and work counters classify identically; malformed/fast-path fallback
has one documented accounting path; `tools/check.sh` and complete `grammar-dev`
suite pass; no source behavior change other than explicit duplicate-work
removal justified by before/after counters.

**S2 — Artifact and validation hot-path cleanup (bounded code).** Scope:
generated frontend `binding.rs`/generated table consumers,
`grammar/semantics/coretree_binding.rs` validation call sites, and parse-driver
validation policy (`tree/validate.rs` / `frontend.rs`). Build immutable
schema/table/binding metadata once per artifact; move grammar-text parsing and
dense rebuild out of runtime initialization (generated manifest/table); move
full tree invariant validation to debug/opt-in qualified verification while
keeping differential/fuzz/qualification coverage. No grammar syntax/runtime
algorithm change. Completion: artifact initialization contains no runtime
grammar parsing/dense conversion; per-parse full validation is opt-in/debug;
all contract/qualification/fuzz tests pass; deterministic footprint and work
counters recorded in a receipt; no claimed wall-time win without separate
matched evidence.

**S3 — Demote qualification-only execution variants (bounded code).** Scope:
recognition-only `grammar/runtime/compact*`/`kernel*`/fused recognition helpers
not called by CoreTree frontends, qualification-only semantic tree
(`semantics/parse.rs` types/entry points), `e1_procedural`/E1 tooling, and their
feature/test/example wiring. Freeze one canonical CoreTree semantic executor
plus derived fused semantic tables; demote/archive research executors behind a
research-only feature or evidence archive rather than compiling them as peer
runtime APIs. Completion: default, analysis, grammar-dev builds/tests/clippy
pass; the canonical generated frontends have one semantic execution path and
documented fallback; qualification evidence remains reproducible via its
declared research feature/archive; source and test surface shrink with no
contract-test deletion.

**S4 — Public boundary and documentation sync (no behavior change).** Narrow
accidental public engine mechanics to `pub(crate)` unless used as supported API;
document feature/module ownership; update `README.md`, `docs/ARCHITECTURE.md`,
and `docs/DEVELOPER-GUIDE.md` to current module map, feature gates, verification
counts, and artifact ownership. Completion: package hygiene checks, cargo doc
builds, and a doc/source consistency review pass; external test support still
compiles (test-only helpers remain available via explicit support paths).

Exit from stabilization: S1–S4 receipts accepted; no new language coverage,
DSL changes, or optimization experiments until then. Only after that start
target workstreams with separate approved scopes.

## 9. Language coverage backlog (separate from stabilization)

| Item | Current evidence / gap | Trigger / completion criterion |
|---|---|---|
| COV-JS-1 | Generated JS gaps: optional chaining/nullish, destructuring/default params, ASI, JSX, TypeScript (spec unsupported reasons `javascript/generated/binding.rs:57-62`; gap fixture currently Recovered/lossless) | Add only with grammar/schema contract from target lexical work; Complete/lossless plus Tree-sitter differential and session/recovery parity |
| COV-PY-1 | Generated Python gaps: `match`/`case`, walrus, deep f-string/format/triple contexts (`tests/fixtures/real_world/python_gap.py`, python_fstrings evidence) | Same criteria; no grammar growth during stabilization |
| COV-LANG-1 | Procedural/CoreTree coverage only JS/TS-family and Python; legacy languages only ranges | Promote one non-JS/Python language only after lexical-mode contract and artifact schema are agreed; must include incremental edit/recovery/projection fixtures |
| COV-FACTS-1 | Facts/analysis JS/TS independent parser (`src/analysis/**`) and no CoreTree fact path for other languages | Future unification through CoreTree+schema facts/queries; verify observable fact parity before replacing any legacy path |
| COV-GRAM-1 | Generality shown on two generated languages + tiny second-language fixtures | Add a third real grammar consumer after grammar-owned lexical/schema contract; measure sidecar proportion, table size, build/test coverage |

## 10. Future research backlog (separate; not to start yet)

- **R-LEX-1 — Lexical context representation:** mode graph/external-scanner
  protocol, nested/delimiter and indentation state, lossless checkpoint
  compatibility; compare against wrapper approach on JS templates, Python
  f-strings, and a third language.
- **R-EXEC-1 — Unified execution semantics:** canonical LR/GLR semantic loop
  with optional derived fused action programs; define exact fallback semantics
  and eliminate fixed-bit-width caps/duplicate decoders; qualification gate
  before any default change.
- **R-INC-1 — Unified document/incremental state:** one edit→invalidation→
  relex/reparse state machine including recovery-incremental reuse; design
  memory budget and snapshot/clone semantics; benchmark only after stable-host
  protocol.
- **R-PROJ-1 — Projection as view/parse-time plan:** avoid post-parse path-copy
  where profitable; preserve `OpaqueRegion` contracts and zero-width tokens;
  reuse structural descriptors across session/reuse/projection.
- **R-PERF-1 — Validation/tree/query costs:** cached schema invariants,
  debug/opt-in validation, cursor span resolution, arena/SoA alternatives only
  as measured experiments (existing PERF-1..5 are inputs, not commitments).
- **R-FACTS-1 — Facts over CoreTree:** lower analysis facts/resolver onto shared
  syntax/schema contracts or define a strict adapter/equivalence boundary;
  avoid a third parser implementation.

## 11. Explicit non-claims and guardrails

- No commit, push, publish, source edit, grammar expansion, or new benchmark
  campaign was performed in this review.
- The immutable tree/schema/request/budget/lossless/projection contracts remain
  the baseline; formal qualification limitations and historical receipts remain
  as recorded and are not waived.
- Any future S1–S4 code change must run the full verification matrix from
  `tools/check.sh` plus the complete `grammar-dev` serial suite, preserve
  production default/analysis feature behavior, and update receipts. Any claim
  of speedup requires matched, host-captured evidence per the project rules.
