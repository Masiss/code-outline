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

## Verification tiers and build resources

Run commands from repository root. Match verification cost to the change; do
not run the entire canonical gate after every small edit, and do not claim a
gate without its evidence.

- **Inner loop:** targeted tests (`cargo test --test <target>` or named tests),
  focused Clippy/`cargo fmt --check`, and concise probes for affected languages.
  Use `tools/check-quick.sh` / `tools/check.sh --quick` when several areas are
  touched. Do not rebuild/regenerate unchanged artifacts.
- **Checkpoint / completion:** `tools/check.sh` is the canonical gate for
  production code changes; it runs rustfmt, architecture rules, the Clippy
  matrix (`-D warnings` across default/analysis/grammar-dev/application,
  application+analysis, application+grammar-dev, application-serde), default/
  analysis tests, application runtime/workspace/adapter/mixed/serde suites,
  grammar-dev frontend/declaration conformance, application+grammar-dev Core/
  vertical-role conformance, release grammar qualification, and package-list
  hygiene. Run it before reporting completion or repository-wide health.
- **Focused required commands** (when not using the full gate): `cargo build`,
  `cargo check --no-default-features`, `cargo test` (legacy outline + core),
  `cargo test --features analysis`, `cargo test --features grammar-dev --
  --test-threads=1`, `cargo test --features grammar-dev --test
  core_grammar_qualification -- --test-threads=1`, and `cargo test --features
  application`; combine touched features as needed. Serialize grammar-dev tests
  that share generated/checkpoint/native resources.
- Documentation-only changes require link/reference/ownership consistency and
  `git diff --check`; do not claim a runtime/Gate PASS from a docs-only change.
- **Build discipline:** run one heavy Rust build/linker/test/benchmark workload
  at a time; batch grammar/source edits and run `grammar_codegen` once, never
  hand-edit `generated_tables.rs`. Keep generated/receipt artifacts under
  ignored `.cache/`; remove only your own temporary files/background jobs.
  Before attributing build/link failures to code, check disk, memory, `/tmp`,
  stale processes, and incremental caches; clean your own stale artifacts and
  retry environment-related failures. Record persistent environment limits.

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

Use Rust's built-in `#[test]` harness. Put parser regressions beside the relevant
implementation/shared machinery; reusable inputs in `tests/fixtures/`;
real-world coverage and explicit gap fixtures in `tests/fixtures/real_world/`.
Name tests for verified behavior. For syntax changes assert complete/recovered
status, expected diagnostics, schema validity, lossless yield and token
inventory where applicable; range changes verify UTF-8 boundaries and selected
source text; recovery changes include malformed input and later-declaration
reachability; incremental/checkpoint changes verify structural equality with
fresh parsing and inspect `WorkCounters`/fallback reasons; generated
frontend/grammar changes run freshness/round-trip tests and regenerate via
`grammar_codegen`. Independent frontend conformance reference:
`experiments/independent_frontend/` (frozen assets, not a production dependency).
Prefer generalized regressions for the root cause over a single-fixture patch.

## Research, autonomy and qualification process

PRODUCT.md owns gates and capability lifecycle; ARCHITECTURE.md owns the
owner-approved technical directions and invariants T1–T10; this section owns
process:

- **System-wide, root-cause reasoning.** Investigate globally and classify
  failures by root cause (grammar ambiguity, lexer/parser state, incremental
  reuse, qualification tooling, environment) before patching. Prefer removing
  accidental complexity—overlapping grammar alternatives, dead branches,
  duplicate materialization—over raising limits or adding fixture-specific
  hacks. Use minimal reproducers, fix shared causes with generalized tests, and
  keep alternatives judged against existing invariants and cost. Gates verify
  results; they do not prescribe implementation strategy or end useful
  simplification.
