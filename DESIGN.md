# Code-outline — Design and Interaction Contracts

**Authority:** This is the single living source for product-facing behavior,
input/output contracts, interfaces, interaction and UX. Product goals/gates are
in [PRODUCT.md](PRODUCT.md); implementation architecture/module contracts are in
[ARCHITECTURE.md](ARCHITECTURE.md); execution rules/commands are in
[AGENTS.md](AGENTS.md). Evidence and dated qualification reports are records.

**Status vocabulary:** *Current* describes caller-visible behavior specified
here; *Target* points to a PRODUCT requirement. Qualification state is owned by
the relevant development plan and qualification record, not inferred from this
interface description.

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

**Owner-approved source-integrity exception:** when a tracked source identity
has changed or the source was deleted so edit evidence is invalid, the Pi
`tool_call` hook may return `{block: true}` with a refresh instruction
(`integrations/pi/extension.ts`). A revision mismatch triggers source
revalidation where possible; by itself it does not justify blocking if source
identity still matches.
The three stale classes are distinct:

| Class | Meaning | Current behavior |
|---|---|---|
| Stale analysis/snapshot | Analysis result belongs to an old document revision | `ApplicationRuntime` rejects the stale request before mutating source/revision (`StaleRevision`); old snapshots remain valid for old source only. |
| Stale result/candidate | Intelligence returned from an earlier lookup/index no longer matches current source revision/fingerprint | Helper `verify`/`verify_index`, workspace context and symbol-source retrieval reject with `stale_revision`/`stale_candidate`; result headers carry revision; stale data is never presented as current. |
| Conflicting source edit | Native `edit`/`write` targets tracked source whose disk/source identity changed since tracked evidence, risking an incorrect write | Pi `tool_call` blocks that edit and asks to refresh; untracked edits are never blocked, and shell tools only mark workspace dirty. |

Blocking is source-integrity protection, not semantic intelligence blocking.
Stale analysis, stale candidates, cache eviction and helper unavailability do
not independently justify blocking. Semantic feedback remains advisory.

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

Revision preconditions apply to operations on an existing application document:
`apply_edit`, `declarations`, `query` and `close` name the expected current
revision. `open` creates a document without an expected revision, and
`snapshot` reads the current snapshot without one. A stale precondition is
rejected before mutation. Results and captures identify the revision they
describe; snapshots and captures are detached DTOs.

Cooperative cancellation (`CancelToken`) is opt-in on engine/application edit
APIs and returns `Cancelled`. A cancellation detected before processing does
not create a new observed source revision. If a source attempt is observed but
analysis does not commit, `ApplicationSnapshot` distinguishes the last
committed `revision`/`source_bytes` from `observed_revision`,
`observed_source_bytes` and `observed_is_current`. Source-integrity evidence
survives parser-cache eviction and analysis failure (owner decision ARCH-13).
Budget failures preserve committed state. Stale results are never presented as
current. Conflicting-source-edit blocking is an owner-approved source-integrity
behavior (§1.1), not a semantic feedback block; the exact stale-signal boundary
is noted in §4.3.

## 2. Library and engine interfaces

### 2.1 Parsing and analysis (`outline`, `analysis`, `engine`)

- `parse_outline(source, Language)` returns legacy declaration ranges/spans
  and does not expose a lossless tree. It rejects sources larger than
  `u32::MAX`. Language coverage and frontend qualification are tracked in the
  [parser and grammar plan](docs/plans/parser-and-grammar.md).
- Engine one-shot and document APIs consume a validated request/plan (language,
  outputs, included regions, `FullSyntax`/`Surface`/`Outline`, budgets and
  optional previous snapshot plus edits). They return one of `Complete`,
  `Recovered`, `Partial`, `Cancelled`, `Unsupported` or `ResourceExceeded`, with
  diagnostics, opaque-region/coverage information and requested tree/facts.
  Limit exhaustion and unsupported requests are explicit; partial results never
  claim completeness.
- Incremental sessions validate edits against the current source and revision.
  They may reuse work only when equivalence and boundaries are established;
  otherwise they widen or fall back. Results must match a fresh parse under the
  structural, lexical, diagnostic and status contract in ARCHITECTURE C6.
  Syntax reuse does not imply semantic reuse.
- Callers may request a retained syntax tree through `IncrementalSession` or a
  diagnostic-focused session that exposes status/diagnostics/work without a
  persistent tree. Typed `query::Pattern` and bounded textual
  `query_text::CompiledQuery`/`QueryLimits` are read-only and source-ordered;
  unsupported patterns and limit hits return explicit errors rather than panic
  or silently truncate.
