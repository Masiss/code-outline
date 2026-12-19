> **Historical experiment report (archived reference).** This file documents the
> independent frontend study at its original date; status/working-tree wording
> is historical. See [../README.md](../README.md) and [docs/EVIDENCE.md](../../docs/EVIDENCE.md)
> for the current classification.

# Independent Language-Frontend Readiness Experiment — Sprig

Status: completed (Phase 12 E6 onboarding dry run).
Scope: `/home/masis/src/code-outline/experiments/independent_frontend/` only.
No core, `src/`, `tests/`, `docs/`, `Cargo.toml` (root), or existing repository files were
modified by this experiment. Core was read and invoked through its public path dependency.
Note: other workers were concurrently refactoring core during this session; the validation
commands below were rerun against the core tree at 2026-12-17 02:57 UTC and passed.

## 1. Verdict

**Usable as an independent onboarding dry run; no core patch is required to build, test,
or run this full-syntax frontend through the public contracts.**

What works via existing public contracts only:

- `LanguageSpec` declaration + `validate_spec`, including deliberate validation failure.
- `Frontend` trait implementation (lexer, top-level item parsing, event stream, plan support,
  incremental lexer checkpoints, and top-level reuse boundary guard).
- `FrontendRegistry` owned registration/lookup without mutating the global `Engine` facade.
- One-shot `parse` (`ParsePlan::FullSyntax`) with complete/recovered statuses.
- `IncrementalSession` open/apply_edit/snapshot/query, incremental lexing, top-level item
  reuse, fallback behavior, and stale-snapshot isolation.
- Lossless green tree, UTF-8 byte spans, deterministic `structural_dump`, walk/cursor/
  `query`/`find_nodes` traversal.
- Typed failure behavior: unsupported plans, `max_source_bytes`, and all resource limits
  tested (`max_steps`, `max_tokens`, `max_depth`, `max_nodes`, `max_inspected_bytes`,
  `max_recovery_attempts`, `max_diagnostics`).
- `grammar-dev` public APIs: `parse_grammar`, both LR table algorithms, `parse_lr`,
  `CompactTable` round-trip, `validate_generated_table`/coverage, and a grammar fixture
  checked against the procedural parser.

This is **not** a production-qualified language claim. It is a small language subset with
no selective projection, no syntax-facts projection, no statement-level incremental reuse
(blocked by a public API gap — see `CORE_CHANGE_REQUESTS.md`), and no oracle qualification
against a real compiler/reference parser. Five core contract/defect items were discovered
and documented in `CORE_CHANGE_REQUESTS.md`; none required a core edit to complete this
frontend (workarounds are isolated in `src/parser.rs` and `examples/contract_probes.rs`).

## 2. Crate and feature configuration

`Cargo.toml`:

```toml
[package]
name = "sprig-frontend"
version = "0.1.0"
edition = "2024"
rust-version = "1.98"
publish = false

[dependencies]
# `engine` is unconditional. `grammar-dev` is needed only by tests/grammar.rs
# for the declarative grammar/LR qualification checks; neither the legacy
# `outline` nor `analysis` feature is required by this frontend.
code-outline = { path = "../..", default-features = false, features = ["grammar-dev"] }
```

Exact features: `default-features = false`, feature `grammar-dev` only.
Justification: `code_outline::engine` is unconditional in `src/lib.rs`; `grammar-dev` is the
only gated module used (`engine::grammar` in `tests/grammar.rs`). Legacy `outline` and
`analysis` are not needed. The standalone target is `experiments/independent_frontend/target/`;
no root build artifacts are written.

## 3. Sprig frontend implemented

- `sprig.gr`: declarative grammar (module items, bindings `let IDENT = sum;`, functions
  `fn IDENT(parameter) block`, `return`, `if`, left-recursive sum/product precedence, atoms).
- `src/spec.rs`: language-local node/token/field IDs, `LanguageSpec` with capabilities
  (`full_syntax`, `incremental`, `queries`, `recovery`; surface/outline/facts false),
  `unsupported` declarations, and `SPEC` static.
