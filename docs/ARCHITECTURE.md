# code-outline Architecture — Living Knowledge Base

Status: reflects the consolidated 2026-12-17 working tree (Phase 12 core engine + legacy outline compatibility layer).
Audience: coding agents and maintainers who need to change the core, add a language frontend, debug a parse, or run qualification without reading the full project history.

Related living documents:

- `docs/DEVELOPER-GUIDE.md` — hands-on workflows, commands, frontend onboarding, debugging, benchmarking, qualification.
- `docs/ARCHITECTURE-DEBT-AUDIT-20261217.md` — evidence-backed debt audit and phased follow-ups (what remains deliberately deferred).
- `docs/CORE-CONTRACTS.md` — normative contract rules (C1–C12).
- `docs/CORE-DESIGN.md` — phase-12 design rationale and non-goals.
- `docs/CORE-QUALIFICATION.md` — qualification suites and gates.
- `docs/CORE-PERF-METHODOLOGY-20261217.md` — predeclared benchmark/profiling protocol.
- `docs/TREE-SITTER-STUDY-20261217.md` — direct source-code comparison with the pinned Tree-sitter revision.
- `experiments/independent_frontend/REPORT.md` — independent frontend onboarding experiment and core change requests (CR-1..CR-5, resolved in this tree).

Historical receipts remain under `docs/CORE-*-2026121*.md` and `.cache/code-parser-20261215/...`; this document describes the current code, not every historical experiment.

## 1. What this crate is

`code-outline` has two coexisting responsibilities:

1. **Legacy/outline API** (`parse_outline`, `Language`, `ParseResult`, `Declaration`, `SymbolKind`, `TextRange`, …): a fast, source-range-based declaration extractor used by `zg-engine`. It produces spans for indexing, not a syntax tree. The default feature `outline` compiles it. Existing behavior and public paths are compatibility contracts.
2. **Phase 12 core engine** (`code_outline::engine`): a backend-neutral, lossless, persistent syntax tree and incremental parsing foundation with a language-spec schema, event protocol, bounded recovery/GLR, query/cursor traversal, reuse descriptors and resource accounting. It currently ships built-in JavaScript/TypeScript and Python frontends plus an opt-in grammar development prototype.

Both live in one package. They share only leaf infrastructure (`span`, `scan`, `language`/`Language`). The core engine never imports legacy outline modules, the legacy analysis deep grammar, or the `frontends` facade; the dependency direction is enforced by `tests/architecture_rules.rs`.

Non-goals for the current phase: production migration of `zg-engine`, Neovim integration, crates.io publishing, plugin ABI, and expanding Python/JS/TS coverage beyond what is needed to validate the core contracts.

## 2. Ownership and module map

### 2.1 Crate root and leaves

| Path | Responsibility | Notes |
|---|---|---|
| `src/lib.rs` | Feature gates, root re-exports, legacy `parse_outline` dispatcher and compatibility tests entry | Small facade. `outline` and `analysis` public types stay reachable at their historical root paths. |
| `src/language.rs` | Neutral `Language` enum shared by legacy outline API and engine adapter metadata | Leaf: no project imports. |
| `src/outline.rs` | Public outline value types (`SymbolKind`, `TextRange`, `ScopeId`, `Declaration`, `DocumentationFragment*`, `Diagnostic*`, `ParseResult`, `ParseError`) plus `Language` use | Leaf types only; no dispatcher or parser dependencies. |
| `src/span.rs` | Half-open UTF-8 byte `Span` and UTF-8 boundary validation | Shared leaf. |
| `src/scan.rs` | Small scanning helpers (strings/templates/regex/comments/keywords) | Shared leaf; no module ownership logic. |

### 2.2 Core engine (`src/engine/`)

The engine is compiled even with `--no-default-features`; it does not require Serde.

