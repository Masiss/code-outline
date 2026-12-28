# Repository Guidelines

## Canonical documentation (four sources only)

Use exactly these four living sources for guidance; every fact has one owner:

| Source | Owns | Does not own |
|---|---|---|
| [PRODUCT.md](PRODUCT.md) | Product goals, users, scope, capabilities, quality/product gates, pending boundaries | Implementation, module details, commands |
| [DESIGN.md](DESIGN.md) | Product-facing behavior, input/output, interfaces, interaction and UX | Module ownership, build commands, gates |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Actual architecture, owner-approved technical directions/vision, modules, ownership, data flow, dependency boundaries, technical contracts/invariants | Product goals/gates, execution checklists |
| [AGENTS.md](AGENTS.md) | Execution rules, research process, build/test commands, qualification process, navigation | Product goals, architecture rationale |

All other files under `docs/` are **records, not parallel guidance**:
[QUALIFICATION.md](docs/QUALIFICATION.md) (historical verification ledger),
[EVIDENCE.md](docs/EVIDENCE.md) (source/report/receipt register),
[DECISIONS.md](docs/DECISIONS.md) (accepted ADR rationales),
[EXPERIMENTS.md](docs/EXPERIMENTS.md) (rejected/uncertain trials),
[ROADMAP.md](docs/ROADMAP.md) (backlog/history),
[PERFORMANCE-METHODOLOGY.md](docs/PERFORMANCE-METHODOLOGY.md) (measurement
protocol), [CHANGELOG.md](docs/CHANGELOG.md), dated milestone scopes/reports,
and frozen `docs/archive/` reports. `README.md` and `docs/README.md` are entry
maps only. Historical files are not edited to match current source; record new
results by adding to the owning record and linking it.

When sources conflict, stop and surface the conflict to the owner rather than
picking the convenient document, lowering a gate, or rewriting history.
Do not open a new milestone, change product goals/scope, or promote
unqualified/experimental capability without owner direction. Implementation
audits and proposed decisions go in a dated record (see
[docs/PRODUCT-0.1-GAP-MATRIX.md](docs/PRODUCT-0.1-GAP-MATRIX.md)).

## Project structure

`code-outline` is a Rust 2024 library (Rust 1.98+); see
[ARCHITECTURE.md](ARCHITECTURE.md) for the full module map and contracts.

- Legacy range-only outline API (`parse_outline`, `src/outline.rs`, legacy
  language modules under `src/{c,cpp,csharp,go,java,python}/`, `src/rust.rs`,
  `src/frontends/js_ts/outline/`, `src/component/`): default `outline` feature.
- Core engine (`src/engine/`): lossless lexing, immutable `CoreTree`, schema/
  request/plan, queries/facts, incremental sessions, recovery, projection,
  registry, procedural JS/TS/Python frontends, mixed regions, opt-in grammar
  tooling. Shared JS/TS scanner: `src/engine/js_lex/` (legacy
  `src/frontends/js_ts/lex/engine.rs` re-exports it). Generated frontends/tables
  are `grammar-dev` only.
- Analysis (`src/analysis/`, `src/unified.rs`): `analysis` feature (implies
  `outline`, adds optional Serde). Default must stay Serde-free; `serde_json` is
  dev-only.
- Application (`src/application/`): `application` implies `outline`;
  `application-serde` separately enables serialized DTOs. Revisioned lifecycle,
  bounded explicit-registration workspace/relationship indexes, deltas and
  conservative live checks.
- Pi integration lives under `integrations/pi/` and `integrations/pi-helper/`;
  it must not add a Pi dependency to the library or change defaults.

## Build and verification commands

Run from repository root. Report any command not run and why; report ignored/
env-gated tests explicitly as not run.

- `cargo build` — default (`outline`) build.
- `cargo check --no-default-features` — featureless leaf build.
- `cargo test` — legacy outline + always-on core engine tests.
- `cargo test --features analysis` — analysis, deep grammar, unified profiles.
- `cargo test --features grammar-dev -- --test-threads=1` — full grammar-dev
  suite (generated frontends, recovered/checkpoint, qualification); use serial
  tests for grammar-dev or shared session/native resources.
- `cargo test --features grammar-dev --test core_grammar_qualification -- --test-threads=1`
  — grammar/E1 qualification smoke matrix.
- `cargo test --features application` — application runtime/workspace/
  relationship/check suites; combine with `analysis`/`grammar-dev`/`serde` where
  touched.
- `tools/check-quick.sh` / `tools/check.sh --quick` — fast research-iteration
  gate: rustfmt, architecture rules, default Clippy plus Clippy for the selected
  features (`--features`, default `application`), and focused tests via
  `cargo nextest run` (`--lib` plus existing application-focused integration
  targets, or explicit `--test <target>` selections). Not a substitute for the
  full canonical gate.
- `tools/check.sh` — canonical gate: rustfmt, architecture rules, Clippy
  `-D warnings` in default/analysis/grammar-dev/application/application+analysis/
  application+grammar-dev/application-serde, default/analysis tests, application
  runtime/workspace/adapter/mixed/serde suites, grammar-dev frontend/declaration
  conformance suites, application+grammar-dev Core runtime and vertical-role conformance suites,
  grammar qualification (release profile) and package-list hygiene. Required
  before reporting completion for production code changes.
- Clippy matrix (all `-D warnings`): default, `--features analysis`,
  `--features grammar-dev`, `--features application`,
  `--features application,analysis`, `--features application,grammar-dev`,
  `--features application-serde`; plus `cargo fmt --check`.
- Documentation-only changes require link/reference/ownership consistency
  checks and `git diff --check`; runtime suites need not be rerun unless code/
  tests/feature defaults changed. Do not claim a gate PASS from a docs-only change.

