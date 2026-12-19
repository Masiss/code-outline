# Developer Guide — code-outline

This is the practical onboarding and task guide for coding agents and humans working on `code-outline`. Read `docs/ARCHITECTURE.md` first for ownership/boundaries; read `docs/CORE-CONTRACTS.md` for normative guarantees before changing public or incremental behavior. Historical decision logs are archived in `docs/CORE-*.md`; do not use them as a substitute for current source and the living documents below.

## 1. Quick start

Requirements: Rust 1.98+; Python 3 only for the qualification orchestrator/oracle tooling; Linux `/usr/bin/time` and `taskset` for benchmark receipts.

```sh
cargo build
cargo test
cargo test --features analysis
cargo test --features grammar-dev --test core_grammar_qualification
```

Full local gate (format, architecture rules, Clippy in three configs with `-D warnings`, tests in default/analysis/grammar-dev, package hygiene):

```sh
tools/check.sh
```

Feature matrix you must keep compiling:

```sh
cargo check --no-default-features
cargo check
cargo check --features analysis
cargo check --features grammar-dev
cargo check --all-features
```

| Feature | Meaning |
|---|---|
| default = `outline` | Legacy `parse_outline` API and language outline parsers. Engine/frontends/leaves compile even with `--no-default-features`. |
| `analysis` | Implies `outline`; fact engine, deep JS/TS grammar, unified profiles. `serde` is optional; `serde_json` is dev-only. |
| `grammar-dev` | Grammar DSL/table/codegen/GLR/E1 tooling. Opt-in research, not a runtime dependency of built-in frontends. |

If a test is `#[ignore]` or env-gated (Python reference oracle, long corpus runs), report it as not run/ignored rather than passing. Never edit a gate, threshold, allowlist, or ignored marker to make a change look green.

## 2. Orientation: finding the right code

Start from the change map in `docs/ARCHITECTURE.md` §8. The short version:

- One-shot parse / driver / status / reuse boundary: `src/engine/frontend.rs`.
- Schema and kinds: `src/engine/schema.rs` + language `mod.rs` constants.
- Lossless lexing and incremental lex: `src/engine/lex.rs`, `src/engine/lex_incremental.rs`, `src/engine/frontends/{python,javascript}/lexer.rs`, shared JS scanner `src/engine/js_lex/`.
- Trees/traversal/trivia: `src/engine/tree/{mod,walk}.rs`, `src/engine/events.rs`.
- Incremental session and reuse collection: `src/engine/session.rs`, `src/engine/reuse.rs`.
- Built-in JS/TS/Python grammar methods: `src/engine/frontends/{javascript,python}/parser/{mod,decl,stmt,expr,collection,primary}.rs` (exact files per language) and `core.rs`.
- Grammar DSL/tables/runtime: `src/engine/grammar/**`, `grammars/*.gr`, `examples/grammar_codegen.rs`.
- Legacy outline frontends: `src/c`, `cpp`, `csharp`, `go`, `java`, `python`, `rust`, `src/frontends/js_ts/outline`, `src/component`, `src/lexer`, `src/grammar`.
- Analysis deep JS grammar: `src/analysis/js_deep/parser/**`; analysis facade: `src/analysis/**`, `src/unified.rs`.

Architecture rules (`tests/architecture_rules.rs`) enforce dependency directions and file budgets. If you need a new file crossing 600 lines, add an explicit reviewed entry with rationale; >800 is forbidden except the `@generated` grammar table file. Do not split files mechanically—split at grammar/domain responsibilities with clear ownership.

## 3. Using the core engine

The public engine entry points are under `code_outline::engine` (always available) and are documented in `docs/CORE-CONTRACTS.md` (C1–C12). Minimal one-shot parse:

```rust
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;

let frontend = find("javascript").expect("built-in frontend");
let result = parse(frontend, "const x = 1;\n", ParsePlan::FullSyntax, ParseLimits::default())?;
assert!(result.status.is_success());
result.tree.validate_lossless("const x = 1;\n")?;
```

