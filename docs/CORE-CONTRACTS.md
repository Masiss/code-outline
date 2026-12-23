# CORE-CONTRACTS — Core Engine Contracts

Status (reconciled at M3, 2026-12-19): normative MUST/SHOULD/MAY contract
specification. Normative labels state required behavior for the surface they
govern; they do not by themselves assert that every future-facing or
qualification-only requirement is implemented in every product stack. Implemented
coverage and gate status are recorded in [QUALIFICATION.md](QUALIFICATION.md),
with evidence in [EVIDENCE.md](EVIDENCE.md). Sections C10–C12 and later dated
appendices retain target requirements/decisions whose current limits are marked
at each section; F2/F3 formal gates remain open where stated below.

Compatibility: existing public `outline` and `analysis` contracts remain binding
until an explicit versioned migration is approved. New core APIs are
separate/versioned, never a lossy overload of legacy types. Dated design/review
records are frozen in [archive/](archive/README.md).

## 0. Versioning, status vocabulary, and scope

- Core contract version `CORE-V1`. Each frontend declares `grammar_schema_version`,
  `node_schema_version`, `outline_projection_version`, `facts_schema_version` (if any),
  `frontend_contract_version`, supported dialects/entry points/capabilities/limitations.
- Parse/session status for new APIs (separate from legacy `ParseResult`):
  `Complete | Recovered | Partial(reason) | Cancelled | Unsupported(request) |
  ResourceExceeded(reason)` (or `Partial` with reason where appropriate).
  - `Complete`/`Recovered`: lossless structural result satisfying all required invariants.
  - `Partial`: explicitly identified incomplete recognition; may cover the remainder with an
    opaque/error span when reserved capacity permits; never reported as Complete.
  - `Cancelled`/`ResourceExceeded`: no guarantee that a complete tree/result is returned; a
    best-effort partial result may be present only if explicitly marked Partial.
  - Reserve emergency result capacity where practical; do not promise recoverable allocation
    behavior for failures the runtime cannot safely recover from. No partial/opaque syntax may be
    reported as Complete.
- Byte offsets are UTF-8 byte offsets unless explicitly derived (line/column, UTF-16).
  Source size limit remains `u32::MAX`; exceeding returns `ParseError::SourceTooLarge` (or new
  API equivalent) before any partial result is claimed.
- Compatibility wrappers preserve legacy `TextRange`/`Span`/`ParseResult`/`Facts`; internal
  models are separate checked types.

## C1. Source, coordinates, edits, and ranges

- `Span { start: u32, end: u32 }` is the canonical checked internal coordinate; `start <= end <=
  source_len`, both on UTF-8 code-point boundaries. Validated at external interfaces and before
  narrowing. Never silently clamp invalid spans. Existing public `TextRange` (outline) and
  `Span` (analysis) remain compatibility surfaces with defined conversion to/from canonical
  coordinates; do not alias incompatible guarantees (`TextRange::text` checked slicing vs
  `Span::is_valid` length/order only, not UTF-8 boundaries).
- Source size validated before narrowing; preserve original bytes exactly (BOM, CRLF, NUL,
  U+2028/U+2029 policy per language, trivia).
- Two implementation paths: batch borrowed `&str` contiguous, no snapshot copy, no mandatory
  whole-source hash; editing `Document` holds immutable revision snapshot with an interface
  permitting shared pieces/chunks. Initial flat copied snapshot is allowed for correctness
  prototype, but must be benchmarked including snapshot creation/edit application before
  claiming incremental memory/latency advantage. Do not put rope dispatch or mandatory hashing
  in the batch outline scanning hot path.
- Revision identity is separate from content fingerprint (`SourceId`/hash is not proof of
  source equality for reuse). `Document` exposes revision + optional source identity; callers
  supply fingerprint/version for external caches; reused cached data must validate revision/source.
- `Edit { start, end, replacement }`: replaces `[start, end)` in old revision; boundaries valid
  UTF-8, start<=end<=len, replacement valid UTF-8; invalid edit errors and leaves session
  unchanged. Multi-edit transaction semantics are explicit (all against one old revision,
  ordered/non-overlapping, or sequential API). Applying edit yields new revision; old snapshots
  remain immutable and valid only with their old source.
- `IncludedRange` list: sorted, non-overlapping UTF-8 ranges within source; gaps explicit;
  original coordinates preserved; mapped through edits; added/removed/overlap changes
  validated or rejected deterministically. Embedded-language host/child mapping explicit.
  The API MUST declare which yield contract applies: full physical source (gaps represented),
  concatenation of selected ranges, or virtual document with explicit excluded gaps. These are
  different contracts; an included range starting inside a function without its required
  context is not automatically a valid standalone entry point. Edits outside included ranges
  can change host-language boundaries and MUST invalidate the embedded parse even if previously
  included bytes are unchanged.
- Lazy line/UTF-16 mapping optional, separate from parsing; never changes parse output.

## C2. Lexical contract

- Lexical model: source revision + byte position + complete lexical state + parser lexical goal
  -> token/trivia span + next state + diagnostics + examined extent. Language-owned state; no
  universal token vocabulary mandated for all grammars.
- Language frontend specifies: complete restartable lexical state; supported parser-supplied
  lexical goals; trivia/line-break policy; token split/join/reclassification; safe checkpoint
  rules; max speculative lookahead/fallback; conditions for lexical skipping regions; malformed
  input/EOF behavior.
- Token kinds language-scoped generated IDs; core structural kinds `EOF`, `ERROR_TOKEN`,
  `MISSING_TOKEN` (zero-width), trivia classes. Full-syntax lexical stream MUST partition the
  included source exactly: every byte in one ordered leaf/trivia/error/gap span, non-overlapping,
  zero-copy where possible. Outline/selective streams may skip storing trivia but MUST still
  observe all required trivia effects (e.g. documentation ownership) and preserve progress;
  no overlapping spans.
- Context-sensitive lexing: parser-directed lexical goals and mode stack; regex-vs-division,
  JSX-vs-generics, template continuations, ASI/newline sensitivity, indentation, preprocessor,
  embedded-language regions owned explicitly by frontend/scanner + parser states. Lexical
  terminal sets under a projected grammar can change tokenization at shared boundaries; E3 and
  recognition tests MUST compare lexical decisions/tokens between Full and projected plans.
