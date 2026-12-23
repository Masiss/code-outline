# Developer Guide — code-outline

Status: living guide reconciled with M14's **COMPLETE** opt-in application
runtime and workspace index. M3 remains the earlier release baseline. Read
[ARCHITECTURE.md](ARCHITECTURE.md) for ownership and
[CORE-CONTRACTS.md](CORE-CONTRACTS.md) before changing public behavior.
Verification status and evidence are in [QUALIFICATION.md](QUALIFICATION.md)
and [EVIDENCE.md](EVIDENCE.md).

## 1. Quick start

Rust 1.98 or later is required. Run from the repository root.

```sh
cargo build
cargo test
cargo test --features analysis
cargo test --features grammar-dev -- --test-threads=1
cargo test --features application --test application_runtime --test application_workspace -- --test-threads=1
cargo test --features application,analysis --test application_runtime -- --test-threads=1
cargo test --features application,grammar-dev --test application_mixed -- --test-threads=1
cargo check --no-default-features
tools/check.sh
```

Feature combinations:

| Command | Coverage |
|---|---|
| `cargo test` | Legacy outline facade + default core engine tests (procedural `javascript`, `python`, `typescript` registry) |
| `cargo test --features analysis` | Adds analysis fact engine, deep JS/TS grammar, and unified profiles |
| `cargo test --features application --test application_runtime --test application_workspace -- --test-threads=1` | Revisioned runtime, feedback, bounded workspace index, and corpus tests |
| `cargo test --features application,analysis --test application_runtime -- --test-threads=1` | Exact passthrough parity with the existing JS/TS analysis layer |
| `cargo test --features application,grammar-dev --test application_mixed -- --test-threads=1` | Vue/Svelte source-mapped diagnostics/query captures and opaque-region handling |
| `cargo test --features grammar-dev -- --test-threads=1` | Full grammar-dev suite, including generated JS/Python/Go/Rust/C#/C/C++/Java frontends, Vue/Svelte component/mixed-region tests, language-package freshness, contextual terminals/GLR, fused tables, recovery/checkpoint parity, qualification smoke, and architecture rules |
| `cargo check --no-default-features` | Featureless leaf build |
| `tools/check.sh` | rustfmt, architecture rules, strict Clippy across default/analysis/grammar-dev and application combinations, default/analysis tests, focused application suites, grammar qualification, and package-list hygiene |

`tools/check.sh` does not run the full grammar-dev suite or
`--no-default-features` check; run those separately when relevant. Long-running
grammar-dev suites should be serial (`--test-threads=1`) and can run in the
background. Ignored `#[ignore]` probes are manual measurements/diagnostics;
they are listed in [QUALIFICATION.md](QUALIFICATION.md) and are not run by
default.

## 2. Orientation: where to work

- Core representations, schema, plan/status/budget, tree/query/facts:
  `src/engine/schema.rs`, `src/engine/parse_plan.rs`,
  `src/engine/budget.rs`, `src/engine/diagnostics.rs`,
  `src/engine/source.rs`, `src/engine/tree/`, `src/engine/query.rs`, and
  `src/engine/facts.rs`.
- Whole-document orchestration, recovered/prefix mapping, projection:
  `src/engine/document.rs`, `src/engine/document/generated.rs`,
  `src/engine/projection.rs`.
- Session/incremental reuse: `src/engine/session.rs`, `session.rs` helpers,
  `reuse.rs`, `session/reuse_collector.rs`.
- Canonical CoreTree semantics, dispatch, input, reduction, recovery,
  checkpoints: `src/engine/grammar/semantics/coretree_*.rs` and
  `semantics/mod.rs`.
- Grammar parsing/validation/table build/codegen/fused runtime:
  `src/engine/grammar/parse/`, `src/engine/grammar/validate.rs`,
  `src/engine/grammar/codegen.rs`, `src/engine/grammar/codegen/`,
  `src/engine/grammar/generated_tables.rs`, `src/engine/grammar/runtime/package.rs`
  (re-exported as `grammar::package`), `src/engine/grammar/lr/`,
  `src/engine/grammar/runtime/`, and language-package manifests
  `grammars/*.pkg`.
- Procedural shipping frontends: `src/engine/frontends/javascript/` and
  `src/engine/frontends/python/`.