| Module | Responsibility |
|---|---|
| `engine::schema` | `LanguageSpec`, node/field/token kinds, `NodeFlags`/`TokenFlags`, projection cuts, capabilities, `validate_spec`. |
| `engine::source` | `Edit`, source validation/application, `IncludedRange`, `YieldContract`, included-range validation and source maps. |
| `engine::budget` | `ParseLimits`, `ParseBudget`, `WorkCounters` (bytes/tokens/bytes_lexed/bytes_reparsed/reused counters, diagnostics slots, recovery attempts, halt status). |
| `engine::diagnostics` | `CoreDiagnostic`, `DiagnosticKind`, `ParseStatus` ordering/combination, deterministic normalization/capping. |
| `engine::lex` | `LosslessToken`, `LexedSource`, `BufferedLexer`, lossless token stream validation. |
| `engine::lex_incremental` | Checkpointed `LexDocument`, restartable lexer trait, incremental lexing with state resume and suffix convergence, `ReusedTokenSegment`, fallback reasons. |
| `engine::events` | Transactional `EventBuffer` (`StartNode`/`FinishNode`/`Token`/`ReuseNode`), checkpoints/rollback, event-to-green-tree construction, event validation. |
| `engine::tree` | Persistent green tree (`GreenToken`, `GreenChild`, `GreenNode`, `CoreTree`), stats/retained bytes, structural dump, schema/lossless validation; `tree::walk` owns lazy `Walk`, `Cursor`, trivia hoisting/normalization, token collection, lossless yield. |
| `engine::query` | Declarative `Pattern`/`SyntaxQuery`, captures, field/node/kind helpers. |
| `engine::facts` | Optional syntax-fact extraction (`SyntaxFact`) served by frontend hooks. |
| `engine::parser_support` | `TokenCursor` over lossless tokens with lazy trivia flushing, transactional checkpoints, reusable-token skipping, missing-token emission, diagnostic/error helpers. |
| `engine::reuse` | Validated reuse protocol: `ReuseUnitKind`, `ReuseDescriptor`, `ReuseCandidate`, monotonic public `ReuseCandidates` queue, leaf-token fallback matcher. |
| `engine::frontend` | `Frontend` trait, `ParsePlan`, `CoreParseResult`, `ItemParse`, `DocumentParse` (complete or `resume_token` prefix), `EngineError`, `parse`, and the shared `parse_lexed_module` driver (optional whole-document fast path, validated recovered documents/prefixes, speculative fallback, top-level loop from resumed raw token, reuse consumption, width checks, normalization, status/flag stamping, schema validation). `engine::document_fast` holds the optional fast-hook invocation, prefix boundary validation, and in-place item flag stamping. |
| `engine::session` | `IncrementalSession` and immutable `DocumentSnapshot`; incremental lex/reuse collection, edit application, snapshot retention. |
| `engine::registry` | Deterministic built-in registry, owned `FrontendRegistry` for embedders, legacy `Language` mapping and support metadata (feature-gated compatibility). |
| `engine::frontends` | Shared `common` helper (`try_reuse_statement`, top-item `finish_item`), built-in JavaScript/TypeScript and Python procedural frontends (spec + lexer + event parser + reuse hooks). |
| `engine::js_lex` | Dependency-free canonical JS/TS lexical scanner (`Scanner`, lexemes, diagnostics, JSX/template/regex scanning). Re-exported by `frontends::js_ts::lex::engine` for compatibility; used by both engine JS and legacy adapters. |
| `engine::grammar` | `grammar-dev` only: grammar DSL parser, validation/coverage, canonical LR(1)/LALR(1) table construction, bounded GLR runtime, compact table/codegen, generated model tables, E1 procedural comparator. Not the default recognition backend. |

### 2.3 Frontends facade and legacy outline path

| Path | Responsibility |
|---|---|
| `src/frontends/js_ts/lex` | Canonical scanner re-export (`engine` wrapper), lossless/deep outline token adapters, neutral analysis `diagnostic` types, test-only legacy token oracles. |
| `src/frontends/js_ts/outline` | Streaming rich JS/TS/TSX outline parser: `mod.rs` scanner/helpers/items/functions, `decl.rs` class/interface/enum/type/module declarations, `members.rs` member/variable grammar. |
| `src/component` | Vue/Svelte `<script>` extraction and JS/TS outline forwarding with range/scope translation. |
| `src/c`, `src/cpp`, `src/csharp`, `src/go`, `src/java`, `src/python`, `src/rust` | Legacy range-only outline parsers, gated by `outline`. They use shared `lexer`, `grammar`, `scan`, and outline value types. |
| `src/lexer` | Legacy outline token sources. Retained for legacy parsers and conformance tests; the engine JS scanner is now `engine::js_lex`, not this module. |
| `src/grammar` | Legacy grammar helpers used by outline parsers (distinct from `engine::grammar` dev tooling). |