Useful APIs:

- `Frontend::tokenize` / `tokenize_document` produce lossless tokens/checkpointed lex documents; token streams must be contiguous UTF-8 spans covering the source, with zero-width synthetic/missing tokens.
- `engine::query::{SyntaxQuery, Pattern, query}` for declarative traversal; `tree.walk()`, `tree.cursor()` for low-level iteration; `engine::tree::lossless_yield` checks source reconstruction.
- `engine::source::Edit` + `engine::session::IncrementalSession::open` / `apply_edit` / `snapshot` for incremental edits. Snapshots share immutable tree/source Arcs and remain valid after later edits.
- `engine::api` / `ParseRequest` for included ranges, selected-range source maps, and explicit opaque gaps.
- `engine::frontend::EngineError` distinguishes `SourceTooLarge`, `UnsupportedPlan`, `InvalidTokenStream`, `InvalidEdit`, `InvalidQuery`, `Invariant`, etc. Check plan/source limits before frontend lexing in new entry points.
- `WorkCounters` reports bytes/tokens inspected, reparsed, lexed, reused and fallback counts; `last_fallback_reason()` and `last_lex_converged()` explain incremental outcomes.

Diagnostics/status rules:

- `ParseStatus` severity: `Complete` < `Recovered` < `Partial(reason)` < `Cancelled` < `ResourceExceeded` < `Unsupported`; `combine` keeps the most severe.
- `Recovered` and losslessness are independent: recovery must still cover every source byte.
- Diagnostics are slot-charged once by the module driver. If you use `TokenCursor::emit_diagnostic`, queue into the buffer/returned diagnostics; do not charge `budget.diagnostic_slot()` yourself.
- `ItemParse.status` is normalized onto item node flags by the driver; incremental reuse skips any item/statement with error/recovered/opaque/partial/context-sensitive flags.

## 4. Adding a language frontend without editing core

The independent experiment in `experiments/independent_frontend/` is a working reference (Sprig toy language, 13 conformance/incremental/grammar tests). Start there before writing a new frontend. Checklist:

1. **Choose the surface.** For a new lossless engine frontend, implement `engine::frontend::Frontend` (spec, reuse boundary hook, tokenize/tokenize_document, optional restartable `lex_incremental`, parse_top_item / parse_top_item_with_reuse, optional `reuse_statement_parent_kinds`, optional facts hook) and register via `FrontendRegistry::register` in your own crate, or contribute a built-in under `src/engine/frontends/<lang>/`. Do not edit the core to add a language.
2. **Declare a valid `LanguageSpec`.** Add `NodeKindSpec`/`FieldSpec`/`TokenKindSpec`, capabilities, root/error kinds, projection cuts as needed. `validate_spec`/`validate_schema` catch duplicate IDs, undeclared kinds, root/error mismatches. Grammar-to-spec synchronization is currently manual; document/verify fixture coverage (`experiments/independent_frontend/tests/grammar.rs` is an example).
3. **Lex losslessly.** Produce tokens including trivia and zero-width missing tokens with contiguous spans. Validate with `validate_lossless_tokens` before parsing. For incremental lexing, implement `IncrementalLexer` and `build_lex_document`; otherwise incremental sessions fall back explicitly to full tokenization with a recorded reason.
4. **Emit events/tree.** Use `TokenCursor` + `EventBuffer` (`start_node`/`finish_node`/`token`/`diagnostic`/`reuse_node`) or direct green-tree construction through public APIs. Ensure node widths equal consumed token widths; hoist leading trivia through the driver's normalization (frontends emit trivia lazily via `TokenCursor`).
5. **Support plans.** `FullSyntax`, `Surface`, `Outline` behavior is declared by frontend `supports_plan`; rejecting unsupported plans must happen before lexing. Preserve losslessness in all supported plans.
6. **Statement reuse (optional but part of full incremental contract).** Return parent node kinds from `reuse_statement_parent_kinds`; inside your block/suite parser try `reuse.take(ReuseUnitKind::Statement, syntax_token_index)` (public API), emit skipped leading trivia, then `buffer.reuse_node(candidate.node, 0)` and advance the raw cursor over the candidate token count. The descriptor already documents language/schema/plan evidence and boundary checks; verify incremental-versus-fresh structural equality.
7. **Conformance tests.** Minimum coverage mirroring the experiment:
   - spec/schema validation; lossless tree/UTF-8 spans; deterministic structural dump;
   - complete/recovered statuses and diagnostics; resource limit behavior;
   - query/walk/cursor and field helpers (`find_field_nodes`);
   - incremental-vs-fresh equivalence across representative edits, reuse reporting, and boundary/EOF edits;
   - grammar-dev agreement if using the grammar tooling.
