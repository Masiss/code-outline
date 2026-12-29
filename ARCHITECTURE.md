# Code-outline — Architecture

**Authority:** This is the single living source for architecture, module
ownership, data flow, dependency boundaries and technical contracts. Product
goals/gates are in [PRODUCT.md](PRODUCT.md); behavior/interfaces/UX are in
[DESIGN.md](DESIGN.md); execution rules and commands are in [AGENTS.md](AGENTS.md).
Evidence, decisions and dated reports are records, not parallel guidance.

**Current checkpoint:** implementation through M32 (`a5cb006`), docs close
`f9f7551`, plus post-checkpoint-96 language-breadth development campaign
(2026-12-28; see [docs/research/CAMPAIGN-LANGUAGE-BREADTH-20261228.md](docs/research/CAMPAIGN-LANGUAGE-BREADTH-20261228.md))
and Wave 1 Core L1/L2 foundation
(2026-12-28; see [docs/research/WAVE1-CORE-L1-L2-FOUNDATION-20261228.md](docs/research/WAVE1-CORE-L1-L2-FOUNDATION-20261228.md));
default feature `outline`. This document describes current source,
not the 0.1 target. M31 mandatory gates passed on their audited checkpoint;
M32 remains OPEN/NOT PASS and historical campaign verdicts are unchanged. The
gap audit against PRODUCT 0.1 is recorded in
[docs/PRODUCT-0.1-GAP-MATRIX.md](docs/PRODUCT-0.1-GAP-MATRIX.md); the
2026-12-26 vision audit and research direction are in
[docs/ARCHITECTURE-AUDIT-20261226.md](docs/ARCHITECTURE-AUDIT-20261226.md).

## 0. Owner-approved architecture vision and technical directions

These directions were approved by the owner on 2026-12-26. They are technical
directions, not numerical gates or a fixed subsystem inventory. Representation,
algorithms, materialization and grammar specialization remain open research
frontiers. The overarching principle is **minimal machinery, maximal useful
capability**.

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

Current code implements a subset of these directions and also contains legacy
and research paths. This document distinguishes actual current architecture
from target direction; the dated audit records implementation facts, measured
evidence, limitations, hypotheses and proposed research directions. These
directions do not alter PRODUCT scope, numerical gates, correctness contracts,
historical evidence or qualification verdicts; M32 remains OPEN.

## 1. System identity and build profiles

`code-outline` is a Rust 2024 library (Rust 1.98+) with two coexisting layers:

1. **Legacy range-only outline/facts API** (default `outline`, optional
   `analysis`): declaration ranges/facts, not a persistent lossless tree.
   Existing public types and behavior are compatibility surfaces.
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
`analysis`/`application-serde`; `serde_json` is dev-only. No `unsafe` exists in
library source.

### Current language routing

| Language | Default `outline` | `application` runtime | `grammar-dev` engine |
|---|---|---|---|
| JavaScript, TypeScript, Python | Legacy outline + procedural engine frontend (`javascript`, `typescript`, `python`) | Incremental Core | Procedural + opt-in generated JS/Python frontends |
| Rust, C, C++, Java, C#, Go | Legacy outline only | `ApplicationRuntime` Core backend for all six under `grammar-dev`; legacy outline (`OutlineOnly`) when `grammar-dev` is not built | Opt-in generated frontends (`c-generated`, `cpp-generated`, `java-generated`, `csharp-generated`, `rust-generated`, `go-generated`) with declaration lowering on every primary frontend (shared schema-field lowerer for Go/Rust; language-owned token-header lowerer for C/C++/Java/C#) |
| Vue, Svelte | Legacy component outline | Legacy outline backend when `grammar-dev` is not built; Core component backend with script-delegated declaration lowering under `grammar-dev` | Component frontends with shared structured template markup, structured CSS-family style parsing, embedded JS/TS/TSX routing and script-region declaration lowering |

Generated frontends are bounded subsets, not full-language or Tree-sitter
parity; Go now uses structured canonical LR(1) tables with contextual brace
terminals (M32 Gate F audit), while style embedding and other subsets remain
explicitly bounded. `legacy_language_support()` advertises full-syntax capability only for
JS/TS/Python by default. The engine registry is deterministic and sorted by id;
custom frontends validate their `LanguageSpec` on registration.

## 2. Ownership and module map

| Path | Responsibility |
|---|---|
| `src/lib.rs` | Crate root; feature-gated facades and always-compiled leaves/engine. |
| `src/outline.rs`, `src/language.rs`, `src/span.rs`, `src/scan.rs`, `src/component/` | Legacy public values and shared leaf types; `outline.rs` is a leaf module. |
| `src/frontends/`; `src/c/`, `src/cpp/`, `src/csharp/`, `src/go/`, `src/java/`, `src/python/`, `src/rust.rs`, `src/lexer/` | Legacy outline scanners and compatibility dispatch; never imported by `engine`. |
| `src/analysis/`, `src/unified.rs` | Optional analysis facts, deep JS/TS fact grammar and unified profiles (`analysis` only). |
| `src/application/` | Opt-in document runtime, workspace/relationship indexes, deltas and conservative live checks (`application` only). |
| `src/engine/source.rs` | Source revisions, edit validation and UTF-8 byte coordinates. |
| `src/engine/schema.rs`, `parse_plan.rs`, `budget.rs`, `diagnostics.rs` | Language schemas/capabilities, request/plan contracts, budgets/limits, statuses/diagnostics. |
| `src/engine/lex.rs`, `lex_incremental.rs`, `parser_cursor.rs`, `parser_support.rs`, `events.rs` | Lossless tokenization, incremental lex convergence, parser cursors/event buffers. |
| `src/engine/tree/` (`mod`, `forest`, `inspect`, `leading`, `validate`, `walk`) | Immutable `GreenNode`/`CoreTree`, traversal, validation and queries. |
| `src/engine/query.rs`, `query_text/`, `facts.rs` | Typed structural queries, bounded textual S-expression queries and extracted syntax facts. |
| `src/engine/frontend.rs`, `registry.rs` | Frontend trait, one-shot entry points, built-in sorted registry and language mapping. |
| `src/engine/document.rs`, `document/generated.rs` | Shared whole-document/projection orchestration, speculative fallback, recovery/prefix mapping and top-item flags. |
| `src/engine/projection.rs`, `grammar/semantics/coretree_*` | Cut-driven keyed field projection; CoreTree semantic parsing/recovery/checkpoint dispatch. |
| `src/engine/session.rs`, `session_state.rs`, `reuse.rs`, `session/` | Persistent `IncrementalSession`, snapshots, reuse candidates/descriptors, validated local replacement and compact diagnostic-summary `DiagnosticSession`. |
| `src/engine/grammar/` | Grammar parsing/validation, LR(1)/LALR(1) construction, codegen, static tables, runtime/GLR and qualification helpers. |
| `src/engine/package_loader.rs` (`package_loader/*`) | Bounded versioned out-of-tree data-package discovery/validation and lazy dynamic generated frontends over built-in base tokenizers (grammar-dev only). |
| `src/engine/grammar/semantics/` | Canonical CoreTree semantic path plus the non-production `SemanticTree`/`parse_semantic*` qualification spike. |
| `src/engine/js_lex/` | Shared dependency-free JS/TS scanner; legacy `frontends/js_ts/lex/engine.rs` is a compatibility re-export. |
| `src/engine/frontends/javascript/outline_projection/`, `src/engine/frontends/python/outline_projection/` | Frontend-owned streaming JS/TS and Python declaration projections over shared token/cursor ABI (`engine::frontends::shared::outline_stream`) emitting neutral `DeclarationFact`s and spans; legacy `frontends/js_ts/outline/` and `src/python/` are thin compatibility adapters to legacy outline result types. |
| `src/engine/frontends/` | Procedural JS/TS/Python frontends; generated JS/Python/Go/Rust/C#/C/C++/Java subsets; Vue/Svelte/component frontends; shared generated/declaration helpers (`shared/decl_lowering.rs` schema-field lowering, `shared/decl_tokens.rs` token-header helper, `component/declarations.rs` script-region delegation). |
| `src/engine/regions.rs` (`regions/component.rs`), `mixed.rs` | Shared byte-safe component region/dialect descriptors, embedded-language parse routing, source maps and mapped queries. |
| `src/engine/e1_tooling.rs`, `grammar/runtime/compact*`, `kernel.rs`, `closure.rs`, `e1_*` | Qualification/research support; non-canonical variants only through `grammar::research`. |
| `integrations/pi/`, `integrations/pi-helper/` | Separate opt-in Pi extension and Rust JSONL sidecar; no Pi dependency in the library. Helper context/outline responses reuse the live document's cached parsed outline and materialize only focus/first declarations. |
| `tests/`, `examples/`, `tools/`, `grammars/`, `experiments/` | Contract/qualification suites, probes, declarative grammars and frozen experiment assets. |

