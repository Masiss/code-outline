# Repository Guidelines

## Documentation authority and change control

The four root documents below are protected foundations. Each concern has one
owner:

| Source | Owns | Does not own |
|---|---|---|
| [PRODUCT.md](PRODUCT.md) | Product goals, users, scope, capabilities, quality/product gates and pending boundaries | Implementation state, module details, commands |
| [DESIGN.md](DESIGN.md) | Product-facing behavior, input/output, interfaces, interaction and UX | Module ownership, build commands, gates |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Approved technical directions, architecture, modules, ownership, data flow, dependency boundaries and technical contracts/invariants | Product goals/gates, execution checklists |
| [AGENTS.md](AGENTS.md) | Execution rules, document authority, research process, build/test commands and qualification process | Product goals, architecture rationale |

The development documents have separate roles:

| Document | Owns |
|---|---|
| [ROADMAP.md](ROADMAP.md) | Product-aligned development horizons, current direction and active plan links |
| [docs/plans/](docs/plans/README.md) | Detailed implementation state, remaining work, dependencies and completion evidence |
| [HANDOFF.md](HANDOFF.md) | The single current session checkpoint and resume context |
| [docs/adr/](docs/adr/README.md) | Accepted decisions and their rationale |
| [docs/research/](docs/README.md#research-and-audit-records) | Dated investigation, alternatives, experiments and audit findings |
| [docs/qualification/](docs/qualification/README.md) | Qualification contracts, result indexes and evidence-routing rules |
| [docs/archive/](docs/archive/README.md) | Historical material preserved without rewriting it to match current source |

README files are navigation only. Existing `docs/ROADMAP.md`, `docs/DECISIONS.md`,
`docs/EXPERIMENTS.md`, `docs/QUALIFICATION.md`, `docs/EVIDENCE.md` and dated
milestone files remain historical records at their existing paths. They do not
become current guidance because an old link points to them. `MEMORY.md` is a
legacy pointer and is not the current handoff. Frozen contracts with tooling
path dependencies remain at their original path and bytes.

Implementation agents may read the protected foundations but must not edit
them, weaken guardrails, change gates or amend accepted decisions without
explicit owner authorization naming the document and change scope. When source
and a protected contract disagree, preserve the contract, record the verified
implementation discrepancy in its owning plan or research record, and escalate
any contract decision to the owner. Editorial cleanup is not authorization to
change an approved meaning.

**Protection requirement:** repository instructions alone are not an
independent lock. Describe protected documents as hard-locked only when
implementation-session permissions make those paths read-only and repository
review rules require owner approval for protected-document and guardrail paths.
Both controls must be outside implementation-agent authority to weaken. The
current enforcement state is recorded in [HANDOFF.md](HANDOFF.md).

## Project structure

`code-outline` is a Rust 2024 library (Rust 1.98+). The feature boundaries and
conceptual ownership rules are in [ARCHITECTURE.md](ARCHITECTURE.md).

- Legacy outline and optional analysis surfaces coexist with the Core engine;
  default `outline` remains Serde-free.
- The Core engine owns parsing, lossless syntax, schemas, queries, facts,
  incremental sessions and recovery. Language frontends own language policy.
- The optional application layer owns revisioned documents and bounded explicit
  workspace/relationship indexes. Pi integrations remain outside the library
  dependency graph.
- This section describes responsibilities, not a required file/module layout.
  Agents may reorganize implementation within the approved ownership and
  dependency boundaries. Use source search and Cargo features for exact current
  locations.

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
  hygiene. The package list excludes ignored/stale paths; distributable crates
  must not depend on private path dependencies. Run it before reporting
  completion or repository-wide health.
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

Core/architecture guardrails are requirements (see
[ARCHITECTURE.md](ARCHITECTURE.md) §4): no `unsafe` in library source;
production `.rs` files ≤800 lines, >600 require a reviewed allowlist entry
(only `@generated` `src/engine/grammar/generated_tables.rs` is exempt); engine
must not import legacy `analysis`/`frontends`/`component`/`lexer`/`outline` or
`application`; legacy frontends must not import `analysis` or `component`;
`src/outline.rs` is a leaf; generated tables are never hand-edited; package
list excludes `.cache/` and stale `frontends/**`. Do not weaken these
guardrails.

Automated enforcement must name the exact test/script and its coverage. Do not
claim that a guardrail is mechanically enforced merely because it appears in
this document or because a selected gate exits successfully. Track verified
enforcement gaps in the [consolidation plan](docs/plans/consolidation-and-extensibility.md)
and report the exact checks actually run.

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

Correctness, recovery, incremental and invariant verification require zero
unexplained mismatches. Property, fuzz and randomized runs record reproducible
seeds and include adversarial-complexity checks. Contract migrations require
applicable legacy parity, independent oracle validation, separate workload
scorecards and controlled paired measurement; do not report best-pass-only
results.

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
  thresholds, choose technical details and work sequence, and define
  experiment-level hypotheses/gates; record accepted decisions in the
  appropriate ADR and keep progress in the owning plan. Do not change product
  or milestone gates. Do not open a milestone, expand approved scope, or promote
  an experimental/unqualified capability without explicit owner direction.
  Technical autonomy within approved scope remains unchanged. Do not pause for
  routine approval or stop after each checkpoint. ROADMAP owns
  direction, plans own implementation state, and HANDOFF owns resume context;
  do not maintain another living strategy or parallel backlog. Escalate
  contract/source conflicts, scope or gate changes, irreversible/high-risk
  actions, and owner-only blockers. Never self-authorize weaker targets, gates
  or contracts.
- **Research freedom and consolidation.** Use long-lived research branches for
  exploration, keep experimental code hidden/feature-gated, and consolidate
  deliberately. Record accepted architecture decisions in `docs/adr/` with a
  rationale; keep investigations and rejected/uncertain trials in
  `docs/research/`. Preserve approved invariants.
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
  record; do not rewrite historical receipts or frozen reports. Follow the
  immutable receipt-path and hash rules in
  [docs/qualification/README.md](docs/qualification/README.md).
- **Qualification tooling is part of the evidence chain.** Treat materializers,
  oracles, labelers and probes as reliability-critical code: preserve exact
  bytes/newlines/UTF-8 boundaries, verify hashes and pins, fail closed on
  mismatch, and never silently drop unresolved samples from the denominator.
  Before consuming a reserve, self-test deterministic fixtures for known
  valid/invalid/CRLF/offset behavior and oracle edge cases. Never couple label
  generation to parser-under-test output. Keep probe output compact and
  machine-readable; write detailed artifacts under ignored `.cache/`.
- **Guardrail enforcement.** Keep the architectural invariant separate from
  the automated check that is supposed to enforce it. Name the exact test/script
  and its coverage; text scans and selected test targets are not proof of all
  possible violations. Track missing enforcement in the owning development
  plan. Do not weaken a guardrail to match current enforcement.
- **Checkpoint context.** Update the single root `HANDOFF.md` at each meaningful
  checkpoint. Replace old session state with the new source identity, changes,
  verification, open issues and resume point. Do not append session history or
  copy plan/qualification content into the handoff.
- **Gate status.** Apply the status vocabulary and milestone completion rules
  in [PRODUCT.md](PRODUCT.md). Preserve each gate's scope and evidence identity;
  do not infer PASS from improvement, empty output, absent samples or a broad
  aggregate. Stretch targets remain direction.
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
