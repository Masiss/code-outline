# code-outline Architecture

Status: living architecture description reconciled with the **M15 COMPLETE**
opt-in Pi integration and **M16 PARTIAL** disposition, in addition to the
**M14 COMPLETE** application runtime/workspace scope (`docs/M15-M16-SCOPE.md`,
`docs/M14-SCOPE.md`). The 11-language bounded portfolio and mixed-region/
source-map routing remain as closed in M8–M12 (`docs/M8-M12-SCOPE.md`); M13-A
is complete in its bounded
Core Improvement scope (`docs/M13-SCOPE.md`), and M13-B is technically qualified
with its owner-approved scope exception (`docs/M13-B-SCOPE.md`). M14 is
COMPLETE in the frozen bounded application/workspace scope (tag
`m14-workspace-intelligence`), with its measurement-sequencing deviation
explicitly disclosed. M14 adds an opt-in application layer; M15 adds a
separate, opt-in Pi adapter under `integrations/pi` without adding a Pi
library dependency. M5 Gate C/F2/F3 remain OPEN / NOT PASS; M14 does not close
them. M4 (`6ea9bd3`, tag
`m4-generalized-framework`) and M3
(`cd13f40d7be22c52e44bc34a3bd9be775abeaef5`, tag `m3-stabilized-framework`)
remain earlier release baselines. Normative requirements are in
[CORE-CONTRACTS.md](CORE-CONTRACTS.md); verified state and measurement caveats
are in [QUALIFICATION.md](QUALIFICATION.md) and [EVIDENCE.md](EVIDENCE.md).

## 1. System identity and product stacks

`code-outline` is a Rust 2024 library serving two coexisting layers:

1. **Legacy range-only outline/facts API** (default `outline`, optional
   `analysis`). It returns declaration ranges and analysis facts, not a
   persistent lossless tree. Existing behavior and public types are
   compatibility surfaces.
2. **Core engine** under `src/engine/`: lossless lexing/parsing, immutable
   persistent trees, schema validation, queries/facts, incremental sessions,
   recovery, projection, and generated-language tooling. The engine's own
   module graph is independent of the legacy modules.

Five build stacks must remain distinguishable:

- Default `outline`: legacy outline facade plus engine core and procedural
  registry frontends; no Serde dependency.
- `analysis`: implies `outline`, adds Serde-backed analysis facts, deep JS/TS
  fact grammar, and unified profiles.
- `application`: implies `outline`, adds a revisioned request-driven runtime and
  bounded explicit-registration workspace index; it does not enable Serde.
  `application-serde` is a separate opt-in serialization feature.
- Featureless (`--no-default-features`): engine/frontend and shared scan/span
  leaves compile; legacy outline and analysis facades are absent.
- `grammar-dev`: opt-in grammar tooling, language-package manifests, generated
  tables, generated JS/Python/Go frontends, qualification harnesses, and
  archived research APIs. It is not a production default promotion.

The feature defaults, package payload, and core dependencies are declared in
`Cargo.toml` (runtime dependencies are `memchr`, `unicode-ident`, and optional
Serde for `analysis` or `application-serde`; `serde_json` is dev-only).

## 2. Ownership and module map