8. **Record core gaps instead of patching core.** If a public contract/tool is missing, write `CORE_CHANGE_REQUESTS.md` in your frontend directory with minimal repro, proposal, and evidence. The 2026-12-17 experiment's CR-1..CR-5 were fixed in this tree; see `experiments/independent_frontend/CORE_CHANGE_REQUESTS.md`.

Grammar-dev route: if exploring a new language through generated LR/GLR tables, add `grammars/<name>.gr`, use `engine::grammar::parse_grammar`/`build_table`, and probe with `examples/e1_gate2_probe` or the E1 qualification tests. Remember the generated backend is currently opt-in research; it does not provide the lossless tree/projection/incremental integration required to replace a procedural frontend (E1 F3).

## 5. Debugging a parse

1. **Check validation first.** `tree.validate_lossless(source)` reports uncovered/reordered bytes, width mismatches, invalid UTF-8 boundaries, synthetic width mistakes; `tree.validate_schema(frontend.spec())` reports undeclared kinds/fields/schema/root errors. Driver invariant errors are `EngineError::Invariant`.
2. **Inspect status and diagnostics.** Print `result.status` (including `Partial`/`ResourceExceeded` reasons), diagnostics with spans, and `result.work` counters. For incremental issues, record `last_fallback_reason()`, `last_lex_converged()`, `bytes_lexed`, `bytes_reparsed`, `reused_nodes/bytes/tokens`, `incremental_fallbacks`.
3. **Dump structure.** `result.tree.structural_dump()` is deterministic and useful for snapshot/diff debugging. `lossless_yield(&tree, source)` must equal `Some(source)` for lossless inputs.
4. **Trace reuse.** Reuse is conservative: candidate must be clean, outside closed edit interval, schema/plan/language descriptor-compatible, leaf-token verified, boundary-guarded, and accepted by the frontend hook. A missing reuse often means boundary guards (`else`/dedent/lookahead), malformed flags, token-count mismatch with old lexer tokens, or a non-restartable lex checkpoint.
5. **Lex checkpoint issues.** Check `LexDocument::has_checkpoints`, `checkpoint_storage_bytes`, `incremental_lex_document` error reasons (`inline: frontend_lexer_not_incremental`, `no_restart_checkpoint`, `state_resume_failed`, etc.). Fallback is intentional correctness behavior; verify result equals fresh parse.
6. **Budget/invariants.** Check `ParseLimits` fields and `ParseBudget` counters; resource exhaustion must return explicit statuses, not panic. Use `cargo test --features analysis` for core/advanced/fuzz qualification.
7. **Profiling.** `core_perf_probe` has a `profile-phases` mode separating tokenize, total parse, lossless validation, schema validation, walk and stats; `parse-workload` reports counting-allocator peak/live/total and process VmHWM/RSS. Use `taskset -c <cpu>` and record host load/memory/pressure; the host is a shared desktop with powersave governor, so absolute timings need host caveats.

## 6. Benchmarking and qualification