- External scanners: `scan(source, offset, state, context) -> Option<Token>` deterministic;
  token span >=1 byte or None; no unbounded work/allocation; examined input extent (including
  lookbehind/lookahead not consumed) reported and charged to budget/dependencies; state save/
  restore/equality/hash/optional serialization. Scanners/regions with incomplete/non-comparable
  state MUST be marked non-restartable; incremental reparse widens rather than guessing.
  Scanner recursion/loops must be iterative or explicitly charged to the work budget.
- Lookahead: bounded streaming cursor, lazy paged tokens with pinned marks/rollback, or buffered
  tokens where justified; lookahead limits explicit/enforced and charged to budget. No silent
  clamping (current `Cursor::peek` clamp is legacy-only, not a foundation API).
- Balanced skip primitive: lexical-aware (comments, strings, templates, regex, JSX/scanner
  regions, nested delimiters), iterative linear, Unicode-boundary safe, progress guaranteed,
  unclosed -> None + diagnostic. Existing `skip_balanced` is experimental/test-only until
  qualified for production; it is a skipping primitive, not an incremental checkpoint protocol.
- Every lexical loop advances inspected bytes or consumes bounded work; zero-progress guard;
  lexical errors produce deterministic token/diagnostic choices, never panics/hangs.

## C3. Language specification: schema, grammar, projections, execution policy

Separate four artifacts:
1. **Recognition grammar/source**: what input is accepted and ambiguity resolution.
2. **Syntax schema**: stable language-local node/kind IDs, token categories, fields,
   cardinalities, child validity, ordering; generated typed accessors/validation.
3. **Projection semantics**: what outline/fact/CFG/query outputs mean, node/field mappings,
   declaration/signature/doc/scope convention references.
4. **Execution policy**: what is recognized, deferred as opaque, skipped, materialized or
   retained for a request; entry points, recovery metadata, safe reparse boundaries.

Requirements:
- A syntax schema does NOT prove two hand-written recognizers accept the same language. For
  procedural backends, shared production ownership/differential fixtures/conformance tests are
  required; generated backends derive recognition from canonical grammar. Grammar/schema/projection
  versioning and drift checks required.
- Canonical grammar (where generated backend used): named/hidden rules, fields, sequences/
  choices/repeats, precedence/associativity, token/literal rules/modes, scanner token hooks,
  declared GLR conflicts, recovery metadata, projection cut declarations. Validation at
  generation: undefined refs, unreachable/never-exercised rules, nullable loops/cycles,
  unresolved/ambiguous lexical overlaps (normal keyword/identifier/contextual/longest-match
  overlaps are allowed when explicitly precedence-ordered), obsolete conflict declarations,
  token/scanner coverage, projection cut closure/requirements, unsupported constructs,
  normalized CST conformance to schema.
- Generated artifacts deterministic/checked in or reproducible development-only generation;
  generator must not be a runtime/default dependency; CI freshness diff; tables static/compact;
  default `outline` build includes only tables needed for enabled outline plans; features are
  real compile gates (not no-op flags). Published package includes all required generated
  artifacts. Each generated package embeds provenance: generator version, grammar/schema digest,
  scanner contract version, projection version, table-format version, supported capabilities/
  dialects. Schema/grammar evolution uses versioned migrations, not silent reinterpretation.
- **Projection cuts are not generic syntax deletion.** Compiled/executed projections MUST declare
  a cut contract per projected production with strategy:
  `Recognize | Summarize | DescendSelective | SkipCertified | Defer | Unsupported`.
  Required fields: entry lexical/parser context, whether nested outputs may occur, required
  classification/summary values, documentation/trivia effects, expected terminal boundary,
  exit scanner/parser context, recovery/malformed behavior, dependencies on following tokens,
  examined input extent, failure/fallback behavior. Generic opaque body/initializer skipping is
  forbidden unless `SkipCertified` with proof; e.g. JS initializers determine Function vs Value,
  comments establish docs, Rust/C# bodies contain nested declarations, Go links methods to
  receivers after scan, component wrappers rebase spans/IDs. Generator rejects cuts lacking
  required information; failure of a cut retains specialized execution rather than weakening
  correctness.
- Language package declares capabilities, dialects, entry points, supported/opaque/unsupported
  constructs, recovery and reparse boundary policy, scanner state capabilities, oracle adapters,
  contract/schema versions, supported projections. Missing/malformed manifest fails generation/
  verification. Registration uses language-local stable IDs; deterministic aggregation sorted by
  explicit stable identity (not filesystem discovery order); integration step regenerates
  aggregate registry; CI verifies aggregate/local artifacts match inputs.

## C4. Parser execution, events, ambiguity, and resource accounting

- Deterministic for fixed input/frontend/request/limits; independent of hash/address iteration.
- Explicit execution stack; maximum native recursion depth MUST be declared/enforced (or make
  recursive work iterative) and all heap/stack/nesting/traversal/destruction/scanner-recursion
  costs subject to limits. `ParseLimits.max_depth` bounds recursive parser-call depth or logical LR
  state-stack depth, according to the execution path; it MUST NOT be charged by materialized
  green-tree height. Current hard ceilings are 128 recursive-descent frames and 512 logical LR stack
  depth; an explicit per-request limit may lower either, never raise them. These distinct ceilings
  are required because recursive-descent frames can exhaust an ordinary thread stack well below the
  LR stack limit. Tree construction is bounded by node/work/source budgets, while tree height remains
  separately observable. Tree normalization that can encounter grammar-induced deep shapes MUST use
  an explicit work stack or a separately enforced execution-recursion bound. No parser panic/unwind
  on malformed input; every loop advances input, reduces bounded pending work, or consumes repair
  budget.
- Private parse-session counters/limits: input bytes, examined/inspected bytes (including
  lookbehind/lookahead not consumed), tokens, parser steps, speculative work, scanner/parser
  nesting, pending marks, ambiguity branches/stack states, syntax nodes, event bytes, fact rows,
  retained source pieces, diagnostics stored/suppressed, cancellation polls, incremental retries/
  fallback work. `ParseLimits` cover them. On exhaustion return explicit status/diagnostic; no
  silent truncation. Zero-width insertions guarded against repeating at same parser state/position.
