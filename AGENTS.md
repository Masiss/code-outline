# Repository Guidelines

## Project Structure

`code-outline` is a Rust 2024 library with two layers:

- Legacy range-only outline API (`parse_outline`, `src/outline.rs` value types, legacy language modules such as `src/python/`, `src/rust.rs`, `src/frontends/js_ts/outline/`, and `src/component/`) gated by the default `outline` feature.
- Phase 12 lossless core engine under `src/engine/` (schema, lexing, incremental lexing, events, persistent tree, query, frontend driver/session/registry, built-in JS/TS/Python frontends, opt-in `grammar-dev` grammar tooling). The shared dependency-free JS/TS scanner is `src/engine/js_lex/`; `src/frontends/js_ts/lex/engine.rs` is a compatibility re-export.

The analysis fact engine, deep JS/TS fact grammar (`src/analysis/js_deep/`), and unified profiles live behind the `analysis` feature (which implies `outline`). The default `outline` build must stay independent of Serde; `serde_json` is dev-only.

Read `docs/ARCHITECTURE.md` for module ownership and allowed dependency edges, and `docs/DEVELOPER-GUIDE.md` for frontend onboarding, debugging, benchmarking, and qualification workflows. Normative core rules are in `docs/CORE-CONTRACTS.md`; measurement protocol is `docs/CORE-PERF-METHODOLOGY-20261217.md`.

## Build and Development

Use Rust 1.98 or later. Run these commands from the repository root.

- `cargo build` builds with default (`outline`) features.
- `cargo check --no-default-features` verifies the engine/frontend leaves compile without legacy outline.
- `cargo test` exercises legacy outline plus always-on core engine tests.
- `cargo test --features analysis` also runs analysis, deep grammar, and unified profile suites.
- `cargo test --features grammar-dev --test core_grammar_qualification -- --test-threads=1` runs grammar-dev/E1 qualification.
- `tools/check.sh` runs formatting, architecture rules, Clippy `-D warnings` in default/analysis/grammar-dev, test suites, and package-list hygiene.

Core/architecture rules enforced by `tests/architecture_rules.rs`: library source must contain no `unsafe`; production `.rs` files have a hard 800-line limit (only `@generated` `src/engine/grammar/generated_tables.rs` exempt) and files >600 lines require an explicit reviewed allowlist entry; engine code must not import legacy `analysis`/`frontends`/`component`/`lexer`/`outline`; frontends must not import `analysis`; `src/outline.rs` is a leaf types module.

## Coding Style

Use four-space indentation, `snake_case` for modules and functions, `UpperCamelCase` for types and variants, and `SCREAMING_SNAKE_CASE` for constants. Format with `cargo fmt`. Treat Clippy warnings as errors in default, analysis, and grammar-dev configurations:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features analysis -- -D warnings
cargo clippy --all-targets --features grammar-dev -- -D warnings
```

Split files by responsibility rather than mechanical line count. Do not weaken architecture tests, qualification gates, or benchmark thresholds to land a change.

## Testing Guidelines

Use Rust’s built-in `#[test]` harness. Place parser regressions beside the implementation and reusable inputs in `tests/fixtures/`. Name tests for the behavior they verify, such as `imports_exports_and_references_resolve`. Core contract/incremental/recovery/qualification suites live in `tests/core_*.rs`; independent frontend conformance reference is `experiments/independent_frontend/`. Run tests serially (`--test-threads=1`) when a suite touches shared session/native resources.

For range changes, assert that byte offsets fall on UTF-8 boundaries and select the expected source text. For recovery fixes, include malformed input and check that parsing still reaches the next valid declaration and remains lossless. For incremental changes, verify structural equality with fresh parsing and inspect `WorkCounters`/fallback reasons. Report ignored or env-gated tests explicitly as not run.

## Commits and Pull Requests

Follow the short, imperative subjects used in Git history, such as `Add 2026-12-16 integration handoff`. In the PR description, identify affected languages/features and report results for default, analysis, and grammar-dev configurations where relevant. For output changes, include a minimal input and show declaration ranges or diagnostics/structural tree before and after. Do not merge/push/publish unless explicitly authorized.