| Path | Responsibility |
|---|---|
| `src/lib.rs` | Crate root; feature-gated legacy/analysis re-exports and always-compiled engine facade |
| `src/outline.rs`, `src/language.rs`, `src/span.rs`, `src/scan.rs`, `src/component/` | Legacy outline public values and shared leaf types; `outline.rs` is a leaf module |
| `src/frontends/`; `src/c/`, `src/cpp/`, `src/csharp/`, `src/go/`, `src/java/`, `src/python/`, `src/rust.rs`, `src/lexer/` | Legacy outline scanners and compatibility dispatch; not dependencies of `engine` |
| `src/analysis/`, `src/unified.rs` | Optional analysis facts/deep grammar/profiles (`analysis` only) |
| `src/application/` | Opt-in revisioned document lifecycle, compact feedback DTOs, and bounded explicit-registration workspace declaration index (`application`) |
| `src/engine/source.rs`, `span`-based coordinates | Source revisions, edit validation, UTF-8 byte mapping |
| `src/engine/schema.rs`, `parse_plan.rs`, `budget.rs`, `diagnostics.rs` | Language schema IDs/capabilities, request/plan contract, budgets/limits, statuses and diagnostics |
| `src/engine/lex.rs`, `lex_incremental.rs`, `parser_cursor.rs`, `parser_support.rs`, `events.rs` | Lossless tokenization, incremental lexical convergence, cursor/event-buffer utilities |
| `src/engine/tree/` (`mod`, `forest`, `inspect`, `leading`, `validate`, `walk`) | Immutable `GreenNode`/`CoreTree`, traversal, lossless/schema validation, wrappers |
| `src/engine/query.rs`, `query_text/` (`mod`, `parse`, `predicates`), `facts.rs` | Typed kind/field queries, compiled textual S-expression structural queries with bounded execution/predicates, and extracted syntax facts |
| `src/engine/frontend.rs`, `registry.rs` | Frontend trait, one-shot entry points, built-in sorted registry, legacy language mapping |
| `src/engine/document.rs`, `document/generated.rs` | Shared whole-document/projection orchestration, speculative fallback, recovery/prefix mapping, top-item flags |
| `src/engine/projection.rs`, `grammar/semantics/coretree_*` | Cut-driven keyed field projection; CoreTree semantic parsing/input/reduction/recovery/checkpoint dispatch |
| `src/engine/session.rs`, `session_state.rs`, `reuse.rs`, `session/reuse_collector.rs` | Persistent `IncrementalSession`, snapshots, reuse candidates/descriptors, validated subtree replacement |
| `src/engine/grammar/` | Grammar parsing/validation, LR(1)/LALR(1) construction, codegen, static generated tables, runtime/GLR, semantic/qualification helpers |
| `src/engine/grammar/semantics/` | Canonical CoreTree semantic helpers plus F3 qualification semantic-arena spike (`SemanticTree`/`parse_semantic`; not a production frontend path) |
| `src/engine/js_lex/` | Dependency-free shared JS/TS scanner; legacy `frontends/js_ts/lex/engine.rs` is a compatibility re-export |
| `src/engine/frontends/javascript/`, `python/` | Procedural shipping frontends and, under `grammar-dev`, generated subset frontends (`generated/{binding,boundary,structure,layout,projection,nested,tokens}`) |
| `src/engine/frontends/{c,cpp,java}/`, `{rust,csharp,go}/`, `decl_common.rs` | Opt-in generated C/C++/Java/Rust/C#/Go frontends and shared declaration lexical helpers (`decl_common` for C-family declaration framing) |
| `src/engine/frontends/{vue,svelte,component}/` | Shared component-document lexer/parser and Vue/Svelte frontends; explicit template/style opaque regions with component structure nodes |
| `src/engine/regions.rs`, `mixed.rs` | Shared document-region descriptors (`DocumentRegion`, `EmbeddedRegionKind`), mixed-language embedded parse routing, source-map translation and routed queries |
| `src/engine/e1_tooling.rs`, `grammar/runtime/compact*.rs`, `kernel.rs`, `closure.rs`, `e1_*` | Qualification/research support; non-canonical execution variants are reachable through `grammar::research` |
| `tests/`, `examples/`, `tools/`, `grammars/`, `experiments/` | Contract/qualification suites, reproducible probes, declarative grammars, and frozen experiments |

## 3. Allowed dependency directions

Enforced by `tests/architecture_rules.rs` and `tools/check.sh`:

- Library source contains no `unsafe`.
- Every non-generated production `.rs` file is at most 800 lines; files over
  600 lines must have an explicit reviewed allowlist entry. Only the
  `@generated` `src/engine/grammar/generated_tables.rs` is exempt from the hard
  limit.
- `src/engine/**` must not import legacy `analysis`, `frontends`, `component`,
  `lexer`, or `outline` modules.
- Frontends must not import `analysis`; `src/outline.rs` remains a leaf value
  module.
- `src/engine/**` must not depend on the application adapter. `src/application/**`
  may compose the engine, the legacy outline API, and (only under `analysis`) the
  existing JS/TS analysis layer; no second resolver or parser core is introduced.
- Generated tables must retain the `@generated` provenance header and are
  produced by `grammar_codegen`, never hand-edited.