- Syntax events separate from legacy semantic `Event`: node start/end, consume token/composite,
  missing token, error/skipped region, forward-parent/Pratt mechanism, checkpoints, rollback and
  commit, diagnostics side channel. Speculative parsing MUST NOT commit declarations, bindings,
  scopes, CFG edges, IDs to irrevocable sinks; transactional local event segments or deferred
  semantic actions required.
- GLR/ambiguity semantics: declared conflicts only; branch caps are resource policy, not proof of
  correctness. When a branch/resource cap is reached, engine MUST apply a documented language-
  semantic resolution rule, enter a separately qualified alternative recognition strategy, or
  return explicit ambiguity/resource-limit status (`Partial`/`ResourceExceeded`); it MUST NOT
  silently return success merely because one branch remained. Measure unresolved branch lifetime,
  graph-stack growth, retained bytes and deferred semantic output (not merely max simultaneous
  branches). Deferred outputs must remain bounded/transactional.
- Event/sink contract: balanced open/close, valid field IDs per kind, source-ordered monotonic
  spans, deterministic; streaming sinks support outline/facts/query without persistent CST/token
  vector; outline plan guarantees zero CST/token-vector allocation.
- No mandatory whole-source hashing/token vector/tree in outline path. New statuses/contracts
  live in new API; legacy adapters preserve exact outputs.

## C5. Persistent lossless syntax tree

- The universal lossless representation is for full-syntax results; it is NOT a mandatory
  execution representation for outline/facts/selective requests. Source-backed persistent green
  tree: immutable, parent-free, position-free width-based nodes;
  kind, width, child count/flags (`contains_error`, `contains_opaque`, `context_sensitive`),
  ordered children, compact field map; token/trivia/error/missing leaves; optional restart
  descriptor at selected boundaries. Owner snapshot binds green root to exact source revision;
  source-backed tree MUST NOT be interpreted independently of snapshot.
- Required invariants: concatenating non-missing leaves + explicit gaps/error spans reproduces
  the declared included source contract byte-for-byte; every byte belongs to one leaf/error/gap;
  sibling extents ordered/non-overlapping; parent width = sum of children widths; missing tokens
  zero-width and distinguished; full supported-language parse has no unexplained opaque regions;
  opaque regions carry explicit flag/span/reason/deferred entry descriptor; partial syntax never
  masquerades as complete.
- Node identity is revision-relative and not occurrence identity; structurally shared nodes keep
  identity across related revisions only as documented; do not silently redefine legacy positional
  `ScopeId`/declaration identities as stable syntax IDs.
- Representational layout is not frozen before E2: compare straightforward immutable green nodes
  with packed/chunked arena variants including traversal, destruction, edit retention, deep
  trees. Do not commit to `Arc` per node/token or a flat arena that copies entire arena per edit.
  Old generations retained by surviving snapshots/handles must be measured. Provide reclamation/
  compaction strategy and a declared bound on physical-to-live memory after releasing old roots/
  handles; release/garbage-collect chunks no longer referenced by any snapshot/cursor. An edited
  green tree with adjusted widths but stale children is INVALID intermediate state: keep private
  and never expose as syntax until reparse validates it.
- Red cursors: stack/checked traversal computes offsets/parent/children/fields lazily without
  per-node allocation; generated typed views wrap cursors; queries match kinds/fields, preserve
  capture order/spans, read-only, deterministic, bounded; missing/error/opaque query-visible.

## C6. Incremental parsing

- Initial policy: conservative **validated regional reparsing**, not arbitrary subtree reuse.
- Edit pipeline requirements: validate edit/source revision/UTF-8/ordering/result length;
  construct new revision + checked old-to-new mapping; compute lexical damage interval expanded
  for token adjacency, line-break/ASI sensitivity, previous-token continuation, scanner/regex/
  JSX/template/indentation/preprocessor/embedded-boundary dependencies; find trusted restart
  checkpoint restoring complete scanner+parser state (not merely enclosing brace); relex until
  tokenization and lexical context converge at mapped unchanged boundary (fixed N matching tokens
  or token coincidence is not proof); choose smallest language-approved/certified reparse unit
  valid for change; reparse and verify exit conditions (token consumption, boundary validity,
  lexer/parser state, delimiters, structure, recovery status); path-copy replace subtree sharing
  unchanged compatible subtrees with relative widths; invalidate/recompute diagnostics whose
  causal/recovery regions overlap change (remap only proven-unaffected entries); widen to
  certified ancestor or perform full parse on uncertainty. "Smaller range" is only allowed if
  independently certified safe; default fallback on invalid boundary assumption is widen-or-full.
- Reuse safety MUST NOT rely on unchanged bytes/hash/top LR state/FOLLOW sets alone. A reusable
  subtree/reparse descriptor records: language/grammar/dialect/execution-policy version; old
  source interval and mapped new interval; full entry parser continuation (LR stack/context, not
  merely top state); entry lexical mode + external scanner state; included-range/embedding
  context; examined input dependencies/lookahead/lookbehind; exit state and accepted nonterminal;
  boundary fragility/contextual dependence; error/ambiguity/recovery flags. Reuse requires
  matching all relevant dependencies, no error/recovery/ambiguity contamination unless proven
  safe, and verified exit. Non-comparable scanner/state disables reuse/widens.
- Lexical checkpoint byte offsets are derived from the start byte of their same-index lossless
  token; the EOF checkpoint resolves to source/token end. Do not store duplicate offsets or a
  parallel offset vector. `LexDocument::checkpoint_byte_offset(index)` is the checked accessor and
  returns `None` for an invalid index or when checkpoint count is not token count plus one.
  Callers must not infer offsets
  from state-arena positions. This M13-B technically qualified contract removes
  the pre-1.0 direct `LexCheckpoint.byte_offset` field surface; see
  `M13-B-SCOPE.md` for the owner-approved H4 scope exception.
- Contract: incremental result MUST equal fresh full parse under defined equivalence (lossless
  yield, node kinds/fields/spans, trivia/missing/error structure, diagnostics modulo documented
  ordering/ID normalization, requested syntax projections). Zero unexplained mismatches;
  fallback correctness preferred over unsafe reuse.