## 3. Data flow and execution paths

### 3.1 One-shot parse and document path

`frontend::parse` validates the request, checks frontend support before lexing,
tokenizes losslessly and selects a `ParsePlan`. For clean whole-document work,
`document::try_fast_document` may run an optional frontend document hook on a
cloned speculative budget; unsupported/dirty/ambiguous/partial/mismatched
results discard it and leave the caller budget untouched. The module driver
owns top-item flags, fallback accounting and per-item parsing.

The generated document protocol lives in `document/generated.rs`: a frontend
supplies terminal mapping, structure cuts and projection rewrite hooks; shared
code owns clean/recovered/prefix decisions, width/diagnostic accounting, resume
validation and fallback. On an unrecoverable program error a validated
completed top-level prefix may be salvaged and the suffix resumed through the
canonical item path; ambiguous/invalid/session cases stay canonical.

### 3.2 Canonical semantics and derived acceleration

Correctness truth is the scalar LR/GLR reference runtime and canonical CoreTree
semantic construction path: scalar stateful reference (with resume), explicit
stack strategies, conflict-triggered bounded GLR, deterministic error
accounting, semantic input preparation, in-place transparent reduction
specialization, bounded transparent-tail recipe cache, recovery/prefix salvage
and checkpoint snapshot/resume. Compact/fused tables and recognition kernels
are derived accelerations; fused tables carry the source `ParseTable` digest
and fall back to the reference on mismatch or error/conflict/unsupported cells.
`grammar::runtime` exposes canonical types; non-canonical compact/kernel/contract
and E1/closure helpers are only through the hidden `grammar::research` facade.
`grammar::semantics::SemanticTree` / `parse_semantic*` are a qualification spike,
not used by built-in frontends.

### 3.3 Incremental path

`IncrementalSession` validates edits against source/revision, updates the source
snapshot, relexes locally where convergence is proven and reparses only
certified changed regions/items. `ReuseCandidate`/`ReuseDescriptor` and
`session/reuse_collector.rs` capture structural/state evidence; reuse requires
matching lexical/parser context and clean boundaries, otherwise widen or fall
back to fresh parsing. Incremental results must match fresh parsing
structurally, diagnostically and in status. Frontends declare synthetic layout
tokens valid at module/item boundaries (for example Python `INDENT`/`DEDENT`)
and reject reuse when the following boundary is such a layout token, so
trailing layout/trivia ownership matches fresh item parsing. Python reuse
boundary checks also reject line-leading punctuation other than decorators,
which may continue/repair a malformed preceding statement. Recovered/error tree
nodes are never partially salvaged into reuse candidates (their diagnostics are
not encoded in clean descendants); while the previous session state is not
`Complete` or contains diagnostics/recovered/partial flags, non-trivial edits
use a conservative fresh parse of the lexed token stream, report an explicit
fallback reason, and resume local reuse once the document is clean. Checkpoints live in `grammar/semantics/coretree_checkpoint*`;
retained-byte accounting counts shared nodes once across session checkpoints
with one reusable traversal scratch bounded by retention limits. Incremental
lexing reserves bounded edit-derived headroom and projection collapse
precomputes synthetic-span output length. Current optimizations include
prefix-preserving in-place lex for eligible JS/TS appends/unchanged-suffix edits
and direct immutable-tree reuse for document-invariant trivia/literal edits
(JS/TS); all other cases use the general incremental/fresh path. For small
clean documents with fewer than `CHECKPOINT_STRIDE` tokens (no interior sparse
checkpoint), tail convergence at an old token boundary is validated by replaying
the old lexer from token 0 for at most one stride and comparing the
reconstructed normalized state/horizon; checkpoint layout stays sparse and the
larger-document in-place prefix path is unchanged.

### 3.4 Recovery, projection and mixed regions

Recovery is bounded, progress-guaranteed and schema-driven through sync sets;
invalid input yields lossless covered `ERROR`/`MISSING` structure, diagnostics
and `Recovered`/`Partial` status, and later declarations remain reachable.

Projection (`Surface`, `Outline`) removes selected spans/bodies while preserving
lossless coverage and schema-valid structure. Language scanners compute cuts
once; layout/projection hooks own language-specific cut/rewrite decisions and
zero-width token boundaries; `projection.rs` performs shared collapse/pruned
rewrite. Clean projected parses use borrowed prepared views; fallback/sessions
use validated item paths. Nested JS template and Python f-string interpolation
emit segments and non-restartable inner contexts preserving outer checkpoints.

`engine::mixed` extracts component regions, routes embedded JS/TS parsing,
maps embedded spans to original source and routes queries. Vue/Svelte template
markup is parsed into structured component elements by the shared component
parser; CSS-family style regions parse into structured rules/selectors/declarations
(basic recovery; unsupported dialects stay explicit), and embedded JS/TS/TSX
regions route through their frontends without a silent full-language claim. Source-map mapping only maps
spans contained in one segment.

## 4. Dependency boundaries and enforced guardrails

Enforced by `tests/architecture_rules.rs` and `tools/check.sh`:

- No `unsafe` in library source.
- Production `.rs` files ≤800 lines; >600 lines require explicit reviewed
  allowlist entry; only `@generated src/engine/grammar/generated_tables.rs` is
  exempt from the hard limit (and must retain its provenance header).
- `src/engine/**` must not import legacy `analysis`, `frontends`, `component`,
  `lexer` or `outline`, and must not depend on `application`.
- Frontends must not import `analysis` or `component` (legacy frontends);
  `src/outline.rs` is a leaf.
