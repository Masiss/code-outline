# Code-outline — Architecture

**Authority:** This is the single living source for architecture, module
ownership, data flow, dependency boundaries and technical contracts. Product
goals/gates are in [PRODUCT.md](PRODUCT.md); behavior/interfaces/UX are in
[DESIGN.md](DESIGN.md); execution rules and commands are in [AGENTS.md](AGENTS.md).
Evidence, decisions and dated reports are records, not parallel guidance.

This document owns the approved architecture directions, module ownership,
dependency boundaries, data flow and technical contracts. It records the
architecture to preserve across implementation changes; it is not a checkpoint
report. Current implementation progress belongs in [ROADMAP.md](ROADMAP.md) and
the [development plans](docs/plans/README.md). Qualification results remain in
their dated records and are indexed by [docs/qualification/README.md](docs/qualification/README.md).

## 0. Owner-approved architecture vision and technical directions

These directions were approved by the owner on 2026-12-26. They are technical
directions, not numerical gates or a fixed subsystem inventory. Representation,
algorithms, caching, execution strategies, implementation organization,
materialization and grammar specialization remain open research frontiers
within the approved obligations and ownership boundaries. The overarching
principle is **minimal machinery, maximal useful capability**.

1. **Canonical language foundation with selective execution**, not mandatory
   full-tree materialization.
2. **Shared machinery with empirical parser-strategy competition** (owner
   decision ARCH-02, 2026-12-26): generated, procedural, hybrid and other
   parsing algorithms compete through experiments; declarative-first is not an
   architectural default. Language packages own language knowledge and
   observable behavior; specialized extensions remain allowed when justified.
3. **Shared intelligence machinery with language-specific semantics.**
4. **Minimal adaptive computation**; avoid generic computation engines and
   speculative infrastructure.
5. **Composable language regions with unified logical views.**
6. **Working-set-centric intelligence**: current file, open buffers,
   agent-active files and relevant dependencies; compact metadata for the
   remaining workspace.
7. **Expose and understand actual resource costs during research** before
   optimizing and establishing production protection; retain emergency safety
   limits.
8. **Algorithmic efficiency first**; selective parallelism based on actual
   benefits.
9. **Package-first extensibility**, inheriting PRODUCT.
10. **Experimental workload-oriented data representation.**
11. **Evolving parsing algorithms**; LR/GLR is the current baseline, not a
    permanent restriction.
12. **Composable intelligence primitives** that evolve from real language
    requirements.
13. **Revision consistency and semantic continuity** (owner decision ARCH-13,
    2026-12-26): distinguish observed source revision from successful analysis
    revision; source-integrity evidence is independent of parser cache lifetime.
    Retain transactional rollback contracts where APIs require them and never
    publish stale intelligence as current. Full-file recomputation is valid when
    cheaper; reuse existing intelligence and relink affected dependencies; no
    mandatory globally stable node identities.
14. **Selective intermediate representations**: choose a simple baseline and
    experimentally improve, merge or remove representations.
15. **Correct grammar first**; research grammar compilation, ambiguity,
    specialization and execution machinery.
16. **Error-tolerant parsing across the entire source**: preserve valid
    intelligence and report incomplete or invalid regions appropriately.
17. **Compact facts and selective relationship materialization**; research
    storage-versus-recomputation trade-offs. Owner decision ARCH-04
    (2026-12-26): file-level summaries and semantic differences are the
    research baseline; finer dependency tracking is investigated only with
    evidence of benefit.
18. **Native default, configurable ordered LSP/native providers and
    capability-aware fallback**; Neovim coexistence remains open.
19. **Progressive workspace discovery** without false completeness claims.
20. **Embeddable core and shared runtime** for official long-lived integrations.
21. **Long-lived research branches, experimental freedom and deliberate
    consolidation**; avoid accumulating experimental backends in production;
    default to one heavy Rust build/test/benchmark workload at a time.
22. **System-wide, problem-driven research**: investigate globally, identify root
    causes, evaluate alternatives across layers and simplify continuously.

Implementation may follow these directions through different representations
and algorithms while preserving the contracts below. Current progress and
measured limitations are maintained in the development plans and dated
qualification or research records. These directions do not alter PRODUCT scope,
numerical gates, correctness contracts, historical evidence or qualification
verdicts.

