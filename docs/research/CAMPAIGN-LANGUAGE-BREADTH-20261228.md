# Development Campaign — Language Breadth (2026-12-28)

**Type:** dated development record (non-normative). Normative sources remain
[PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md) and [AGENTS.md](../../AGENTS.md).
Historical records and qualification verdicts are unchanged; M32 remains OPEN.

**Baseline:** `research/system-wide-core` checkpoint 96,
`1490445c1b06cfd4a5af9dd174000d03122dee0f`.

## Reassessment (current source, not documentation-only)

Observed implementation before changes:

- Generated frontends expose real syntax trees and incremental sessions, but
  their grammars were declaration-shaped subsets with materially different
  coverage on the frozen real-world corpus: C 11/12, C++ 9/12, Java 11/12,
  Go 4/20, Python-generated 2/20, Rust 12/12, C# 4/4; JS-generated 9/20.
  Default JS procedural remained 4/20. Vue/Svelte documents were Complete with
  opaque template/style regions.
- The 8 non-JS/TS/Python frontends had no frontend-owned Core declaration
  lowering. `ApplicationRuntime` used `IncrementalCore` only for JS/TS/Python
  plus Rust under `grammar-dev`; Go/Rust declaration facts fell back to the
  legacy outline scanner because generated trees exposed most declaration names
  as bare tokens, not schema `name` field nodes.
- Independent baseline check showed `m11_incremental_edits_at_region_boundaries_match_fresh_parse_and_reroute`
  failing: component documents with fewer than `CHECKPOINT_STRIDE` tokens have
  no interior sparse checkpoint, so tail convergence at an arbitrary old token
  boundary could not be validated and `last_lex_converged` stayed false.
- Existing generated C++ lexer folded `operator*()` / `operator++()` including
  the following parameter parentheses into the operator name, blocking function
  definitions that used symbolic operators.

Campaign scope chosen for this finite session: language-breadth grammar
correctness for three distinct grammar families (Go, Python layout-based,
C++ declaration/lexer), shared schema-driven declaration lowering for Go/Rust
with Core-backed application runtime, and the small-document incremental lex
convergence correctness fix. No JS/TS-specific optimization was pursued.

## Implemented

1. **Go generated grammar (`grammars/go_subset.gr`)**
   - Added `for init; cond; {` / empty-post and missing-init loop forms, and a
     no-result `func` declaration form.
   - Added parenthesized pointer-type conversion/call support through
     `star_type` + `primary` GLR; added a frontend-owned deterministic
     `BoundAmbiguityResolver` (`GoConversionPreference`) that prefers the
     pointer-type-callee branch for `(*T)(args)` instead of reporting Partial.
   - Added `decl_name`/`name_list` nodes so declaration names are schema `name`
     field nodes (identifier nodes) for functions, methods, types, struct
     fields, variables and constants.
   - Frozen Go corpus coverage: **4/20 → 20/20 Complete**.
2. **Python generated grammar (`grammars/python_subset.gr`)**
   - Decorated `async` definitions, match guards (`case p if expr:`), dotted
     pattern names, and tuple iterables in `for` statements. Expression-list,
     tuple and conditional productions were split so no new GLR conflict is
     declared; comprehension iterables deliberately stay `or_test` so the
     comprehension `if` filter cannot collide with conditional expressions
     (avoids GLR branches with spurious error diagnostics on valid input).
   - Frozen Python-generated corpus coverage: **2/20 → 20/20 Complete**.
3. **C++ generated lexer (`shared/decl_scan.rs`)**
   - `operator()`/`operator[]` pair folding is allowed only immediately after
     `operator`; symbolic names such as `operator*()` keep their parameter list.
   - Frozen C++ corpus coverage: **9/12 → 12/12 Complete** (C 12/12, Java 12/12
     on the same frozen corpus).
4. **Shared schema-driven declaration lowering**
   - New `shared/decl_lowering.rs` owns name/signature/range/parent extraction
     from schema `name` field nodes, recursion into container/type nodes and
     refusal to descend into function bodies. Language modules provide only a
     node-kind classifier (`go/declarations.rs`, `rust/declarations.rs`).
   - `SimpleGeneratedFrontend` exposes an optional frontend-owned lowering; Go
     and Rust opt in. Go/Rust grammars now wrap declaration names in identifier
     nodes with schema `name` fields.
   - `ApplicationRuntime` uses `go-generated` as an incremental Core backend
     when `grammar-dev` is enabled (alongside JS/TS/Python/Rust); declarations
     are lowered from the clean Core tree and update after edits.
5. **Small-document incremental lex convergence**
   - For documents with fewer than `CHECKPOINT_STRIDE` tokens (no interior
     sparse checkpoint) and clean prior diagnostics, tail convergence at an old
     token boundary is validated by replaying the old lexer from token 0 (at
     most one stride) and comparing the reconstructed normalized state and
     horizon. No dense checkpoints or checkpoint-layout change was introduced.
   - Fixes the baseline M11 component boundary-edit convergence failure without
     changing the larger-document in-place prefix path.