- Generated qualification frontends:
  `src/engine/frontends/{javascript,python,go,c,cpp,java}/` with shared token
  mapping in `src/engine/frontends/shared/generated.rs`, shared C-family declaration
  lexing in `decl_common.rs`, and `grammars/*_subset.{gr,pkg}` manifests
  (including Rust/C# via `simple_generated`).
- Application lifecycle, feedback and workspace intelligence:
  `src/application/{runtime,feedback,workspace}/`; `ApplicationRuntime` is
  revisioned and request-driven, while `WorkspaceIndex` requires explicit file
  registration and retains only bounded declaration candidates.
- Mixed-language components and embedded routing:
  `src/engine/frontends/{component,vue,svelte}/` and `src/engine/mixed.rs`;
  run `tests/m9_frontend_qualification.rs` and
  `tests/m11_frontend_qualification.rs` when changing these frontends or shared
  package validation/projection paths.
- Legacy outline compatibility and analysis: keep changes inside the respective
  feature stacks; engine code must not depend on them.
- Frozen experiments: `experiments/e1_direct_codegen/` (rejected direct-codegen
  prototype) and `experiments/independent_frontend/` (independent conformance
  reference). Neither is a production dependency.

## 3. Using and testing the core engine

The one-shot entry point is `engine::frontend::parse(frontend, source, plan,
limits)`. Frontends are resolved through `engine::registry::find(id)` or
`FrontendRegistry::builtins()`. `ParsePlan::{FullSyntax, Surface, Outline}`
must be checked via `Frontend::supports_plan` before lexing; unsupported plans
return an explicit error rather than a misleading success.

Minimal parse/query skeleton:

```rust
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{parse, ParsePlan};
use code_outline::engine::registry::find;

let frontend = find("javascript").expect("built-in frontend");
let source = "const answer = 42;";
let result = parse(frontend, source, ParsePlan::Outline, ParseLimits::default())?;
result.tree.validate_lossless(source)?;
```

Typed structural queries use `engine::query::Pattern`/`SyntaxQuery`. The M5
textual query layer compiles S-expression source against the language schema
and executes with explicit range/limits, for example:

```rust
use code_outline::engine::query_text::{CompiledQuery, QueryLimits};
use code_outline::engine::registry::find;

let frontend = find("javascript").expect("built-in frontend");
let source = "function add(a) { return a; }";
let result = parse(frontend, source, ParsePlan::FullSyntax, ParseLimits::default())?;
let query = CompiledQuery::compile(
    frontend.spec(),
    "(function_declaration) @decl",
)?;
let captures = query.execute(&result.tree, source, None, QueryLimits::default())?;
```

Supported textual query forms are documented in
`docs/archive/M5-QUALIFICATION-REPORT-20261220.md` and exercised by
`tests/query_language.rs`/`tests/m5_qualification.rs`; invalid kinds/fields,
unsupported predicates, malformed syntax and step/capture budget exhaustion
return explicit errors.

When changing parsing behavior, test the contract rather than only one happy
path:

- FullSyntax: Complete, zero diagnostics, lossless yield, schema validity,
  token inventory where relevant, and expected node/field structure.
- Surface/Outline projection: lossless source preservation, zero-width token
  ownership at boundaries (`INDENT`/`DEDENT`, synthetic tokens), projection
  cuts, and `work.steps` not exceeding full syntax.
- Recovery: malformed input remains lossless, has explicit diagnostics/status,
  and preserves later declarations; fuzz/differential sweeps compare against
  fresh canonical parsing.
- Incremental sessions: after edits, tree equality with fresh parsing, valid
  snapshots, expected reuse, and explicit fallback reasons when reuse is unsafe.
- Budgets: limits bound tokens/nodes/steps/depth/stack/recovery work and return
  explicit `ResourceExceeded`/partial statuses instead of panicking or claiming
  Complete.
- Invalid UTF-8 boundaries/out-of-order spans must be rejected at external
  boundaries, never silently clamped.
- M5 qualification fixtures live under `tests/fixtures/m5/` (frozen licensed
  real-world corpus) and `tests/fixtures/real_world/` (supported/malformed/known
  gap fixtures); `tests/m5_qualification.rs` is the bounded representative
  acceptance suite for JS/Python/Go. Do not remove known-gap fixtures or change
  denominators to hide unsupported syntax; record new gaps explicitly.

## 4. Adding or extending a frontend

Implement `Frontend` in a language module; do not add language checks inside
the generic document/session/tree layers.

1. Declare a `LanguageSpec` with stable node/token/field IDs, schema/grammar
   versions, field cardinality, recovery metadata, and projection capabilities.
   Keep schema and grammar terminal/production mappings synchronized.
2. Implement lossless tokenization and top-item parsing with explicit
   plan/error validation before lexing and bounded budget accounting.
3. Prefer event-buffer or direct CoreTree construction using existing tree
   contracts; do not expose unvalidated partial trees as Complete.
4. Add optional `parse_document` or generated document hooks only when a clean
   whole-document path has exact fallback parity. `document::try_fast_document`
   runs speculative budgets and leaves the caller budget untouched on fallback.
5. Add regression tests with layout/recovery/incremental/query/schema checks.
   For a third-language generality experiment, follow the shared boundary
   scanner and generated-artifact protocol rather than copying JS/Python
   orchestration adapters.

Generated frontend-specific work also touches `grammar_codegen`, static dense
manifest data, binding validation, and projection cuts. Generated frontends are
opt-in under `grammar-dev`; do not add them to production defaults without an
approved scope and evidence.

Package manifest syntax (see `grammars/*.pkg` for complete examples):
`package-id`, `package-name`, `unsupported`, `entry`, `error-node`,
`error-node-flags`, `error-token`, `error-token-flags`, `missing-token`,
`missing-token-flags`, `extra-node <id> <name>`, `extra-token <id> <name>
syntax|trivia`, `terminal <name> kind <token-kind> [flags <flags>] [special]
[text <literal>...]`, `fallback <token-kind> <terminal>`, `recovery
insertion|sync|report-sync|general-insertion ...`, and `flattened
<node-kind>...`. Optional parser-state automatic-semicolon directives are
`automatic-semicolon <terminal>`, plus any of
`automatic-semicolon-restricted-after <terminal>...`,
`automatic-semicolon-forbidden-after <terminal>...`,
`automatic-semicolon-non-terminating-after <terminal>...`,
`automatic-semicolon-restricted-before <terminal>...`, and
`automatic-semicolon-forbidden-before <terminal>...`. The configured terminator
and every listed terminal must be declared by the grammar. Restricted boundaries
insert the terminator only when the current LR state accepts it; forbidden line
breaks force the recovery path. Default ASI insertion is attempted only at a
line break, before `}`, or at EOF when the current token has no LR action and
the terminator does. `non-terminating-after` suppresses that fallback when the
previous token requires a continuation, without blocking an accepted raw
lookahead. These package-level rules are opt-in and do not imply complete
ECMAScript ASI coverage.
Attributes on a `terminal` line must precede `text`; `text` consumes all
remaining arguments as literal texts (use multiple literals when one terminal
maps several spellings). Package validation rejects unknown types/names,
duplicate schema ids/names, reserved extra-node id 0, extra-token ids below
`FIRST_CUSTOM_TOKEN`, incomplete/duplicate terminal bindings, invalid fallback
maps, and recovery policies whose insertion/sync options are incoherent.
Schema extras and terminal mappings belong in the package manifest, not
duplicated handwritten Rust.

Adding a new in-tree opt-in generated language touches the shared registration
surface as well as language files: grammar/package sources, the model/codegen
input list (`grammar/e1_models.rs`, `examples/grammar_codegen.rs`), generated
tables, the frontend module/registration (`frontends/mod.rs`,
`registry.rs`), lexer/boundary/projection/schema modules, fixtures and tests.
That is an evolvable-core change: run the full matrix and obtain review for
shared contracts/defaults; no separate plugin ABI exists.

## 5. Grammar tooling and generated artifacts

Declarative grammars are in `grammars/` for the JS/Python/Go subsets
(`*.gr` with inline `%node`/`%transparent` production annotations plus
`*.pkg` language-package manifests), GLR fixtures, and stress grammars.
Grammar changes require:

1. Update the grammar (and inline production annotations) plus any
   schema/token/binding/projection metadata in the corresponding `.pkg`
   manifest that depends on it. Package manifests own schema extensions,
   terminal token-kind/literal bindings and fallbacks, recovery policy,
   flattened wrapper kinds, and package identity; do not duplicate that
   metadata in generated Rust files.
2. Update model language descriptions in `src/engine/grammar/e1_models.rs`
   and any procedural reference/qualification fixtures when applicable.
3. Regenerate checked-in tables; never hand-edit the generated file:

```sh
cargo run --features grammar-dev --example grammar_codegen
```

The generator writes `src/engine/grammar/generated_tables.rs` with an
`@generated` provenance header and emits a static dense manifest used by
generated artifacts at runtime. Preserve the header and run grammar
freshness/round-trip tests.

4. Update generated frontend token/binding/layout/boundary/projection files
   under `src/engine/frontends/*/generated/` and add real-world fixtures under
   `tests/fixtures/real_world/`. Prefer the shared `frontends/shared/generated.rs`
   mapping helper and `parse_generated_document_with` orchestration; do not
   copy JS/Python document adapters for a new language.
   For Go, the independent reference oracle is manual and ignored by default:

```sh
cargo test --features grammar-dev --test go_oracle_qualification -- --ignored --test-threads=1
```
5. Run the full `grammar-dev` verification matrix and record new receipts per
   [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md). Do not commit
   `.cache/` receipts, tarballs, or build outputs.

## 6. Debugging, qualification, and benchmarks

- Start with a minimized source input and inspect status, diagnostics,
  `tree.validate_lossless`, `tree.validate_schema`, and `WorkCounters`.
- Use `SyntaxQuery`/`tree` traversal for structural expectations; compare
  fresh output with session/edit output for incremental bugs.
- Contract and qualification suites live in `tests/`; reusable fixtures live in
  `tests/fixtures/` and `tests/fixtures/real_world/`. Hidden ignored manual
  probes in `tests/` document how to reproduce historical measurements; inspect
  their `#[ignore = "..."]` reason and environment variables before running.
- Grammar/E1 qualification smoke:

```sh
cargo test --features grammar-dev --test core_grammar_qualification -- --test-threads=1
```

- Full grammar-dev verification:

```sh
cargo test --features grammar-dev -- --test-threads=1
```

- Reproducible performance/qualification harness:
  `tools/run_phase12_qualification.py --out .cache/code-parser-20261215/phase12-20261217/receipts/<run-id>`
  (build release probes first as required by the script; inspect `--help`).
- Observable real-world comparison against Tree-sitter:
  `tools/tree_sitter_observable_probe.py --out <dir> tests/fixtures/real_world/*`
  (requires `tree-sitter` CLI and cached JS/Python grammar crates; manual tool,
  not part of `tools/check.sh`).

Follow [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md): capture host
state before/after each measurement, treat shared/unpinned host runs as
diagnostic, prefer matched alternating comparisons, preserve raw logs, and do
not report exploratory or unmatched measurements as definitive gains.

## 7. Legacy outline maintenance

`parse_outline` and legacy language modules are compatibility surfaces. They
must remain independent of engine/analysis internals except through documented
feature boundaries. Do not change legacy output ranges/diagnostics while
working on core engine changes unless explicitly in scope; preserve `Span` /
`TextRange` coordinate guarantees and range compatibility tests.

## 8. Documentation and recording findings

Canonical documentation hierarchy and ownership are defined in
[README.md](README.md). Use the owning living document:

- Architecture/module ownership → [ARCHITECTURE.md](ARCHITECTURE.md)
- Required behavior/status → [CORE-CONTRACTS.md](CORE-CONTRACTS.md)
- Workflows/commands → this guide
- Verified tests/gates → [QUALIFICATION.md](QUALIFICATION.md)
- Measurement rules → [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md)
- Active backlog → [ROADMAP.md](ROADMAP.md)
- Milestones/decisions/negative outcomes → [CHANGELOG.md](CHANGELOG.md),
  [DECISIONS.md](DECISIONS.md), [EXPERIMENTS.md](EXPERIMENTS.md)
- Source/report/receipt identities → [EVIDENCE.md](EVIDENCE.md)
- Dated research/handoff reports → `docs/archive/` only (frozen; do not edit)

Do not create a parallel summary document for new work. Update living docs and
record new evidence in `EVIDENCE.md`; do not rewrite archived measurements.

## 9. Before reporting completion

- Run `tools/check.sh`, plus full grammar-dev tests and
  `cargo check --no-default-features` when the change can affect those
  configurations; state explicitly any command not run or ignored.
- Review `git diff` for unrelated changes and generated-file noise.
- Verify docs/links/ownership if documentation changed.
- Report unresolved gates, ignored tests, host/measurement limitations, and
  remaining backlog honestly. Do not commit, push, merge, or publish unless
  authorized.
