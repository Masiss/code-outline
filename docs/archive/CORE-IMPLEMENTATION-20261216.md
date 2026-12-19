# CORE-IMPLEMENTATION — Phase 12 Core Engine Foundation receipt (2026-12-16)

This is the implementation receipt for the approved Phase 12 work. It records
what is actually implemented and verified, and separates it from experiments
and roadmap items that remain open. It does not retroactively assert P0–P8
completion where no evidence or artifact exists.

## 1. Landed implementation

New crate surface: `src/engine/`, exported as `code_outline::engine`.

| Module | Implemented responsibility |
| --- | --- |
| `engine::source` | Checked byte spans, lazy physical line index, validated `Edit` with offset/span mapping and closed-boundary overlap helper, `IncludedRange`/`YieldContract` validation. |
| `engine::schema` | Versioned `LanguageSpec`, node/field/token ids and flags, projection-cut contract validation, capability validation. |
| `engine::lex` | `LosslessToken`/`LexedSource`, lossless partition validation (contiguous bytes, UTF-8 boundaries, zero-width synthetic/missing leaves), restartable `LosslessLexer` trait/checkpoint and `BufferedLexer` adapter used by built-in frontends. |
| `engine::diagnostics` | Diagnostic kinds, deterministic ordering/coalescing and suppression cap, honest `ParseStatus` lattice (`Complete/Recovered/Partial/Cancelled/ResourceExceeded/Unsupported`). |
| `engine::budget` | Explicit parse-session limits and work counters (steps, tokens, nodes, depth, inspected bytes, diagnostics, recovery attempts, reused/reparsed accounting); atomic token reservation. |
| `engine::events` | Transactional syntax-event buffer with checkpoint/rollback, balanced-event validation and deterministic green-node construction. |
| `engine::tree` | Immutable `Arc<GreenNode>` tree, compact green tokens/children, lazy red `Cursor` navigation and spans, lossless validation/yield, deterministic structural dump, tree statistics and embedded-error diagnostics. |
| `engine::query` | Read-only structural/token `SyntaxQuery` patterns with fields, flags and named captures in deterministic source order. |
| `engine::frontend` | Backend-neutral `Frontend` trait, `ParsePlan` (`FullSyntax`/`Surface`/`Outline`), module parse driver, validated incremental candidate reuse with conservative boundary checks, budget/status/diagnostic accounting, lossless emergency fallback, `EngineError`. |
| `engine::mod` (`api` inline) | High-level `Engine`/`ParseRequest` facade over registry/frontends/sessions; validates included ranges, supports whole/partial ranges under `PhysicalSource`/`VirtualDocument` (explicit opaque gap leaves, original coordinates) and `SelectedRanges` (concatenated selected source), enforces aggregate range work limits, and exposes syntax-fact facade. |
| `engine::facts` | Source-ordered syntactic declaration facts (`function`/`class`/`method`/`variable`/`import`/... with name spans); explicitly syntax-level, not semantic binding/CFG/type facts. |
| `engine::frontends::javascript` (split `mod/lexer/core/parser`) | JS/TS lossless tokenization over the existing canonical JS/TS scanner; sectioned full-syntax CST parser for imports/exports, functions/arrows, classes/methods/fields, variables/patterns, control flow, calls/members/subscripts, objects/arrays, literals, decorators, TS interfaces/type aliases/enums/namespaces. `Surface`/`Outline` skip function/method bodies into lossless `opaque_region` nodes with declared projection cuts; class members remain descended selectively. |
| `engine::frontends::python` (split `mod/lexer/core/parser`) | Lossless tokenizer with indentation tokens, comments, continuations and Python strings/numbers/operators; sectioned CST parser for imports, decorators, functions/classes, indentation suites, assignments/augmented assignments, control flow, comprehensions, calls/attributes/subscripts, collections, lambdas and delimiters. `Surface`/`Outline` skip def suites into lossless `opaque_region` nodes; class suites descend selectively to member defs/classes with declared projection cuts. |
| `engine::registry` | Deterministic sorted frontend registry (`javascript`, `python`, `typescript`), lightweight lookup, owned `FrontendRegistry` with unique-id/spec validation for embedders/tests, and honest legacy-coverage metadata. |
| `engine::session` | Immutable `DocumentSnapshot` and `IncrementalSession` with validated edits, old-snapshot preservation, conservative top-level subtree reuse, and fresh-parse-equivalence verification. |