### 2.4 Analysis facade (`analysis` feature)

`analysis` implies `outline`. The analysis crate module owns the fact engine (`types`, `events`, `sink`, `cfg`, `evidence`, `intern`, `resolver`, `validate`) and, after the 2026-12-17 inversion, the deep JS/TS fact grammar under `src/analysis/js_deep/` (split into `parser/{mod,decl,decl_fn,control,imports,pattern,types,expr/{mod,scan,primary}}`). The deep parser consumes token views from `frontends::js_ts::lex`; it no longer lives under `frontends`, eliminating the previous `analysis ↔ frontends` module cycle. `DiagnosticFact`/`DiagnosticKind` live in `frontends::js_ts::lex::diagnostic` and are re-exported by `analysis::types` to preserve public paths. `src/unified.rs` sits above both for unified profile lowering.

The legacy outline cycle (`outline_api ↔ component/frontends`) was also removed: outline value types are in leaf `src/outline.rs`; `parse_outline` in `src/lib.rs` is the one-way dispatcher above parsers. Component and JS/TS outline code depend on `crate::outline` types, not on the root dispatcher.

### 2.5 Experiments and tooling

- `experiments/independent_frontend/` — standalone Sprig frontend crate (path dependency on the root crate) used as an onboarding/conformance probe. It is not part of the default workspace build.
- `examples/core_perf_probe/` — release measurement probe for parse throughput, allocation profiling, memory churn, and incremental edit traces.
- `examples/e1_gate2_probe/` — E1 grammar/table/recognition probe.
- `examples/e1_qualification.rs`, `examples/grammar_codegen.rs` — `grammar-dev` qualification and generated table regeneration.
- `tests/architecture_rules.rs` — automated size/dependency/unsafe/generated-file enforcement.
- `tools/run_phase12_qualification.py` — reproducible host-state-capturing measurement harness; `tools/check.sh` — full formatting/lint/test/package gate script.

## 3. Allowed dependency directions

These are enforced mechanically by `tests/architecture_rules.rs`:

```
crate leaves:      scan, span, language, outline types
engine            -> { engine, span, scan, language }            (no analysis/frontends/component/lexer/outline)
frontends/js_ts   -> { frontends, engine::js_lex, legacy lexer/scan/span, outline types }  (no analysis/component)
component         -> { component, frontends::js_ts::outline, outline types, language/span }
outline.rs        -> { language }                                (leaf; no engine/frontends/component/analysis)
analysis          -> { analysis, frontends::js_ts::lex, span/scan, legacy outline types via unified facade }
lib.rs facade     -> all feature-gated modules + one-way outline dispatcher
```

Rationale:

- If `engine` imported `frontends` or `analysis`, `--no-default-features` engine builds would break or the core contracts would depend on legacy semantics. The JS scanner was moved into `engine::js_lex` to remove that inversion.
- If `frontends` imported `analysis`, feature-gating and independent frontend ownership would invert. Diagnostic leaf types are neutral and re-exported by `analysis` for API compatibility.
- The root `lib.rs` dispatcher is intentionally above both legacy outline types and outline parsers, preserving historical public paths without creating a module cycle.

## 4. Parse and data-flow architecture

### 4.1 One-shot parse

1. Caller resolves a frontend (`engine::registry::find` or owned `FrontendRegistry`) or calls `parse_outline` for legacy.
2. `engine::frontend::parse`/`parse_module` pre-validates `supports_plan` and source/limit size (before lexing).
3. Frontend `tokenize` produces `LexedSource` of contiguous `LosslessToken`s (including trivia and zero-width synthetic/missing tokens). `validate_lossless_tokens` checks UTF-8 spans/coverage.
4. `parse_lexed_module` creates `ParseBudget`, collects lexer diagnostics under the slot cap, then loops over raw tokens:
   - root-level trivia is emitted as root token children;
   - top-level `ReuseCandidates` are consumed by raw token index if present;
   - otherwise `Frontend::parse_top_item`/`parse_top_item_with_reuse` parses one item into an `EventBuffer`, optionally consuming statement reuse candidates through `reuse.take(ReuseUnitKind::Statement, ...)`;
   - `event_buffer_to_green` builds the item tree; `hoist_node` moves leading trivia out of semantic nodes into the parent/root, preserving exact byte coverage; `mark_top_item` + status flags stamp item roots; width is verified against consumed tokens;
   - diagnostics are admitted through the driver's slot cap; statuses combine by severity.