- `src/application/**` may compose engine, legacy outline and (under
  `analysis`) existing JS/TS analysis; it introduces no second parser/resolver.
- Generated tables are produced by `grammar_codegen`; never hand-edited.
- Package list excludes `.cache/` and stale `frontends/**` paths.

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
  identities where a runtime/workflow observes source that failed analysis
  (budget/cancellation/rejection). Transactional APIs retain rollback semantics;
  source-integrity tracking must survive parser-cache eviction and analysis
  failure (ARCH-13).

### C2. Lexical contract

- Lexing is lossless: every source byte belongs to exactly one token/trivia/
  error/gap under the declared included-source contract; trivia ownership is
  deterministic.
- Incremental lexing must converge to the same token/state/document as a fresh
  lex; ambiguous/unsupported scan state widens or falls back. Prefix-preserving
  same-length edits must check the suffix invariant in O(1) and abort as soon
  as emitted tokens diverge from the old sequence, never rescanning suffixes
  per token.
- Lexical checkpoints are **sparse** entries `{ token_index: u32, horizon: u32,
  state_id: u16, diagnostic_marker: u16 }` persisted at token 0, every 16th
  token boundary and EOF, plus edit convergence/restart boundaries; byte
  offsets derive from lossless token starts (EOF boundary = source/token end)
  via checked `LexDocument::checkpoint_byte_offset(token_index)` (`None` for
  out-of-range boundaries) with no parallel offset vector. `LexCheckpoint`
  remains 8 bytes; `CheckpointEntry` stores the token index. Restart scans use
  `checkpoint_at_token`/`checkpoint_at_or_before_token`; bounded relex work
  from the nearest sparse checkpoint (at most the stride plus lookahead)
  replaces per-token checkpoint state. Checked index/id/marker conversion
  overflows fall back to checkpoint-free documents (fresh lex) rather than
  silently truncating. Normalized state bytes live once in a refcounted
  interned state table and `LexDocument::state_bytes(entry_index)` resolves
  them; incremental splice/prefix paths preserve sparse ordering, token-0 and
  EOF entries and refcounted state release. Restart states use bounded
  variable-length encoding; decoders reject truncated/overflowing/invalid
  states and never trust persisted bytes. Small clean documents without an
  interior stride checkpoint may reconstruct an old token-boundary state by
  replaying at most one stride from token 0 to validate tail convergence; this
  does not add persisted checkpoints or relax state/horizon comparison.
- Lexical lookahead that fails and backtracks to a shorter token (for example
  JavaScript regex-start `/` falling back to division, or `<` falling back from
  a failed JSX element scan) records the examined horizon in scanner
  state/checkpoints; edits inside that range invalidate prefix reuse rather than
  freezing the stale shorter token. Lookahead horizon is encoded only when
  active, preserving compact common-state size.
- Outline/facts paths must not require whole-source hashing, a token vector or
  a tree; event/sink contracts require balanced open/close, valid field IDs,
  source-ordered monotonic spans and determinism.

### C3. Language specification, schema, grammar, projections and policy

- `LanguageSpec` owns versioned node/token/field IDs, cardinalities,
  projection/recovery metadata and declared capabilities. Built-in and external
  schemas are validated at trust boundaries; registry rejects empty/duplicate
  ids or invalid specs.
- `ParsePlan` requests are orthogonal dimensions: language/dialect, entry point,
  requested outputs, recognition depth/included regions, representation/
  retention, recovery policy, resource limits and optional prior snapshot+edits.
  The planner validates support, expands recognition dependencies and reports
  unsupported/capabilities explicitly; legacy `parse_outline` does not pay for a
  heap-heavy general planner.
- Grammar/package manifests own schema extensions, terminal bindings/fallbacks,
  recovery policy, flattened wrappers, package identity and optional
  parser-state automatic-semicolon policy. Validation rejects unbound syntax
  token kinds unless fallback binds them, and rejects malformed ASI metadata.
- Generated artifacts (`GeneratedArtifacts`) assemble immutable table/binding/
  spec/recovery bundles once and validate binding/schema/recovery invariants;
  debug/external traversal validates tree invariants while release built-ins may
  rely on constructor invariants.

### C4. Parser execution, events, ambiguity and accounting

- Canonical reference LR/GLR is the semantic truth; optimizations preserve
  observable semantics and logical accounting. `grammar::research` variants are
  hidden/non-canonical.
- Parser output statuses `Complete`, `Recovered`, `Partial`, `Cancelled`,
  `Unsupported`, `ResourceExceeded` are distinct; resource/ambiguity/recovery
  failures never masquerade as `Complete`.
- `ParseBudget`/`ParseLimits` bound tokens, nodes, parser steps, stack/depth,
  GLR branches, diagnostics, speculative work, recovery attempts and related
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

- The universal lossless representation is for full-syntax results; it is not
  mandatory for outline/facts/selective requests. `GreenNode` is immutable,
  parent-free, position-free width-based storage with kind, flags, children and
  compact field map; leaves are tokens/trivia/error/missing. A snapshot binds a
  tree to its exact source revision.
- Single-token leaf nodes may be structurally shared within one parse via a
  bounded parse-scoped `LeafCache` keyed by node/token kind/width/flags;
  sharing changes allocation identity only (never spans/source ownership), is
  dropped with the parse budget/request, and reports `reused_leaves` in work
  counters. Speculative budget clones start with an empty cache.
- Invariants: non-missing leaves plus explicit gaps/error spans reproduce the
  declared included source byte-for-byte; every byte belongs to one leaf/error/
  gap; sibling extents are ordered/non-overlapping; parent width equals sum of
  child widths; missing tokens are zero-width and distinguished; full supported
  parses have no unexplained opaque regions; opaque regions carry explicit
  flag/span/reason/deferred descriptor; partial syntax never masquerades as
  complete.
- Node identity is revision-relative, not occurrence identity; do not redefine
  legacy positional `ScopeId`/declaration identities as stable syntax IDs.
- Representation layout is intentionally not frozen: immutable nodes and
  packed/arena variants must preserve traversal, reclamation, edit retention,
  deep trees and declared physical-to-live memory bounds; stale adjusted-width
  trees are never exposed. Cursors compute offsets/parent/fields lazily; typed
  views wrap cursors; queries are read-only, deterministic, bounded and expose
  missing/error/opaque nodes.

### C6. Incremental parsing

- Policy is conservative validated regional reparsing, not arbitrary subtree
  reuse. Surface edit validation, lexical damage expansion (token adjacency,
  line-break/ASI, scanner/regex/JSX/template/indentation/preprocessor/embedded
  boundaries), trusted restart checkpoints (full lexical+parser state), relex
  until convergence, smallest certified reparse unit, verified exit conditions
  and path-copy sharing of unchanged compatible subtrees; widen/full-parse on
  uncertainty.
- Reuse safety must not rely only on unchanged bytes/hash/top state/FOLLOW
  sets. A reuse descriptor records language/grammar/dialect/execution-policy
  version, old/new interval, full entry parser continuation, lexical mode and
  scanner state, included-range/embedding context, examined lookahead/dependencies,
  exit state/accepted nonterminal, boundary fragility and error/ambiguity/recovery
  flags; all relevant dependencies must match.
