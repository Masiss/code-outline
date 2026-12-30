# Code-outline — Design and Interaction Contracts

**Authority:** This is the single living source for product-facing behavior,
input/output contracts, interfaces, interaction and UX. Product goals/gates are
in [PRODUCT.md](PRODUCT.md); implementation architecture/module contracts are in
[ARCHITECTURE.md](ARCHITECTURE.md); execution rules/commands are in
[AGENTS.md](AGENTS.md). Evidence and dated qualification reports are records.

**Status vocabulary:** *Current* = verifiable in source/tests today. *Target* =
required by PRODUCT.md. *Unqualified* = implemented but not qualified under
PRODUCT gates. This document documents current behavior honestly and flags
where current behavior does not yet meet the PRODUCT target (see
[docs/PRODUCT-0.1-GAP-MATRIX.md](docs/PRODUCT-0.1-GAP-MATRIX.md)).

## 1. Product behavior principles

### 1.1 Change-centric, advisory only (PRODUCT-01/02)

Behavior: Pi focuses on the current change, its dependencies and directly/
indirectly affected locations; it prioritizes new faults, worsened faults and
change-related inconsistencies, and stays quiet about unrelated old faults.
Semantic intelligence is **Observe + Advise**: context/declarations/definitions/
references/relationships on request; pre/post-edit change and residual-issue
feedback when useful; warnings, affected locations, stale context/revision and
optional structured repair suggestions. Semantic feedback must not block task
completion or edit for intelligence reasons, and code-outline never modifies
source on its own.

**Owner-approved source-integrity exception (M30):** conflicting-source-edit
protection is retained. When a tracked source file has changed so an edit based
on a stale revision could write incorrectly, the Pi `tool_call` hook may return
`{block: true}` with a refresh instruction (`integrations/pi/extension.ts`).
The three stale classes are distinct:

| Class | Meaning | Current behavior |
|---|---|---|
| Stale analysis/snapshot | Analysis result belongs to an old document revision | `ApplicationRuntime` rejects the stale request before mutating source/revision (`StaleRevision`); old snapshots remain valid for old source only. |
| Stale result/candidate | Intelligence returned from an earlier lookup/index no longer matches current source revision/fingerprint | Helper `verify`/`verify_index`, workspace context and symbol-source retrieval reject with `stale_revision`/`stale_candidate`; result headers carry revision; stale data is never presented as current. |
| Conflicting source edit | Native `edit`/`write` targets tracked source whose disk/source identity changed since tracked evidence, risking an incorrect write | Pi `tool_call` blocks that edit and asks to refresh; untracked edits are never blocked, and shell tools only mark workspace dirty. |

This blocking is source-integrity protection, not semantic intelligence
blocking. Tests verify both rejection of stale intelligence and blocking of
conflicting edits (`integrations/pi/extension.test.ts`, helper `protocol.rs`,
`application_runtime.rs`).

### 1.2 Evidence and feedback (PRODUCT-05)

All outputs distinguish evidence/uncertainty rather than collapsing to "error"
or "correct":

| Product state | Application/design representation | Behavior |
|---|---|---|
| Confirmed | `ConfirmedSyntax` only for `Complete` parse, exact revision and supported syntax (or confirmed diagnostics); syntax facts are not type/module/compiler claims | Prefer actionable automatic feedback when change-related; repair suggestions are structured proposals the agent may accept or ignore. |
| Candidate | `Candidate` declarations/workspace/relationship facts; lexical relationship states (`exact`, `suffix`, `qualified`, `ambiguous`, `unresolved`, `unsupported`, `local_binding`) | Provide with explicit uncertainty; never present as semantic resolution. |
| Unknown | `coverage_uncertain`, opaque/unsupported regions, truncation flags, unresolved/unsupported states | State missing coverage; never infer "valid code" from no findings. |

Automatic feedback should be short, located and actionable; no useful
information means silence. When output is bounded, report truncation/coverage
instead of silently omitting important locations. Explicit queries may return
all three states.

### 1.3 Stale data and revisions

Current contract: every application request names the exact document revision;
stale requests fail before mutation; results carry the revision they describe;
snapshots/captures are detached DTOs. Cooperative cancellation (`CancelToken`)
is opt-in on engine/application edit APIs, returns `Cancelled`, and preserves
the last committed source/revision/tree; budget failures likewise preserve
committed state and recover with larger limits or a retry. Observed source
revision and successful analysis revision are distinct identities where a
runtime observes source that failed analysis: `ApplicationSnapshot` carries the
committed `revision`/`source_bytes` plus `observed_revision`,
`observed_source_bytes` and `observed_is_current` when an attempt failed or was
cancelled; source-integrity evidence must survive parser-cache eviction and
analysis failure (owner decision ARCH-13).
Helper/Pi reject stale candidates, distinguish source change from analysis-state
eviction/unavailability, and verify tracked document/index revisions. Stale
results are never presented as current. Conflicting-source-edit blocking is
owner-approved source-integrity protection (§1.1), not a semantic feedback
block.