Core/architecture guardrails enforced by `tests/architecture_rules.rs` and
`tools/check.sh` (see [ARCHITECTURE.md](ARCHITECTURE.md) §4): no `unsafe` in
library source; production `.rs` files ≤800 lines, >600 require reviewed
allowlist entry (only `@generated` `src/engine/grammar/generated_tables.rs`
exempt); engine must not import legacy `analysis`/`frontends`/`component`/
`lexer`/`outline` or `application`; legacy frontends must not import `analysis`;
`src/outline.rs` is a leaf; generated tables never hand-edited; package list
excludes `.cache/` and stale `frontends/**`. Do not weaken these guardrails.

## Coding style and testing

Four-space indentation, `snake_case` modules/functions, `UpperCamelCase` types/
variants, `SCREAMING_SNAKE_CASE` constants; format with `cargo fmt`. Split files
by responsibility, not mechanical line count. Preserve immutable-tree, schema,
request/plan, budget/accounting, projection, lossless, fallback and revision
contracts.

Use Rust's built-in `#[test]` harness. Parser regressions go beside the
implementation; reusable inputs in `tests/fixtures/`; real-world coverage and
explicit gap fixtures in `tests/fixtures/real_world/`. Name tests for verified
behavior. For syntax changes assert complete/recovered status, expected
diagnostics, schema validity, lossless yield and token inventory where
applicable; range changes verify UTF-8 boundaries and selected source text;
recovery changes include malformed input and later-declaration reachability;
incremental/checkpoint changes verify structural equality with fresh parsing and
inspect `WorkCounters`/fallback reasons; generated frontend/grammar changes run
freshness/round-trip tests and regenerate via `grammar_codegen` (never hand-edit
`generated_tables.rs`). Independent frontend conformance reference:
`experiments/independent_frontend/` (frozen assets, not a production dependency).

## Research process and qualification contract

PRODUCT.md owns gates and capability lifecycle; ARCHITECTURE.md owns the
owner-approved technical directions and invariants T1–T10; this section owns
process:

- **Problem-driven, system-wide research.** Investigate globally, identify root
  causes, evaluate alternatives across layers and simplify continuously.
  Research may challenge existing algorithms, representations, ownership, module
  boundaries and core architecture; prefer the simplest sufficient solution and
  do not retain local optimizations that introduce systemic debt. Do not
  prescribe or prematurely freeze solutions before investigation. **Gates
  verify results; they do not determine implementation strategy or terminate
  valuable research merely because a target is reached.**
- **Research freedom and consolidation.** Use long-lived research branches for
  exploration; experimental freedom is expected, followed by deliberate
  consolidation. Do not accumulate experimental backends in production; keep
  experimental code hidden/feature-gated and remove or integrate it deliberately.
  Evidence-based architectural decisions (representations, algorithms,
  ownership, module boundaries, core architecture) require a recorded rationale
  (ADR/dated record). Preserve ARCHITECTURE invariants T1–T10 and technical
  contracts while exploring alternatives.
- **Resource/workload discipline.** Expose and understand actual resource costs
  during research before optimizing or establishing production protection;
  retain emergency safety limits. Prefer algorithmic efficiency; use selective
  parallelism only when measured benefits justify it. Default to **one heavy
  Rust build/test/benchmark workload at a time** to avoid distorting timings and
  contending for host resources.
- **Owner direction and qualification:** owner sets product goals, acceptance
  targets, scope and limits. Agent researches problem-driven across layers,
  selects experiments/hypotheses, and may set experiment-level gates, but must
  not change product/milestone gates. Formal qualification remains needed for
  release/capability claims; research is not a gate-closure checklist.
- Before formal qualification freeze scope, baseline, corpus/workloads, oracle,
  denominator, sample size, measurement method, environment and exception
  handling. Qualification sets are independent of development sets. Report
  per-language/per-capability/per-workload; never use aggregate to mask a failed
  gate. Preserve evidence sufficient for re-verification. Research may open
  parallel investigations across layers, but formal qualification uses a
  frozen, reproducible contract and does not rewrite historical verdicts.
- Track gates separately: **PASS** only with evidence matching the contract;
  **OPEN/FAIL** when unmet; **NOT MEASURED** when no contract-valid evidence exists.
  No PASS from improvement alone, empty output, or absent samples. Milestones
  are COMPLETE only when mandatory assigned gates pass; otherwise PARTIAL with
  explicit blocker/gap. Stretch targets remain direction without changing scope;
  research priorities are driven by problems/evidence rather than a gate-closure
  checklist, and gates do not terminate valuable research merely because a
  target is reached.
- Do not rewrite historical receipts, scopes or frozen archived reports to match
  a change. Add new evidence/decisions and link the old record. Raw receipts
  remain ignored under `.cache/` and are cited in `docs/EVIDENCE.md`; only
  reports/hashes/manifests/source checkpoints recorded there belong in docs.
  Measurement rules (host capture, matched workloads, reporting caveats) follow
  `docs/PERFORMANCE-METHODOLOGY.md` and must be applied when measuring; that
  file is a protocol record, not a product gate source.

## Completion and commits

Before reporting completion: run the relevant verification above (normally
`tools/check.sh`; state exactly what could not run and why), review `git diff`
for unrelated changes/generated noise, verify docs/links/ownership if docs
changed, and report unresolved gates/limitations honestly. Follow short
imperative commit subjects (e.g. `docs: reconcile canonical project knowledge`);
in the description identify affected languages/features and default/analysis/
grammar-dev results where relevant; for output changes include minimal input and
before/after ranges/diagnostics/structural tree. Do not merge, push or publish
unless explicitly authorized by the owner (this audit's instruction authorizes
commit/push for the verified documentation result only).