- First incremental feature promises syntax equivalence only. Semantic/binding/CFG incremental
  correctness is NOT implied by syntax reuse (whole-file semantic recomputation is valid initial
  policy; later dependency-based invalidation needs separate equivalence gate and independent
  oracle checks). Edits outside included ranges can invalidate embedded parse.
- Included ranges map edits; added/removed/overlapping ranges validated/error. Old tree remains
  valid for old source; session single-writer per revision; no hidden global caches; old
  generations retained only by explicit snapshots; memory accounting includes retained generations.
- Performance/incremental memory gates separate from correctness; full-reparse fallback satisfies
  equivalence but fails incremental performance gate; report fallback rates/causes and long edit
  histories. Long-history traces must include in-place token replacement, near-beginning/end
  edits, chunk-boundary insert/delete, deleting most document while retaining one old subtree,
  thousands of undo/redo revisions, retaining every Nth snapshot then releasing, retaining one
  old cursor/handle then releasing. Measure reachable logical bytes, physical arena/chunk bytes,
  dead bytes retained by chunks, source-piece/checkpoint storage, allocation traffic/high-water,
  old revisions retained directly/transitively; after release, memory must converge toward a
  declared bound relative to current live document.

## C7. Error recovery, diagnostics, and partial results

- For `Complete`/`Recovered`, always preserve lossless complete coverage within included range:
  skipped bytes in explicit ERROR/opaque leaves/nodes; inserted expectations zero-width MISSING;
  no silent deletion. For `Partial`/`Cancelled`/`ResourceExceeded`, no unconditional complete-tree
  guarantee; return honest status and any coverage permitted by reserved capacity. Legacy
  malformed behavior vs configured limits resolves by explicit contract/status, never by
  silently claiming complete lossless success after budget exhaustion.
- Deterministic bounded recovery: progress guarantee; zero-width insertion guard; declared/
  inferred recovery sets/sync metadata; ordered strategy: insert missing expected token when
  safe, delete/skip bounded unexpected sequence, synchronize at language-approved boundary,
  preserve later declarations, represent unconsumed material, terminate with identifiable
  partial/resource status at limits. Every retry consumes budget/progress; bounds on attempts/
  lookahead/branches/recovery nodes.
- Language-aware synchronization; malformed input must not suppress later parseable declarations
  until EOF unless budget exhaustion; error recovery policy declared per frontend; facts/outline
  projections state how error/opaque/missing nodes are ignored/reported, never misattribute spans.
- New API statuses distinguish Complete/Recovered/Partial(reason)/Cancelled/Unsupported/
  ResourceExceeded; legacy `ParseResult` keeps existing `DiagnosticKind::UnclosedDelimiter` etc.
  unless separately approved additive/new API; do not retrofit rich statuses changing legacy.
- Diagnostics: stable kind (core + language extension IDs), valid UTF-8 span, optional
  expected/found, severity, deterministic order; cap with count metadata; coalesce adjacent
  errors per contract; error node coverage exact. Legacy malformed-output parity preserved.
- Recovery quality measures beyond termination: unaffected declaration recall after fault,
  clean-subtree preservation outside damage, skipped bytes/tokens per fault, error-location
  distance from injected fault, time/tokens until correct sync, spurious diagnostics, incorrect
  missing-token insertions, complete/recovered/partial rates, recovery work/peak memory
  (median and tail). A whole-file ERROR node satisfies yield but fails quality gate.

## C8. Memory, budgets, dependency, feature, and safety guarantees

- Default build normal deps remain only `memchr` and `unicode-ident`; no mandatory serde/tree-
  sitter/generator/runtime-tree dependencies. `serde`/`serde_json` optional only for analysis
  (or explicit feature approved); new syntax/query/incremental features define actual compile
  gates and dependency impact, audited with `cargo tree`/metadata/package contents including
  `--no-default-features` and feature combinations (current `outline=[]` is no-op and must be
  audited/clarified before relying on it). Published package includes required generated files.
- Outline execution plan allocates no token vector, CST node arena, resolver/facts structures, or
  mandatory full-source hash; allowed outputs (`ParseResult` vectors), bounded diagnostics,
  lookahead/scratch. No input-proportional scratch allocations on declaration-sparse outline
  workloads. Preserve throughput/RSS against frozen baseline.
- Persistent tree compact chunked/arena/shared design measured (bytes/source byte, bytes/node/
  token, allocation count, retained generations, destruction, physical-to-live ratio); reclamation/
  compaction requirement in C5/C6. Facts are currently vectors of fact structs partitioned by
  category (not field-level SoA); preserve compact span/numeric/lazy-evidence/no-snippet properties
  or improve with measured evidence. No global AST cache.
- Explicit budgets/limits cover all work; overflow deterministic; no OOM by unbounded structures.
- Safe Rust by default (`#![forbid(unsafe_code)]` unless versioned exception approved with
  benchmark evidence + audit + sanitizer/Miri gate where applicable).

## C9. Public compatibility contracts

- `parse_outline(source, Language) -> Result<ParseResult, ParseError>` signature, existing
  `Language` variants, `ParseError`, `ParseResult`/`Declaration`/`DocumentationFragment`/
  `Diagnostic` fields/order/equality/serialization behavior remain compatibility-bound.
- `analysis::analyze` public types (`AnalysisOptions`, `Profile`, `Representation`, `Facts`
  schemas, `AnalysisResult`, diagnostics/stats/evidence) keep JSON/serde shapes and semantics
  for JS/TS until versioned change approved; exact parity + oracle gates apply. Source identity
  and externally meaningful stats compared; differences not dismissed as incidental.
- `unified::analyze` lossless profile dispatch semantics preserved.
- Compatibility projection vs language syntax are separate targets: a legacy indexing/fact route
  preserves frozen historical behavior exactly; full syntax recognizes independently qualified
  intended language syntax. Do not contaminate FullSyntax to reproduce legacy indexing mistakes,
  and do not silently change legacy results because new grammar is more accurate; use versioned
  compatibility adapter or separately approved behavior migration with before/after fixtures.
- New syntax/query/incremental APIs are separate versioned surfaces; legacy compatibility
  adapters retain historical outputs; new status/capability/limitation fields not retrofitted
  lossily.
- Feature combinations must not silently alter existing outline/facts semantics; each supported
  combination documented/tested/packaged; outdated docs/claims corrected per contract.