- The package list must not include `.cache/` or stale `frontends/**` paths.

The normative architecture direction remains: canonical core owns immutable
trees/schemas/requests/budgets/source maps; frontends supply language mapping
and schema hooks; grammar/table acceleration is derived and fallback-guarded.

## 4. Core representations and invariants

- **Source and coordinates:** spans use UTF-8 byte offsets validated at external
  boundaries; invalid/out-of-order spans are rejected rather than silently
  clamped.
- **Schema:** `LanguageSpec` owns versioned node/token/field IDs, field
  cardinalities, projection/recovery metadata, and frontend capabilities.
  Built-in and external schemas are validated at trust boundaries.
- **Lossless tree:** `GreenNode` is immutable width-based storage with kind,
  flags, token count, ordered children, and field IDs; shared nodes use
  reference-counted handles. `CoreTree` binds a root to source revision/context
  where applicable. In non-synthetic regions leaves cover source bytes exactly
  once; synthetic/missing leaves are zero-width; parent width equals the sum of
  child widths.
- **Tokens/events:** lexing retains lossless tokens and leading/trailing trivia
  ownership. Event-buffer parsing is one input path; clean generated parses
  stream borrowed token metadata directly into prepared parser input instead of
  materializing an owned token vector or event stream.
- **Budget/status/accounting:** `ParseBudget`/`ParseLimits` bound tokens,
  nodes, steps, depth, stack/branches, and recovery attempts. Work counters
  record logical work; physical acceleration counters are reported separately.
  `Complete`, `Recovered`, `Partial`, `Cancelled`, `Unsupported`, and
  `ResourceExceeded` are distinct outcomes; resource/ambiguity failures never
  masquerade as Complete.
- **Memory/validation:** immutable artifacts are shared process-wide; snapshots
  and cached structures are bounded by revision/reuse contracts. Release
  built-in frontends declare constructor invariants and collect opaque regions,
  while debug builds and external frontends perform full tree validation.

## 5. Execution and orchestration

### 5.1 One-shot parse and document paths

`frontend::parse` validates the request, checks frontend support before
lexing, tokenizes losslessly, and selects a plan. For clean whole-document
execution, `document::try_fast_document` runs an optional frontend document
hook on a cloned speculative budget; unsupported, dirty, ambiguous, partial, or
mismatched results discard the speculative result and leave the caller's budget
untouched. The module driver remains the canonical owner of top-item flags,
fallback accounting, and per-item parsing.

`document/generated.rs` owns the generated-language document protocol. A
frontend supplies only language-specific terminal mapping, structure cuts, and
projection rewrite hooks; the shared module owns clean/recovered/prefix
decisions, width/diagnostic accounting, resume token validation, and fallback.
On an unrecoverable program error, a validated completed top-level prefix may
be salvaged; the module driver resumes only the remaining suffix through the
canonical item path. Ambiguous, invalid, or session/candidate cases stay on the
canonical path.

### 5.2 Canonical semantics and derived acceleration

The correctness truth is the scalar LR/GLR reference runtime and the canonical
CoreTree semantic construction path. Runtime machinery includes:

- scalar stateful reference (`runtime::parse_stateful_reference`, resume
  support), explicit stack strategies, conflict-triggered bounded GLR, and
  deterministic error accounting;
- semantic CoreTree input preparation (borrowed `PreparedView` for clean paths,
  owned prepared input for recovery/checkpoint paths), in-place transparent
  reduction specialization, transparent-tail recipe cache on the parser stack
  (lazy, fixed-size, no shared heap allocation), recovery/prefix salvage, and
  checkpoint snapshot/resume and continuation (resumed parses may record new
  checkpoints after the prefix; prefix evidence is shared);
- derived compact/fused tables and recognition kernels used as accelerations.
  Fused tables carry the source `ParseTable` digest; recognition and semantic
  dispatch fall back to the reference if a table comes from another grammar.
  Error/conflict/unsupported cells fall through before applying optimized work.