## 2. Library and engine interfaces

### 2.1 Parsing and analysis (`outline`, `analysis`, `engine`)

- `parse_outline(source, Language)` returns legacy declaration ranges/spans;
  no fallback parser; rejects source > `u32::MAX`. It does not expose a lossless
  tree. All 11 languages have legacy outline entry; default engine full-syntax
  frontends are JS/TS/Python only, with generated bounded subsets opt-in under
  `grammar-dev`. JavaScript/TypeScript and Python declaration extraction is
  owned by the engine frontends' streaming declaration projections over shared
  token/cursor ABI; the legacy outline modules are result-type adapters.
- Engine one-shot/document APIs consume a validated request/plan (language,
  outputs, included regions, plan `FullSyntax`/`Surface`/`Outline`, budgets,
  optional previous snapshot+edits) and return a status (`Complete`, `Recovered`,
  `Partial`, `Cancelled`, `Unsupported`, `ResourceExceeded`), diagnostics, opaque
  regions/coverage and optionally a lossless `CoreTree`/facts. Limit exhaustion
  and unsupported requests are explicit; partial results never claim completeness.
- Incremental `IncrementalSession` validates `Edit` values against the current
  revision, returns a new snapshot/session state and must be structurally
  equivalent to a fresh parse; uncertainty widens/falls back rather than reusing
  unsafely. Syntax reuse does not imply semantic reuse. Lexical checkpoints
  are sparse token-boundary entries (`token_index: u32` + 8-byte checkpoint:
  `u32` horizon + `u16` state id + `u16` diagnostic marker; overflow falls back
  to checkpoint-free fresh lex) persisted at token 0, every 16 tokens, EOF and
  edit convergence/restart boundaries, so fresh and edited documents retain
  O(tokens/16) state instead of one record per token; edits relex at most the
  nearest sparse checkpoint gap (bounded extra work, reflected in work
  counters) while tokens/diagnostics/structures match fresh. Normalized states
  are interned by id and reclaimed when checkpoints are replaced; public
  accessors resolve token boundaries, exact/nearest checkpoint entries and
  entry-indexed state bytes.
- Selective materialization: `DiagnosticSession` returns full-syntax status/
  diagnostics/work for clean documents using retained lex tokens/checkpoints
  and top-level item token ranges without retaining `CoreTree`; edits reparse
  only changed item ranges and fall back to full `IncrementalSession` for
  recovered/opaque/other-plan documents. `DiagnosticSession::query` lazily
  materializes a temporary full session from committed source; snapshots expose
  source/status/diagnostics/opaque/work, and rollback/cancellation/resource
  failure leaves committed source/revision intact. Callers needing persistent
  tree queries should use `IncrementalSession`.
- Structural queries: typed `query::Pattern` and bounded textual
  `query_text::CompiledQuery`/`QueryLimits`; matches are read-only, deterministic,
  source-ordered, bounded and include missing/error/opaque nodes; unsupported
  queries fail at compile time with byte offset, runtime limit hits return
  `LimitExceeded` rather than panic/silent truncation.
- Facts/analysis: syntax facts and optional JS/TS analysis adapter return
  existing fact/evidence semantics; no implicit compiler/type-resolution claim.
- Mixed component APIs (`engine::mixed`) return region descriptors, embedded
  parse results, source-mapped diagnostics/queries; spans crossing segment
  boundaries are explicitly unmappable; qualifying embedded style/script regions are routed to their parsers;
  unsupported dialects and opaque regions remain coverage uncertainty. **Direction (owner-approved 2026-12-26):** composable
  language regions with unified logical views; current per-region routing/source
  maps do not yet expose a single logical document view across all regions.
- **Direction:** canonical language foundation with selective execution rather
  than mandatory full-tree materialization; selective intermediate
  representations and compact facts remain research frontiers. Current
  `ParsePlan` (`FullSyntax`/`Surface`/`Outline`), projections and event sinks
  are the simple baseline; no future representation is committed here.

### 2.3 Bounded out-of-tree packages (`grammar-dev`)