- Publish a compatibility matrix mapping legacy APIs/types to new core APIs/statuses/feature
  gates; instrumentation/metric fields intended for diagnostics are marked non-stable/versioned
  and excluded from semantic compatibility guarantees.
- Existing `Language` enum preserved; additive `LanguageId` registry may serve extensibility;
  public exhaustive enum changes reviewed separately. No new public panics/unwraps.

## C10. Frontend package and multi-agent ownership

**M3 status.** The engine has built-in language ownership under
`src/engine/frontends/`, a versioned schema/registry boundary, and two
generated frontends validated against real-world fixtures. There is no public
plugin ABI or dynamic loading; multi-agent package isolation, deterministic
aggregate registry generation, and onboarding evidence from two independently
developed third-party adapters remain roadmap target conditions, not a current
capability claim.

- Each language owns directory: manifest, lexical state/scanner, recognition grammar (canonical
  generated grammar and/or procedural parser module), syntax schema + generated accessors,
  outline projection, optional fact projection, recovery/incremental-boundary policy, fixtures/
  oracle adapter, capability/limitation declaration, generated artifacts with provenance.
- Core owns source validation, cursor/session/budget protocols, syntax building/edit mapping,
  conformance tooling, deterministic registry generation. No language-specific keyword arrays
  in generic core; no sibling frontend direct dependencies except defined embedding contract; no
  independently invented span/edit/diagnostic types; stable language-local syntax IDs; no
  central enum requiring concurrent edits per production; unsupported capabilities explicit.
- Package-local generated artifacts + manifest are owned by language agent; aggregate registry
  is regenerated deterministically sorted by explicit stable IDs and never hand-edited; CI
  verifies local and aggregate artifacts/freshness/provenance. Agents must be able to add a
  component without editing core/changing existing IDs/manually resolving registry conflicts.
- Frontend provider interface versioned internally before any published plugin ABI; no dynamic
  plugin loading needed for parallel development.
- Schema/recognition drift validation: reachability of declared nodes, actual field cardinalities,
  token/scanner coverage, conflict declarations still applicable, productions exercised by
  fixtures, projection cut unmet dependencies, handwritten semantic hook coverage, normalized CST
  conforming to schema. A node in schema is not proof recognizer can produce it; schema alone is
  not proof of recognition equivalence for procedural backends.
- Onboarding evidence requires two real independently developed frontend adapters (e.g. JS/TS +
  Python or Rust), not only a toy; each can declare capabilities, generate schema/accessors, run
  executable fixtures, use core limits/recovery/incremental boundaries/conformance harness
  without editing core or each other's source.

## C11. Selective parsing, requests, projections, and facts

**M3–M12 status.** `ParsePlan` implements `FullSyntax`, `Surface`, and
`Outline`; included-range requests and validation are implemented with explicit
unsupported handling. For mixed-language component documents, `engine::mixed`
provides region extraction, embedded parse results with source maps, mapped
span translation and routed queries; template markup/style syntax is reported
as explicit opaque/unsupported region content rather than silently claimed as
fully parsed. The full request taxonomy, certified selective recognition,
materialization dimensions, and future facts-research routes remain roadmap or
research surfaces. Query selection is not evidence of selective parsing.

- Distinguish FOUR operations explicitly:
  1. **Included ranges** — define which source regions constitute the parsed document/embedded
     language; gaps/coordinates/entry context semantics explicit.
  2. **Recognition selection** — avoid executing unnecessary grammar productions (e.g. certified
     projection cut).
  3. **Materialization selection** — avoid constructing unnecessary syntax/fact/event rows.
  4. **Query selection** — filter/traverse an already-created representation; a query returning a
     few nodes from a complete CST is NOT selective parsing.
- Model requests as orthogonal dimensions: language/dialect, entry point, requested outputs,
  recognition depth/included regions, representation/retention policy, recovery policy, resource
  limits, optional previous snapshot + edits. Planner validates support, expands recognition
  dependencies, returns explicit unsupported/capabilities; no heap-heavy general planner in legacy
  `parse_outline` call.
- Representative requests: Rich Outline (legacy streaming/specialized strategy initially);
  Syntax Full (recognize every supported production, lossless tree); Syntax Surface (headers
  recognized, bodies explicit opaque regions with descriptor); Selected Body (verified region
  under contextual entry state; report missing external context rather than inventing); Facts
  profiles with required recognition/materialization; Syntax+Facts only when shared recognition
  equivalence/cost measured.
- Report three optimization dimensions independently: recognition selectivity (grammar rules not
  executed), materialization selectivity (nodes/events/facts not allocated), retention
  selectivity (transient results not retained). Existing materialization reductions do not prove
  CPU recognition skipping; instrument lexed bytes/tokens, skipped bytes/regions, production
  entries, LR shifts/reductions/branches/speculation, expression/statement recognitions, lookahead/
  rescans, resolver ops, nodes/events, allocated/retained bytes. Paired scaling inputs with
  nearly constant output and larger irrelevant bodies must show recognition work not scaling with
  skipped grammar, while outline output remains identical; lexical scanning may remain linear.
- Existing `Direct` facts default remains; `EventStream`/`SelectiveIr` research modes not
  relabeled true selective without evidence; tree-free direct event extraction allowed; switching
  facts/default routes gated by exact parity/oracle/perf/memory plus facts semantic gates:
  preserve all profiles (not only Full), representation/ordering/IDs/spans/source identity/
  diagnostics; cross-profile identity joins; independent binding-resolution oracle on qualified
  subset; CFG reachability/edges against normalized expected graphs incl. exception control flow;
  declaration hoisting/shadowing/closures/destructuring/type-value namespaces/forward references;
  speculative failure no leaked events/advanced IDs; facts bound to immutable source revision and
  stale-handle rejection; analysis on unchanged reused syntax after edits altering surrounding
  bindings. Syntax reuse is not semantic reuse; initial semantic recomputation whole-file valid.
- Partial syntax never masquerades as full: opaque region has explicit flag/byte range/reason/
  deferred entry-point descriptor where valid; capability/limitations manifest lists unsupported/
  dialect constructs; no semantic/type/CFG-correctness claims from structural oracle.

## C12. Automated verification contract