5. The root tree is validated for schema and losslessness; opaque regions and source map are collected; result status is refined (`Partial("opaque_unsupported_syntax")` if full syntax contains unsupported opaque tokens).
6. `CoreParseResult` exposes tree, diagnostics, status, opaque regions, source map, and `WorkCounters`.

Key invariants: every non-synthetic leaf spans contiguous source bytes exactly once; synthetic/missing leaves are zero width; node width equals child-width sum; root width equals source length; all node/field/token kinds are declared by the spec; normalization preserves order and total width.

### 4.2 Persistent lossless tree and traversal

- `GreenNode` is immutable and reference-counted (`Arc`), with kind, width, token count, flags, and boxed children (`GreenChild::Node { field, node }` or `InlineToken`). Sharing enables incremental subtree reuse and snapshots without copying.
- `CoreTree` wraps a root and derives stats/retained-byte accounting, structural dumps, validation, and cursor/walk entry points.
- `Walk` is lazy stack traversal yielding nodes and tokens with absolute spans; `Cursor` is a red-tree path cursor computing spans lazily without parent pointers or per-node allocation. `collect_tokens`, `lossless_yield`, and `normalize_trivia` live in `tree::walk`.
- Tree nodes are constructed through `GreenNode::new` or event-buffer conversion; library source contains no `unsafe` (enforced).

### 4.3 Incremental session

`IncrementalSession::open` pre-checks plan/source size, tokenizes with checkpoints (`LexDocument`), parses the initial tree, and stores immutable source/tree/diagnostics. `snapshot()` clones Arc-backed fields and remains valid across later edits.

`apply_edit(edit)`:

1. Validates/applies the edit to the new source.
2. Calls `Frontend::lex_incremental`: finds the latest restartable checkpoint before the edit, resumes lexer state, relexes until suffix convergence, and splices shifted old tail tokens/checkpoints. On invariant failure, falls back to full `tokenize_document` and records a fallback reason; `bytes_scanned`/`incremental_fallbacks` are reported in `WorkCounters`.
3. Collects reuse candidates from the old tree via `collect_reuse_candidates`: only clean (no ERROR/RECOVERED/OPAQUE/PARTIAL/CONTEXT_SENSITIVE) top items/statements outside the conservative closed edit interval, with mapped spans/token indices, unchanged entry continuation/lexical evidence/accepted kind/exit state/included-range context, and passed frontend boundary/lookahead checks. Candidates are validated by reused lexer segments or exact leaf-token matching. They enter a monotonic FIFO queue keyed by raw token start.
4. Calls the same `parse_lexed_module` driver with candidates. The driver splices top-item candidates; frontends splice interior statement candidates through the public `take` API.
5. Applies the new tree/lex document/work/fallback fields; returns the new `CoreParseResult` and updates the prior session state without mutating old snapshots.

Long-history memory is bounded by snapshot sharing and dropping old snapshots; allocator live-byte reclamation is measured by the T4/T6/T7 traces in `examples/core_perf_probe`.

### 4.4 Included ranges and request facade

`engine::source` validates non-overlapping included ranges and maps coordinates/gaps. The `engine::api` request path supports physical-source and selected-range modes with `OpaqueRegionKind::ExcludedGap` and explicit `SourceSegment` maps; a cut that splits a construct must report recovery losslessly rather than fabricate lossless coverage. See `tests/core_engine_advanced.rs` for contract examples.

### 4.5 Recognition/grammar infrastructure (`grammar-dev`)

- Grammar source DSL (`grammars/*.gr`) defines grammar name/version/start, tokens, precedence, rules and optional `glr`.
- `engine::grammar::parse` produces `Grammar`; `validate` checks undefined symbols, reachability, nullable cycles, precedence/coverage.
- `engine::grammar::lr::build` constructs canonical LR(1) or LALR(1) tables; `lr/mod.rs` holds table types and digest/size helpers. Conflicts are resolved by precedence, declared GLR, or reported unresolved.
- `engine::grammar::runtime` is a bounded LR/GLR runtime over the same `RuntimeToken` streams; `e1_models` supplies JS/Python subset model grammars/corpora; `e1_procedural` is the hand-written comparator (rules separated in `e1_procedural/rules.rs`).
- `engine::grammar::codegen` emits compact canonical tables; `src/engine/grammar/generated_tables.rs` is marked `// @generated` and its freshness is checked by `tests/core_grammar_qualification.rs`; `examples/grammar_codegen.rs` regenerates it.
- **Status:** E1 generated backend remains opt-in `grammar-dev` research. Procedural built-in frontends remain the default. Gate 2 evidence and decision are recorded in `docs/CORE-QUALIFICATION-20261217.md`; F2/F3 remain open where evidence requires it (no default switch).