## 1. System identity and build profiles

`code-outline` is a Rust 2024 library (Rust 1.98+) with two coexisting layers:

1. **Legacy range-only outline/facts API** (default `outline`, optional
   `analysis`): declaration ranges/facts, not a persistent lossless tree.
   This remains a distinct API surface; compatibility guarantees are only those
   stated for the applicable release by PRODUCT.
2. **Core engine** (`src/engine/`): lossless lexing/parsing, immutable
   persistent trees, schema/request/plan validation, queries/facts, incremental
   sessions, recovery, projection, mixed-region routing and grammar tooling.
   Its module graph is independent of legacy modules.

Feature profiles (declared in `Cargo.toml`, never changed by docs):

| Profile | Meaning |
|---|---|
| `outline` (default) | Legacy outline facade + core engine + procedural JS/TS/Python frontends; no Serde. |
| `analysis` | Implies `outline`; Serde-backed analysis facts, deep JS/TS fact grammar, unified profiles. |
| `application` | Implies `outline`; revisioned document runtime, bounded in-memory workspace/relationship indexes and live checks; no Serde. |
| `application-serde` | Implies `application`; serialized application DTOs only. |
| `grammar-dev` | Opt-in grammar toolchain, generated tables/frontends, qualification harnesses and hidden research APIs; not a production default promotion. |
| `--no-default-features` | Featureless engine/frontend/shared scan/span leaves; legacy/analysis facades absent. |

Runtime dependencies are `memchr`, `unicode-ident`, and optional `serde` for
`analysis`/`application-serde`; `serde_json` is dev-only. Library source must
remain free of `unsafe`; enforcement and verification are owned by
[AGENTS.md](AGENTS.md).

### Frontend and profile boundaries

Feature profiles define which frontend families and application surfaces are
available. Language registration does not imply full syntax coverage or
qualification. Frontend ownership belongs to the registry and the modules
listed below; current per-language implementation and qualification state is
tracked in [parser-and-grammar.md](docs/plans/parser-and-grammar.md) and the
qualification records. Do not infer product capability from feature presence.

## 2. Ownership boundaries

The following responsibilities are architectural boundaries. Internal modules,
files and representation may move or be reorganized while these ownership and
dependency obligations remain satisfied.

| Conceptual owner | Responsibility and boundary |
|---|---|
| Legacy public facades | Preserve the range/fact API surfaces specified by PRODUCT/DESIGN. The legacy outline value layer remains a leaf and is not imported by Core. |
| Core engine | Own source coordinates, language schemas, requests/plans, parsing, lossless syntax, recovery, projections, facts, queries, incremental sessions, budgets and fallback semantics. It does not depend on application or legacy analysis/frontend layers. |
| Language frontends | Own language syntax, scanner/parser mapping, schema roles, recovery details and language-specific declaration/fact policy; shared engine code owns common mechanics, not language meaning. |
| Optional analysis layer | Own its analysis facts and adapters without changing default Serde behavior or importing that layer into the Core engine. |
| Application layer | Own revisioned document lifecycle, explicit bounded indexes, deltas and conservative checks. It composes engine/frontends and does not create a competing parser/resolver. |
| Integrations | Compose the library through explicit protocols. Pi helper/extension code remains outside the library dependency graph. |
| Grammar and research tooling | Own opt-in grammar validation/code generation and qualification-only experiments; generated/research paths are not silently promoted to production surfaces. |

The source tree is free to change within these boundaries. Current file-level
navigation is an execution aid, not an additional ownership or compatibility
contract.

## 3. Data flow and execution paths

### 3.1 One-shot parse and document path

The engine validates a parse request and frontend capability before processing
source. Lexical analysis, recognition, recovery, projection and requested output
construction are coordinated under one declared budget. Frontends own language
mapping and syntax policy; shared engine machinery owns common orchestration,
accounting and fallback contracts. Speculative or unsupported paths must leave
caller-visible state and budgets consistent with the request contract.

### 3.2 Parser semantics and execution strategy