`grammar::runtime` exposes the canonical reference runtime types/limits/tokens.
Non-canonical compact/kernel/contract variants and E1/closure helpers are
available only through the `#[doc(hidden)]` `engine::grammar::research`
archive facade for differential/qualification reproduction. The
`grammar::semantics::SemanticTree` arena and `parse_semantic*` APIs remain a
qualification spike in the semantics module; they are not used by built-in
frontends and are retained for historical/differential evidence (see
[ROADMAP.md](ROADMAP.md)).

### 5.3 Incremental execution

`IncrementalSession` validates edits against source/revision, updates the
source snapshot, relexes locally where convergence is proven, and reparses only
certified changed regions/items. `ReuseCandidate`/`ReuseDescriptor` and
`session/reuse_collector.rs` capture structural/state evidence used for safe
reuse. Reuse requires matching lexical/parser context and clean boundaries;
uncertain cases widen or fall back to fresh parsing. Every incremental result
must match fresh parsing structurally; unchanged top-level items/suffixes can
be shared. Checkpoint/resume logic is isolated in
`grammar/semantics/coretree_checkpoint*.rs` and covered by parity tests.
Session checkpoints may continue through resumed suffix parsing across
JS/Python/Go; checkpoint snapshots currently retain cloned flattened sequence
state. Retained-byte accounting counts shared immutable tree nodes once across
all checkpoints using one session-owned reusable traversal scratch, bounded by
retention limits and tracked in [ROADMAP.md](ROADMAP.md). Incremental lexing
reserves bounded edit-derived headroom instead of forcing whole-document vector
growth, and projection collapse precomputes synthetic-span output length.

### 5.4 Recovery

Recovery is bounded, progress-guaranteed, and language-aware through schema
metadata and synchronization sets. Invalid input yields lossless covered
ERROR/MISSING structure, diagnostics, and `Recovered`/`Partial` status; later
declarations remain reachable. Clean recovered document reuse maps diagnostics
to containing top-level items; validation failures fall back to the item
driver. Recovery behavior is tested with malformed fixtures, fault-injection,
and fresh/session parity.

### 5.5 Projection

Projection plans (`Surface`, `Outline`) remove selected spans/bodies while
preserving lossless source coverage and schema-valid structure. Ownership is
split cleanly:

- generated frontend scanners compute item boundaries and cut ranges once
  (`javascript/generated/boundary.rs`, `python/generated/structure.rs`,
  `go/generated/boundary.rs`);
- `python/generated/layout.rs` handles indentation/layout normalization and
  incremental lex convergence; the Go lexer handles automatic semicolon
  insertion and restartable lex checkpoints;
- `javascript/generated/projection.rs`, `python/generated/projection.rs`, and
  `go/generated/projection.rs` supply language-specific cut/rewrite decisions,
  including zero-width token boundary ownership (`INDENT`/`DEDENT`) and Go
  semicolon boundaries;
- `projection.rs` performs shared cut-span collapse and pruned keyed rewrite;
- clean projected whole-document parsing uses the borrowed prepared-view path
  with precomputed cuts (`parse_bound_entry_projected_clean`), while fallback
  and sessions use validated per-item paths.

Nested lexical/parser contexts are language wrappers over the shared parser:
JavaScript template interpolation (`generated/nested.rs`) and Python f-string
interpolation (`generated/nested.rs`) emit segment tokens and non-restartable
inner context while preserving outer restartable checkpoints.

## 6. Grammar artifacts and generated frontends