## 5. Error statuses, recovery, and invariants

- `ParseStatus`: `Complete` → `Recovered` → `Partial(reason)` → `Cancelled` → `ResourceExceeded(reason)` → `Unsupported(reason)` by severity; `combine` keeps the most severe. `is_success`/`is_complete_lossless` are true for Complete/Recovered only. Losslessness and completeness are separate: a recovered tree is still lossless.
- Recovery is bounded by `ParseLimits` (`max_depth`, `max_nodes`, `max_tokens`, `max_diagnostics`, recovery attempts, steps/source bytes, etc.). Budget exhaustion returns explicit statuses rather than panics/OOM.
- Diagnostics are charged once by the driver when it collects returned diagnostics; `TokenCursor::emit_diagnostic` only queues them (CR-1 fix). Missing tokens are zero-width with `MISSING`; error leaves retain source bytes.
- Driver-side item status flag stamping (CR-5 fix) ensures `ItemParse.status` recovery/partial state is visible on the item root flags, so incremental reuse cannot accidentally treat a recovered item as clean.
- `Frontend::parse_top_item_with_reuse` receives the monotonic candidate queue; `ReuseCandidates::take` is public (CR-3 fix) so external frontends can participate in statement reuse.
- `parse_module`/`IncrementalSession::open` validate plan and source-size limits before lexing (CR-2 fix).

## 6. Features, packaging, and dependencies

| Feature | Enables | Notes |
|---|---|---|
| `outline` (default) | legacy outline modules, `parse_outline`, outline value types | `--no-default-features` still compiles `engine`, `frontends`, `scan`, `span`. |
| `analysis` | implies `outline`; analysis fact engine, deep JS grammar, unified profiles, neutral diagnostic leaf derivative/serde | `serde` is optional; `serde_json` is dev-only for tests after 2026-12-17 cleanup. |
| `grammar-dev` | `engine::grammar` tooling, qualification tests/examples | Independent of `analysis`; not a runtime dependency for built-in frontends. |

- Normal dependencies: `memchr`, `unicode-ident`; optional `serde` with `analysis`. No Tree-sitter dependency in production or dev for the core engine (pinned Tree-sitter clone under `.cache` is study material only).
- `Cargo.toml` uses anchored include patterns (`/src/**`, `/grammars/**`, `/examples/**`, `/tests/**`, `/docs/**`, root files) and no `.cache`/`.serde`/experiment target leakage; `tools/check.sh` verifies package listing hygiene.
- Library source forbids `unsafe`; tests and examples use a counting global allocator only inside probe binaries.
- Generated exemption: `src/engine/grammar/generated_tables.rs` (849 lines) is the only >800-line source file and is `@generated`.

## 7. Automated architecture guardrails

`tests/architecture_rules.rs` enforces:

1. Source line budget: hard limit 800 for `src/**/*.rs` (only `@generated` table exempt); 601–800 requires an explicit reviewed entry in `REVIEWED_OVER_600` with rationale. New files crossing 600 without review fail.
2. Forbidden dependency directions: `engine` cannot reference `analysis`, `frontends`, `component`, `lexer`, `outline`; `frontends` cannot reference `analysis`/`component`; `outline.rs` is a leaf.
3. Generated provenance header on `generated_tables.rs`.
4. No `unsafe` in library source.

`tools/check.sh` runs formatting, architecture rules, Clippy `-D warnings` under default/analysis/grammar-dev, default/analysis/grammar-dev qualification tests, and package-list hygiene. Do not weaken these checks to land a change; refactor or add an explicit reviewed allowlist entry with rationale.

## 8. Change map (where to work)