- Facts and the optional JS/TS analysis adapter expose syntax/evidence semantics,
  not compiler or general type-resolution guarantees.
- Mixed component APIs return region descriptors, embedded parse results and
  source-mapped diagnostics/queries. Spans crossing source-map segments are
  explicitly unmappable. Unsupported dialects and opaque regions are coverage
  uncertainty. A composable logical view across regions remains an
  owner-approved direction, not an additional current interface promise.

### 2.2 Bounded out-of-tree packages (`grammar-dev`)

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

### 2.3 Standalone CLI

PRODUCT includes a standalone parser/CLI target without a daemon requirement.
Its command and configuration interface is not specified here; implementation
progress belongs in the [Core 0.1 plan](docs/plans/core-0.1.md). Provider
ordering and capability-aware fallback remain owner-approved directions, not a
public CLI contract.

## 3. Application API (`code_outline::application`)

Enabled by `application` (implies `outline`); `application-serde` adds
serialization. It is request-driven, local and in-memory; no filesystem discovery,
background worker, persistent DB, LSP, general semantic resolver/type inference or
compiler fallback.

### 3.1 Document runtime

`ApplicationRuntime` owns bounded in-memory documents and parser sessions. The
caller-visible revision contract is:

| Operation | Revision precondition |
|---|---|
| `open` | None; creates a document and returns its snapshot. |
| `snapshot` | None; returns the current snapshot. |
| `apply_edit` | Expected current document revision. |
| `declarations` | Expected current document revision. |
| `query` | Expected current document revision. |
| `close` | Expected current document revision. |

Stale revision preconditions fail before mutation. A successful edit advances
the committed document revision once. A failed or cancelled analysis can expose
an observed source revision separately from the last successfully analyzed
revision; callers must not treat that observation as a committed result.
Cancellation and budget failure preserve the last committed state, subject to
the observed-source fields described in §1.3. Runtime defaults are 8 active
documents, 4 MiB total live source and 1 MiB per source, in addition to core
parse limits.

The runtime exposes declaration and structural-query results only for
capabilities supported by the selected language backend. Unsupported capability
is reported explicitly rather than returned as an empty successful result.
Snapshots carry committed/observed revisions and diagnostics within that
snapshot. `DeclarationView` and `QueryCapture` carry a document revision;
`AppDiagnostic` itself contains only kind and byte range. `open_shared`,
`open_with_bound_outline_shared`, `apply_edit_with_source_shared` and
`runtime.source(id, expected_revision)` expose shared immutable source APIs.
`ApplicationRuntime::open_with_parsed`, `apply_edit_with_parsed` and
`WorkspaceIndex::upsert_parsed` accept caller-supplied parse artifacts under a
trusted-caller precondition: the parse must correspond to the supplied source
and language, but these APIs do not prove that semantic correspondence.
`SourceBoundOutline` stores a language and source identity, not a revision. Its
bound update APIs compare language and source identity before publication; the
identity is a hash-based integrity hint, not adversarial proof that the supplied
parse was produced from those bytes. Runtime revision checks are separate.
`source_outline_artifact(language, source)` exposes the shared Core-backed
outline producer decision. `ApplicationRuntime::new` and
`ApplicationRuntime::diagnostics_only` differ in tree retention, not in the
status/diagnostic/declaration/query contract. Without `grammar-dev`,
JavaScript/TypeScript/Python use Core and the other eight languages report
`OutlineOnly`; with `grammar-dev`, all 11 current languages route through Core.
Internal artifact caches and parse fast paths do not alter these observable
behaviors.

### 3.2 Workspace index

`WorkspaceIndex` is an explicitly registered, in-memory declaration index.
Callers own file discovery, root/symlink checks and path normalization; the
index does not crawl or watch a workspace. `complete_for_registered_inputs`
only describes the registered set. Rejected/oversized paths invalidate prior
facts and remain inspectable with bounded `unindexed_files(limit)` reporting.

Lookup returns bounded, path-sorted declaration candidates with file revision
and evidence; it does not choose a winner or claim semantic resolution. Exact
path filters inspect only that file. Unrelated updates do not stale a candidate;
changed file content/revision does. Registered paths and coverage counts remain
explicit, so absence of a candidate is not proof that a path or declaration was
fully indexed.

`WorkspaceIndex::upsert_parsed` is a trusted-caller API: the supplied parse must
correspond to the supplied source and language. Verified variants compare the
provided `VerifiedSource` identity with the indexed source, but do not prove that
the parse result was semantically produced from those bytes. Current
`IndexLimits` defaults are 256 files, 1 MiB per file, 50,000 declarations,
512-byte names, 16 MiB estimated retained logical bytes, 32 results, 256-byte
context excerpts and 32 scope frames. Limits and truncation are explicit.