No production files outside this repository were changed; `parse_outline`,
analysis APIs and existing specialized outline parsers remain intact behind
their existing features. The default build still has no Serde dependency.

## 2. Verification executed

Commands (run from repository root, 2026-12-16):

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features analysis -- -D warnings
cargo test -- --test-threads=1
cargo test --features analysis -- --test-threads=1
```

New verification coverage includes:

- Unit tests in `src/engine/*` for source edits/mapping, schema validation,
  lexical lossless partition/checkpoint rules, budget bounds, event rollback,
  tree losslessness/cursors, queries, registry validation and session errors.
- `tests/core_engine.rs` + `tests/core_engine_advanced.rs`: JS/TS/Python full-syntax lossless parse and queries;
  malformed-input recovery with lossless coverage and later declaration
  survival; lexical diagnostics status; small-budget `ResourceExceeded` with
  lossless tree; source-limit errors; Unicode edit boundary rejection and
  replacement; immutable old snapshots; insertion/deletion edits; deterministic
  incremental differential fuzz (300 edits per JS and Python) comparing every
  incremental tree's structural dump to a fresh full parse; reuse accounting
  for clean items; boundary/indentation edit cases; `Surface`/`Outline`
  selective bodies with opaque-region verification and fewer parser steps;
  incremental `Outline` equivalence/reuse; `Engine` request validation and
  syntax-fact extraction; restartable lexer checkpoint/tail restoration on
  JS/Python; indented-comment/blank-line Python regression; 400-edit
  long-history snapshot isolation/generation retention (400 edits) and
  10,000-edit reclaim trace; owned registry validation; included-range
  physical/virtual/selected semantics, coordinate preservation, invalid
  range errors, cut-recovery, range budget aggregation, and selective
  recognition scaling (constant nodes under a 400-statement skipped body).

Additional Phase 12 hardening tests added in `tests/`:
`core_language_regressions.rs` (modern Python expressions, comprehensions,
annotations, slices, f-/t-strings, clauses; JS optional chaining, object
methods and tagged-template honesty) and `core_fixture_qualification.rs`
(repository TS fixtures lossless/schema-valid/deterministic across plans;
Python reference fixture complete and selective-plan lossless).
`python_oracle_qualification.rs` contains the optional Python 3 AST declaration
oracle and corpus harnesses (ignored by default because they require `python3`).

## 3. Contract status (honest)

| Contract area | Status in this receipt |
| --- | --- |
| C1 source/edits/ranges | Implemented checked coordinates, edit validation/mapping, overlap, included-range ordering/bounds/overlap validation, and `Engine::parse` range execution: `PhysicalSource`/`VirtualDocument` preserve full physical coordinates with explicit opaque gap leaves; `SelectedRanges` yields concatenated selected coordinates; slices are recognized independently and cuts inside constructs report recovery losslessly. Range execution is stateless; included ranges are not yet threaded through incremental session reuse. |
| C2 lexical | Implemented lossless token protocol and validation; JS/TS/Python tokenize losslessly. Built-in frontends expose restartable `BufferedLexer` checkpoints with tail-restoration tests (buffered, not yet streaming incremental lexing). |
| C3 schema/spec/projection | Implemented versioned specs and validation; JS/TS/Python specs declare unsupported features. Compiled outline cut projection is not implemented. |
| C4 execution/events/budget | Implemented event buffer rollback/validation, bounded step/token/node/depth accounting, `ResourceExceeded` and deterministic status combination. No generated LR/GLR executor yet. |
| C5 tree/query | Implemented immutable green tree, red cursor, lossless validation/yield, deterministic dump and pattern queries; tested on built-in fixtures and 400/10,000-edit snapshot retention/reclamation traces. No packed/chunked storage variant or hardware memory-ceiling benchmark. |
| C6 incremental | Implemented conservative top-level item reuse validated by token/leaf equality and boundary guards, with fresh-parse differential fuzz and 400/10,000-edit snapshot isolation/reclaim tests; no full checkpoint-state regional reparser or interior expression-level reuse. |
| C7 recovery | Implemented parser recovery/error nodes, missing-token diagnostics, lossless coverage for recovered/partial/budget-limited fixtures, progress guards and budget cap. No recovery-quality corpus metrics yet. |
| C8 memory/safety | Tree uses `Arc` sharing and immutable snapshots; no unsafe code added. No measured memory/throughput qualification against baseline yet. |
| C9 public compatibility | Existing `parse_outline`/analysis APIs and feature split preserved; new engine APIs live under `engine` and do not retrofit old statuses. |
| C10 frontend packages | Built-in JS/TS/Python frontends are in-crate modules with deterministic registry specs. External package manifest/generation pipeline and multi-agent package contract are not yet implemented. |
| C11 selective/facts | `Surface`/`Outline` selective body skipping is implemented for JS/TS/Python with declared projection cuts and `opaque_region` nodes; class suites selectively descend members. Included ranges are implemented for all three yield-contract variants with explicit gap/exclusion semantics (independent slice recognition; cuts report recovery). Recognition selectivity is evidenced by node-count scaling tests; syntax-level declaration facts are implemented, semantic facts are not claimed. |
| C12 verification | Unit/integration suites and randomized differential edit test run in both feature configurations. Full S1–S12 qualification scorecards, frozen performance baseline, long-history traces and independent gate receipts remain open. |

## 4. Explicit non-claims / remaining roadmap

- E1 Gate 2 (generated LR/GLR vs procedural recognition comparison) has not
  been run. This implementation is a procedural event/direct-tree foundation,
  not proof that a generated backend is unnecessary.
- `Template`/`Jsx` are lossless opaque token leaves with `TokenFlags::OPAQUE`;
  template expressions/JSX internals are not parsed into subtrees. TS type
  alias/interface/template-type bodies are collected as lossless regions, not
  a full TS type-system grammar.
- Python parameters, function/class bases, match patterns, and type annotations
  are represented as lossless token regions rather than semantic subgrammars;
  PEP 695 brackets and soft-keyword type statements are accepted losslessly,
  and f-/t-strings are scanned losslessly as single string tokens without
  interpolation subtrees. Full Python semantic/type/CFG facts are not claimed.
- Only JS, TS and Python have new engine frontends. Rust/C/C++/C#/Go/Java/Vue/
  Svelte remain on legacy outline parsers; they are not ported to full syntax.
- Incremental reuse is deliberately conservative and descriptor-validated:
  clean top-level items and clean direct statements inside declared block/suite
  containers, with closed-interval boundary widening and token/lex-state entry
  checks. No latency speedup or memory bound is claimed; deterministic scaling
  tests show selective node counts (`9` vs `2411` nodes on a 400-statement
  body), localized incremental work counters, and a 10,000-edit history
  snapshot retention/reclamation trace, but no hardware throughput/time/
  memory-ceiling qualification is claimed.
- `Surface`/`Outline` skip bodies as opaque regions but top-level expressions and
  headers are still recognized by the same parser; this is not yet compared
  against legacy specialized outline throughput or exact legacy outline output.
- `deslop-please` reports no new engine debt after the parser hardening
  (new language parser/string-scanner modules stay under the long-file
  thresholds). The default configuration still reports one pre-existing
  legacy `component`/`outline_api`/`frontends` module-cycle debt report; with
  `-F analysis`, the pre-existing `analysis`↔`frontends` cycle, the
  six-module `frontends::js_ts::deep::parser` cycle,
  `CfgBuilder::current` getter/setter field exposure, and wide `src/` root
  (17 entries > 15) remain. Those legacy items are not claimed fixed here.
- No zvec-grep integration, production deployment, publish or release was
  performed.

## 5. Follow-up corpus qualification evidence (2026-12-16 hardening)

These measurements were run on the host working tree; corpus directories are
environment-specific and are not bundled as frozen gate fixtures. They are
concrete evidence, not a substitute for the remaining S1–S12 scorecards and
frozen performance qualification.

- **Python stdlib purity probe** (`/usr/lib/python3.14`, Python 3.14): 6,601
  `.py` files discovered; 6,597 files within the 500 KB probe cap parsed in
  `FullSyntax`: 6,597 `Complete` with zero diagnostics, every tree lossless and
  schema-valid, 0 failures/panics.
- **Python AST declaration oracle**: 5,796 AST-valid stdlib files (500 KB cap)
  and 147,564 `function`/`class` declarations matched Python `ast` in
  source order, kind, name, declaration start byte, and exact `name_span`
  source text; every file also parsed `Complete` with zero diagnostics and
  valid lossless/schema invariants. (Oracle preserves CRLF source bytes to
  compare byte offsets against Rust `read_to_string`.)
- **JS/TS corpus probe** (300 files from a host `node_modules` tree): 211
  `Complete`, 89 `Partial("opaque_unsupported_syntax")` from declared opaque
  template/JSX/type-token coverage with zero additional diagnostics, 0
  lossless/schema failures or panics.
- **Syntax coverage fixed by this hardening**: Python conditional expressions
  with `or` conditions, depth-aware class/field annotations, multidimensional
  slices and omitted bounds, starred expressions/unpacking, inline and nested
  dict/list/set comprehensions, async comprehensions, walrus expressions,
  parenthesized `with` bindings, bare `except`, PEP 758 except tuples/C-14
  `except*` token coverage, match patterns containing mapping colons, PEP 695
  headers/type statements, and nested f-/t-string interpolation/format specs;
  JS optional computed member access, tagged template postfix attachment,
  async/get/set/generator object literal methods, and lossless TS type-literal
  brace regions.


## 6. Phase 12 continuation — grammar infrastructure and validated interior reuse (2026-12-17)

### 6.1 Grammar development infrastructure and E1 recognition prototype

- Added dev-only `grammar-dev` feature and checked-in grammar sources under
  `grammars/` for the JS/Python model subsets plus pathological fixtures
  (`lr1_not_lalr1`, `glr_dangling_else`, `glr_ambiguous_expr`,
  `nullable_delayed`).
- `src/engine/grammar/` implements grammar parsing/validation, canonical LR(1)
  and LALR(1) table construction with explicit conflict resolution/GLR branch
  caps, compact table serialization/codegen, runtime LR/GLR driving,
  coverage validation, and a procedural comparison recognizer.
- `examples/grammar_codegen.rs` regenerates `src/engine/grammar/generated_tables.rs`
  with provenance digests; generated arrays are emitted in a stable layout that
  matches `cargo fmt --check`, and the freshness/round-trip test verifies the
  checked-in tables against rebuilt tables.
- `examples/e1_qualification.rs` runs the functional E1 probe over all six
  grammar fixtures and both model languages, printing table size/conflict/
  digest/parse receipts for canonical LR(1), LALR(1), and procedural
  recognition (e.g. JS subset LALR: 145 states, 225 conflicts, 15,856 compact
  bytes, complete parse; Python subset LALR: 135 states, 195 conflicts, 13,856
  compact bytes, complete parse). These are functional receipts, not a
  performance/timing benchmark.
- `tests/core_grammar_qualification.rs` verifies model/pathological grammar
  construction, canonical vs LALR conflict behavior, valid corpus acceptance by
  both LR tables and the procedural recognizer, malformed corpus rejection,
  explicit GLR ambiguity/branch-cap status, all reachable productions/scanner
  terminals coverage, deterministic digests/compact tables, and generated table
  freshness/round-trip. This is functional/determinism qualification only; the
  E1 E1/G2 performance, compile-cost, table-size, recovery-quality, and final
  backend-selection decision remains open and no generated backend is wired
  into default frontends.

### 6.2 Incremental lossless lexing checkpoint fix

- The Python lexer's incremental adapter now reports the true examined-input
  horizon for checkpoint states and preserves a pre-line-start restart state
  before emitting the first token of a line. This fixes edits at file/line start
  that change leading indentation (e.g. replacing `c\n ` with ` + 1`): the
  restart is rejected or redoes line-start indentation instead of silently
  dropping a synthetic `INDENT` token. Restartable checkpoints and tail reuse
  remain active away from inspected line-start lookahead.
- Added differential tests covering edit matrices, deterministic fuzz, prefix/
  tail reuse, chained edits, and the explicit leading-indentation regression in
  `tests/core_incremental_lex.rs`.

### 6.3 Validated incremental interior statement reuse

- `GreenNode` now stores subtree leaf-token count (`token_count`) so validated
  reuse can advance the raw token cursor in O(1) without re-walking reused
  subtrees; event-tree construction and direct tree constructors maintain it.
- New `src/engine/reuse.rs` defines the explicit reuse protocol
  (`ReuseUnitKind`, `ReuseDescriptor`, `ReuseCandidate`, `ReuseCandidates`) and
  fallback leaf-token verifier. Descriptors record language/schema versions,
  plan, old/new byte spans, old/new raw token starts, token count, entry
  continuation, lexical-entry-state evidence, accepted node kind, exit state,
  included-range context, clean node flags, and boundary/lookahead guards.
- `Frontend` exposes opt-in hooks with safe defaults:
  `parse_top_item_with_reuse`, `reuse_statement_parent_kinds`, and
  `reuse_boundary_safe`. JS and Python opt into statement reuse inside
  `STATEMENT_BLOCK`/`BLOCK` lists; their parser block/suite loops consume
  validated candidates, emitting hoisted leading trivia into the parent before
  splicing the reused subtree. Independent frontends can opt in per container
  kind without core changes.
- Session candidate collection requires exact old-tree/token-stream alignment,
  rejects error/recovered/opaque/partial/context-sensitive nodes, rejects any
  edit touching candidate spans (closed interval), maps unchanged intervals,
  and validates candidate token ranges through reused lexer segments or exact
  leaf-token matching plus the frontend boundary-safety hook. Non-comparable
  lexical/state results fall back to fresh full tokenization/parsing with an
  explicit reason; forced fallback is covered by a test that asserts no reuse.
- `WorkCounters` now reports `bytes_lexed`, `bytes_reparsed`, `reused_tokens`,
  and `incremental_fallbacks` in addition to reused nodes/bytes. Deterministic
  JS/Python interior-edit tests assert fresh-parse structural equivalence,
  fallback-free execution, reused interior nodes/tokens/bytes, and strictly
  localized reparsed/lexed bytes relative to source length.

### 6.4 Verification run (host working tree)

- `cargo fmt --check` — pass.
- `cargo clippy --all-targets -- -D warnings` — pass.
- `cargo clippy --all-targets --features analysis -- -D warnings` — pass.
- `cargo test -- --test-threads=1` — pass (default outline build).
- `cargo test --features analysis -- --test-threads=1` — pass; the two
  `python_oracle_qualification` tests remain ignored because they require an
  external `python3` AST oracle/stdlib corpus.
- `cargo clippy --all-targets --features grammar-dev -- -D warnings` — pass.
- `cargo test --features grammar-dev --test core_grammar_qualification --
  --test-threads=1` — 7 passed.
- `cargo run --features grammar-dev --example e1_qualification` — all six
  grammars and both model-language canonical/LALR/procedural runs complete.

Remaining open qualification gates are unchanged: reproducible paired hardware
baseline/thresholds (Q9/Q10), full S1–S12 scorecards, E1 Gate 2 backend
performance/compile/memory comparison and final backend decision, and
qualified external-language frontend onboarding. No production migration,
Neovim integration, publish, or release was performed.

## 7. Phase 12 continuation — E1 Gate 2, performance baseline, independent frontend & architecture consolidation (2026-12-17)

This section supersedes stale intermediate counts above with links to living documents:

- **E1 Gate 2 + performance/memory/incremental/ceiling qualification:** `docs/CORE-QUALIFICATION-20261217.md` and raw receipts under `.cache/code-parser-20261215/phase12-20261217/receipts/{baseline,post-consolidation,final}-20261217/` plus follow-up `p1-core-opt-20261217/` and `p1-core-opt2-20261217/`. Decision: procedural recognizers remain default; generated LR/GLR stays opt-in `grammar-dev`; E1 F2 throughput-ratio/F3 integration remain gate-open. P1 FullSyntax throughput now passes on follow-up receipts (JS 12.69 / Python 11.49 MiB/s at 512 units; threshold 10 MiB/s unchanged) after scoped EventBuffer recycling, inline-first trivia, Python lexer fast path, and combined lossless/schema/opaque validation. P2/P3/P4/P5 core metrics pass with documented host/repeat caveats.
- **Architecture consolidation & developer readiness:** value types extracted to leaf `src/outline.rs`; deep JS grammar moved to `src/analysis/js_deep/` (removed `analysis ↔ frontends` cycle); canonical scanner moved to `src/engine/js_lex/` (removed engine→frontends edge); all >800-line hand-written source files split by domain (hard-limit test + reviewed 601–800 allowlist in `tests/architecture_rules.rs`); shared frontend helpers extracted; package/feature hygiene fixed (`serde_json` dev-only, anchored includes); automated gate in `tools/check.sh`.
- **Independent frontend experiment:** `experiments/independent_frontend/` (13 tests pass; CR-1..CR-5 fixed in core: diagnostic slot ownership, pre-lex plan/size checks, public `ReuseCandidates::take`, `query::find_field_nodes`, driver status-flag stamping; residual metadata/schema/ABI gaps documented).
- **Knowledge Base & comparisons:** `docs/ARCHITECTURE.md`, `docs/DEVELOPER-GUIDE.md`, `docs/ARCHITECTURE-DEBT-AUDIT-20261217.md`, `docs/TREE-SITTER-STUDY-20261217.md`; repository `AGENTS.md` and `README.md` reconciled with current layout/gates.
- **Final gate:** `tools/check.sh` passes: default 178 passed / 2 env-gated ignored; analysis 197 passed / 2 ignored; grammar-dev qualification 7 passed; Clippy `-D warnings` default/analysis/grammar-dev; architecture rules; package-list hygiene.
- **Checkpoint verdict:** do not freeze core contracts yet; see `docs/CORE-QUALIFICATION-20261217.md` §8 for blockers and recommended next actions. No merge/push/publish performed.

## 9. Phase 12 continuation 2 — canonical action table, optimization levels & F3 spike (2026-12-17)

- **Canonical packed table** (`src/engine/grammar/lr/mod.rs`, `lr/build.rs`,
  `codegen.rs`, `runtime/`): replaced the duplicate dense `actions: Vec<ActionCell>`
  mirror with canonical `action_codes` plus sorted sparse conflict side arrays
  (`conflict_cells`, `conflict_offsets`, `conflict_actions`). `ActionCellView`
  is the borrowed runtime/codegen view; `ActionCell` stays a builder helper.
  Digest and checked-in generated tables remained compatible.
- **Runtime modular split** (`src/engine/grammar/runtime/`): `mod.rs` holds
  parsing/accounting, `stack.rs` holds experimental Vec/inline state stacks,
  `glr.rs` holds bounded-GLR execution. All files are below 600 lines.
- **Level 1 dispatch**: deterministic loop monomorphized for no-conflict vs
  conflict-bearing tables, with GLR entered only on an actual conflict cell.
- **Level 2 physical work**: exact reduction-chain macro-actions (full logical
  pop/goto/accounting), in-place replacement for single-symbol reductions,
  deferred outcome finalization via one helper, local counters/used bitset.
- **Level 3 investigation**: padded fixed-cell recognition prototype and
  single-symbol grouping analysis were measured and recorded as receipts; the
  prototype is not integrated because the gain (~1.5-2% wall) does not justify
  the representation complexity or close F2.
- **Stack/branchless decisions**: stack strategies benchmarked (VecReserved32,
  VecReserved256, inline64); VecReserved32 stays default. Branchless dispatch is
  rejected for current evidence because branch misses are negligible in profile.
- **F3 spike** (`src/engine/grammar/semantics/{mod,build,parse}.rs`): bottom-up
  semantic nodes with fields/spans/trivia/error ownership, branch-local GLR arenas,
  recovery/resource accounting matching runtime, and reuse descriptors with
  lexical content digests. Four F3 spike tests pass; production F3 integration
  remains open.
- **Tests added**: `tests/core_grammar_f3_spike.rs` and
  `tests/core_grammar_optimization.rs` (`required-features = ["grammar-dev"]`);
  architecture allowlist updated for reviewed `src/engine/grammar/codegen.rs`
  (607 lines). Full evidence is in
  `.cache/code-parser-20261215/phase12-20261217/receipts/e1-canonical-f3-opt-20261217/`.

Gates remain unchanged: F2 still fails (current ratios 0.239x JS / 0.187x Python),
F3 remains open, representation is not frozen, and the procedural recognizer
remains the default production backend.

## 8. Direct-coded execution, compiled closure and cross-language stress experiments (2026-12-17 continuation)

Experimental qualification artifacts added behind `grammar-dev` (not a frozen
representation, not the default backend):

The direct-codegen artifacts below were later archived under `experiments/e1_direct_codegen/` (no longer Cargo examples) after the compact fused runtime superseded them.

- `examples/e1_direct_codegen.rs`: generates specialized Rust LR fast paths
  (state/terminal matches, constants for shifts/reductions, padded per-LHS goto
  arrays, cached terminal, fixed stack) with reference fallback on errors,
  conflicts, limits or unsupported shapes. `examples/e1_direct_probe.rs`,
  `examples/e1_direct_probe/generated_{js,python}.rs` and
  `examples/e1_direct_gate_probe.rs` verify exact outcomes and measure F2
  methodology timing.
- `src/engine/grammar/closure.rs`: precomputed unit-reduction closure keyed by
  reachable state pairs and terminals; stores final state/pair, compact recipe
  slices, reduction counts and 128-production used masks (recipe replay for
  larger tables), plus `parse_with_closure` / tracked wrapper and reference
  fallback. `examples/e1_closure_probe.rs` verifies equivalence and measures
  coverage/timing.
- `grammars/stress/{rust,c,cpp,csharp}_stress.gr`, `examples/e1_stress_probe.rs`
  (+ declarative token corpora in `examples/e1_stress_probe/corpora.rs`)
  and `tests/core_grammar_cross_language.rs`: Rust/C/C++/C#-shaped stress
  grammars plus a synthetic large-table generator; verify LALR build, zero
  unresolved conflicts, complete valid parses, non-complete malformed
  outcomes, closure/runtime equality and resource-limit fallback.
- `Cargo.toml` registers the new examples/tests with `required-features =
  ["grammar-dev"]`.

Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/e1-direct-closure-stress-20261217/`.
Key results and caveats are recorded in `docs/CORE-QUALIFICATION-20261217.md`
§2.2.3: direct code passed the F2 ratio on CPU 6 JS/Python model LALR
(0.792x/0.574x proc/direct) but failed on the CPU 14 slower core class
(0.449x/0.363x) and had impractical naive codegen/compile scaling for stress
and synthetic tables (2.1 MB four-module attempt >5 min without finishing;
3.99 MB synthetic source). Closure gave only ~1.03-1.09x cycle gains on model
JS/Python (still ~0.20-0.24x procedural ratio) and mixed stress results while
adding 0.37-2.90 MB tables. Gate 2 F2/F3 remain OPEN; no default/backend switch
or representation freeze.

## 8. Shared logical state contract and kernel v0 (2026-12-17)

- `src/engine/grammar/runtime/machine.rs`: explicit `LogicalParseState`
  snapshot (logical stack, token index, counters, used productions,
  diagnostics, recovery/skip accounting), invariant validation, pause/resume
  stateful reference executor. Handoff continues at the current action
  boundary without replaying the consumed prefix.
- `src/engine/grammar/runtime/contract.rs` +
  `tests/core_grammar_kernel_contract.rs`: reusable exactness harness
  (`ExactnessCase`, `LrExecutor`, outcome field diff) and standard suite
  (valid, empty, malformed, invalid terminal, limits, conflict/GLR, branch
  cap), including single and consecutive handoffs.
- `src/engine/grammar/runtime/kernel.rs`: experimental shared kernel v0 with
  three independent toggles:
  - `predecode`: one 64-bit packed action cell candidate (kind 3 bits, arg
    29 bits, lhs 16 bits, rhs_len 16 bits) with inline reduce metadata;
    falls back to canonical decode on overflow/unsupported tables;
  - `constant_goto`: proof over reachable predecessor states at the
    production's RHS depth (transition graph backward by `rhs_len`, filtered
    to reachable states), not a requirement that the whole goto column has no
    `NO_GOTO`; invalid/missing goto paths reject specialization;
  - `cached_top`: `DeferredTopStack` implementing the same logical stack
    contract while keeping the authoritative top state out of committed
    storage until it must persist or be snapshotted.
  - Malformed tables or semantic/structure validation failures hand off to
    the reference contract at the current logical state; no restart/replay.
- `examples/e1_ab_matrix.rs`: A-H matrix probe for the three toggles; checks
  exact outcome equality on valid and malformed corpora before timing.
- Tests: `tests/core_grammar_kernel_v0.rs` and extensions in
  `tests/core_grammar_cross_language.rs` verify exactness across all toggle
  combinations, stress grammars and synthetic large table, plus RHS-length
  overflow and invalid-table fallback.

## 9. Kernel v0 stress/E-core matrix and F3 mode probe (2026-12-17)

- Extended `examples/e1_ab_matrix.rs` to run the same A-H toggle matrix on
  rust/c/cpp/csharp stress grammars and the synthetic large table
  (`--case`, `--synthetic-k`), with exactness checks on valid/malformed before
  timing.
- Added `examples/e1_f3_modes.rs`: measures recognition-only (reference and
  kernel H), recognition + semantic construction (`parse_semantic` positional
  spec + ownership validation), token-stream conversion/size baseline, and
  explicitly reports production-lossless-tree mode unavailable until grammar
  backend integrates `CoreTree`/`SyntaxEvent`/`Frontend`.

## 10. Token-stream and semantic attribution probe (2026-12-17)

- Added `examples/e1_attribution.rs` (measurement only, no redesign):
  - token attribution: scan vs terminal mapping/conversion timing, span/text
    validation loop, linear terminal lookup lower bound, output push/copy,
    allocation/reallocation counts and bytes;
  - semantic attribution: recognition reference vs semantic parse, ownership
    validation, proxy re-hash of every node span (content_digest work), proxy
    tree clone (finalize materialization), allocation/reallocation counts and
    retained bytes, node/container structure, child scan pass estimates, and
    semantic stack footprint vs frame count.
- No token or semantic layout was changed in this step.

## 11. Scalability, redundancy, GLR/recovery and incremental attribution probes

Measurement-only additions (no semantic/token representation changes):
- `examples/e1_semantic_scaling.rs`: scaling families for source size
  (JS/PY model), nested expression depth, nested block depth, long parameter
  lists, trivia/whitespace density, synthetic flat N-child productions and
  left-recursive long-list chains; tree depth / max children / hashed bytes /
  retained capacity; log-log slopes; `SemanticNode` field offsets/sizes and
  retained/duplicate byte inventory; tree drop timing.
- `examples/e1_glr_recovery_incremental.rs`: ambiguous vs unambiguous GLR
  branch scaling and capped-branch aborts with exact allocator counts;
  recovery valid/one-error/error-density and malformed model corpora;
  equal-length edit baseline showing full reparse/hash/nodes and dual-snapshot
  memory across edit cycles (no incremental execution engine yet).
- Receipts under `receipts/scaling-redundancy-20261217/` and
  `receipts/glr-recovery-incremental-20261217/`.
- Extended `examples/e1_profile_probe.rs` with `--engine kernel` (kernel H) for
  PMU hardware-counter collection; receipt
  `receipts/kernel-hw-counters-20261217/`.

## 12. Stage 1 direct instrumentation + CoreTree feasibility prototype (2026-12-17)

Per the adjusted roadmap, no SemanticNode layout optimization or digest/finalize
rewrite was performed; stage 2 deep representation work was intentionally
deferred until the direct-CoreTree feasibility path is evaluated.

- `SemanticProfile` + `parse_semantic_profiled(...)` and
  `SemanticTree::validate_ownership_profiled()` in
  `src/engine/grammar/semantics/{mod,build,parse}.rs`. Counters are compiled
  out of the normal `parse_semantic` entrypoint (`const PROFILE: bool`):
  - direct content-digest calls/bytes hashed (current eager span hash);
  - child scan visits, field lookup calls, node index accesses;
  - used-production inserts, error nodes created;
  - GLR branch clone count/nodes/child+field+trivia+used-production entries and
    branch_id rewrite node count;
  - ownership validation owner entries/child scans/field checks/trivia clones/
    leaf fold entries.
- `tests/core_grammar_semantic_profile.rs`: verifies exact correspondence of
  direct counters with walked tree structure and GLR branch prefix cloning.
- `src/engine/grammar/semantics/coretree_binding.rs`: minimal
  `GrammarSchemaBinding` bridge (terminal token-kind/flags, production
  `Transparent` vs `Node { kind, fields }`, recovery mapping, provenance/
  version/schema compatibility checks). Not a grammar IR/compiler layer; not
  every reduction is required to create a GreenNode.
- `examples/e1_coretree_feasibility.rs` + shared
  `examples/coretree_support/fixture.rs`: tiny fixture with direct bottom-up
  CoreTree GreenNode construction, transparent reductions, production
  EventBuffer parity (including trivia hoisting), recovery artifact,
  incremental Arc-sharing splice, GLR-style branch-fork allocation, schema/
  lossless validation, allocation/Arc/walk cost measurements and a
  direct-vs-SemanticTree scaling comparison.
- Receipts: `receipts/coretree-feasibility-20261217/`; updated
  `receipts/attribution-20261217/profile_counters.txt` and
  `receipts/glr-recovery-incremental-20261217/profile_branch_clone.txt`.