| Need to change… | Primary locations | Minimum verification |
|---|---|---|
| Frontend trait, parse driver, item flags/status | `engine/frontend.rs`, `engine/frontend` reuse boundary; `frontends/common.rs` | `cargo test --features analysis`, `core_engine*`, incremental/regression tests, experiment conformance |
| Schema/spec or node/field/token flags | `engine/schema.rs`; per-language `mod.rs` constants; `validate_spec` | all feature checks; core/fuzz/grammar-dev tests; public API test |
| Lossless lexing or incremental checkpointing | `engine/lex.rs`, `engine/lex_incremental.rs`, language lexers (`python/lexer.rs`, JS scanner `engine/js_lex` or JS engine lexer wrapper) | `core_incremental_lex`, fuzz/incremental tests, oracle tests |
| Tree structure, traversal, trivia, validation | `engine/tree/{mod,walk}.rs`, `engine/events.rs` | `core_engine*`, `core_fuzz_qualification`, tree-sharing tests, perf probes |
| Reuse protocol/descriptors or candidate collection | `engine/reuse.rs`, `engine/session.rs`, frontend `reuse_boundary_safe`/`reuse_statement_parent_kinds` | incremental traces, structural equality tests, long-history memory tests |
| Labor/grammar tooling or generated tables | `engine/grammar/**`, `grammars/*.gr`, `examples/grammar_codegen.rs` | `cargo test --features grammar-dev`, generated freshness test, E1 probes |
| JS/TS/Python engine frontend grammar | `engine/frontends/{javascript,python}/parser/*`, `core.rs`, `lexer.rs`, `schema/spec in mod.rs` | core/language regression + fixture + fuzz tests + perf probes |
| Legacy outline language parser | `src/<language>/`, `src/frontends/js_ts/outline`, `src/lexer`, `src/grammar` | default/analysis tests, outline compat, differential/legacy receipts |
| Analysis deep JS facts | `src/analysis/js_deep/parser/*`, `src/analysis/*` | analysis tests, unified profiles, analysis_engine suite |
| Architecture budgets/features/packaging | `tests/architecture_rules.rs`, `tools/check.sh`, `Cargo.toml` | `tools/check.sh`, package dry-run/list |

## 9. Known debt, reviewed exceptions, and non-claims

- Detailed findings and priorities: `docs/ARCHITECTURE-DEBT-AUDIT-20261217.md`.
- Reviewed 601–800-line files are listed with rationale in `tests/architecture_rules.rs`: legacy scanners (`c/cpp/go/java`), analysis deep parser sections, legacy outline members, and cohesive engine sections (`frontend.rs`, schema-heavy frontend mods, Python lexer, LR builder, E1 procedural). These are reviewed exceptions, not permission to grow further; new cross-cutting code should split along responsibility boundaries rather than mechanically by line count.
- Recognized legacy debt: legacy/engine Python lexical differences (tab width/string prefixes), legacy outline helper duplication, `CfgBuilder` public current-state access inside the analysis crate, `GreenNode` public invariant fields and analysis `EventBuffer` field exposure, root module width, and grammar-to-spec metadata coupling. These are documented with proposed fixes; do not silently change legacy behavior without differential tests and a compatibility decision.
- Tree-sitter comparison and opportunities are in `docs/TREE-SITTER-STUDY-20261217.md`; no blanket Tree-sitter parity/performance claim is made.
- Qualification/perf gates that failed or lack evidence are reported open in `docs/CORE-QUALIFICATION-20261217.md`; architecture consolidation does not waive functional or performance gates.

## Update — grammar-dev runtime/semantic module map (2026-12-17)

- `src/engine/grammar/runtime/{mod,stack,glr}.rs`: deterministic/GLR runtime,
  experimental state-stack strategies, and bounded-GLR branch finishing.
- `src/engine/grammar/semantics/{mod,build,parse}.rs`: F3 qualification spike for
  bottom-up semantic construction, field/trivia/byte ownership, GLR branch arenas,
  recovery/resource accounting and reuse descriptors. Not a production frontend.
- `src/engine/grammar/lr/mod.rs` + `lr/build.rs`: canonical packed action table
  with sparse conflict side table; experimental, not frozen.
- Probe/evidence: `examples/e1_profile_probe.rs`, `tools/perf_exec.c`, and
  `.cache/code-parser-20261215/phase12-20261217/receipts/e1-canonical-f3-opt-20261217/`.


## Update — bounded generated frontend with fused semantic execution (2026-12-18)