`engine::package_loader::PackageRegistry::discover(root)` is the explicit
package-root discovery API for bounded versioned data packages. Each child
directory contains `package.meta` (`format = 1`, `data-version`, `id`, `name`,
`base` built-in frontend id, optional `algorithm`), `grammar.gr`, `package.pkg`
and optional `queries.txt` (`<name>\t<query text>` per line). Discovery
validates metadata/version, base existence, grammar/manifest resolution, schema
and query compilation within bounded byte/count limits, isolates per-package
errors without hiding sibling packages, and builds parser artifacts lazily only
when `PackageEntry::frontend()` is used. Loaded frontends reuse the base
built-in frontend tokenizer/incremental lexer/declaration lowering and support
FullSyntax parse, recovery, incremental edit, queries and facts; no arbitrary
native code ABI, projection plans or automatic package download is provided.
Packages are immutable snapshots; updated package files are accepted by
re-running discovery in the same engine binary. `package_id` must match between
`package.meta` and `package.pkg` and must not shadow a built-in frontend id.

### 2.2 Standalone CLI

Target PRODUCT includes a standalone parser/CLI with no daemon requirement.
**Current:** the crate has library/examples only; there is no installed `bin`
CLI or user configuration file. CLI remains an implementation gap. Provider
configuration/ordering (native default, ordered LSP/native providers with
capability-aware fallback) is also not implemented as an interface today; the
Pi helper currently selects its in-process engine/native-tool fallback directly.

## 3. Application API (`code_outline::application`)

Enabled by `application` (implies `outline`); `application-serde` adds
serialization. It is request-driven, local and in-memory; no filesystem discovery,
background worker, persistent DB, LSP, general semantic resolver/type inference or
compiler fallback.

### 3.1 Document runtime

- `ApplicationRuntime` owns bounded active documents, monotonic per-document
  revisions and parser sessions. Open/edit/replace/query/close require the
  current revision. Callers may open with a shared immutable source allocation
  (`open_shared`/`open_with_bound_outline_shared`); `runtime.source(id,
  expected_revision)` returns the current shared allocation, and the Pi helper
  reuses it across document/index/relationship consumers instead of retaining a
  second source copy. Edits can adopt the caller's replacement source Arc via
  `apply_edit_with_source_shared` after allocation-free edit-result matching,
  avoiding a second source allocation/copy; mismatched sources are rejected
  without advancing revision. Outline-only and bound Core parsed outline
  artifacts are likewise passed as shared immutable `Arc<ParseResult>` values
  instead of deep-cloning per document/edit; Core backends retain the shared
  artifact for declarations (`cached_outline_artifact`) and parsed edits update
  the same cache, so `declarations` never reparses a bound document. Retained
  Core sessions without a bound artifact lower declarations directly from the
  existing Core tree into that cache; clean diagnostic sessions opened without
  captured facts materialize the same Core fact artifact on demand through the
  shared Core producer (cached per revision, independent of API order), falling
  back to legacy `parse_outline` only for dirty/opaque/unsupported-lowering
  items; an uncertain fallback artifact cached by `declarations()` is never
  exposed as a lowered artifact. Stale/
  unknown revision returns a clear error; rejected edit/
  replacement leaves source and revision unchanged; accepted mutation advances
  once. Close releases session/accounting. Defaults: 8 documents, 4 MiB total
  live source, 1 MiB per source plus core parse limits (`RuntimeLimits`).
- Backend selection: JavaScript/TypeScript/Python use incremental Core by
  default; without `grammar-dev` the other eight languages use legacy outline
  and report `OutlineOnly` (never synthetic `Complete`). Under `grammar-dev`
  all 11 languages route to their Core frontend (C/C++/Java/C#/Go/Rust/Vue/
  Svelte add generated/component Core with declaration lowering).
  `ApplicationRuntime::new` retains full Core trees; `diagnostics_only` uses
  compact diagnostic summaries with full-session fallback and lazy structural
  query materialization. The Pi helper uses `diagnostics_only`; snapshots,
  diagnostics, declarations and query results preserve the same observable
  contract, while clean documents report zero retained tree bytes.
- Non-active consumers can call `application::source_outline_artifact(language,
  source)` to obtain the same Core-backed outline producer decision used by
  runtime document artifacts instead of selecting legacy parsing locally.