- Incremental results must equal fresh full parse under defined equivalence
  (lossless yield, kinds/fields/spans, trivia/missing/error structure,
  diagnostics modulo documented ordering/ID normalization, requested
  projections); zero unexplained mismatches. Syntax equivalence does not imply
  semantic/CFG incremental correctness; whole-file semantic recomputation is
  valid until a separate equivalence gate exists.
- Included-range edits are validated; old trees remain valid; sessions are
  single-writer per revision; no hidden global caches; old generations retained
  only by explicit snapshots and included in memory accounting. Fallback rates/
  causes and long-history retained/physical/dead memory must be reported.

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
- Retained logical accounting is not physical RSS; measurements must state the
  metric and process boundary. Immutable artifacts are shared process-wide;
  snapshots/caches are bounded by revision/reuse/retention contracts.
- `IncrementalSession::memory_stats` reports a deterministic logical breakdown
  (source, unique tree nodes/tokens/retained tree bytes, lex token capacity,
  sparse checkpoint entries, interned state table and estimated total);
  `DiagnosticSession::memory_stats` additionally reports item-range capacity and
  zero tree bytes for summary mode while keeping the same lex/source fields.
  `RuntimeStats` and Pi helper `stats` aggregate the open-document tree/lex estimates. These estimates
  guide bounded comparisons and diagnostics but remain distinct from measured
  RSS/physical reclamation. Full lexical-document construction trims geometric
  Vec spare capacity once (`tokens`, `diagnostics`, `checkpoints`, `states`) so
  retained session storage tracks counts without extra doubling slack.
- Feature defaults are stable; default `outline` has no Serde; `application`
  must not pull Pi/extension code into the library; generated/research code is
  gated. Library source has no `unsafe` and no non-local/uncontrolled hidden
  state.

### C9. Public compatibility contracts

- Existing `outline` and `analysis` public surfaces stay source-compatible until
  an explicit versioned migration is approved; new core APIs are separate and
  never lossy overloads of legacy types.
- Legacy adapters preserve exact outputs/status vocabulary; new statuses live in
  new API. `src/outline.rs` remains a leaf value module.
- Grammar/runtime research and qualification spikes are not supported public
  integration surfaces.

### C10. Frontend packages and multi-agent ownership

- In-tree grammars/manifests are the authoritative language-package source;
  adding a language must reuse shared orchestration rather than fork generic
  core. Generated frontends share token mapping, document protocol, recovery,
  projection, checkpoint and session paths. Shared schema-driven declaration
  lowering (`shared/decl_lowering.rs`) extracts names only from schema `name`
  field nodes, derives signatures/ranges/parents and refuses to descend into
  function bodies; language modules supply only classification (Go/Rust).
  C/C++/Java/C# use language-owned lowering over their token-header subset
  grammars with shared `shared/decl_tokens.rs` helpers (validated across the
  four declaration-header grammar families), widening ranges over same-line
  modifier trivia and preserving template/annotation boundaries without forcing
  a uniform grammar representation. Language-owned lowering may emit member
  facts from flattened bodies in source order (Rust struct fields/enum variants
  and named variant fields; C/C++/Java/C# enum constants; Java/C# record
  components) and finalize cross-item fact ownership over the flattened fact
  list (Go receiver methods link to declared receiver types; Rust `impl`
  methods link to their declared target type; C# file-scoped namespace members
  attach to the namespace module) without moving language policy into
  application layers. Java enum grammar separates constants from a trailing
  member list; Python lowering promotes direct module/class assignments to
  value facts while keeping function locals as L3 bindings. Vue/Svelte document
  lowering delegates embedded `<script>` regions to the existing JS/TS Core
  frontends and remaps spans into document coordinates.
  `javascript-generated`/`python-generated`
  remain opt-in grammar-dev alternatives (no runtime selection and no
  declaration-lowering parity investment in Wave 1). The Go generated grammar
  exposes declaration names as identifier field nodes and uses a
  frontend-owned deterministic ambiguity resolver for `(*T)(args)`
  conversion/call syntax.
- Two real independent frontend pilots and conformance/oracle harnesses exist;
  multi-agent package isolation and a public plugin ABI are not implemented and
  must not be claimed. Frontend onboarding evidence cannot rely on toy adapters.

### C11. Selective parsing, requests, projections and facts

Distinguish four operations: (1) **included ranges** define parsed source
regions; (2) **recognition selection** avoids grammar work (certified
projection/cuts); (3) **materialization selection** avoids constructing rows;
(4) **query selection** filters an already-built representation and is not
selective parsing. Report recognition/materialization/retention selectivity
independently and do not claim selective parsing from materialization/query
reductions alone.

Implemented status: `ParsePlan` supports `FullSyntax`, `Surface`, `Outline`;
included ranges are validated with explicit unsupported handling; `engine::mixed`
provides regions/embedded parse/source maps/routed queries; Vue/Svelte
template markup is structured component markup (not an opaque region), and
CSS-family style bodies parse into structured style nodes while unsupported
dialects remain explicit descriptors.
`DiagnosticSession` separates full-syntax
diagnostic recognition from persistent tree materialization: for clean
whole-document `FullSyntax` inputs it retains lossless lex checkpoints plus
top-level item token ranges, incrementally reuses unaffected item ranges on
edits, and returns status/diagnostics/work without retaining a `CoreTree`.
Opaque-region possibility is a frontend-owned contract; frontends whose
full-syntax parser can only expose opaque regions through opaque lexer tokens
(template/JSX) certify absence from the item token range, letting the summary
path skip the full-tree opaque walk while preserving diagnostics and explicit
opaque fallback, and summary item parsing reuses the scoped event-buffer pool.
`Frontend::parse_top_item_summary` defaults to `parse_top_item`; the procedural
JS summary path keeps leaf-ordered trivia tokens, declaration-relevant
expression nodes (arrow/function/class expressions and destructuring patterns)
and top-level expression statements intact while omitting child storage from
other multi-child direct expression nodes, so diagnostics, item ranges and
Core-tree declaration lowering remain exact with less transient tree memory.
The summary event-tree builder additionally collapses function/method body
`statement_block` subtrees: the body node keeps its kind/width/token-count/
flags for declaration spans, while descendant event nodes/tokens are dropped
and nested collapsed frames allocate no GreenNodes. JS/TS both use summary body
subtree collapse; TypeScript keeps full direct-node child storage because
type-annotation lowering reads those children. JS/TS summary parsing also runs
function/method bodies in a validation-only discard mode: the same statement/
expression grammar and diagnostics execute with event emission suppressed and
direct expression-node construction returning discard placeholders instead of
GreenNode/Arc allocations, then emits one collapsed `SyntaxEvent::CollapsedNode`
with the body's width/token count; malformed bodies still report the same
diagnostics and fall back to full parsing while clean body facts keep the same
spans.
Recovered/diagnostic/opaque/request-unsupported documents fall back to full
`IncrementalSession`; `DiagnosticSession::query` materializes a temporary full
session from committed source and releases it after the query. Declaration
facts captured by a collecting summary are exposed verbatim via
`declaration_facts_snapshot` (and the compatibility `take_declaration_facts`
still consumes them); runtime artifact lowering snapshots facts so summary
edits retain them incrementally: prefix facts are reused, changed middle items
are lowered during the existing incremental reparse, and suffix facts are
shifted only when all spans are provably after the edit; otherwise facts are
invalidated conservatively. Failed/cancelled/resource-exhausted summary edits
preserve committed source/revision/diagnostics. Active Pi-helper document
updates now derive their outline/relationship artifact from the runtime's
Core-cached/lowered artifact before falling back to legacy parsing, reusing
the same summary fact pipeline rather than reparsing the edited source with
legacy outline scanners.
`ApplicationRuntime::diagnostics_only` selects this storage mode; structural
query/fallback behavior remains explicit. The full future request/facts taxonomy
remains roadmap/research. Partial syntax never masquerades as full; capability
manifests list unsupported/dialect constructs; structural oracles do not claim
semantic/CFG correctness.