- `src/lexer.rs`: lossless UTF-8 scanner (identifiers with `_`/Unicode alphanumeric/alphabetic,
  ASCII decimal numbers, `#` line comments, whitespace trivia, punctuation/keywords, lexical
  error tokens) implementing `IncrementalLexer` with restartable empty-state checkpoints,
  trimmed maximal-munch horizons, and a `u32`-overflow guard.
- `src/parser.rs`: event-buffer parser over `TokenCursor` for top-level items; flat
  operator-chain SUM/PRODUCT nodes (no recursion per operator); grouping/blocks recurse;
  missing-token and unexpected-token recovery; ERROR/MISSING leaves; recovered item roots are
  flagged `RECOVERED`; budget checks on nodes/tokens/steps/recovery-attempts.
- `src/lib.rs`: `Frontend` implementation wiring `tokenize`, `tokenize_document`,
  `lex_incremental`, `reuse_boundary_safe` (clean function/binding boundaries), and
  `parse_top_item`; static `SPRIG` frontend for `&'static dyn Frontend` registration.

Language coverage is intentionally small; statement-level incremental reuse is not claimed
because `ReuseCandidates::take` is `pub(crate)` (CR-3). Top-level item reuse works through
the core driver and is asserted in `tests/incremental.rs`.

## 4. Conformance / qualification evidence

All commands below were run from `/home/masis/src/code-outline/experiments/independent_frontend`
unless noted. Results recorded from actual runs.

### 4.1 Experiment test suite

Command:

```sh
cargo test --offline
```

Result: **13 passed, 0 failed** (plus 0 lib tests and 0 doc-tests).

- `tests/conformance.rs` (9 passed):
  - `spec_and_owned_registry_validate_and_dispatch` — `validate_spec(&SPEC)` ok; invalid
    spec (root==error kind) rejected; owned `FrontendRegistry::builtins()` register/find,
    duplicate register rejected, sorted IDs; dispatch through found frontend returns
    `language_id == "sprig"` and `Complete`.
  - `owned_registration_does_not_change_the_global_facade` — custom registration does not
    leak into `Engine::parse`; unknown language error preserved.
  - `lossless_tokens_and_utf8_spans_match_the_original_lexer` — empty, comment-only CRLF with
    emoji, and Unicode identifiers (`αύξηση`, `数`) produce lossless validated tokens, exact
    leaves matching lexer tokens/flags, concatenated leaf slices equal source, every walk
    span/diagnostic span is valid UTF-8 boundary (`validate_span`), schema valid.
  - `recovery_preserves_errors_and_reaches_the_next_function` — lexical error (`💥`) span
    exact, missing-token empty span + `MISSING` leaf, two FUNCTION nodes captured, second
    reaches valid `fn next() { return 5; }`, status `Recovered`.
  - `query_and_walk_show_names_and_multiplication_precedence` — field-constrained `NAME`
    query returns `coût`, `f`; product walk yields `1`, `2 * 3` (left-assoc) and `量`.
  - `cursor_traversal_and_find_helpers_agree_with_walk` — `Cursor` DFS `(depth, kind, field,
    span)` equals `walk()` node sequence; `find_nodes(FUNCTION)` span exact; declared-name
    fields verified through cursor/walk.
  - `structural_dumps_and_diagnostics_are_deterministic` — repeated parses equal in
    `structural_dump`, diagnostics, status, work; `2+3` vs `2*3` dumps differ.
  - `unsupported_plans_and_source_limits_fail_explicitly` — `Surface`/`Outline` return
    `EngineError::UnsupportedPlan`; source over `max_source_bytes` returns `SourceTooLarge`.
  - `resource_exhaustion_is_typed_and_preserves_the_remainder` — each of `max_steps`,
    `max_tokens`, `max_depth`, `max_nodes`, `max_inspected_bytes`,
    `max_recovery_attempts` yields `ParseStatus::ResourceExceeded(reason)` while tree stays
    lossless/schema-valid; `max_diagnostics: 1` yields 1 returned diagnostic and 1 suppressed.