**M3 status.** The concrete required matrix and ignored-probe policy are in
[QUALIFICATION.md](QUALIFICATION.md); architecture/lossless/incremental/recovery
suites enforce the contracts listed here. Some long-horizon items (independent
fresh holdouts, multi-agent package isolation, exhaustive cross-language
corpora, and hardware performance gates) remain targets, not completed
qualification.

- Every change passes fmt/clippy `-D warnings` (all real feature combos), unit/contract tests,
  grammar/schema validation + freshness, package/dependency audit, and language conformance.
- Baseline reproducibility: frozen v0.1.0 + reconstructable corpus selection manifests/digests/
  exclusions/toolchain/oracle versions; external acquisition receipts; unconfigured corpus tests
  reported skipped, never counted successful; independent fresh holdout unknown to frontend
  agents; no private developer path dependency.
- Lossless/incremental/recovery/invariants/property/fuzz gates per contracts; zero unexplained
  incremental-vs-full mismatches (non-negotiable); goal-oriented recovery metrics; adversarial
  complexity tests (quadratic scans/stack depth/zero-progress); deterministic seeds/results.
- Contract migrations pass exact legacy parity + oracle/subset qualification + separate workload
  scorecards (legacy outline, legacy facts, full syntax, incremental, queries, embedded/selective,
  downstream extraction, compile/package) with controlled host state, paired measurements,
  fallback/reuse reporting, predeclared provisional thresholds/decision rules; no best-pass-only
  claims. Structural oracle keys do not verify binding targets/CFG/semantic correctness.
- Two real frontend pilots; multi-agent package isolation; receipts in repo or reproducible
  external acquisition; docs distinguish verified vs unverified claims/non-claims.

## 10. Representation freeze deferred — canonical table and F3 spike checkpoint (2026-12-17)

- The canonical packed action table (`action_codes` + sparse conflict side
  arrays) is an **experimental internal representation**, not a frozen contract;
  digest compatibility and roundtrip tests are preserved. `ActionCellView` is the
  temporary borrowed view; `ActionCell` remains a builder/qualification helper.
- Optimization levels preserve observable semantics and logical accounting:
  Level 1 changes dispatch only; Level 2 changes physical stack/outcome work while
  executing every logical reduction and limit check; Level 3 recognition work
  reduction remains a research/prototype surface and must not drop logical
  `used_productions`, steps, diagnostics, recovery or resource status.
- The `grammar-dev::semantics` module contains both the F3-qualification
  semantic-arena spike (`SemanticTree`/`parse_semantic*`) and the canonical
  CoreTree helpers (input preparation, dispatch, reduction, recovery,
  checkpoints, and transparent-tail execution). Bounded generated JS and Python
  frontends exercise production-schema lossless CoreTree output, projection,
  included ranges, contextual terminals, nested interpolation, recovery, and
  session/checkpoint reuse. Those contracts are qualified only for the declared
  generated subsets and do not freeze an internal representation; archived
  `SemanticTree` is not a production frontend representation.
- `runtime::compact_fused` supplies the derived compact semantic-table path used
  by generated CoreTree execution; `runtime::compact`, kernel, contract, and E1
  variants are non-canonical research accelerations reachable through
  `grammar::research`. Fused tables carry the source `ParseTable` digest and
  fall back to the canonical reference on mismatch. Error, conflict, and
  unsupported cells fall through before applying optimized work at the current
  logical state; no prefix replay or event materialization occurs. GLR-forked
  branches disable constant-GOTO fusion and retain reference GOTO. Differential
  tests cover tree/diagnostic/status parity, used productions, logical action
  counts, budget counters, malformed recovery, and session/checkpoint resume.
- Gate status at M3 (2026-12-19): formal F2/F3 stable-host
  performance/memory/lifecycle gates remain **OPEN** and were not waived by
  stabilization. Historical matched receipts show isolation improvements and
  bounded-suite parity, but shared/unpinned host windows are diagnostic;
  procedural frontends remain the production default and generated frontends
  remain opt-in under `grammar-dev`.

## C13. Shared logical execution state and exactness harness (grammar-dev, 2026-12-17)

- Recognition executors (reference interpreter, predecoded kernels and future
  fused/deferred paths) share one authoritative **logical parse state**:
  materialized logical state stack, token index, logical `steps`/`shifts`/
  `reductions`, `peak_stack_entries`, `used_productions`, diagnostics,
  recovered flag, skipped token/byte counters and recovery attempts. Physical
  stack layout (cached/deferred top, row/shared representation, bitsets) may
  differ, but handoff and boundary snapshots expose this complete logical state.
- **Fallback/handoff never restarts from the prefix.** Switching from optimized
  execution to the reference interpreter at an action boundary preserves the
  exact logical state and continues from the current token/state. Handoff must
  not re-emit diagnostics, semantic/tree events or `used_productions`, must not
  double-count steps/limits, and must preserve GLR conflict snapshots, recovery
  stack inspection/truncation and incremental entry/exit state. Invalid table
  entries, error cells, conflict cells and limit checks retain their exact
  reference semantics before/at handoff.
- Logical state invariants are validated at boundaries: non-empty stack in
  table state range, `peak_stack_entries >= stack.len()`, production-set length
  matches the table, token index in range, diagnostic spans valid and recovery
  accounting consistent (`recovered == attempts > 0`, one diagnostic per
  recovery attempt). Diagnostics, spans and order are part of exactness, not
  auxiliary output.
- The shared state contract in `runtime::machine` exposes explicit state and a
  resumable reference executor (`parse_stateful_reference` /
  `resume_stateful_reference`). `runtime::contract` and
  `tests/core_grammar_kernel_contract.rs` verify exact `LrOutcome` equality
  (status, diagnostics, counters, stack peak/bytes, GLR branch counters,
  accepted branches, used productions, skipped/recovery accounting) against the
  production `parse_lr` runtime across valid, empty, malformed, invalid-terminal,
  custom-limit, conflict/GLR and branch-cap cases, including pause/resume at
  multiple action boundaries and consecutive handoffs.
- Exactness is a prerequisite, not a performance claim. Layout candidates
  (32/64-bit encoding, density/shared rows, AoS/SoA, metadata duplication,
  overflow behavior, footprint on large grammars), constant-goto predecessor
  proofs/guards and token-stream representation remain experimental decisions
  to be chosen by Pareto evidence. Three F3 workloads (recognition-only,
  recognition + semantic construction, production lossless tree) must constrain
  the kernel representation; semantic value/subtree/node materialization cost
  is part of the qualification, not an afterthought.