### 3.3 Relationship and live checks (experimental/unqualified L5a)

`relationship_snapshot`, `relationship_delta`, `RelationshipWorkspace` and the
compact `RelationshipIndex` return conservative, bounded lexical facts and
impact candidates: explicit imports/exports, parameter/local/block bindings,
qualified facts and unresolved or ambiguous evidence. Local `let`/`const`/`var`
shadow and qualified/member usages are excluded from cross-file candidates by
design. A usage is a lexical candidate, not a semantic binding. Cross-file
consumers must preserve that distinction and surface coverage/truncation rather
than claiming a complete module graph.

`check_file` and helper live checks return bounded findings with evidence and
may include a structured `CheckFix`. Rules cover supported imports/exports,
duplicates, usages/typos and selected call, type, nullability, heritage, return,
flow and initializer checks. Unsupported or uncertain cases remain unknown;
resource limits may lower coverage and must be reported. L5a remains experimental
until independent PRODUCT qualification. Its owner-approved default-on testing
state is not a qualification verdict. Current gaps and evidence are tracked in
the [intelligence plan](docs/plans/intelligence.md) and qualification records.
In helper `--scale` mode, semantic checks skip sources above 2 MiB and report
explicit coverage uncertainty.

### 3.4 Configuration, observability, cache and platform

Compile-time Cargo features and the Pi helper's explicit root/scale options are
configuration surfaces. Runtime and helper responses expose status, capability,
coverage and limit information needed to interpret results. Resource evidence
must distinguish logical accounting from measured memory and must be reported
under the applicable qualification contract.

The owner-approved direction is to expose actual resource costs, retain emergency
safety limits, prefer algorithmic efficiency and use selective parallelism only
when measured benefit supports it. PRODUCT owns configuration, privacy and
platform targets. A future user configuration or persistent cache must define
clear validation, freshness, size, eviction, inspection, deletion and disable
behavior before becoming a supported interface. This document does not freeze
internal cache representation or benchmark results.

## 4. Pi integration (opt-in, `integrations/pi` + `integrations/pi-helper`)

### 4.1 Lifecycle and scope

The Pi extension is opt-in. When disabled it does not change global Pi
configuration. The helper uses JSONL over stdio, opens no listener and exposes
no command-execution API. It is scoped to a Pi session/project; session switch
and shutdown release its tracked state. Native Pi tools (`read`, `grep`, `edit`,
etc.) remain available and are not replaced. Build and invocation commands are
in [README.md](README.md).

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
  checks document/index evidence; a revision mismatch requires source-identity
  revalidation where possible. Only changed/deleted source that invalidates
  edit evidence may block and ask for refresh. Semantic findings never block an
  edit. Source-integrity evidence is
  retained independently of live parser-document eviction. Helper
  unavailability is reported as uncertainty, not treated as proof that source
  changed. Bash/powershell edits mark workspace dirty; external mutation is
  detected at edit time. Session switching/closing closes helper and clears
  tracked state. Current implementation discrepancies are tracked in the
  [consolidation plan](docs/plans/consolidation-and-extensibility.md).
- Helper `search` reports `freshness: {mode, basis, checked, refreshed,
  removed, truncated}` separately from index coverage. The bounded profile checks
  registered-file metadata by default; the scale profile defaults to
  `unverified` unless `verify_freshness=true`. Metadata verification is not a
  content-identity proof. Helper `sync_paths` is a sequential bounded batch and
  may apply earlier paths before a later path error; it is not an atomic
  `WorkspaceIndex` transaction.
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

### 4.4 Pi capability and qualification references

The Pi integration uses the caller-visible behaviors in §§4.1–4.3. Product
acceptance criteria are owned by [PRODUCT.md §3.3](PRODUCT.md).
Implementation coverage and qualification state are maintained in the
[integration-related development plan](docs/plans/consolidation-and-extensibility.md)
and the [qualification index](docs/qualification/README.md). Installing or running
the integration does not establish a product-gate PASS.

## 5. Neovim and other integrations

Neovim is a PRODUCT target after Pi. Shared runtime/single-instance/multi-client
behavior and configurable ordered LSP/native providers with capability-aware
fallback are owner-approved directions. Neovim coexistence remains open.
PRODUCT explicitly excludes Pi, Neovim and shared-service integration from the
Core 0.1 release gates; later integration gates remain owned by PRODUCT.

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