- The opt-in `javascript-generated` production-schema frontend remains bounded
  to `js_subset`; it uses the production lexer/schema, lossless CoreTree,
  projection cuts, included ranges, and session-native changed-item checkpoints.
  It does not claim full ECMAScript/ASI support or replace the procedural default.
- `runtime::compact_fused` now has two distinct consumers: the recognition-only
  LR candidate and a semantic cell decoder used by `coretree_parser` for
  `javascript-generated`. Direct cells decode to scalar operations; fused cells
  validate atomically and expose a compact pending-cell cursor that is consumed
  one logical operation at a time through the existing CoreTree reducer (no
  fixed-size operation array is stored in the branch). Semantic-only GOTO proofs live in
  `FusedSemanticTables`; recognition-only `FusedTables` keeps no semantic stack
  metadata. The path does not materialize events or replay a parse.
- The semantic path is wired through stateless full parse, selective projection,
  profiled entry parsing, and fresh/checkpoint-resumed session parsing. Each
  fused logical operation retains its own step/depth/node budget checks; constant
  GOTO targets avoid repeated table lookups. Error/conflict/unsupported cells
  fall through before executing the cell, at the current branch state. GLR-forked
  branches disable constant-GOTO fusion because conflict reductions are not part
  of deterministic target proofs. Checkpoints are captured only after a complete
  shift program, with semantic values and token/trivia ownership unchanged.
- Differential coverage compares tree structure, diagnostics, status, used
  productions, logical actions, and budget counters against the reference
  CoreTree parser; profile counters also expose physical dispatches and fused
  operations. Targeted session/Stage 6 suites pass. No matched performance,
  allocation-lifecycle, or stable-host F2/F3 benchmark was run in this change;
  formal F2/F3 qualification is still open and the default backend is unchanged.


## Update — semantic execution & representation research continuation (2026-12-18)

- Full report: `docs/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md`; receipts:
  `.cache/code-parser-20261215/phase12-20261217/receipts/semantic-representation-research-20261218/`.
- Clean stateless `javascript-generated` full parses now use an optional
  `Frontend::parse_document` driver hook (default `None`) inside the grammar's
  `program` entry, instead of re-invoking the parser for every top-level item.
  The hook runs on a speculative budget and returns `None` for any non-clean,
  partial, ambiguous or unsupported input, so recovery and session/candidate
  paths keep the canonical item driver and exact fallback accounting. This is a
  source-compatible additive trait method and `DocumentParse` result type; the
  generated frontend remains opt-in `grammar-dev`.
- Generated sequence-wrapper productions (`statements`, binding/parameter/
  argument/element/class-member lists) are accumulated as `BoundChild` sequence
  values and spliced directly into parent reductions. No wrapper `GreenNode` is
  materialized and no post-parse flatten pass is needed; final trees/fields/
  trivia/schema remain byte-for-byte equivalent. Other frontends/bindings are
  unchanged unless they opt into flattened sequence kinds.
- Semantic execution removes the inline `FusedProgram` array from `Branch`,
  keeps the active branch local across deterministic actions, and validates a
  fused cell into a compact `PendingSemanticCell` cursor. Hot decoder paths are
  inlined. On the 24 KB workload semantic fusion is at parity with reference
  semantics (~1.00–1.02x) while recognition fusion remains ~2.07x faster.
- Prepared input is right-sized and uses compact leading trivia. Clean
  whole-document entry now uses a zero-copy `PreparedView` over the lexed token
  slice (compact terminal ids + raw token indices; token/trivia metadata
  synthesized on demand), sharing the generic entry parser with owned prepared
  input used by recovery/checkpoint suffix paths. Item root flags are stamped
  via `Arc::get_mut` when unique. Full generated allocation traffic drops ~75%
  from baseline (now below procedural), raw semantic materialized nodes drop
  33%, and isolated single-parse live peak drops to within ~0.65% of procedural
  (763,384 B vs 758,488 B; per-item driver 697,720 B). `deslop-please` passes
  in default and grammar-dev after removing the `document_fast` module cycle
  via a callback hook and consolidating private semantics modules.
- Verification: default tests, grammar-dev targeted suites (parity, depth,
  GLR, recovery, checkpoints, Stage 6, incremental, cross-language, stress),
  `tools/check.sh` matrices and architecture rules cover the change. No
  production default, public parse result contract, commit or publication
  changed.