## C14. Minimal GrammarSchemaBinding and parity split (grammar-dev, 2026-12-17)

`GrammarSchemaBinding` is a compatibility/mapping bridge between one generated
grammar/table and one `LanguageSpec`, not a grammar IR or compiler layer. It
maps terminal -> token kind/flags, production -> construction behavior
(`Transparent` or `Node { kind, fields }`), RHS position -> `FieldId`, and
recovery error/missing artifacts. Not every reduction must create a node.
Compatibility covers grammar/table provenance and schema versions/kinds/fields.

Parity must be split by contract: recognition/recovery/limits/GLR outcomes use
the reference generated executor; production node kinds/fields/trivia/flags
use the production tree contract (EventBuffer path where equivalent); semantic
spike structure is an oracle only where the semantic mapping shares the same
contract; incremental reuse uses full reparse plus the production reuse
protocol. Exact production tree parity is required only over the shared
semantic contract, not between procedural and generated frontends with
different schema/tree shape.

A generated insertion policy separately declares the synchronization-token
diagnostic contract. When configured to report an unexpected synchronization
token, the diagnostic uses that real token's span even though a synthetic token
is inserted to complete the generated parse. This is an explicit diagnostic
mapping, not proof that the generated error-node/tree shape matches the
procedural recovery strategy; broader recovery parity remains a qualification
item.

## C15. Content, structure, and reuse identity (decision record, 2026-12-17)

This record sharpens the identity terms used by C1 and C6. It is contract-only:
it does not select a digest algorithm, descriptor encoding, or production tree
representation.

- **Revision identity** identifies one immutable document/source revision. It is
  distinct from content equality: identical bytes in different revisions remain
  different revisions, and a `SourceId`, version, or hash is not proof that two
  source intervals are equal. Cached/reused data remains bound to its source
  revision and must validate the mapped source against the new revision.
- **Content identity** means exact equality of the bytes in a declared source
  interval under the same yield contract (physical document, selected-range
  concatenation, or virtual document with explicit gaps). It answers only
  whether those input bytes are equal. A content digest is a comparison hint:
  unequal digests may reject a match; equal digests alone do not prove byte
  equality or syntax equality. If a future reuse path needs content equality as
  proof, its chosen mechanism must provide collision-safe verification; the
  mechanism is deferred until after Stage 3.
- **Structural identity** means equality of the parsed syntax contract under
  compatible language, grammar/schema, dialect, and parse options: node kinds,
  ordered child/token structure, fields, relative widths, trivia ownership,
  missing/error/opaque/recovery flags, and any other observable tree data.
  Absolute spans and source revision identity are not structural identity.
  Equal source bytes do not imply equal structure when grammar, lexical state,
  included-range context, or parse options differ; a structural fingerprint is
  likewise only a hint until exact structural comparison or a separately proven
  collision-safe representation exists.
- **Reuse eligibility** is a contextual proof that an old subtree may stand for
  parsing the corresponding new interval. It requires compatible versioned
  language/grammar/schema/execution settings; checked old-to-new interval and
  token mapping; exact or validated content evidence; the complete entry parser
  continuation and lexical/scanner state; included-range/embedding context;
  all examined lookahead/lookbehind and boundary dependencies; accepted kind
  and verified exit state; and safe ownership/diagnostic consequences. Error,
  recovery, ambiguity, partial, opaque, or context-sensitive contamination
  disables reuse unless a language-specific proof establishes safety. These
  requirements refine, but do not weaken, C6; any missing or non-comparable
  evidence widens the parse or falls back to full parsing.

Consequences:

1. Hash/digest equality, unchanged bytes alone, equal geometry, top LR state,
   FOLLOW membership, or node-kind equality cannot independently authorize
   reuse.
2. Reuse correctness is still judged against a fresh full parse under C6's
   declared syntax equivalence. Hashes may accelerate rejection/lookup but do
   not replace this oracle or the required evidence.
3. Identity/reuse evidence belongs to the source/session or an external reuse
   descriptor, not implicitly to `GreenNode` or a particular semantic-tree
   layout. Green-node representation remains unfrozen until Stage 3–5 evidence.
4. The current grammar-dev `SemanticReuseDescriptor` and production
   `ReuseDescriptor` fields are not, by themselves, proof that every required
   dependency has been validated. In particular, the production descriptor's
   descriptive string/boolean state fields do not encode a typed, comparable
   parser/scanner-state snapshot; candidate admission must validate the actual
   frontend evidence and boundary checks rather than trust those labels alone.

**Stage decision:** no digest/hash or reuse algorithm is selected here. Defer
Merkle/structural digest design, eager full-span digest changes, leaf-byte
verification strategy, and any external fingerprint/cache mechanism until a
real schema and direct CoreTree path are measured in Stage 3. Also defer
`SemanticTree`-specific finalize-clone, capacity-slack, and compact-layout work;
none is currently demonstrated to be a representation-independent fix. The
representation-independent requirements retained now are the identity
separation above, source-revision validation, keeping reusable evidence outside
syntax-node layout, and full-reparse equivalence. No implementation change is
justified by Stage 1 alone.


## C16. Textual structural query layer (M5, working-tree extension)

`engine::query_text` compiles bounded S-expression source against a
`LanguageSpec` and executes read-only matching over an immutable `CoreTree`.
The normative guarantees are:

- **Compilation:** node/token/field names resolve through the schema; unknown
  names, malformed syntax, unsupported predicates, and top-level quantifiers
  return `QueryCompileError` with a byte offset. Compilation never mutates the
  schema or tree.
- **Supported surface:** named node/token patterns, `_` wildcard, string token
  literals, field prefixes, captures, alternation, quantifiers on child
  patterns, predicates (`#eq?`, `#not-eq?`, `#starts-with?`, `#ends-with?`,
  `#contains?`, `#not-contains?`, `#any-of?`), optional span range filter, and
  explicit `QueryLimits { max_steps, max_captures }`. Semantics are defined by
  `tests/query_language.rs`; predicates are dependency-free (no regex).