### C12. Automated verification contract

Every change must pass formatting, architecture rules, Clippy `-D warnings` in
all real feature combinations, unit/contract tests, grammar/schema validation and
freshness, package/dependency audit and language conformance where affected.
Baseline reproducibility requires frozen corpora/manifests/digests/oracles/
toolchains; unconfigured/ignored tests are reported skipped, never counted
successful; no private path dependency. Lossless/incremental/recovery/invariant/
property/fuzz gates require zero unexplained mismatches, deterministic seeds and
adversarial complexity checks. Contract migrations require legacy parity + oracle
+ separate workload scorecards with controlled host state and paired measurement;
no best-pass-only claims. Discovery and status statements distinguish verified
from unverified claims/non-claims.

### C13–C15. Shared execution state, bindings and reuse identity

- `grammar-dev` shared logical execution state/exactness harness and
  `GrammarSchemaBinding` parity split remain qualification infrastructure; the
  packed action table is an experimental internal representation, not a frozen
  contract. Observable semantics and logical accounting are preserved across
  optimization levels; digest compatibility and round-trip tests stay valid.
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
non-terminating line boundaries. Immutable validated metadata drives insertion:
restricted-after/before inserts zero-width synthetic terminator only when the
current LR state has a non-error action; forbidden rejects raw action and enters
bounded recovery (never bypassed by fused dispatch); otherwise insert only when
raw lookahead has no action, terminator does, and position is line break/`}`/EOF;
`non_terminating_after` suppresses fallback when raw token cannot continue;
accepted raw token never triggers redundant insertion; explicit terminators
never trigger. Synthetic terminators consume no source bytes, trivia stays with
the next raw token, losslessness/byte ranges hold, checkpoints include previous
shifted terminal and pending/attempted state, resumed parses equal fresh.
Manifest validation rejects undeclared terminals, boundary metadata without a
terminator, self-restrictions, duplicates and overlapping restricted/forbidden/
non-terminating entries. JS uses this for its bounded subset; not complete
ECMAScript ASI.

### C18. Application runtime and workspace intelligence

`application` is opt-in and implies `outline`; `application-serde` adds
serialization and must not introduce Serde into default. The layer composes
existing frontends/sessions/outline/JS-analysis and must not create a competing
parser/resolver.