Read `docs/CORE-PERF-METHODOLOGY-20261217.md` before measuring; thresholds and protocols are predeclared and must not be lowered post hoc. Build probes in release and run the harness:

```sh
python3 tools/run_phase12_qualification.py --out .cache/code-parser-20261215/phase12-20261217/receipts/<run-id>
```

The harness captures host state before/after every build/measurement, runs cases pinned to one CPU where available, wraps each process with GNU `/usr/bin/time -v`, stores stdout/stderr/time/exit/host receipts per case, and writes `SHA256SUMS.txt`. Do not edit raw receipts; add a new run directory and summarize with the host caveats (load, pressure, governor, single-run vs repeats).

Probe commands (examples):

```sh
cargo build --release --example core_perf_probe
cargo build --release --features grammar-dev --example e1_gate2_probe
target/release/examples/core_perf_probe parse-workload --lang js --plan full --units 512 --repeats 3
target/release/examples/core_perf_probe profile-phases --lang js --units 512 --repeats 3
target/release/examples/core_perf_probe incremental-trace --trace T1 --lang js --units 512 --edits 500
target/release/examples/core_perf_probe memory-churn --lang js --units 256 --cycles 12
target/release/examples/e1_gate2_probe --mode parse --language js_subset --algo lalr1 --units 256 --repeats 5
```

Qualification interpretation:

- E1 Gate 2 decision rules F1/F2/F3 are in the methodology; report failed rules as gate-open, and distinguish default runtime from opt-in `grammar-dev`.
- P1–P5 thresholds cover full-syntax throughput, memory/scaling, incremental selectivity/latency, long-history reclamation, and the 2 GiB ceiling. Report observed values, ratios, and host load; a single-run measurement has uncertainty. Current status/receipts are summarized in `docs/CORE-QUALIFICATION-20261217.md`.
- Correctness suites: `core_engine`, `core_engine_advanced`, `core_incremental_lex`, `core_language_regressions`, `core_fixture_qualification`, `core_fuzz_qualification`, `python_oracle_qualification` (env-gated), `outline_compat`, `analysis_engine`, `unified_profiles`, `core_grammar_qualification` (`grammar-dev`), and `architecture_rules`. Run serial (`--test-threads=1`) where tests share session/native resources; report exact command/results.

## 7. Grammar tooling workflow

```sh
cargo test --features grammar-dev --test core_grammar_qualification -- --test-threads=1
cargo run --features grammar-dev --example grammar_codegen
cargo run --features grammar-dev --example e1_gate2_probe -- --mode table --grammar js_subset --algo lalr1
```

- Edit DSL in `grammars/*.gr`; parser/validator in `src/engine/grammar/{parse,validate}.rs`.
- After intentional table changes, regenerate `src/engine/grammar/generated_tables.rs` with `grammar_codegen`; never hand-edit the generated file. The freshness test compares regenerated tables byte-for-byte and checks digests.
- `e1_models.rs` owns the model JS/Python subset grammars/corpora; `e1_procedural/rules.rs` contains language-specific Pratt/sync rules; `lr/build.rs` constructs tables; `runtime.rs` executes bounded LR/GLR.
- Required and unresolved conflicts are explicit; bounded GLR branch caps must produce `ResourceExceeded("max_glr_branches")` rather than unbounded expansion.

## 8. Legacy outline maintenance

Legacy modules stay behind `outline` and preserve `parse_outline` behavior/public types. Rules:

- Keep outline value types in `src/outline.rs`; never import `frontends`/`component` there.
- `component` and `frontends::js_ts::outline` may depend on `outline` types and `language`/`span` leaves; they must not import analysis.
- `analysis` owns the deep JS fact grammar (`analysis::js_deep`) and consumes lexical views from `frontends::js_ts::lex`; do not move fact grammar back under `frontends`.
- Engine JS lexer uses `engine::js_lex` directly; the canonical scanner must not depend on legacy outline/analysis. `frontends::js_ts::lex::engine` is a compatibility re-export only.
- Known lexical divergences (legacy Python tab width/string prefixes; legacy vs engine helper duplication) are documented debt. Do not silently unify them without a compatibility decision and differential/oracle tests.
- For range/output changes, include a minimal input and before/after spans/diagnostics in PRs; run both default and analysis configurations.