- `tests/grammar.rs` (1 passed):
  - `both_lr_tables_cover_all_rules_and_agree_with_the_procedural_parser` — `parse_grammar`
    on `sprig.gr`; `version == SPEC.grammar_schema_version`; Canonical LR(1) and LALR(1)
    tables conflict-free; `CompactTable` round-trip preserves actions/gotos; `parse_lr`
    complete iff fixture valid and agrees with procedural frontend status; all reachable
    productions and declared terminals exercised; `validate_generated_table` returns no
    errors.
- `tests/incremental.rs` (3 passed):
  - `sequential_edits_reuse_unaffected_items_and_recover_without_fallback` — 10 sequential
    edits (unicode, syntax error/recovery, comments, deletion/insertion); every step
    incremental == fresh (structural dump, status, diagnostics, opaque regions, source map,
    query); first edit converges lexically, `bytes_lexed < source.len()`, `reused_nodes > 0`,
    `reused_tokens > 0`; no fallback; initial snapshot remains unchanged.
  - `invalid_utf8_edit_does_not_change_the_session` — mid-char edit rejected with
    `EngineError::InvalidEdit(SourceError::NotCharBoundary)`; revision/source/tree unchanged.
  - `boundary_edits_match_fresh_tokens_diagnostics_and_trees` — for every char boundary in a
    mixed unicode/comment/error source, edits (insert δ/#/\n/💡, delete char) match fresh
    incremental lex tokens/diagnostics and fresh parse trees with no fallback.

### 4.2 Contract probe example

Command:

```sh
cargo run --offline --quiet --example contract_probes
```

Observed output (probes document boundary behavior; not baked into assertions):

```text
one-shot: SourceTooLarge, lexer calls=1
session: SourceTooLarge, lexer calls=1
unsupported plan: UnsupportedPlan("surface_syntax"), lexer calls=1
find_field_nodes(DECLARED_NAME)=0
cursor: Recovered, returned=0, stored=1, suppressed=1
Sprig: Recovered, returned=1, stored=1, suppressed=0
```

Interpretation: tokenization runs before plan/size rejection (CR-2); `find_field_nodes`
returns empty despite existing declared-name nodes (CR-4); using the stock cursor diagnostic
path loses the only allowed diagnostic due to double slot charging, while Sprig's direct
event diagnostic path returns 1 (CR-1).

### 4.3 Core qualification tooling check

Run core's existing grammar-qualification suite using a isolated target directory inside the
experiment (no root build artifacts, `--locked` prevents root lockfile changes):

```sh
cd /home/masis/src/code-outline
CARGO_TARGET_DIR="$PWD/experiments/independent_frontend/target/core-qual" \
  cargo test --locked --offline --features grammar-dev --test core_grammar_qualification
```

Result: **7 passed, 0 failed** (`glr_reports_explicit_ambiguity_and_branch_cap`,
`malformed_corpora_are_rejected_or_recovered_never_silently_complete`,
`checked_in_generated_tables_are_fresh_and_roundtrip`,
`corpus_coverage_reaches_all_reachable_productions_and_scanner_terminals`,
`grammar_sources_are_deterministic_and_emit_stable_tables`,
`valid_corpora_parse_completely_with_both_lr_tables_and_procedural_parser`,
`model_and_pathological_grammars_build_as_designed`).

The Sprig grammar itself is additionally checked through the same public qualification APIs
in `tests/grammar.rs` (see above).

### 4.4 Style/static checks

```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
```

Result: both passed with no diagnostics.

## 5. Discovered friction

Detailed proposals/evidence are in `CORE_CHANGE_REQUESTS.md`.

1. **CR-1 (defect, medium)** — `TokenCursor::emit_diagnostic` charges
   `budget.diagnostic_slot()`, then the module driver charges the same returned
   `ItemParse.diagnostics` again. With `max_diagnostics: 1`, diagnostics silently disappear
   and suppression is double-counted. Workaround: Sprig calls `EventBuffer::diagnostic`
   directly and leaves slot charging to the driver.
2. **CR-2 (order defect, medium-low)** — one-shot `parse` and `IncrementalSession::open`
   tokenize/validate tokens before checking unsupported plan or source-size limits
   (`max_source_bytes`, 4 GiB). Probe confirms lexer calls for rejected requests; for a
   >4 GiB source the infallible `tokenize` cannot encode spans, likely yielding
   `InvalidTokenStream` instead of `SourceTooLarge` (code inspection; >4 GiB not allocated).
3. **CR-3 (public contract gap, medium)** — `ReuseCandidates::take` is `pub(crate)`, so
   external frontends cannot consume statement reuse candidates passed via
   `Frontend::parse_top_item_with_reuse`. Statement reuse is implementable only inside core;
   Sprig uses top-level driver-owned reuse only.
4. **CR-4 (defect, medium)** — `query::find_field_nodes` stops at the first non-node item in
   `Walk` (tokens), returning `[]` for normal trees. The cursor test initially failed with
   `left: [], right: ["x", "f"]`; the probe demonstrates `find_field_nodes = 0`. Workaround:
   use `query`/`walk`/`find_nodes`.
5. **CR-5 (onboarding footgun, low-medium)** — the driver combines `ItemParse.status` into
   the module root but does not stamp recovered/partial flags on the item node. Reuse safety
   checks only item node flags; external frontends must manually set `NodeFlags::RECOVERED`
   (as Sprig does) or risk reusing malformed items.

Non-blocking observations:

- `grammar-dev` is a dev-only feature with no generated link between grammar terminals and
  `LanguageSpec` token IDs; `sprig.gr` and `src/spec.rs` are kept consistent manually and
  drift is checked by fixtures in `tests/grammar.rs`.
- `Engine` intentionally cannot register external frontends without core edits; public
  `parse`, `IncrementalSession`, and `FrontendRegistry` provide the working extension path.
- `LanguageSpec`/`validate_schema` do not declare per-node field cardinality/allowed-parent
  schema, so field usage correctness is validated by tests rather than schema.

## 6. Reproduction checklist

```sh
cd /home/masis/src/code-outline/experiments/independent_frontend
cargo test --offline
cargo run --offline --quiet --example contract_probes
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cd /home/masis/src/code-outline
CARGO_TARGET_DIR="$PWD/experiments/independent_frontend/target/core-qual" \
  cargo test --locked --offline --features grammar-dev --test core_grammar_qualification
```

## 7. Maturity verdict

- **Independent full-syntax + top-level incremental frontend: qualified for the toy
  onboarding experiment.** No core source edits were made; all required contracts worked
  through public APIs, and conformance coverage includes spec/schema, lossless UTF-8 trees,
  complete/recovered statuses, deterministic dumps, incremental-vs-fresh equivalence,
  query/traversal, failure/budget behavior, and grammar-dev qualification.
- **Full E6 onboarding contract: not yet complete.** Statement-level incremental reuse is
  blocked by CR-3; several public helper paths have defects (CR-1, CR-2, CR-4) and one
  frontend-safety footgun (CR-5); manifest/codegen integration, normalized CST field schema,
  and real-language oracle qualification remain outside this experiment.
- **Recommended order if pursued:** fix CR-1/CR-4 (small driver/query defects), CR-2
  (pre-lex validation), CR-3 (publish reuse consumption), then add normalized field schema
  and grammar-to-spec generated metadata before onboarding real languages.

## Post-fix revalidation (core working tree, 2026-12-17 later)

After the core fixes for CR-1..CR-5, the standalone crate was re-run unchanged:
`cargo test --offline` passed **13/13** tests, and `contract_probes` now shows
zero lexer calls for pre-lex rejections, `find_field_nodes=1` for the recovered
field node, single diagnostic-slot charging for both the cursor helper and
Sprig, and matching stored/suppressed counts. No core change was required inside
the experiment crate.