## Update — malformed/recovered whole-document reuse (2026-12-18 continuation)

- `generated/document.rs` (split from generated `mod.rs`) validates a
  `Recovered` program-entry outcome against full source width and maps every
  diagnostic to a containing top-level item. It stamps `TOP_ITEM | RECOVERED`
  on affected items, accounts diagnostic slots/reparsed tokens/bytes, and
  returns the complete document through `DocumentParse`. On a 198-case
  character-deletion differential sweep the transformed recovered tree matched
  canonical item parsing (tree/status/diagnostics) with zero mismatches.
- On an unrecoverable program error, the shared parser can salvage the
  completed top-level `BoundChild::Sequence` prefix from the failing branch
  (`SalvagedPrefix`, including diagnostics from earlier insertion-recovered
  items). The generated hook maps prefix diagnostics/flags and returns
  `DocumentParse { resume_token: Some(raw_index), .. }`; the module driver keeps
  the validated prefix children and runs the canonical item parser only for the
  remaining suffix, avoiding duplicate prefix computation and double token-slot
  reservation. Invalid/unvalidated prefixes return `None` and use the untouched
  canonical path; ambiguous and session/candidate paths stay canonical.
- Measured 24.32 KB malformed near-EOF workloads improve from 1.56–1.58× slower
  than the canonical item driver to ~0.78–0.81× (allocation 3.48–3.68 MB →
  1.25–1.33 MB; baseline 2.70 MB), with exact tree/status/diagnostic/lossless
  parity and exact token/reparsed/diagnostic accounting; 36 KB middle-error
  cases measure 0.795–0.967× with 16–51% lower allocation. Work steps/nodes
  reflect actual work and are lower on near-EOF reuse.
- Zero-copy input A/B (6 KB, 64 interleaved runs; two windows): borrowed input
  trades +2.7–4.0% parse latency (final 571.7→594.4 µs) for -32.9% allocation
  and -40.9% peak extra live bytes versus owned prepared input; parser work
  counters identical. The memory decision is separate from the latency decision.
- Registry tests now use the feature-appropriate frontend list (default three;
  global `grammar-dev` includes `javascript-generated`). Full grammar-dev suites,
  `tools/check.sh`, and `deslop-please` default/grammar-dev pass. Receipts:
  `.cache/code-parser-20261215/phase12-20261217/receipts/semantic-representation-research-20261218/`.


## Stabilization closeout — 2026-12-19

Post-research S0–S4 stabilization narrowed duplicated orchestration and exposed
surfaces without changing the GreenNode/CoreTree, schema, request/plan, budget,
lossless, or projection contracts:

- **Document orchestration (S1):** whole-document, projected, and item paths
  consume one `ValidatedEntry` context through `document/generated.rs`; clean
  whole-document execution remains the shared fast path with the canonical item
  driver as fallback/differential oracle. Recovery and projection retain their
  own strategies where fallback semantics differ.
- **Artifacts and validation (S2):** `grammar_codegen` emits a static `DENSE`
  manifest, so generated artifacts build `ParseTable` directly without runtime
  compact-to-dense reconstruction or grammar-source parsing. Compatibility and
  recovery bindings are validated once when immutable artifacts are built.
  Generated item/session/document paths reuse that context; external adapters
  and session boundaries still validate. Built-in frontends declare
  `guarantees_tree_invariants`; the module driver still collects opaque regions
  in release and performs full tree validation in debug builds and for external
  frontends.
- **Execution variants (S3):** the canonical scalar LR/GLR stateful reference
  and CoreTree semantic path remain the correctness truth. Fused semantic and
  recognition tables are derived accelerations guarded by source table digest;
  a mismatched table falls back to the canonical reference. Archived E1
  procedural/closure/compact/kernel/contract experiments are retained only for
  differential qualification and receipts.
- **Public surface (S4):** canonical `engine::grammar::runtime` exposes the
  scalar reference, limits, tokens, and diagnostics. Runtime compact/kernel/
  contract variants and E1/closure research modules are reachable only through
  the explicitly documented, `#[doc(hidden)]` `engine::grammar::research`
  archive facade. Internal generated-frontend entry modules remain `pub(crate)`
  where possible.

The final stabilization review, benchmark evidence, and residual backlog are in
`docs/STABILIZATION-20261219.md`; historical architecture findings remain in
`docs/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md`.