## 9. Documentation and change discipline

- Update living docs when behavior/ownership changes: `docs/ARCHITECTURE.md` (boundaries/change map), this guide (workflows/commands), `docs/CORE-CONTRACTS.md` (normative contract changes), and qualification receipts (`docs/CORE-QUALIFICATION-20261217.md`) when measurements change. Avoid duplicating long contract text; link it.
- Keep architecture budgets: target 300–500 lines per cohesive source file; 601–800 requires explicit review in `REVIEWED_OVER_600`; >800 forbidden except `@generated`. Split by responsibility, not line count.
- Preserve public compatibility (`parse_outline` and root outline types, `engine` public modules/contracts) unless a documented contract decision approves a change.
- Keep generated files formatted/generated through their tools; keep `Cargo.toml` include patterns anchored and free of `.cache` leakage; keep `serde_json` dev-only.
- Before reporting completion: run `tools/check.sh` (or explicitly state which commands could not run and why), review `git diff` for unrelated changes, and report open gates/non-claims honestly.

## 10. Where to record findings

- Architecture/debt/priorities: `docs/ARCHITECTURE-DEBT-AUDIT-20261217.md`.
- Core contract/design decisions: `docs/CORE-CONTRACTS.md`, `docs/CORE-DESIGN.md`.
- Performance/qualification evidence and open gates: `docs/CORE-QUALIFICATION-20261217.md`, `docs/CORE-PERF-METHODOLOGY-20261217.md`, raw receipts under `.cache/code-parser-20261215/phase12-20261217/receipts/`.
- Tree-sitter comparison/opportunities: `docs/TREE-SITTER-STUDY-20261217.md`.
- Independent frontend experiment and core requests/resolutions: `experiments/independent_frontend/{REPORT,CORE_CHANGE_REQUESTS}.md`.


## Generated artifact and research-API notes (2026-12-19 stabilization)

- Run `cargo run --features grammar-dev --example grammar_codegen` after model
  grammar changes. It emits `DENSE` static slices in
  `src/engine/grammar/generated_tables.rs`; generated artifacts construct
  `ParseTable` directly from `DENSE.to_parse_table()` and never parse grammar
  text or rebuild dense actions from compact tables at startup. The generated
  file is marked `@generated` and dense arrays/grammar loader use
  `#[rustfmt::skip]` so codegen output is both freshness-test exact and
  `cargo fmt --check` clean.
- `GeneratedArtifacts::validated_entry()` is the immutable trust boundary for
  built-in generated frontends. Public entry points still call
  `ValidatedEntry::validate`; external `GeneratedEntryAdapter` implementations
  default to `artifacts_already_validated() == false` and therefore validate on
  session boundaries.
- Built-in frontends return `guarantees_tree_invariants() == true`; the driver
  skips full tree post-validation only in release builds and still collects
  opaque descriptors from the trusted tree. Debug builds and external frontends
  always run full lossless/schema validation.
- Canonical runtime APIs live under `engine::grammar::runtime` (reference
  scalar LR/GLR and CoreTree-facing code). Research-only compact/kernel/contract
  recognition variants, `e1_models`, `e1_procedural`, and `closure` are
  archived behind `engine::grammar::research` (`#[doc(hidden)]`), which remains
  available to qualification tests, examples, and reproducible receipts.
- Fused tables carry the source `ParseTable` digest. Recognition and semantic
  dispatch fall back to the canonical reference when handed a table from a
  different grammar; do not bypass this guard by constructing acceleration
  tables from untrusted descriptors.