- **Execution:** deterministic traversal/source ordering, read-only, bounded
  work; exceeding step/capture limits returns `QueryError::LimitExceeded`
  rather than panicking or silently truncating. Range filtering requires the
  matched root/capture span to lie within the requested range.
- **Compatibility:** the existing typed `query::Pattern`/`SyntaxQuery` API and
  match semantics remain unchanged. `DocumentSnapshot::query_text` and
  `IncrementalSession::query_text` are additive conveniences.
- **Validation status:** implemented and qualified under `grammar-dev` M5
  suites; available in the default engine build. Query token-field limitations
  follow the underlying tree representation (fields are materialized on node
  children; token fields are matched by token kind/text/predicates).


## C17. Package-declared automatic-semicolon policy (M6 WP5)

Generated grammar packages may opt into parser-state-aware automatic
semicolon insertion by binding a terminator terminal plus restricted,
forbidden, and non-terminating line-terminator boundaries. The policy is
immutable metadata in the validated
grammar/schema binding; packages without it retain the prior parser behavior.

- A restricted-after or restricted-before boundary inserts a zero-width
  synthetic terminator only when the current LR state has a non-error action
  for that terminator. A forbidden boundary rejects the raw action and enters
  ordinary bounded recovery; it must not be bypassed by fused dispatch.
- Otherwise, the parser may insert only when the raw lookahead has no LR action
  and the terminator does, and only at a line break, before `}`, or at EOF. A
  `non_terminating_after` terminal suppresses this fallback when the raw token
  cannot otherwise continue the expression; if the raw token is accepted, it
  remains a continuation. Explicit terminators never trigger a redundant one.
- Synthetic terminators consume no source bytes. Source trivia remains owned
  by the next raw token, so exact lossless yield and byte-range invariants
  are unchanged. Checkpoint state includes the previous shifted terminal and
  the pending/attempted insertion state; resumed parsing must remain
  structurally equivalent to a fresh parse.
- Manifest validation rejects undeclared terminal references, boundary metadata
  without a terminator, self-restrictions, duplicate terminal entries,
  restricted-after overlap with forbidden-after/non-terminating-after, and
  restricted-before overlap with forbidden-before.

The JavaScript package uses this facility for its bounded generated subset. It
is not a claim of complete ECMAScript ASI: special grammar cases such as the
same-line `do ... while (...)` insertion rule and unsupported syntax remain
outside this WP5 contract. See `docs/DEVELOPER-GUIDE.md` for manifest syntax
and `docs/EXPERIMENTS.md` for corpus evidence.

## C18. Opt-in application runtime and workspace intelligence (M14)

The `application` feature is opt-in and implies `outline`; it MUST NOT change
production defaults or make the engine depend on application code. The separate
`application-serde` feature adds serialization and MUST NOT introduce Serde into
the default `outline` build. The application layer composes existing frontends,
`IncrementalSession`, legacy `parse_outline`, and (only under `analysis`) the
existing JS/TS fact analyzer; it MUST NOT create a competing parser or resolver.

`ApplicationRuntime` owns document identities, monotonically increasing
per-document revisions, current parser sessions and live-source accounting.
Every edit, replace, query and close request MUST identify the current revision;
stale requests MUST fail before mutating current source/revision. A rejected
edit or replacement MUST leave the current document content and revision
unchanged. Successful edits/replacements advance exactly once. A returned
`ApplicationSnapshot` is a detached DTO and MUST NOT expose or retain a
`GreenTree`, parser session or source buffer. Closing a document releases its
runtime accounting and parser session. The default runtime caps are eight open
documents, 4 MiB total live source, 1 MiB per source, plus the explicit core
`ParseLimits` in `RuntimeLimits`.

The default application runtime uses incremental core sessions for JavaScript,
TypeScript and Python; other languages use the legacy outline backend. A
legacy-outline result MUST remain `OutlineOnly`, never synthetic `Complete`.
Declarations from the outline API and workspace index are `Candidate` evidence.
Structural query captures can be `ConfirmedSyntax` only for a `Complete` parse,
its exact current revision, and syntax within the selected frontend's declared
support; recovered, partial, resource-exceeded, unsupported or opaque coverage
MUST remain uncertain. No syntax fact is a type, module-reachability or compiler
semantic claim. The optional JS/TS analysis adapter MUST return the existing
analysis result without upgrading `Syntactic`/`Unresolved` references or
inventing undefined-variable diagnostics.

`WorkspaceIndex` is an explicitly registered in-memory declaration index. It
MUST NOT crawl/watch a filesystem or imply that its caller registered every
file. `complete_for_registered_inputs` describes only the explicitly registered
set; rejected/oversized updates invalidate previous facts for the affected path
and make coverage incomplete. A name lookup returns bounded, path-sorted
candidates, not a winner or cross-file resolution. A candidate is usable only
for its current file identity/revision and matching supplied source; an
unrelated file update MUST NOT stale it. Before returning context, the index
MUST compare caller-visible candidate metadata with the canonical indexed
record, so a mutated DTO cannot alter name/ranges or upgrade evidence. The fast
source fingerprint is
FNV-1a-64 plus byte length and is not a cryptographic collision guarantee.
Callers with adversarial source identity requirements MUST perform stronger
validation outside this index. The index MUST NOT own source, trees or parser
sessions. File discovery, symlink policy and actual filesystem root checks are
caller responsibilities.

Default workspace caps are 256 registered files; 256 UTF-8 bytes per
normalized relative path; 1 MiB per source; 50,000 declarations; 512 bytes per
name; 16 MiB estimated retained logical bytes; 32 candidates per lookup; 256
bytes per source excerpt; and 32 enclosing scope frames. These counters are
application limits/logical accounting, not a promise about physical RSS or
allocator overhead. Rejected registrations and truncated query/context results
MUST be observable.

Vue/Svelte source-map helpers are available only with `application,grammar-dev`.
Embedded diagnostic/query spans are mapped only when one source-map segment
contains the entire span; otherwise they remain explicitly unmappable. Opaque
template/style regions are coverage uncertainty, not syntax errors. These
helpers are one-shot routing, not an incremental embedded-session manager. The
application feature does not implement a filesystem indexer, background worker,
persistent database, Pi adapter, LSP protocol, general semantic resolver,
type inference or compiler fallback.