Owner-approved directions ARCH-02 and ARCH-11 allow empirical competition
among parser algorithms and execution strategies. No particular LR/GLR runtime,
table layout, reducer, cache or acceleration is the protected correctness
truth. The observable parse contract is authoritative: alternative strategies
must preserve accepted syntax, losslessness, diagnostics, status, coverage and
logical accounting, and must fall back explicitly when they cannot establish
those results. Derived accelerations preserve equivalence with their applicable
reference. Acceleration artifacts are checked against their applicable
reference/schema identity and rejected or fall back when incompatible. Replacing
an applicable correctness reference requires evidence supporting the new basis.
`grammar::research` remains hidden/non-canonical; the
`SemanticTree`/`parse_semantic*` spike remains qualification-only and is not a
built-in frontend surface.

### 3.3 Incremental path

An edit is validated against the session source and revision. The session may
reuse lexical or structural work only when it can establish compatible state,
boundaries and source mapping; otherwise it widens the reparsed region or falls
back to a canonical parse. Recovered state does not categorically prohibit
reuse: localized reconstruction is permitted when the changed region and all
carried diagnostics and structure can be attributed safely. Reuse must preserve
the same observable result as a fresh parse, including tree structure, token
inventory, diagnostics and status. Fallback reasons and work accounting remain
observable. The binding correctness and accounting requirements are in
[C6](#c6-incremental-parsing); algorithm and cache choices remain implementation
details unless separately approved as an architecture contract.

### 3.4 Recovery, projection and mixed regions

Recovery is bounded and progress-guaranteed. Invalid input retains covered
source, emits diagnostics and `Recovered`/`Partial` status, and preserves later
declaration reachability where synchronization permits. Unsupported or opaque
regions remain explicit coverage uncertainty.

Projection and included-range processing preserve source-coordinate and schema
contracts. Mixed-language processing identifies regions, routes supported
embedded languages and maps diagnostics/queries back to source coordinates.
Spans crossing a mapping boundary are explicitly unmappable; unsupported
regions are never silently presented as parsed source.

## 4. Dependency boundaries

The engine is independent of the application layer and legacy frontends. Engine
code must not import `application`, `analysis`, legacy `frontends`,
`component`, `lexer` or `outline`. Legacy frontends must not import `analysis`
or `component`; `src/outline.rs` remains a leaf. The application layer may
compose the engine, legacy outline and optional JS/TS analysis, but must not
introduce a second parser or resolver. Generated tables are outputs of
`grammar_codegen` and are never hand-edited. These are architecture
requirements; execution and automated-enforcement coverage are owned by
[AGENTS.md](AGENTS.md).

Ownership direction: canonical core owns immutable trees, schemas, requests,
budgets, source maps and execution contracts; frontends supply language mapping
and schema hooks; grammar/table acceleration is derived and fallback-guarded;
applications/integrations compose the library without changing defaults.

## 5. Technical contracts

These clauses are binding for current code and supersede the former standalone
`docs/CORE-CONTRACTS.md`; contract changes require source/tests and an ADR.

### Cross-cutting architecture invariants (T1–T10)

These invariants apply across current and future research/implementation; they
are constraints on designs and evidence, not a separate gate matrix. Existing
contracts below and in tests are their current enforcement points.

- **T1 — Avoid unjustified duplicated computation.** Do not repeat parse,
  projection, analysis or index work without a measured reason or reuse
  contract; shared machinery is preferred over duplicate execution variants.
- **T2 — Dependency-aware invalidation.** Invalidate or reuse only what recorded
  lexical/parser/index dependencies and validated descriptors permit; widen or
  recompute when dependencies are uncertain.
- **T3 — Incremental/fresh equivalence.** Incremental syntax results must match
  fresh parsing under the defined structural/lossless/diagnostic equivalence;
  syntax reuse never silently implies semantic equivalence (C6).
- **T4 — Transparent computation accounting.** Budgets, limits, fallback causes,
  retained/measured memory and work counters are explicit and distinguish
  logical accounting from physical resources (C8, C11).
- **T5 — Revision consistency.** Results, snapshots and cached facts name the
  exact revision/source they describe; stale data is rejected or marked, never
  presented as current. Observed source revision, successful analysis revision
  and artifact/cache lifetime are distinct concepts; source-integrity evidence
  must not depend on parser-cache retention (C1, C18, DESIGN §1.3).
- **T6 — Failure/cancellation-safe publication.** Transactional APIs preserve
  their committed source/revision state on rejected, cancelled, budget-exhausted
  or failed operations; publication is all-or-nothing at the API boundary
  (C4, C6, C18). Runtime/workflow APIs may separately observe newer source while
  exposing only the latest successful analysis revision and must not present
  stale analysis as current.
- **T7 — Physical memory reclamation under churn.** Dropped sessions, snapshots,
  workspaces and caches release retained/backing memory under edit/connect
  churn; logical byte accounting is not a substitute for physical reclamation
  evidence (C6, C8, C18).
- **T8 — Explicit and correct fallback.** Unsupported, uncertain, ambiguous or
  resource-limited paths fall back only to a declared compatible path and
  report status/coverage; never to an unrelated language/parser or silent
  completeness (C4, C7, C9, C11).
- **T9 — Adversarial robustness.** Malformed/ambiguous/large/deep/cyclic or
  otherwise hostile inputs, edits, packages and queries terminate with bounded
  work/recursion, no panic/corruption and explicit outcomes (C7, C8, C12).
- **T10 — Evidence-based architectural decisions.** Material changes to
  representations, algorithms, ownership, module boundaries or core
  architecture require recorded rationale/evidence (ADR/experiment record);
  local optimizations that create systemic debt are not retained without
  justification.

### C1. Source, coordinates, edits and ranges

- Byte offsets are UTF-8 byte offsets unless explicitly derived (line/column,
  UTF-16). External offsets/spans are validated at boundaries; invalid or
  out-of-order spans are rejected rather than clamped.
- Source size is capped at `u32::MAX`; exceeding returns `ParseError::SourceTooLarge`
  (or equivalent) before any partial result is claimed.
- `Edit` application validates revision, UTF-8 boundaries, ordering and
  resulting length; old snapshots remain valid for old source.
- Ranges in a result are tied to the declared source revision; revision identity
  is separate from content fingerprints (`SourceId`/hash is not proof of source
  equality for reuse).
- Observed source revision and successful analysis revision are separate
  identities where a runtime/workflow accepts a source attempt for observation
  but analysis does not commit. Invalid/stale preconditions and cancellation
  rejected before source observation do not create a new observed revision.
  Transactional APIs retain rollback semantics; source-integrity evidence must
  survive parser-cache eviction and analysis failure (ARCH-13).

### C2. Lexical contract

- Lexing is lossless: every source byte belongs to exactly one token/trivia/
  error/gap under the declared included-source contract; trivia ownership is
  deterministic.
- Incremental lexing must converge to the same token/state/document as a fresh
  lex. If scanner state or convergence cannot be proven, widen the relex region
  or fall back. The checkpoint and state representation are implementation
  choices.
- When lookahead examines source and later backs up to a shorter token, edits
  overlapping that examined input must invalidate or revalidate the token; stale
  lookahead cannot be reused as if it were independent of the edit.
- Outline/facts APIs need not materialize a full syntax tree. Event/sink
  contracts require balanced open/close, valid field IDs, source-ordered
  monotonic spans and deterministic output.

### C3. Language specification, schema, grammar, projections and policy

- `LanguageSpec` owns versioned node/token/field IDs, cardinalities,
  projection/recovery metadata and declared capabilities. Built-in and external
  schemas are validated at trust boundaries; registry rejects empty/duplicate
  ids or invalid specs.
- `ParsePlan` requests are orthogonal dimensions: language/dialect, entry point,
  requested outputs, recognition depth/included regions, representation/
  retention, recovery policy, resource limits and optional prior snapshot+edits.
  The planner validates support, expands recognition dependencies and reports
  unsupported/capabilities explicitly; the legacy outline surface remains a
  separate API rather than an implicit overload of the general request model.
- Grammar/package manifests own schema extensions, terminal bindings/fallbacks,
  recovery policy, flattened wrappers, package identity and optional
  parser-state automatic-semicolon policy. Validation rejects unbound syntax
  token kinds unless fallback binds them, and rejects malformed ASI metadata.
- Generated grammar/package artifacts validate binding, schema and recovery
  invariants before use. External metadata and untrusted tree boundaries are
  validated; implementation and artifact assembly may evolve while preserving
  those checks.

### C4. Parser execution, events, ambiguity and accounting

- Observable parse semantics and logical accounting are the contract across
  parser algorithms and execution strategies. Hidden research variants remain
  non-canonical until owner-approved and qualified.
- Parser output statuses `Complete`, `Recovered`, `Partial`, `Cancelled`,
  `Unsupported`, `ResourceExceeded` are distinct; resource/ambiguity/recovery
  failures never masquerade as `Complete`.
- `ParseBudget`/`ParseLimits` bound tokens, nodes, parser steps, stack/depth,
  branching/speculative work, diagnostics, recovery attempts and related
  work. Exhaustion returns explicit status/diagnostic, never silent truncation;
  zero-width insertions are guarded against repeating at the same state/position.
  Physical/virtual multi-range dispatch shares remaining additive request limits
  across subparses instead of resetting per-range budgets and overshooting.
- Cooperative cancellation uses normalized `engine::cancel::CancelToken` polled
  by parser budgets and incremental/application edits/analysis/checks. A
  cancelled parse/edit returns `ParseStatus::Cancelled`/`AppParseStatus::Cancelled`
  and leaves committed source/revision/tree/index state unchanged; retrying with
  larger limits or after cancellation clears is the recovery path and must not
  mutate prior committed state on budget failure.
- Events are balanced, field-valid per kind, source-ordered, monotonic and
  deterministic; streaming sinks support outline/facts/query without a
  persistent CST/token vector.

### C5. Persistent lossless syntax tree

- Full-syntax results provide a lossless syntax representation bound to their
  exact source revision. Outline/facts/selective requests are not required to
  materialize that representation.
- Invariants: non-missing leaves plus explicit gaps/error spans reproduce the
  declared included source byte-for-byte; every byte belongs to one leaf/error/
  gap; sibling extents are ordered/non-overlapping; parent width equals the sum
  of child widths; missing tokens are zero-width and distinguished; opaque
  regions carry explicit flag/span/reason/deferred descriptor; partial syntax
  never masquerades as complete.
- Node identity is revision-relative, not occurrence identity; legacy
  positional `ScopeId`/declaration identities are not stable syntax IDs.
- Storage representation may evolve if traversal, source binding, reclamation,
  edit retention, deep-tree safety and declared physical-to-live memory bounds
  remain valid. Stale adjusted-width trees are never exposed. Queries remain
  read-only, deterministic, bounded and able to expose missing/error/opaque
  structure.

### C6. Incremental parsing

- An edit is validated against its source revision. Reuse is allowed only when
  the implementation can prove that relevant source, lexical/parser state,
  included ranges, embedding context, examined lookahead and recovery/boundary
  dependencies remain compatible. Widen or fully reparse when proof is
  incomplete; no particular reuse descriptor, checkpoint, cache or reparse-unit
  representation is required.
- Incremental results must equal a fresh parse for the requested contract:
  lossless yield, kinds/fields/spans, trivia/missing/error structure,
  diagnostics under documented normalization, requested projections, status
  and coverage. Syntax equivalence does not imply semantic/CFG incremental
  correctness; whole-file semantic recomputation is valid until separately
  proven.
- Included-range edits are validated and old snapshots remain valid. Sessions
  are single-writer per revision; any shared state has explicit ownership,
  invalidation and retention semantics. Reuse/fallback and retained/physical
  memory costs remain observable.

### C7. Error recovery, diagnostics and partial results

- Recovery is bounded, progress-guaranteed and language-aware through schema
  metadata/sync sets; invalid input yields lossless covered error/missing
  structure, diagnostics and `Recovered`/`Partial`; later declarations remain
  reachable. No recovery path may loop without progress or drop source coverage.
- Diagnostics carry stable kind/span/message semantics and never claim certainty
  beyond evidence; opaque/unsupported regions are coverage uncertainty, not
  syntax errors. Partial results must state coverage/limits explicitly.

### C8. Memory, budgets, dependencies, features and safety

- Budgets/limits are explicit and configurable in API types (`ParseLimits`,
  `RuntimeLimits`, `IndexLimits`, `RelationshipLimits`, `CheckLimits`); limit
  hits are observable, not silent.
- Logical accounting is distinct from physical RSS/reclamation. Resource claims
  identify the metric and process boundary; snapshot/cache retention respects
  the applicable bounds. Accounting representation may evolve while preserving
  observable limits and truthful measurement.
- Default `outline` remains Serde-free; `application` does not pull Pi or
  extension code into the library; generated/research code remains gated.
  Library source remains free of `unsafe` and uncontrolled hidden state.

### C9. Public compatibility contracts

- Existing legacy `outline` and `analysis` public surfaces remain
  source-compatible until an explicit versioned migration is approved. Legacy
  adapters preserve their established outputs and status contracts; new Core
  statuses remain in the Core API.
- Legacy surfaces remain distinct from Core APIs; new Core APIs are not lossy
  overloads of legacy types. Core 0.1 carries no blanket public API
  backward-compatibility commitment.
- `src/outline.rs` remains a leaf value module. Grammar/runtime research and
  qualification spikes are not supported public integration surfaces unless
  explicitly promoted by owner direction.

### C10. Frontend packages and ownership

- Language frontends own syntax, schema-role and declaration/fact policy.
  Shared engine machinery owns common orchestration and may not invent
  language-specific syntax or semantic meanings. Application/integration layers
  consume declared frontend capabilities and do not maintain copied keyword or
  syntax-policy lists or a competing parser/resolver.
- Shared machinery is preferred where semantics align, but language-owned
  representations and specialization remain valid when evidence supports them;
  do not force a uniform grammar or fact representation.
- Grammar packages are bounded data inputs under the opt-in grammar tooling.
  This does not establish an arbitrary native-code plugin ABI, automatic
  downloads or isolation guarantee.

### C11. Selective parsing, requests, projections and facts

Distinguish four operations: (1) **included ranges** define parsed source
regions; (2) **recognition selection** avoids grammar work; (3) **materialization
selection** avoids constructing representations; (4) **query selection** filters
an already-built representation and is not selective parsing. Report
recognition/materialization/retention selectivity independently and do not claim
selective parsing from materialization/query reductions alone.

Requests validate language, entry point, outputs, included regions, plan,
retention, recovery and resource limits. Unsupported capability, partial status
and opaque coverage remain explicit. A diagnostic-oriented API may omit
persistent tree retention, but snapshots, facts and any temporary query path
remain tied to the committed source revision and the same observable parse
contract. Language-owned facts are produced by frontends; application code does
not duplicate syntax policy.

### C12. Automated verification contract

Architecture invariants require regression evidence at the boundaries they
protect. Verification reports identify source, feature profile, tests actually
run and any skipped or unmeasured dimensions; an unselected test or an
improvement alone is not evidence of a gate result. Exact commands, gate
process, qualification independence and enforcement coverage are owned by
[AGENTS.md](AGENTS.md) and the qualification records.

### C13–C15. Shared execution state, bindings and reuse identity

- Grammar execution parity and exactness checks remain qualification
  infrastructure under `grammar-dev`, not a default production surface.
  Algorithm-specific tables, binding structures and packed representations are
  not frozen architecture contracts; observable semantics and logical
  accounting remain invariant across implementation strategies.
- `SemanticTree`/F3 spike APIs remain qualification-only; representation changes
  require identity separation, source-revision validation, reusable evidence
  outside syntax-node layout and full-reparse equivalence.
- Content, structure and reuse identity are distinct: revision identity is not
  content equality; digests are comparison hints, not proof of byte/syntax
  equality.

### C16. Textual structural query layer

`engine::query_text` compiles bounded S-expressions against `LanguageSpec` and
executes read-only over immutable `CoreTree`. Node/token/field names resolve via
schema; unknown names, malformed syntax, unsupported predicates and top-level
quantifiers return `QueryCompileError` with byte offset without mutating schema/
tree. Supported surface: named node/token patterns, `_`, string token literals,
field prefixes, captures, alternation, child quantifiers, dependency-free
predicates (`#eq?`, `#not-eq?`, `#starts-with?`, `#ends-with?`, `#contains?`,
`#not-contains?`, `#any-of?`), optional span filter and `QueryLimits
{max_steps,max_captures}`. Execution is deterministic/source-ordered, bounded,
read-only; limit hits return `QueryError::LimitExceeded`; range filter requires
matched root/capture span within range. Typed `query::Pattern` semantics remain
unchanged; `DocumentSnapshot::query_text` and `IncrementalSession::query_text`
are additive. Token-field limitations follow tree representation (token fields
match kind/text/predicates).

### C17. Package-declared automatic semicolon insertion (ASI)

Generated packages may bind a terminator terminal and restricted/forbidden/
non-terminating line boundaries. Validated metadata defines insertion and
recovery behavior: restricted boundaries permit a zero-width terminator only
when the parser can accept it; forbidden boundaries reject continuation and
enter bounded recovery; default insertion applies at a line break, `}` or EOF
only when the raw token cannot continue and the terminator can. A declared
`non_terminating_after` boundary suppresses fallback when the raw token cannot
continue. Accepted raw tokens and explicit terminators are not followed by a
redundant insertion. Synthetic terminators consume no source bytes, trivia
ownership stays deterministic, losslessness/byte ranges hold, and resumed
parses equal fresh parses.
Manifest validation rejects undeclared terminals, boundary metadata without a
terminator, self-restrictions, duplicates and overlapping restricted/forbidden/
non-terminating entries. Language-specific application and coverage are tracked
in the [parser and grammar plan](docs/plans/parser-and-grammar.md).

### C18. Application runtime and workspace intelligence

`application` is opt-in and implies `outline`; `application-serde` adds
serialization without introducing Serde into the default profile. The layer
composes existing engine/frontends and does not create a competing
parser/resolver or pull Pi integration code into the library.

`ApplicationRuntime` owns document IDs, revisions and transactional publication.
`open` creates a document without an expected revision; `snapshot` reads the
current snapshot without one; edits, declarations, queries and close use the
expected current revision. Rejected/stale operations do not mutate committed
source/revision; a successful committed edit advances once. Observed source and
successful analysis revisions remain distinct when source has been observed but
analysis did not commit. A cancellation rejected before source observation does
not create an observed revision. Snapshots are detached; results must identify
the revision and coverage they describe.

`SourceBoundOutline` binds a language and source identity, not a runtime
revision. It checks those identity fields before publication but cannot prove
that a supplied `ParseResult` was produced from the source; that correspondence
remains a trusted-caller precondition. Runtime revision validation is separate.
A source identity hash is integrity evidence, not adversarial equality proof.

The runtime owns artifact producer selection for an active document revision;
consumers such as the Pi helper use the runtime-owned artifact for that revision
when available. An unavailable or unsupported artifact may use an explicit
fallback with uncertainty, but consumers must not silently switch producers by
language or size. Frontends own lowering and language policy. The helper must
not infer that parser-cache eviction means source changed.

Source-integrity blocking is allowed only when source identity changed or source
deletion invalidates the edit evidence. Revision mismatch alone triggers
revalidation where possible and does not justify blocking if the source still
matches. Stale analysis/candidates, cache eviction and helper unavailability do
not independently justify blocking. Semantic feedback remains advisory.

`WorkspaceIndex` is explicitly registered, bounded and in-memory; callers own
file discovery and path/security checks. Registered-input completeness is not
workspace-wide completeness. Rejected entries and coverage remain explicit.

### C19. Relationship intelligence and live checks (application)

Relationship APIs expose bounded lexical facts and cross-file impact candidates
from declarations, imports/exports and supported binding scopes. Candidates are
not semantic bindings or compiler conclusions; ambiguous, unresolved,
unsupported and incomplete coverage remain explicit. Cross-file updates are
revision/source-identity aware; invalidated facts are not published as current.

File-level observable-interface summaries and semantic differences are the
approved baseline for dependency reasoning (ARCH-04). Recomputing a whole-file
summary is valid when cheaper or safer; no globally stable syntax-node identity
is required. Local declaration/binding changes may be incrementally applied only
when validated against the fresh parse and current source identity.

Live checks emit bounded findings with evidence and optional structured
`CheckFix`. Unsupported or uncertain rules remain unknown, not confirmed.
Product qualification state and release applicability are owned by PRODUCT and
current development/qualification plans.


## 6. Architecture evolution and implementation state

The cross-cutting invariants T1–T10 and technical contracts C1–C19 define the
architecture obligations. Implementation gaps, language coverage, performance,
resource measurements and qualification readiness are mutable state and belong
in the [development plans](docs/plans/README.md) and dated records linked by the
[qualification index](docs/qualification/README.md). A source change that
preserves these approved contracts does not require an architecture-document
change solely because its internal algorithm, cache or module layout changed.
Changes to approved direction, contract meaning, ownership boundaries or
dependency rules require owner authorization and a recorded decision.