- **Autonomy and escalation.** Within approved contracts, invariants and
  thresholds, choose technical details, sequences of work, and decisions; record
  rationale in dated records and continue until the goal is complete or a real
  external blocker remains. Do not pause for routine approval or stop after each
  checkpoint. Maintain one concise, evidence-updated development strategy record
  (actual maturity, bottlenecks, leverage order, review triggers); gates confirm
  results and do not prescribe roadmap order. Escalate only contract/source
  conflicts, scope or gate changes, irreversible/high-risk actions, or
  owner-only blockers. Never self-authorize weaker targets, gates, or contracts.
- **Research freedom and consolidation.** Use long-lived research branches for
  exploration, keep experimental code hidden/feature-gated, and consolidate
  deliberately. Evidence-based architectural decisions require a recorded
  rationale (ADR/dated record); preserve all invariants.
- **Qualification independence and evidence.** Before formal qualification,
  freeze scope, baseline, corpus/workloads, oracle, denominator, sample size,
  method, environment, and exception handling. Keep development/validation
  corpora separate from the untouched final holdout; use exposed cases as a
  development stress corpus for iteration, freeze labels/manifests before parser
  execution, and if repairs follow viewing a validation split, confirm on a
  fresh disjoint split before formal PASS. Materialize the final reserve only
  when preflight and tooling are clean, then run it once per contract. Labels
  must come from frozen independent oracles/adapters, never parser output.
  Record source URL/commit/license/hash and oracle pins. Report per-language,
  per-capability, per-workload with sample sizes; never average away failures.
  Preserve raw receipts under `.cache/` and cite paths/hashes in the owning
  record; do not rewrite historical receipts or frozen reports.
- **Qualification tooling is part of the evidence chain.** Treat materializers,
  oracles, labelers and probes as reliability-critical code: preserve exact
  bytes/newlines/UTF-8 boundaries, verify hashes and pins, fail closed on
  mismatch, and never silently drop unresolved samples from the denominator.
  Before consuming a reserve, self-test deterministic fixtures for known
  valid/invalid/CRLF/offset behavior and oracle edge cases. Never couple label
  generation to parser-under-test output. Keep probe output compact and
  machine-readable; write detailed artifacts under ignored `.cache/`.
- **Gate status.** Track gates separately: **PASS** only with contract-valid
  evidence; **OPEN/FAIL** when unmet; **NOT MEASURED** when no valid evidence
  exists. No PASS from improvement alone, empty output, or absent samples.
  Milestones are COMPLETE only when mandatory assigned gates pass; otherwise
  PARTIAL with explicit blocker/gap. Stretch targets remain direction.
- **Resource/workload discipline.** Expose actual resource costs before
  optimizing or setting protection; retain emergency safety limits. Prefer
  algorithmic efficiency; use selective parallelism only when measured benefit
  justifies it. Measurement rules follow `docs/PERFORMANCE-METHODOLOGY.md`.

## Context and output efficiency

- Keep agent-visible output concise and structured: JSON/table summaries of
  counts, paths, spans, statuses; avoid dumping source excerpts, large
  diagnostics, generated tables, or raw logs. Put detailed logs/receipts under
  `.cache/` and inspect targeted slices. Prefer summaries from probes rather
  than full source snippets in failure records.
- Use targeted searches/reads and focused commands; batch independent checks;
  avoid re-running unchanged full suites or repeating known-large outputs.
  Summarize root cause/fix/test in the dated record rather than pasting
  unrelated tool output.

## Completion and commits

Before reporting completion: run the relevant verification tier (normally
`tools/check.sh` for production code), review `git diff` for unrelated
changes/generated noise, verify docs/links/ownership if docs changed, and report
unresolved gates, skipped/ignored/env-gated tests, and commands that could not
run. Commit locally on the research branch for meaningful checkpoints unless
the owner says otherwise; use short imperative subjects (e.g.
`docs: reconcile canonical project knowledge`) and descriptions identifying
affected languages/features and default/analysis/grammar-dev results. For output
changes include minimal input and before/after ranges/diagnostics/structural
tree. Do not merge to main, push or publish unless explicitly authorized by the
owner.