`ApplicationRuntime` owns document ids, monotonic per-document revisions, parser
sessions and live-source accounting. Every edit/replace/query/close names the
current revision; stale requests fail before mutating source/revision; rejected
edits/replacements leave content/revision unchanged; successful ones advance
once, including explicit rollback/preservation on budget exhaustion and
cancellation (T5/T6, ARCH-13). Returned `ApplicationSnapshot` is detached DTO (no tree/session/source
ownership). Close releases accounting/session. Default caps: 8 open documents,
4 MiB live source, 1 MiB per source plus core parse limits. Default incremental
Core backend: JS/TS/Python. With `grammar-dev` built, all 11 languages route to
their Core frontend (including C/C++/Java/C#/Vue/Svelte) and lower declaration
facts from the clean Core tree; without `grammar-dev`, the other eight
languages remain legacy outline (`OutlineOnly`), never synthetic `Complete`.
Vue/Svelte Core declaration facts delegate embedded script regions to JS/TS
lowering and remap spans to document coordinates (script payloads are parsed
for lowering, a documented consolidation candidate with mixed-region parse
reuse). `ApplicationRuntime::new` retains
full Core trees for query/evidence; `ApplicationRuntime::diagnostics_only`
uses `DiagnosticSession` summary state/fallback for clean documents while
preserving same status/diagnostics/declarations and lazy query materialization;
the Pi helper uses the diagnostics-only runtime mode so active clean documents
do not retain full syntax trees solely for helper diagnostics. Outline/workspace declarations are
`Candidate`; query captures are `ConfirmedSyntax` only for `Complete` parse,
exact current revision and supported syntax; recovered/partial/resource-exceeded/
unsupported/opaque coverage stays uncertain. No syntax fact claims type/module/
compiler semantics; optional JS/TS analysis adapter returns existing analysis
result without upgrading `Syntactic`/`Unresolved` references or inventing
undefined-variable diagnostics.

Core/application/helper source ownership can share one immutable `Arc<str>`:
`IncrementalSession::open_shared` and `DiagnosticSession::open_shared` retain
the caller's allocation, `ApplicationRuntime::open_shared`/
`open_with_bound_outline_shared` and `ApplicationRuntime::source` expose the
same allocation, and helper document state uses the runtime-owned source Arc
after edits instead of duplicating persistent source bytes. Edit paths can also
adopt a caller-owned replacement source (`IncrementalSession`/
`DiagnosticSession::apply_edit_with_source*`, `ApplicationRuntime::
apply_edit_with_source_shared`), accepting it only after allocation-free proof
that it equals the edit applied to the committed source (`Edit::matches_result`;
mismatch is `SourceError::SourceMismatch`); otherwise edits materialize their
own source. Outline-only and bound Core parsed artifacts are shared as immutable
`Arc<ParseResult>` between runtime and helper
(`open_with_bound_parsed_shared`/`apply_edit_with_parsed_shared`); Core
backends cache the caller-bound/shared artifact (including replacement edit
artifacts) in their declaration cache and expose it through
`cached_outline_artifact`, so `ApplicationRuntime::declarations` and helper
declaration/relationship consumers reuse one artifact without reparsing or
deep-cloning, and helper document state no longer owns a duplicate parsed
pointer. When a retained Core session has no bound artifact, declarations lower
frontend-owned facts directly from its already-materialized `CoreTree`
(`declaration_facts_from_tree`/`IncrementalSession::declaration_facts`) into the
same shared artifact cache; only dirty/opaque trees or items without lowering
fall back to legacy `parse_outline`. Declaration-only workspace/relationship
indexing still uses the lightweight legacy outline scanner for sources not
already open in Core, because full or selective Core summary parsing costs
several times more for declaration extraction alone.
Source-integrity verification/tracking is independent of parser-cache eviction:
evicting a cached analysis session must not be reported or used as evidence that
the source changed. Observed-source identity can be revalidated from source
while successful-analysis/derived-intelligence revisions remain separately
reported (ARCH-13). `ApplicationSnapshot` exposes `revision`/`source_bytes`
(latest committed) and `observed_revision`/`observed_source_bytes`/
`observed_is_current` (latest source attempt, including failed/cancelled
analysis); helper compact snapshots include the same fields.

Application outline fast paths may reuse spans only with frontend/language-owned
certification; application code must not maintain copied keyword/syntax lists.
Line insertion/deletion reuse requires lexical certification that the edit
boundary is not inside a comment/string/expression; uncertified insertion falls
back to fresh parsing. Same-length identifier-byte edits inside one complete
top-level declaration may be certified by reparsing only that declaration's
source slice with the language's legacy `parse_outline` and accepting only when
the reparsed block matches the previous declaration/kind/range/signature/scope
structure; parser diagnostics, docs, nested/context mismatch or structural
change fall back to fresh full parsing.
Workspace/relationship incremental updates must validate reused declaration
facts against the fresh frontend parse and recompute name-dependent semantic
attributes (for example Python/Go visibility/export) before publishing.
Caller-supplied parsed outlines are trusted-caller artifacts bound to the exact
supplied source/revision; legacy-shaped APIs validate bounds/shape but not
semantic binding, while `SourceBoundOutline` + bound runtime/workspace/
relationship APIs verify source/language identity and reject mismatched
artifacts before publication (integrity hint, not adversarial proof).
Rejected index entries do not publish candidate `index_file_revision` through
helper responses; helper `sync_paths` may partially apply earlier paths before a
later error, and helper stats expose relationship-store file coverage separately
from workspace-index coverage. Input freshness, index coverage and discovery completeness remain distinct:
`WorkspaceIndex::registered_paths` exposes sorted bounded registered-path
provenance; helper `search` verifies metadata freshness for the bounded profile
by default (scale requires explicit `verify_freshness`) and reports
`mode`/`basis`/`checked`/`refreshed`/`removed`/`truncated` rather than folding
freshness into coverage. Metadata verification is a hint, not content identity.
Bounded lookup constrains path/name before sorting and truncation, uses
direct per-file symbol scans for exact path filters and bounded top-k selection
without fully sorting common-name postings, and coverage counters are maintained
incrementally rather than rescanning all files per lookup. Syntax facts take declaration names only from schema-declared `name`
field roles (not first-descendant identifier heuristics) and preserve multiple
declarators where the language exposes them. Helper workspace/relationship
refresh paths that receive no pre-parsed artifact parse each changed source
once and bind that shared outline to both the workspace index and relationship
snapshot instead of reparsing independently. Helper context/outline/sync paths
that already hold a runtime-owned `Arc<ParseResult>` and shared source seed the
bounded lazy workspace source/parsed cache by verified source identity, so later
lookup/search reuses the same allocations instead of reading and reparsing a
second legacy artifact; transient standalone sync parses are not retained in
that cache.

`WorkspaceIndex` is explicitly registered in-memory declaration index; no crawl/
watch/global completeness claim. Its name index is a keyless open-addressed
table with 64-bit overflow bitmap, hash resolved from the owning symbol entry
(no parallel 32-bit key array/bloom), compact 8-byte duplicate nodes and wide
fallbacks; per-file declaration records stay adaptive `Tiny`/`Compact`/`Wide`. `complete_for_registered_inputs` covers only
explicitly registered inputs; rejected/oversized updates invalidate previous
facts and mark coverage incomplete; known rejected paths/reasons are exposed by
bounded `unindexed_files`/helper coverage fields rather than inferred from
candidate absence. Lookup returns bounded path-sorted candidates,
not a winner/resolution; candidate usable only for current file identity/revision
and matching source; unrelated updates do not stale it; context compares
caller-visible metadata with canonical record so mutated DTO cannot alter
name/ranges/evidence. Source content identity is owned once by
`SourceIdentity` (length + 64-bit mixing hash, not cryptographic) and
`VerifiedSource` (`application::source_identity`) computes it exactly once for
callers passing the same revision through workspace indexes, workspace
`context_verified`, bounded/scale relationship caches and helper provenance
(`verified` APIs reuse the identity instead of rehashing); the legacy packed
`u128` identity form and public
`RelationshipSnapshot` FNV-1a fingerprint remain compatibility values, not
separate source-identity implementations. Index owns no source/trees/sessions;
file discovery/symlink/root checks are caller
responsibilities. Defaults: 256 files, 256-byte normalized paths, 1 MiB/source,
50,000 declarations, 512-byte names, 16 MiB estimated logical bytes, 32
candidates/lookup, 256-byte excerpts, 32 scope frames; rejected/truncated results
observable.

`SourceBackedWorkspaceIndex` is the source-backed continuation of that API for
cold bulk workspaces: files retain front-coded declaration names, compact name
refs, qualified-chain suffix hashes and source content identity; declaration
ranges/signatures/scopes are materialized by parsing selected candidates
through a caller-supplied `WorkspaceSourceProvider`. Warm hits require matching
file stamps `(len, modified)` and content identity; reads/misses verify full
content identity before parsing, and stale/mutated sources fail with
`SourceMismatch`. A bounded caller-configured source+parsed cache is keyed by
file; pending ref/qualified-ref deltas avoid whole-index rewrites for single-file
updates and compact when bounded thresholds are reached. Incremental lazy-index
updates accept an unchanged ordered declaration-name/parent-scope list and only
advance source identity/revision (and invalidate the cached parse) instead of
rebuilding front-coded names, hash refs and qualified refs. A single top-level
declaration rename without parent scopes is also applied incrementally by
streaming the existing sorted front-coded names into a replacement table while
merging the one removed/inserted name in order, regenerating refs/wide refs in
the same pass (including name-set-unchanged and length-changing renames);
nested, multi-declaration or limit-crossing cases fall back to full
replacement. Full lazy rebuilds sort borrowed declaration-name slices rather
than allocating an owned string vector. The helper uses this source-backed
index behind a validated filesystem provider (symlink/excluded-path/root
checks) with a 16 MiB cache in both default and `--scale` modes, paired with
the compact `RelationshipIndex` active/passive store, so the helper no longer
maintains eager `WorkspaceIndex` or bounded `RelationshipWorkspace` state
duplicates; those APIs remain available to library consumers. For newly
opened large (>=512 KiB) JavaScript/TypeScript documents, helper open tokenizes
once, then overlaps Core summary validation/lowering with a worker's streaming
declaration parse and compact relationship snapshot preparation sharing that
same `Arc<LexDocument>` token slice (bounded to the threshold so small-file
opens avoid thread/duplicate-projection overhead); the worker parsed artifact
is reused only if Core lowering falls back. Summary edits mutate the lex
document copy-on-write only if another Arc reference outlives the open scope.
Helper scale live-check target snapshots reuse that verified source+parsed cache
when present and seed it on the first parse, so repeated checks avoid repeated
legacy parsing while still reading/validating source identity and retaining no
full target snapshots.
Both expose the same `IndexOutcome`/rejection coverage/freshness and query
semantics; scale-mode search still defaults to unverified freshness and
context validates the supplied source identity. Vue/Svelte source-map helpers only with `application,grammar-dev`;
one-shot mapping, explicit unmappable spans, no incremental embedded-session
manager. No filesystem indexer/background worker/persistent DB/Pi adapter/LSP/
general resolver/type inference/compiler fallback in the library.

### C19. Relationship intelligence and live checks (application)

`relationship_snapshot`/`relationship_delta`/`RelationshipWorkspace` (and compact
`RelationshipIndex` for the helper scale profile) expose shared, bounded lexical
relationship facts and change-impact candidates over existing outline
declarations/scopes plus conservative lexical scanning. They retain no source
text/trees; labels are lexical candidates (`exact`/`suffix`/`qualified`/
`ambiguous`/`unresolved`/`unsupported`, plus `local_binding`), never semantic
binding. Workspace updates are revision/fingerprint-aware, bounded by
`RelationshipLimits`, expose truncation/coverage, and keep cross-file links
candidate evidence. Bounded workspace snapshots patch certified local edits
incrementally even when other files are cached, sharing the same bounded
cross-file affected-usage calculation as full replacement. Cached dependent
check reports key dependencies by a file-level observable-interface fingerprint
(declarations including ranges, imports/exports, semantics, coverage and
language; excluding same-document usages/bindings), so interface-preserving
dependency edits reuse reports while observable changes invalidate them.
Compact scale name-index extraction skips binding/declaration/type/flow
annotation stages and call-argument shape work that only full snapshots
consume, while preserving imported/unresolved/local/qualified name selection;
declaration parameter scope names use compact per-declaration vectors instead of
per-declaration hash maps. Compact index retained-byte projection compares
sorted integer name ids instead of scanning a hash map and binary-searching
string names per removed name, keeping update accounting linear apart from
inherent name lookup. Scale active updates use a lexical snapshot tier (no
semantic side tables) for change deltas and accept conservative declaration-name
edit patches only after fresh `declarations_match_parsed` and clean diagnostic
parity validation; patched active snapshots refresh their source fingerprint.
Same-length digit-only edits inside an unquoted numeric literal token (including
partial multi-digit literal edits whose minimal diff covers one digit) are
certified directly even when the edit does not span the whole literal; quoted
and identifier-embedded digits stay on the conservative fallback. Analyzer
parameter setup walks declaration signature token ranges with one monotonic
cursor when signature starts are source-ordered (binary-search fallback
otherwise), marks parameter-name tokens skipped during that same signature
pass instead of rescanning the full token stream, and skips declarations whose
signature has no `(` byte before forming token slices instead of
binary-searching the full token stream per declaration. Nested JS/TS binding
setup builds its enclosing-range index lazily on the first nested binding and
uses a monotonic cursor over declaration name ranges for top-level function
membership instead of binary-searching per function keyword. Import/export
directive scanning dispatches only on identifier tokens through one
language-selected scanner function pointer, and analyzer setup skips sorting
declaration-name/range metadata that is already source-ordered. Borrowed
runtime-token views precompute per-language token class/embedded-syntax
tables once and pack kind/variant/line-break/runtime-index into one direct
`u32` per relationship token, avoiding separate kind-map and line-break bitset
storage; token-kind-only consumers such as import/export directive prefiltering
use the packed kind without decoding spans/lossless tokens. Passive extraction
keeps its single-pass application scanner.
The scale index retains the active document snapshot in a compact columnar form
(declarations/usages/bindings with source-span-derived names rather than
per-fact strings and wide vertex structs); declaration/usage/binding name text
is derived from the current source span, and the shared representation-neutral
token-edit patcher preserves full-snapshot delta semantics. The active snapshot
is included in `RelationshipIndex::retained_bytes` and `max_retained_bytes`
accounting; passive replacement of the same path clears the cached snapshot and
the active cache is dropped rather than violating the retained-byte limit. Initial/open active
updates stream raw analyzer usages directly through the shared resolver into the
compact snapshot without materializing either a full `RelationshipSnapshot` or a
raw usage vector; site usages are injected in source order, the token stream is
dropped before finalization, and full-snapshot extraction preallocates expected
usage/token capacity to avoid reallocation/copy churn. The analyzer consumes a
copyable `TokenSlice` abstraction over either owned scanner tokens or a borrowed
canonical runtime `DiagnosticSession` lossless-token document (compact direct
coarse-to-runtime index plus line-break bitset; no second owned token Vec);
helper scale initial/open active extraction uses runtime tokens when the source
is eligible and falls back to the lightweight scanner for template/JSX/regex,
formatted/continued-string and related edge constructs so legacy snapshot
semantics remain exact. Active extraction builds compact snapshots from source
spans without owned fact-name strings or full declaration records: a shared
`DeclarationRef` view over full and compact declarations lets the same lexical
analyzer/usage resolver consume compact `ActiveDeclaration` facts directly
(no `RelationshipDeclaration` vector allocated, no owned names, no callable
signature shapes/digests, and the compact declaration vector is moved straight
into the snapshot), binding facts validate lengths/sort without an owned name
field, declaration-scope parameter ranges use one flat span arena with sparse
runtime additions and reusable parameter-extraction scratch, the token-skip
table is a bitset, the resolver stores unique candidate indices in a compact
`u32` map (multiple sentinel) instead of per-name candidate vectors, and
import/export ranges are collected directly instead of cloning full owned
import/export records. Helper `context`/`outline` open and
update the live
runtime/revision first so this active path owns relationship state; workspace
indexing and the passive relationship snapshot fallback run after it (passive
refresh only when the active path did not match the source identity), avoiding
redundant passive extraction and populating the active snapshot for the first
edit. Open-path live checks computed by `update_document` are reused by
`context`/`outline` when the relationship source matches (no duplicate check
pass), and `SourceBackedWorkspaceIndex::cached_parsed_verified` lets helper
document refresh reuse a source-identity-verified parsed `Arc` already cached
by workspace lookup/search instead of parsing the same legacy outline again.
For eligible clean Python Core documents (<=256 KiB), the engine summary item
parse captures frontend-owned neutral declaration facts during the existing
item parse; the runtime lowers them into its shared outline artifact cache
(`lower_outline_artifact`) instead of running the legacy outline parser. The
neutral lowering contract receives the pending leading-documentation span
accumulated from preceding trivia tokens (doc-comment accumulation, ordinary
comment reset) so declaration provenance is owned by the shared item driver
without language knowledge in application code. Python lowering owns
kind/name/range/signature/parent/own-scope/docstring and leading-comment
documentation facts in the Python frontend (full legacy declaration-field
parity, including docstring/leading-comment spans) and returns no artifact for
same-line header-comment legacy quirks or non-clean summaries.
JavaScript/TypeScript lowering owns the bounded clean top-level
function/variable/class/interface/enum/type-alias/namespace declaration subset
and export/declare wrappers, including multiple declarators, simple
object/array destructuring bindings, arrow-function/function-expression/
TypeScript-annotated variables, multiline class methods/fields with inline
comment spans, interface members, enum members, simple module.exports/module
assignment statements and legacy-compatible function/header scanning; it
ignores non-declaration statements that legacy outline skips, and returns no
artifact for module-block/arrow-body or chained semicolon-less module
statements, cross-item legacy function headers, JSX/opaque regions or
non-clean/ambiguous Core item parses; helper falls back to legacy
`parse_outline` and caches that shared artifact
(`cache_outline_artifact_shared`) for those shapes. Edits/larger files
keep the legacy parse path (bounds: Python 256 KiB, JS/TS 6 MiB to bound
fact-to-declaration transient memory). Unsupported edits fall back to full
lexical extraction, and the compact snapshot is dropped if source-span name
derivation or fresh parsed-declaration validation is uncertain.

`application::check_file` and helper live checks are conservative bounded rules
(imports/exports, duplicates, usages/typos, arity/types/nullability/heritage/
return/flow/initializer). Each finding carries evidence level and optional
structured `CheckFix`; uncertain/unsupported cases must be reported as
uncertain/unknown, not confirmed. Checks are currently exposed through the
application API and helper/Pi automatic feedback without a separate feature gate;
they are **experimental/unqualified as L5a semantic intelligence** under PRODUCT
until independent qualification (see gap matrix and owner decision).

## 6. Known architecture limits and change map

- Generated frontends are bounded subsets; Python remaining gaps include
  parenthesized context managers and some statement forms; JS/TS remaining gaps
  include tagged templates and advanced TypeScript forms (labels and structured JSX are now covered); Go is complete on its frozen corpus
  but channels/select/generics remain explicitly bounded. C/C++/Java/C#
  headers/declarations retain language-owned token-header lowering; a shared
  structural body post-pass upgrades clean common statements/expressions into
  schema nodes for C/C++/Java/C#/Rust, and clean C/C++/Java/C# declaration
  names are wrapped into schema `identifier` nodes carrying the `name` field
  (including C/C++ function-pointer declarators, C/C++/Java/C# enum member names,
  Java/C# record component names and C# delegate declarations) while token-header
  lowering still owns fact classification/signatures. Each frontend owns its structural keyword
  and schema-role policy; the shared parser owns statement/expression shape
  (`if`/`while`/`for`/`do`/`switch`/`case`/`try`/`catch`/`return`/`break`/
  `continue`, Rust `loop`/`match`/arms, local declarations, calls/members/
  indexing, preserves C-family prefix casts, C++/Java/C#/Rust type-argument
  groups, Java/C# arrow lambdas, C++ capture lambdas, Rust closures and
  precedence expressions). Unparsed headers/expressions remain
  lossless tokens inside structured statements, and blocks that cannot be
  parsed retain their original grouped form. Structural single-token leaves use
  the parse-scoped `LeafCache` with `reused_leaves` accounting. Member/body
  syntax beyond that bounded structural subset remains grouped/not a full
  compiler AST. Member facts exist for Rust fields/variants, C/C++/Java/C# enum
  constants and Java/C# record components, and Python module/class assignments
  including control-flow-nested, chained and tuple/list destructuring targets;
  Python function-local assignments remain L3 bindings, and
  attribute/subscript/augmented assignments do not declare new names. C/C++
  preprocessor
  lines are lossless trivia; C additionally treats bare uppercase macro lines
  as trivia, and C/C++ trailing-operator validation allows arbitrary call-like
  macro argument token sequences while keeping control headers/non-macro code
  strict. Preprocessor `#ifdef` symbols are not evaluated, so conditional
  branches remain tokenized and syntactically validated, but standalone `@`
  invalid-token diagnostics apply only outside conditional directive regions
  (macro-template spellings may occur in conditional branches). Vue/Svelte
  template markup is structured shared component markup; CSS-family style
  regions parse into structured style nodes, while unsupported dialects remain
  explicit descriptors. This is not a structured declaration
  source.
  Language-breadth campaign evidence is in
  [docs/research/CAMPAIGN-LANGUAGE-BREADTH-20261228.md](docs/research/CAMPAIGN-LANGUAGE-BREADTH-20261228.md);
  Wave 1 Core L1/L2 conformance and remaining gaps are in
  [docs/research/WAVE1-CORE-L1-L2-FOUNDATION-20261228.md](docs/research/WAVE1-CORE-L1-L2-FOUNDATION-20261228.md);
  Wave 2 vertical role validation and remaining representation gaps are in
  [docs/research/WAVE2-VERTICAL-ROLES-20261228.md](docs/research/WAVE2-VERTICAL-ROLES-20261228.md);
  Wave 3 member ownership, typed cross-file member resolution and Go incremental
  ambiguity parity are in
  [docs/research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md](docs/research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md).
- Resolution is bounded lexical/import-candidate based: unbound identifiers,
  implicit Go interface satisfaction, re-exports/star imports/full module graph,
  full CFG/path-sensitive narrowing, generics/type inference/variance/macro
  modeling are not implemented.
- M31 mandatory gates were recorded **COMPLETE** on the audited checkpoint
  (historical evidence includes 5 MiB end-to-end p95 47.69 ms and 50k HWM
  122.63 MiB). The later M32 final-verification run on current source recorded
  helper 5 MiB p95 52.05 ms on a noisy host; it is not treated as a clean current
  PASS and does not rewrite M31's historical verdict. Live sync overlaps
  disjoint runtime, structural-delta and relationship updates (runtime failure
  restores relationship state); workspace index update stays ordered/
  synchronous. Helper scale still skips >2 MiB semantic checks with explicit
  coverage uncertainty. See [docs/M31-GATE-MATRIX.md](docs/M31-GATE-MATRIX.md)
  and [docs/M32-FINAL-VERIFICATION-a5cb006.md](docs/M32-FINAL-VERIFICATION-a5cb006.md).
  Stretch targets 50k≤64 MiB, 5 MiB≤15 ms and cross-file≤5 ms remain unmet. M32
  (grammar/intelligence qualification and consolidation) remains open; see
  [docs/M32-GATE-MATRIX.md](docs/M32-GATE-MATRIX.md).
- No shared daemon across long-lived clients; no public plugin/package
  isolation ABI; no persistent cache/CLI/Neovim implementation. M30 baseline
  details: [docs/M30-REPORT.md](docs/M30-REPORT.md).
- See [docs/ROADMAP.md](docs/ROADMAP.md) for backlog, [docs/DECISIONS.md](docs/DECISIONS.md)
  for rationale, [docs/EVIDENCE.md](docs/EVIDENCE.md) for receipts and
  [docs/QUALIFICATION.md](docs/QUALIFICATION.md) for historical qualification.

| Concern | Start here | Verify with |
|---|---|---|
| Language schema/plan/capabilities | `src/engine/schema.rs`, `parse_plan.rs` | architecture rules, schema/query/core tests |
| Tree/query/facts | `src/engine/tree/`, `query.rs`, `query_text/`, `facts.rs` | core engine, query, tree/schema tests |
| Document/projection/recovery | `src/engine/document*`, `projection.rs`, `grammar/semantics/coretree_*` | generated/real-world coverage, recovery, checkpoint tests |
| Incremental session/reuse | `src/engine/session*`, `reuse.rs`, `lex_incremental*` | session/checkpoint parity, randomized edit tests |
| Grammar/codegen/frontends | `src/engine/grammar/`, `frontends/`, `grammars/*.{gr,pkg}` | grammar qualification, freshness, language oracles |
| Mixed components | `src/engine/mixed.rs`, `frontends/{vue,svelte,component}/` | mixed/frontend qualification |
| Application runtime/workspace/relations/checks | `src/application/` | application runtime/workspace/relation/live-check suites |
| Pi integration | `integrations/pi*` | helper protocol/process tests, extension tests |
| Guardrails/package | `tests/architecture_rules.rs`, `tools/check.sh`, `Cargo.toml` | `tools/check.sh`, package hygiene |