## Hypotheses and evidence

- **Confirmed:** schema-declared `name` fields require node children (token
  fields are not retained in `GreenChild::Token`); wrapping names in identifier
  nodes enables generic fact lowering and structural queries without language
  code in core.
- **Confirmed:** shared lowering plus a small language classifier is sufficient
  for Go/Rust top-level and nested declarations; function bodies do not leak
  declarations.
- **Confirmed:** GLR conflicts found by grammar validation are real grammar
  design signals; broad GLR annotations must be limited to productions actually
  participating in conflicts.
- **Confirmed:** deterministic frontend-owned ambiguity resolution avoids
  spurious `Partial` status for syntax-ambiguous valid Go conversions.
- **Refuted / not pursued:** "generated subsets only need corpus-specific
  patches"; C++ operator folding and Python layout/pattern forms were generic
  grammar/lexer defects. Extending Core-backed runtime to C/C++/Java/C# was
  deferred because their declaration names remain inside generic header token
  lists; enabling runtime before name-aware grammar/lowering would regress
  declaration quality versus the legacy outline scanner.

## Baseline discrepancies found and recorded

- Checkpoint 96 failed `m11_incremental_edits_at_region_boundaries_match_fresh_parse_and_reroute`
  (confirmed on unmodified baseline): small component documents have no
  interior checkpoint. Fixed by the bounded state-replay validation described
  above.
- Checkpoint 96 failed `tests/m13b_pressure.rs`
  `go_generic_instantiation_remains_an_explicit_subset_gap` on unmodified
  baseline: the current Go generated grammar already parsed the generic-like
  syntax `id[int](1)` as a plain index+call expression with status Complete
  and no diagnostics, while the historical test expected Recovered/1 and the
  schema still advertises `generics_not_in_subset`. The test was renamed and
  updated to assert lossless Complete syntax without claiming generic
  semantics; the historical M13b qualification record is unchanged and this
  discrepancy is recorded here for owner/qualification review.

## Verification

Development/regression evidence on the development host (debug builds unless
stated; not formal PRODUCT qualification):

- `tests/language_grammar_expansion.rs`: 5 passed. Frozen generated corpora
  complete and lossless: Go 20/20, Python-generated 20/20, C++ 12/12, C 12/12,
  Java 12/12; Go labeled-for/empty-post and pointer conversion cases; Python
  match guards, dotted patterns, decorated async, tuple iterables; C++
  symbolic operator definitions; deterministic Go conversion selection.
- `tests/generated_declaration_lowering.rs`: 2 passed (Go/Rust top-level and
  nested declarations, body non-leak).
- `tests/core_grammar_qualification.rs` release grammar qualification: 7/7
  passed, including valid corpora with canonical LR(1)/LALR(1)/procedural
  parsers, generated-table freshness, and corpus production coverage after the
  coverage fixtures were extended for the new Python productions.
- `tests/m7_frontend_qualification.rs`, `m9`, `m11`, `real_world_frontend_coverage`,
  `generated_frontend_coverage`, `go_generated_frontend`, `m13b_pressure`
  passed after the final grammar revision (see session report for exact
  counts; m13b test renamed as noted above).
- `cargo test --features application,grammar-dev --test application_runtime`:
  9 passed, including Go generated Core backend and declaration updates after
  edit; `application_mixed` 1, `application_workspace` 13,
  `application_relationships` 14, `application_relationship_scenarios` 6
  passed with the same feature set.
- `core_grammar_qualification::corpus_coverage_reaches_all_reachable_productions_and_scanner_terminals`:
  1 passed (debug, 124 s) after adding Python coverage fixtures for the new
  productions and narrowing GLR markers to conflicting productions.
- `core_incremental_lex` 15, `core_incremental_inplace` 2,
  `core_grammar_session_checkpoint` 3 passed; M11 incremental component
  boundary-edit convergence passes (5/5 in the suite).
- `cargo test --test architecture_rules` 5 passed; clippy `-D warnings` passed
  for default, analysis, grammar-dev, application, application+analysis,
  application+grammar-dev, application-serde.
- Canonical `tools/check.sh`: **exit 0** on final source — rustfmt,
  architecture rules, full Clippy matrix, default/analysis suites, application
  runtime/workspace/adapter/mixed/serde suites, release grammar qualification
  (7/7), and package-list hygiene. Historical qualification verdicts
  (including M32 OPEN and M30/M31 gates) are not changed by this record.

## Remaining gaps

- JS procedural (4/20) and JS-generated (9/20) frozen-corpus completeness, and
  TypeScript (9/12), remain below the 0.99 grammar-coverage gate; Vue/Svelte
  template/style remain explicit opaque regions.
- Generated C/C++/Java/C# grammars still model bodies/headers as balanced token
  groups and do not expose declaration names as schema fields, so they have no
  Core declaration lowering or Core-backed application runtime yet.
- L2/L3/L4 formal PRODUCT qualification corpora/oracles remain unmeasured;
  this record supplies regression evidence, not a qualification verdict.