- `grammar::validate` and `grammar::lr::build` construct canonical LR(1)/LALR(1)
  tables and validate coverage/conflicts. Contextual terminal declarations
  resolve declared state-specific fallbacks against a primary bitmask; explicit
  bounded-GLR conflicts are permitted where a grammar declares them (for
  example Go's composite-literal/block ambiguity).
- Language packages are declared by `grammars/*.gr` grammars with inline
  production annotations (`%node`, `%transparent`, `%transparent_or`) plus
  `grammars/*.pkg` manifests. The manifest owns language schema extensions,
  terminal token-kind/literal bindings and fallbacks, recovery policy,
  flattened wrapper kinds, package identity, and optional parser-state
  automatic-semicolon policies. `grammar/codegen/package/` parses/resolves the
  manifest (`grammar::package` owns runtime package data).
- `grammar_codegen` emits declarative tables, a static dense manifest
  (`GeneratedDenseTableData`), static grammar metadata (`GrammarMetadata` and
  terminal names), and static language-package data alongside generated schema
  bindings/token maps. Artifact initialization builds `ParseTable` directly
  from the manifest and metadata without constructing the heap `Grammar` IR,
  reconstructing dense actions from compact tables, or reparsing grammar source
  at runtime.
- `GeneratedArtifacts` (assembled once by `grammar::semantics::build`) owns the
  immutable table/binding/spec/recovery bundle and validates
  binding/schema/recovery invariants once. Generated frontends reuse
  `ValidatedEntry` through document/item/session/checkpoint paths; debug and
  external traversal still validate tree invariants. Shared token mapping lives
  in `frontends/shared/generated.rs`; document orchestration is shared through
  `parse_generated_document_with` rather than copied per language.
- Generated JS/Python/Go grammars are bounded qualification frontends under
  `grammar-dev`. They share structural scanners, contextual terminals, nested
  interpolation, and execution infrastructure, but grammar/layout/binding
  details remain backend-specific where the languages differ. M5 extends the
  bounded JS/Python/Go surfaces (JS destructuring/optional chaining/nullish,
  Python match/case+walrus, Go result lists/variadics/type assertions) while
  keeping generated frontends opt-in and schema-bound. The Go frontend is a
  third-language generality proof of the shared package/document/session path;
  its remaining function-literal/generic/channel gaps are product boundaries,
  not hidden promotions.
- The M7 six-language checkpoint is COMPLETE in its frozen scope and adds
  generated Rust and C# qualification frontends under `grammar-dev` through
  `frontends/shared/simple_generated.rs`, which owns shared brace/semicolon item
  framing, generated-document/recovery/session wiring, projection cuts and
  opaque-region projection only for non-FullSyntax plans. Five generated
  frontends now sit behind `grammar-dev` (JS/Python/Go/Rust/C#). Rust and C#
  keep their own lexers, schemas, package manifests and cut markers. The
  procedural/engine TypeScript frontend is separate from those generated
  frontends: it remains registered as `typescript` on the shared JS/TS
  scanner/parser/spec core under `javascript`/`js_ts`, and M7 did not fork a
  duplicate TypeScript grammar. There is no public plugin ABI or multi-agent
  package isolation yet.
- M8–M12 extend the bounded opt-in portfolio to 11 languages: C, C++ and Java
  generated subset frontends (`frontends/{c,cpp,java}`) share package/
  generated-document infrastructure and `frontends/shared/decl_common.rs`; Vue and
  Svelte (`frontends/{vue,svelte}`) share the component lexer/parser
  (`frontends/component`) and expose template markup/style as explicit opaque/
  unsupported regions; `engine::mixed` owns region extraction, embedded JS/TS
  parse routing, source maps and query mapping. Generated package validation
  rejects unbound syntax token kinds unless a fallback binds them. No template/
  style full syntax, full-language parity, performance promotion or public
  plugin ABI is claimed.
- M13-A is COMPLETE in the bounded Core Improvement scope: the shared
  `lex_incremental.rs` edit path bulk-copies unchanged tail tokens for
  zero-delta edits and bulk-copies the tail checkpoint state arena once with
  checked `state_start` rebasing; non-zero-delta shifted-token/checkpoint/
  diagnostic handling is unchanged. Parser/tree/query/recovery/semantics
  contracts and production defaults are unchanged, allocator accounting is not
  physical RSS, and the result is not an M5 Gate C pass.
- M13-B is **TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE
  EXCEPTION**. H3 removes redundant checkpoint-offset storage and derives
  offsets from lossless tokens; H4 adds one schema-bound Go function-literal
  capability through existing function-type/block rules and separates top-level
  items from block statements, preserving checkpoint resumes without a new GLR
  cell; H5 enriches unresolved grammar-build diagnostics with source productions
  and lines. The frozen H4 implementation cap is exceeded and two compile-only
  sketches have unpredeclared experiment classification; campaign budget
  compliance is not declared PASS. No new frontend, default-feature change, or
  application adapter is included. See `M13-B-SCOPE.md` for the complete handoff.

## 7. Public surface and compatibility

Public engine entry points remain split by responsibility: `engine::frontend`,
`registry`, `session`, `document`, `projection`, `query`, `query_text`, `facts`,
`schema`, `budget`, `diagnostics`, `tree`, and grammar runtime helpers reached through
documented modules. Internal generated entry adapters are `pub(crate)` where
possible. The legacy `parse_outline`/`Language`/`ParseResult` and analysis
facade remain source-compatible compatibility surfaces.

Experimental E1/procedural/closure/compact/kernel/contract variants are not
part of the supported runtime surface; their `grammar::research` facade is
explicitly hidden. Qualification-only `parse_semantic*`/`SemanticTree` APIs are
retained as a separately named spike and should not be used for new product
integrations.

## 8. Known architectural debt and change map

Architectural limitations and accumulated debt are tracked with entry
conditions in [ROADMAP.md](ROADMAP.md); negative/rejected research is recorded
in [EXPERIMENTS.md](EXPERIMENTS.md), accepted trade-offs in
[DECISIONS.md](DECISIONS.md), and dated rationale/audits in `docs/archive/`.

| Concern | Start here | Verify with |
|---|---|---|
| Language schema, plan/capability validation | `src/engine/schema.rs`, `parse_plan.rs` | architecture rules, schema/query/core tests |
| Tree representation/validation/query | `src/engine/tree/`, `query.rs`, `facts.rs` | `core_engine*`, tree/schema validation tests |
| Whole-document/recovered/projected orchestration | `src/engine/document.rs`, `document/generated.rs` | generated/real-world coverage, recovery, checkpoint tests |
| Incremental session and reuse | `src/engine/session.rs`, `reuse.rs`, `session/` | session/checkpoint parity and randomized edit tests |
| CoreTree semantics/checkpoints/recovery | `src/engine/grammar/semantics/coretree_*`, `coretree_dispatch.rs` | `core_grammar_coretree_*`, depth, recovery, checkpoint suites |
| Grammar/LR/table generation/freshness | `src/engine/grammar/`, `codegen.rs`, `examples/grammar_codegen.rs` | grammar qualification, compression/fused/contextual tests |
| Generated JS/Python/Go/Rust/C#/C/C++/Java frontends | `src/engine/frontends/*`, `grammars/*.{gr,pkg}` | generated/real-world coverage, table freshness, projection/session suites, language oracles |
| Mixed-language components and embedded routing | `src/engine/mixed.rs`, `src/engine/frontends/{vue,svelte,component}/` | `m11_frontend_qualification` |
| Legacy outline/facts compatibility | `src/frontends/`, language modules, `src/analysis/` | `outline_compat`, `analysis_engine`, unified profile tests |
| Application runtime/workspace lifecycle and feedback | `src/application/` | `application_runtime`, `application_workspace`, `application_mixed` and feature-combination Clippy via `tools/check.sh` |
| Architecture/package/format constraints | `tests/architecture_rules.rs`, `tools/check.sh`, `Cargo.toml` | `tools/check.sh`, package-list hygiene |


### M14 application boundary

`ApplicationRuntime` owns active document sessions and application revisions;
returned snapshots/captures are compact DTOs rather than tree/source ownership.
Only the built-in JS, TypeScript and Python frontends use the incremental core
in the default application build; other supported languages use explicitly
labeled legacy-outline candidates. Under `grammar-dev`, Rust also routes through
the generated Rust Core frontend; this remains opt-in. `WorkspaceIndex` is
request-driven and stores
bounded declaration candidates, not source, trees or sessions. Callers explicitly
register files and remain responsible for filesystem discovery, symlink and
workspace-boundary policy. Candidate results are not cross-file resolution.
The existing JS/TS analysis layer is passed through as `RevisionedAnalysis`
without adding a competing semantic engine. M14 did not add a background worker,
persistent index, LSP, or production-default feature. The Pi extension and
Rust helper are a separate integration package; only the helper runs as a
subprocess. Neither adds a Pi dependency to the core library; lifecycle and
limits are documented in `PI-INTEGRATION.md`.
See [`M14-SCOPE.md`](M14-SCOPE.md) and [`M15-M16-SCOPE.md`](M15-M16-SCOPE.md)
for the complete gate/evidence records. M14's measurement-sequencing caveat
remains disclosed; no unqualified process-compliance claim is made.
