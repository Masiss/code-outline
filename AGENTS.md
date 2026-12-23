# Repository Guidelines

## Project Structure

`code-outline` is a Rust 2024 library (Rust 1.98+) with distinct default, analysis, and optional application layers:

- Legacy range-only outline API (`parse_outline`, `src/outline.rs` value types, legacy language modules such as `src/python/`, `src/rust.rs`, `src/frontends/js_ts/outline/`, and `src/component/`) gated by the default `outline` feature.
- Stabilized core engine under `src/engine/` (schema, lossless lexing, incremental lexing, events, persistent `CoreTree`, query/facts, document/session orchestration, recovery, projection, registry, procedural JS/TS/Python frontends, and opt-in grammar tooling). The shared dependency-free JS/TS scanner is `src/engine/js_lex/`; `src/frontends/js_ts/lex/engine.rs` is a compatibility re-export. Generated JS/Python frontends and grammar tables are opt-in under `grammar-dev`.

The analysis fact engine, deep JS/TS fact grammar (`src/analysis/js_deep/`), and unified profiles live behind the `analysis` feature (which implies `outline`). The opt-in application adapter (`src/application/`) adds revisioned document lifecycle, bounded explicit-registration workspace candidates, and edit feedback; `application` implies `outline`, while `application-serde` separately enables serialized application DTOs. The default `outline` build must stay independent of Serde; `serde_json` is dev-only; `serde` is optional for `analysis` or `application-serde`.

Normative contracts are in `docs/CORE-CONTRACTS.md`; living architecture and allowed dependency edges are in `docs/ARCHITECTURE.md`; workflows are in `docs/DEVELOPER-GUIDE.md`; verification state/commands are in `docs/QUALIFICATION.md`; measurement rules are in `docs/PERFORMANCE-METHODOLOGY.md`; backlog is in `docs/ROADMAP.md`. Dated reports under `docs/archive/` are historical evidence, not current state.

## Build and Development

Run from the repository root.

- `cargo build` builds default (`outline`) features.
- `cargo check --no-default-features` verifies the featureless leaf build.
- `cargo test` runs legacy outline plus always-on core engine tests.
- `cargo test --features analysis` also runs analysis, deep grammar, and unified profile suites.
- `cargo test --features grammar-dev -- --test-threads=1` runs the complete grammar-dev suite, including generated frontend, recovered/checkpoint, and qualification tests.
- `cargo test --features grammar-dev --test core_grammar_qualification -- --test-threads=1` runs the grammar/E1 qualification smoke matrix.
- `tools/check.sh` runs rustfmt, architecture rules, Clippy `-D warnings` in default/analysis/grammar-dev and application/analysis-adapter/mixed/serde combinations, default/analysis tests, application runtime/workspace/adapter suites, grammar qualification, and package-list hygiene.

Core/architecture rules enforced by `tests/architecture_rules.rs`: library source must contain no `unsafe`; production `.rs` files have a hard 800-line limit (only `@generated` `src/engine/grammar/generated_tables.rs` exempt) and files >600 lines require an explicit reviewed allowlist entry; engine code must not import legacy `analysis`/`frontends`/`component`/`lexer`/`outline`; frontends must not import legacy `analysis`; `src/outline.rs` is a leaf types module. Do not weaken these guardrails.

## Coding Style

Use four-space indentation, `snake_case` modules/functions, `UpperCamelCase` types/variants, and `SCREAMING_SNAKE_CASE` constants. Format with `cargo fmt`. Treat Clippy warnings as errors in default, analysis, and grammar-dev configurations:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features analysis -- -D warnings
cargo clippy --all-targets --features grammar-dev -- -D warnings
cargo clippy --all-targets --features application -- -D warnings
cargo clippy --all-targets --features application,analysis -- -D warnings
cargo clippy --all-targets --features application,grammar-dev -- -D warnings
cargo clippy --all-targets --features application-serde -- -D warnings
```

Split files by responsibility rather than mechanical line count. Preserve immutable-tree, schema, request/plan, budget/accounting, projection, lossless, and fallback contracts. Do not change feature defaults, weaken gates, or rewrite historical receipts to match a change.

## Testing Guidelines

Use Rust's built-in `#[test]` harness. Put parser regressions beside the implementation and reusable inputs in `tests/fixtures/`; real-world coverage and explicit gap fixtures live in `tests/fixtures/real_world/`. Name tests for the behavior they verify, such as `real_world_supported_fixtures_keep_complete_lossless_projection_contracts`.

- For syntax changes, assert complete/recovered status, zero or expected diagnostics, schema validity, lossless yield, and token inventory where applicable.
- For range changes, assert byte offsets fall on UTF-8 boundaries and select expected source text.
- For recovery changes, include malformed input and verify lossless coverage and reachability of later declarations.
- For incremental/checkpoint changes, verify structural equality with fresh parsing and inspect `WorkCounters`/fallback reasons.
- For generated frontend or grammar changes, run grammar freshness/round-trip tests and regenerate artifacts with `grammar_codegen`; never hand-edit `src/engine/grammar/generated_tables.rs`.
- Run tests serially (`--test-threads=1`) for full grammar-dev or suites touching shared session/native resources. Report ignored/env-gated tests explicitly as not run.
- Independent frontend conformance reference: `experiments/independent_frontend/` (frozen experiment assets, not a production dependency).

## Documentation and Commits

Use the canonical docs linked from `docs/README.md`; update the owning document rather than appending a parallel report. Raw receipts stay ignored under `.cache/` and are cited in `docs/EVIDENCE.md`; only reports, hashes, manifests, and source checkpoints recorded in evidence belong in documentation. Frozen `docs/archive/` files are not edited.

Follow short imperative commit subjects, such as `docs: reconcile canonical project knowledge`. In the PR/commit description, identify affected languages/features and report results for default, analysis, and grammar-dev configurations where relevant. For output changes, include a minimal input and show declaration ranges or diagnostics/structural tree before and after. Do not merge/push/publish unless explicitly authorized.

## Completion Checks

Before reporting completion: run `tools/check.sh` (or state exactly what could not run and why), review `git diff` for unrelated changes, and report unresolved gates/limitations honestly. Documentation-only changes require link/reference/consistency checks and do not need runtime test reruns unless they also change code.