- Incremental sessions allow localized root reconstruction after recovered
  states when the edit replaces the old diagnostic range and all carried
  diagnostics/structure outside the reparsed region are attributable; clean
  structural bodies are post-processed per top-level item even in recovered
  documents so recovered→complete reuse matches fresh Complete trees. When the
  previous revision was Complete/clean, single-token identifier/keyword/number/
  character text edits that cannot change validation-sensitive tokens reuse the
  empty validation result; all other edits recompute frontend validation and
  fall back to canonical parsing when findings exist. Recovered-state reuse
  straddling a reused/reparsed boundary remains conservative fallback.
  Localized reparses share a bounded session-local structural block cache
  (content-keyed over the exact raw block source slice with two mixing hashes,
  capped at 512 blocks and 512 KiB of source width) so unchanged
  method/function bodies keep their transformed atomic subtree instead of being
  re-parsed and re-materialized on every edit; cached nodes contain relative
  widths only and are position independent. Localized reconstruction maps
  raw-token ranges even when generated parsers insert zero-width synthetic
  tokens (for example Go implicit semicolons), and may carry recovered/error
  prefix or suffix items plus boundary-owned diagnostics when their changed
  region remains exact; partial/opaque/context-sensitive reuse still falls
  back. Generated C++/C#/Java/Rust sessions combine localized root reuse with
  generated-entry prefix checkpoints inside the reparsed top-level items
  (structural block cache remains wired into the session parse budget); C and
  Go keep localized item reuse because macro/declaration item-driver trees
  differ from whole-document trees on exposed files and Go checkpoint overhead
  is higher than localized reuse. Localized reconstruction may carry
  region-local lexer diagnostics; frontends whose item parsing regenerates all
  diagnostics in a reparsed region (generated C/C++/Java/C#/Rust/Go) opt into
  dropping old region-owned diagnostics, while other frontends remain
  conservative unless the old diagnostic was replaced by the edit. Recovered
  caretaker edits still accept unchanged package/EOF validation anchors when
  the edit does not touch them. When a generated frontend produces a trusted
  localized Complete/Recovered result, the session keeps it without a redundant
  full canonical reparse; other frontends retain the canonical recovery pass.
  For clean Complete FullSyntax revisions, a frontend may also prove that a
  same-length edit preserves token spans/kinds/flags and mapped grammar
  terminals (allowing only trivia or literal/identifier spelling changes that
  do not alter structural keywords); the session then reuses the entire tree
  with zero reparse/re-transformation and fresh validation. Generated Java/C#
  sessions may also splice an edited class/namespace member: only the edited
  member (or minimal container chain) is reparsed through the synthetic-member
  entry wrapper and structurally transformed, while unchanged sibling members
  remain shared; any recovery/ambiguity or uncertain child-boundary edit falls
  back to localized/full parsing. Structural declaration name spans inspect
  header token views that stop at body/initializer boundaries (full token views
  remain for enum members and C aggregate trailing declarators), and schema
  name lookups use direct index/binary-search fast paths with conservative
  linear fallback for non-canonical specs. Frontends with local validation rules may
  provide an incremental validation fast path: Go scans only syntax pairs
  around the edit plus package/EOF anchors; shared generated C/C++/Java/C#/Rust
  validate around the edit and conservatively fall back to full validation for
  preprocessor/bracket/`@`/newline/directive-sensitive edits while the default
  recomputes full document validation.
- Outputs: detached `ApplicationSnapshot` (revision, observed revision, language,
  status, backend, bytes, declarations/opaque regions/diagnostics/coverage),
  query captures and diagnostic/structural deltas; `RuntimeStats` includes
  estimated retained tree/lex/logical bytes for open Core documents (estimates,
  not physical RSS). Mutating a returned DTO cannot mutate runtime
  state. Under `analysis`, `RevisionedAnalysis` passes through existing JS/TS
  analysis without upgrading evidence or inventing undefined-variable findings.
- Generated C declaration lowering treats aggregate trailing declarators
  (`typedef enum { ... } Color;`, `struct Outer { enum { ... } field; }`) as
  the container name/alias or field/value fact with the enclosing parent scope,
  while anonymous non-typedef aggregates remain transparent. C/C++ lexers keep
  alternate `#else`/`#elif` preprocessor branches as lossless trivia through
  the matching `#endif` so item boundaries stay balanced; declarations found
  only in skipped alternate branches remain an explicit Gate C seed gap.

### 3.2 Workspace index

- `WorkspaceIndex` is explicit-registration, in-memory, declarative and bounded.
  Callers own file discovery, root/symlink checks and path normalization;
  normalized relative paths are validated. No crawl/watch or global completeness
  claim; `complete_for_registered_inputs` covers only registered inputs.
- **Direction (owner-approved):** working-set-centric intelligence — current
  file, open buffers, agent-active files and relevant dependencies, with compact
  metadata for the rest of the workspace — and progressive workspace discovery
  without false completeness claims. Current registration/tracking provides
  active-file metadata but no explicit working-set prioritization, progressive
  discovery protocol or dependency-selected materialization; these are research
  targets, not current promises.
- Registering/updating stores declaration candidates (not source/trees/sessions)
  and a fast length + 64-bit mixing content identity (not cryptographic; the
  public relationship snapshot keeps its FNV-1a compatibility fingerprint).
  `SourceIdentity`/`VerifiedSource` is the single content-identity owner:
  helper sync computes one identity per source revision and passes it through
  verified workspace-index, bounded/scale relationship-cache and provenance APIs
  instead of rehashing the source in each subsystem; bounded workspace cache
  matching uses canonical `SourceIdentity` internally while public snapshots
  keep their FNV-1a compatibility fingerprint. In helper
  `--scale` mode the workspace index is source-backed: cold files retain compact
  declaration names/qualified-chain hashes and materialize declaration details
  from validated disk reads on candidate lookup, with a bounded source+parsed
  cache and stamp/content-identity freshness validation.
  `cached_parsed_verified(path, VerifiedSource)` exposes a cached parsed `Arc`
  only when source identity matches, so helper document refresh/relationship
  consumers reuse one parsed artifact instead of reparsing the same source;
  helper `context`/`outline` also reuse the live-check result computed during
  document open when relationship state matches the verified source. Helper
  active-document artifact consumers always take the runtime-owned artifact for
  the active revision (cached or lowered) regardless of language or size:
  clean Core documents materialize the same Core fact artifact on demand when
  facts were not eagerly collected, while recovered/opaque/unsupported-lowering
  documents fall back to the legacy outline parser with explicit uncertainty.
  Eager fact collection during helper open remains bounded by language/size
  policy, but does not change producer identity; no legacy pre-parse precedes
  runtime edit application. Core Rust declaration ranges/signatures include
  leading lexer-trivia visibility modifiers (`pub`, `pub(...)`) to preserve the
  documented first-modifier range contract alongside legacy parity.
  Caller-supplied `ParseResult` variants (`open_with_parsed`/
  `apply_edit_with_parsed`/`upsert_parsed`) carry a trusted-caller precondition:
  the parse must correspond to the exact supplied source/language/revision;
  these APIs verify bounds/shape but do not prove semantic source binding.
  `SourceBoundOutline` plus bound runtime/workspace/relationship update APIs
  bind the parsed outline to source/language identity and reject mismatched
  artifacts before publishing; helper sync/index refresh parses an unbound
  source once and passes that bound outline to both workspace and relationship
  indexes; helper open/context paths seed the bounded lazy workspace cache with
  their shared runtime source/parsed allocations so later verified lookup/search
  reuses them without a second legacy parse; helper open and workspace-index
  paths use the
  bound boundary.
  Defaults: 256 files, 256-byte paths, 1 MiB/file, 50,000 declarations, 512-byte
  names, 16 MiB estimated logical bytes, 32 candidates/lookup, 256-byte excerpt,
  32 scope frames; truncation/rejections are explicit.
- Helper `search` distinguishes lookup coverage from input freshness through
  `freshness: {mode, basis, checked, refreshed, removed, truncated}`. Bounded
  default profile verifies registered-file metadata (size/mtime) before lookup
  and refreshes changed/missing files within the bounded batch; scale profile
  defaults to `unverified` unless `verify_freshness=true`. This metadata basis
  is a cheap freshness check, not a content-hash/cryptographic proof.
- Rejected registered paths remain explicitly inspectable through
  `WorkspaceIndex::unindexed_files(limit)` (path + `IndexRejection`, sorted,
  bounded) and helper `stats`/`search` payloads carry `unindexed` +
  `unindexed_truncated` alongside coverage counts; callers must not treat the
  registered set as complete for unknown files.
- Rejected registered paths expose no candidate revision through helper
  `context`/`sync` (`index_file_revision` is null when rejected) so clients
  cannot mistake an unavailable candidate for a valid current index revision.
  Helper `sync_paths` is a sequential bounded batch: earlier valid paths may be
  applied before a later path error/rejection aborts the request; callers must
  refresh/verify and inspect `stats`/search coverage rather than assuming an
  atomic batch transaction.
- Lookup/context returns path-sorted bounded candidates with file revision and
  evidence; never a winner/resolved symbol. Exact path filters inspect only the
  named file's symbols, and common-name/qualified lookups retain bounded top-k
  results without materializing/sorting all discarded candidates. Context revalidates caller-visible
  metadata against the canonical record so mutated DTOs cannot alter name/range/
  evidence. Unrelated file updates do not stale a candidate; changed source
  identity/revision does. Candidate source display is bounded and truncated
  explicitly.

### 3.3 Relationship and live checks (experimental/unqualified L5a)

- `relationship_snapshot`/`relationship_delta`/`RelationshipWorkspace` (and
  compact `RelationshipIndex` used by helper `--scale`) provide shared lexical
  relationship facts and change-impact candidates across the 11 languages
  (compact facts + selective materialization and storage-versus-recomputation
  trade-offs remain research directions; full-file recomputation is valid when
  cheaper, file-level summaries and semantic differences are the research
  baseline per owner decision ARCH-04, and no globally stable node identity is
  required):
  explicit imports/exports, parameter/local/block bindings, qualified facts and
  conservative unresolved/ambiguous evidence. They retain no source/trees,
  respect `RelationshipLimits`, expose coverage/truncation and label every usage
  as a lexical candidate, not semantic binding. Local `let`/`const`/`var`
  shadow and qualified/member usages are excluded from cross-file candidates by
  design.
- Helper `context`/`outline` reuse the already parsed outline cached in live
  document state instead of calling the runtime declaration path again, and
  materialize declaration views only for the focus/returned items rather than
  allocating a full view vector for every declaration. They open/update the
  live runtime revision before workspace indexing so the scale relationship
  active path (borrowed runtime tokens, compact active snapshot) owns
  relationship state and the first subsequent edit patches incrementally;
  passive relationship indexing remains only as a fallback when the active
  path did not match the source identity.
- `check_file` and helper live checks emit conservative bounded findings with
  evidence and optional `CheckFix` (imports/exports, duplicates, usages/typos,
  call/arity/type/nullability/heritage/return/flow/initializer). Limits apply
  (`CheckLimits`); scale mode bounds affected paths/targets, skips large files
  with explicit uncertainty, and reuses/seeds the bounded verified workspace
  source+parsed cache for repeated on-demand target snapshots without retaining
  full target snapshots. In bounded workspaces, certified local relationship
  edits patch multi-file snapshots incrementally (preserving cross-file affected
  candidates); scale-index active declaration-name edits use the same
  patched-snapshot validation against fresh parsed declarations without semantic
  side tables, falling back to full lexical extraction when validation is
  uncertain. The scale index retains its active document snapshot in a compact
  columnar form whose declaration/usage/binding names are derived from source
  spans instead of repeated strings; open/active updates stream analyzer usages directly into
  the compact snapshot and store it so the first local edit avoids a full
  snapshot extraction, while unsupported shapes fall back to full extraction.
  The relationship analyzer reads tokens through a borrowed `TokenSlice` over
  the runtime `DiagnosticSession` lossless token document (direct coarse index,
  no second owned token Vec) for eligible sources, falling back to the
  lightweight scanner for template/JSX/regex/formatted-string edge syntax so
  relationship snapshots stay exact. Scale active extraction builds compact
  span-derived views directly: the shared lexical analyzer/usage resolver
  consumes compact `ActiveDeclaration` facts through a declaration-view
  abstraction, so no full owned `RelationshipDeclaration` vector is allocated,
  declaration names/signature shapes and digests are not materialized, and the
  compact declaration vector moves directly into the active snapshot; bindings
  and declaration-scope parameter ranges avoid owned name strings (flat scope
  arena plus sparse runtime additions and reusable parameter scratch), the
  token-skip table is a bitset, the resolver stores unique candidate indices in
  a compact `u32` map instead of candidate vectors, and import/export ranges
  are collected without cloning owned records; full snapshots keep owned names
  for their public contract.
  The active snapshot is accounted in the relationship index's retained-byte
  limit (dropped if it would exceed the limit, and cleared by passive
  replacement of the same path). Cached dependent check reports are keyed by a file-level
  observable-interface fingerprint: body/usage-only dependency edits reuse the
  report, while changed declarations, signatures, imports/exports, semantic
  facts, coverage, language or target ranges invalidate it. **Current behavior (owner decision M30):** L5a
  live checks stay default ON and are computed/surfaced by the Pi helper on
  sync/context/post-edit on the current implementation; they remain subject to
  independent PRODUCT qualification before being called Qualified/Supported.
  Do not disable or downgrade proactively; M30 evaluates ON/OFF behavior,
  precision/recall, freshness and overhead. In helper `--scale` mode a sync
  computes the full baseline pipeline synchronously (outline, structural delta,
  relationship update, workspace index); scale live checks skip sources >2 MiB
  with explicit `coverage_uncertain=true`, as in M30. The M31 audited checkpoint recorded full synchronous
  5 MiB sync p95 47.69 ms; the later M32 final verification recorded 52.05 ms on
  a noisy host, so no clean current-source PASS is claimed. No deferred response
  is used to claim capability coverage. M32 qualification remains open (see M32
  gate matrix and M32 final verification record).

### 3.4 Configuration, observability, cache and platform

- **Current:** compile-time Cargo features (`outline`/`analysis`/`application`/
  `application-serde`/`grammar-dev`); helper flags `--root <workspace>` and
  `--scale`; no user config file, no persistent cache, no telemetry/network code,
  no language-package auto-download. Runtime/helper expose stats/capability/limit
  fields in snapshots/responses; parser work counters/limits are explicit, but
  there is no first-class runtime time/memory/retention cost report. Linux is
  the only development/verification platform.
- **Direction (owner-approved):** expose and understand actual resource costs
  (including measured versus logical accounting) during research before
  optimization/production protection; retain emergency safety limits; prefer
  algorithmic efficiency and selective parallelism only where benefits are
  measured. Native-first with configurable ordered LSP/native providers and
  capability-aware fallback is the target; current behavior remains the
  in-process engine plus native-tool fallback.
- **Target (PRODUCT §6.4/§7):** an official simple configuration with documented
  options, clear invalid-config errors, shared/targeted integration settings,
  observable runtime/capability/resource usage, and user-controlled persistent
  cache (freshness, size, eviction, inspect/delete/disable) if caching is added.
  Current implementation does not yet provide that config/cache UX; lack of cache
  means no stale/corrupt-cache path exists today. WebAssembly/mobile/macOS/Windows
  are not implemented/qualified.

## 4. Pi integration (opt-in, `integrations/pi` + `integrations/pi-helper`)

### 4.1 Install, lifecycle and scope

From repository root:

```sh
npm install --prefix integrations/pi --ignore-scripts --no-audit --no-fund
cargo build --manifest-path integrations/pi-helper/Cargo.toml
pi -e ./integrations/pi/extension.ts
```

`-e` loads the local extension; omitting disables it and changes no global Pi
configuration. The Rust helper is launched lazily from `target/{debug,release}`
or `integrations/pi-helper/target/{debug,release}`; it is per-session/per-project
in this implementation (no shared daemon across Pi/Neovim). JSONL over stdio,
no listener, no command-execution API; closed on session switch/shutdown. The
helper owns explicit workspace registration and bounded runtime/index state;
native Pi tools (`read`, `grep`, `edit`, etc.) remain available and are not
replaced.

### 4.2 Model-facing tool `code_outline`

One tool, registered **inactive by default**; deterministic `before_agent_start`
activation when the user prompt requests structure/declaration/signature/source
span, with a one-request grace lease for short follow-ups; assistant/tool
continuation and custom messages do not consume the lease; session
start/switch/shutdown resets. Explicit user opt-in is never removed; native-only
read/grep does not start the helper. Parameters (`CodeOutlineParams`):
`symbol`, `symbols` (up to 8 exact names, metadata only), `path`, `offset`,
`source_start`, `include_source`, `outline`, `max_bytes` (default 3,072/max
4,096).

Modes:

1. **Exact declaration lookup** (`symbol`; optional `path` filter): returns
   compact candidates (name/kind/path/exact byte + 1-based line range/evidence/
   signature/enclosing scopes) with coverage/ambiguity; `include_source=true`
   only for one unambiguous delta with exact evidence, bounded source. Ambiguous
   matches return candidates without bodies. `symbols` batch returns metadata
   only and does not combine with outline/offset/source. Stale candidate between
   lookup and retrieval returns `stale_candidate` rather than mismatched source.
2. **Focused source** (`path` + optional `offset` or `source_start` +
   `max_bytes`): smallest enclosing declaration for `offset` or bounded explicit
   range; no full declaration list fallback, no unrelated declaration when
   offset has no enclosing declaration; oversized output reports `truncated` +
   `next_offset` or native-read guidance.
3. **Explicit outline** (`path` + `outline=true`): declaration items up to 32
   with `declarations_truncated`, no source bodies; native read/symbol lookup for
   the rest.

Output is allowlisted compact text (not raw DTO JSON), bounded to 6,000 chars
for focused/symbol implementation results, 14,000 for explicit outline and
12,000 for symbol/batch lookup. Includes status/diagnostics/opaque coverage,
revision and evidence; omits repeated metadata/internal indices/null bookkeeping
and unrequested stats. Native tools remain fallback for free text/large files/
semantics; compiler/LSP/tests remain authority for type/semantic correctness.

### 4.3 Automatic Code Guard and post-edit feedback

- `tool_call` (edit/write): for untracked files, lazily captures pre-edit
  context; failure to capture never blocks an untracked edit. For tracked files,
  verifies current document and index revisions; real source mismatch returns
  `block: true` with refresh instruction as conflicting-source-edit protection
  (owner-approved M30). Source-integrity evidence is retained independently of
  live parser-document eviction: helper revalidates the disk source identity
  when a document cache entry was evicted, while helper unavailability is
  reported rather than treated as proof that source changed. Bash/powershell
  edits mark workspace dirty; external mutation is detected at edit time.
  Session switching/closing closes helper and clears tracked state.
- `tool_result` (successful edit/write unless bash/powershell): requests helper
  `sync`, updates tracked revisions, emits at most one compact ≤400-character
  post-edit note only if actionable (syntax/diagnostic/structural change with
  evidence, affected relationship candidates with bounded/truncated display,
  live-check summary), otherwise stays silent. Display deduplicates cross-file
  paths (up to two distinct affected files), uses exact evidence tags and
  truncation markers. If feedback is unavailable, emits an explicit
  availability/uncertainty note rather than claiming correctness.
- Helper protocol (machine-facing, JSONL v1, request id, bounded 512 KiB
  request/1 MiB response, no listener): operations `search`, `context`,
  `outline`, `sync`, `verify`, `verify_index`, `register_paths`, `sync_paths`,
  `invalidate_workspace`, `stats`/lifecycle controls as implemented. Paths are
  normalized relative paths; source windows are UTF-8-safe and bounded
  (default 3,072/max 4,096 bytes); batch path limits apply; validation errors
  use stable error codes (`invalid_request`, `invalid_path`, `stale_*`,
  `workspace_*`, etc.).

### 4.4 Pi capability matrix and qualification status

| Language | Default Pi/helper backend | Notes |
|---|---|---|
| JS, TS, Python | Incremental Core | Lossless/query/feedback where supported; generated JS/Python optional under `grammar-dev` |
| Rust, C, C++, Java, C#, Go | Legacy outline (`OutlineOnly`) without `grammar-dev` | Declaration/ranges only unless built with `grammar-dev`; under `grammar-dev` all six route to generated Core with declaration lowering |
| Vue, Svelte | Legacy outline (`OutlineOnly`) without `grammar-dev` | Under `grammar-dev` shared structured template markup, structured CSS-family style regions (CSS/SCSS/LESS brace syntax + indented Sass basics), embedded JS/TS/TSX routing and Core declaration lowering; unsupported style dialects remain explicit unsupported regions |

The Pi product gate in PRODUCT §3.3 (≥55 independent tasks, ≥5 per 11 languages,
3 runs/task/condition, ≥2 models, real workspaces, independent oracle) has
**not been measured**. Existing evidence (M20 6 JS/Rust tasks single model/single
trial; M28/M29 small single-model repeated tasks) establishes bounded behavior
only, not PRODUCT gates. M16 remains PARTIAL historically; M16-C/M16-D/M16-E
partial checkpoints and later M20–M29 evidence are historical records, not a
Pi gate PASS.

## 5. Neovim and other integrations

Neovim plugin is a PRODUCT target after Pi (not current implementation); no
Neovim adapter, shared runtime service or editor protocol exists in this tree.
Shared runtime/single-instance/multi-client behavior in PRODUCT §5.1/§6.2 is a
target for official long-lived integrations; current Pi launches a per-session
helper and is not that shared service. Native default, configurable ordered
LSP/native providers and capability-aware fallback are owner-approved
directions; Neovim coexistence remains open. PRODUCT explicitly excludes
Pi/Neovim/shared-service from core 0.1 release gates.

## 6. Error, truncation and degradation behavior

- Unsupported request/language/frontend: explicit `Unsupported`/`None`/error;
  never fall back to an unrelated language/parser.
- Limit/budget: explicit status/diagnostic/coverage; no silent truncation.
- Missing helper/binary/source: extension/tool returns clear unavailable/error
  text; native tools remain usable; automatic capture failure does not block
  untracked edits; post-edit availability failure says correctness was not checked.
- Opaque/unsupported regions: reported as coverage uncertainty, not syntax error.
- Invalid paths/config/arguments: clear error/usage exit without crash; no
  automatic package download or network access.
