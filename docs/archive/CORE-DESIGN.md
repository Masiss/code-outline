# CORE-DESIGN — Phase 12 Core Engine Foundation

Status: design checkpoint after research + independent review (no implementation changes).
Related: `CORE-CONTRACTS.md` (normative interfaces/invariants), `CORE-PLAN.md` (staged work,
experiments, ownership), `CORE-QUALIFICATION.md` (evidence/gates), `CORE-REVIEW-20261216.md`
(independent review + rebuttal record). Phase 1–11 behavior remains the compatibility baseline
until a migration gate explicitly approves a change.

## 1. Mission, scope, and definition of “competitive”

Build a parsing foundation that can support Tree-sitter-class capabilities without claiming
they are achieved by the foundation alone. “Competitive with Tree-sitter” is defined per
workload and measured separately:

1. complete lossless syntax + queries/views;
2. malformed-input recovery quality/honesty;
3. incremental edit latency/reuse/memory after long edit histories;
4. multi-language grammar development and independent-agent scalability;
5. throughput/memory for both full syntax and existing batch extraction paths.

A reusable engine API, a production-quality syntax frontend, an incremental algorithm, and an
ecosystem sustaining many independent grammars are distinct milestones; the core milestone does
not pretend all four are complete after infrastructure exists.

Hard constraints:
- Preserve Phase 1–11 outline fast path/contracts exactly during migration; default build stays
  lean (normal deps only `memchr`, `unicode-ident`; serde optional only under analysis; no
  tree-sitter/generator runtime dependency; new features are real compile gates).
- Preserve JS/TS deep fact contract/oracle parity, profiles, lazy evidence, bounded memory.
- No panics/hangs/stack overflow/silent truncation; explicit budgets, statuses, and honest
  partial/resource-exceeded results.
- Safe Rust by default; any unsafe exception needs benchmark evidence + audit + sanitizer/Miri.
- Core does not add type checking, type-directed resolution, cross-file symbol graph, or compiler
  diagnostics; those remain separate semantic layers.
- Separate **compatibility targets** (frozen legacy outline/fact behavior) from **language
  syntax targets** (independently qualified intended grammar). Do not contaminate FullSyntax to
  reproduce legacy indexing mistakes, and do not silently change legacy results because a new
  grammar is more accurate; use versioned compatibility adapters or separately approved behavior
  migrations with before/after fixtures.

Explicit non-goals: universal typed semantic AST, default CST allocation in outline/batch
extraction, mandatory universal lexer/parser/CST across all execution modes before evidence,
mandatory whole-source hash/token vector, global resident AST cache, rewriting existing analysis
resolver/CFG/evidence contracts in this phase.

## 2. Evidence-based audit (current state)

Sources: `README.md`, `docs/HANDOFF-20261216.md`, `docs/PILOT-UNIFY-JS-20261216.md`, `src/**`,
`.cache/code-parser-20261215/phase{7,8,9,10}-20261216/**`, plus independent reviewer audit with
line-level verification (`CORE-REVIEW-20261216.md`, `CORE-INDEPENDENT-REVIEW-20261216.md`).

### 2.1 What exists / what is proven
- Outline is a flat, source-range contract: `ParseResult { declarations,
  documentation_fragments, diagnostics }`; `Declaration` stores byte spans, signature/doc
  ranges, positional `ScopeId` indices; only outline diagnostic is `UnclosedDelimiter`.
- Deep analysis (JS/TS only) has event/fact/resolver/CFG/evidence layers, profiles,
  `Direct`/`EventStream`/`SelectiveIr`; facts are compact spans/numeric structs grouped in
  category vectors (not field-level SoA) with serde under `analysis`.
- JS/TS has one canonical streaming lexical engine (`frontends/js_ts/lex/engine.rs`) consumed by
  lazy outline adapter (4-token cursor) and buffered deep adapter; other languages have separate
  hand-written lexers; 10+ bespoke range parsers.
- Measured strengths (record bytes/second as canonical units; historical throughput notation is
  inconsistent across reports—e.g. Phase 10 27,667,806 B / 136.1 ms is ~203.3 decimal MB/s or
  ~193.9 MiB/s, not directly comparable to pilot ~79.5 decimal MB/s due harness/host/units):
  * Phase 7 all-13 extraction 232.63s -> 17.70s wall (13.14×), parser sum 157.57s -> 5.33s
    (29.6×), ~181 MB/s aggregate/all-13 parser, selected 209–333 MB/s; 1.5M fuzz 0 panics; 16
    adversarial cases incl. 62.4MB minified C -> 238MB PSS (~3.8×).
  * Phase 10 VSCode dev outline ~136.1ms single-run (exact parity A/B/C); pilot canonical outline
    348.0ms vs 350.5ms baseline under contention, exact outline parity on 18,591 files; facts Full
    pilot 1205.9ms/22.9MB/s vs 1437.8ms/19.2MB/s; memory outline ~30MB RSS, facts ~49MB.
  * Deep oracle Phase 9 (5 corpora, 11,464 files, 74,196,250 B, TS Compiler 5.9.3): references
    P/R .999997/.999998, members 1.0/.999995, calls 1.0/.999994, operations .999995/.999996;
    validation errors 0, halted 0, diagnostics 0; evidence hydration 0 mismatches. These keys do
    NOT independently verify declaration completeness, resolved binding targets, or CFG
    correctness; those need separate oracles/measurements.
- Robustness/coverage: historical fuzz 1.5M+10k mutations 0 panics; known limits documented
  (opaque JS bodies, Vue/Svelte templates not parsed, JSX deep facts unqualified, C/C++
  macros/templates, Rust syn residual, Go conventions, zero-decl files expected under contract).
  Phase 9 pathological table records `halted=1` deep parentheses/blocks/arrays despite zero
  validation errors—partial status must be explicit.

### 2.2 Gaps, hazards, limitations
- **Coordinate/source model split**: `TextRange` (private, checked slicing) vs `Span` (public,
  `is_valid` checks order/length only, not UTF-8 boundaries); u32 narrowing with saturation in
  canonical scanner; whole-source FNV hash before every analysis call; no edit/revision/included-
  range/embedded mapping; Vue/Svelte is textual script-island extraction, not full markup/
  embedded grammar.
- **Lexical model limits**: `Cursor::peek` silently clamps lookahead >3; shared primitives are
  narrow; JSX opaque, templates rescan/rebase spans; regex/JSX eligibility heuristic; existing
  `skip_balanced` is experimental/test-only (not production call sites; creates new scanner with
  fixed initial flags/stack), not checkpoint protocol; no mode stack/external-scanner contract/
  serializable checkpoints/explicit lookahead budgets; CRLF/U+2028/U+2029/token-adjacency/
  quoted-is-closed conventions differ by path and need explicit contract/tests.
- **Grammar/representation gaps**: hand-written per-language grammars/heuristics with duplicated
  syntax knowledge; no lossless CST/AST, trivia/error/missing nodes, stable syntax IDs or queries;
  `SelectiveIr` is buffered event replay, not true selective IR; facts are separate and JS/TS
  only; partial/opaque/unsupported/resource-limit states lack explicit vocabulary.
- **Execution/resource limits**: deep parser materializes whole `Vec<Token>`; outline lexical
  errors merged/mapped without full status; parser step counter doesn't cover scanner recursion/
  scans/lookahead/all allocations; reverse scope lookup/CFG validation scans are hot spots;
  diagnostics cap lacks status differentiation; `source_identity` full hash is mandatory per
  analysis; deep parser indexed lookahead/forward searches risk pathological work.
- **Projection counterexamples**: generic body/initializer skipping cannot preserve existing
  outline behavior: JS comments establish/clear documentation ownership, JS initializer syntax
  determines Function vs Value, Rust discovers nested items/docs inside function bodies, C# emits
  local functions from nested blocks, Go links methods to receivers after scan, component parser
  rebases declarations/scope IDs. Projection must use explicit cut contracts, not generic cuts.
- **Incremental/selective**: no incremental API/checkpoints/reuse; outline body-skipping is
  materialization selectivity only, not proof of recognition-selectivity CPU savings across
  profiles; no included-range/embedded semantics; no query distinction from selective parsing.
- **Verification/reproducibility**: 124 tests, no in-repo benchmark/CI corpus harness; raw
  corpora deleted and archive locally excluded; `outline=[]` feature is currently a no-op flag;
  env-gated conformance test silently returns when corpus missing and prints diffs rather than
  failing; pilot parity lacks fresh independent holdout; oracle structural keys don't verify
  binding/CFG/semantic correctness; stale docs (Rust experimental note, analysis “independent
  of code-outline”); package include list only covers `src/**`, README, license, manifest.

### 2.3 Historical decisions challenged
- Pilot D’s separate outline/deep grammars was an indexing optimization, not a general foundation
  for full syntax/incremental/multi-agent consistency.
- Phase 7 “no CST/incremental” was a workload decision, not an architectural prohibition.
- “No universal AST” remains right for typed semantic AST; a universal lossless syntax tree as
  shared substrate is different.
- Hand-written per-language parsers give control but do not scale independent full-syntax agents
  without shared grammar/recognition contracts; generated LR-family is a strong candidate but not
  yet proven. Schema alone cannot prove two procedural recognizers match.

## 3. Architecture alternatives and decision

### 3.1 Alternatives
- **A. Hand-written procedural/event parsers + green/red tree (rust-analyzer/Roslyn style)**:
  strong context-sensitive control/recovery; proven persistent trees; no generator/conflict
  machinery; but each language/agent re-implements full grammar/recovery/checkpoint semantics,
  risking duplication/drift (visible in current JS outline/deep split and 10+ bespoke parsers).
- **B. Declarative grammar + generated LR-family/GLR + persistent CST (Tree-sitter style)**:
  canonical recognition definition/validation/node-field schema/queries/error metadata; table-
  driven explicit stack; scales declarative grammars across agents; but generator/table/runtime
  complexity, table size/compile time, external scanner/context-sensitive state, bounded GLR
  correctness, and projection/outline speed/parity are unproven here.
- **C. PEG/packrat/combinators**: expressiveness/linear-time memoization, but ordered-choice
  opacity, left-recursion/precedence rewrites, memo memory, weak conflict analysis/recovery,
  complex incremental invalidation; not recommended as default (bounded subgrammars only).
- **D. Backend-neutral shared core + language-owned specs (selected direction)**:
  share checked source/session/budgets/statuses, lexical state/checkpoints, syntax schema/
  projections/cut contracts, persistent tree/query/reclamation, recovery/incremental protocols,
  conformance/registry tooling; recognition backend plugs behind versioned event/output boundary.
  Preserve specialized streaming outline as first-class. **Generated LR-family recognition is
  the preferred initial hypothesis for full syntax, subject to a genuine competitive prototype
  (E1/Gate 2); procedural event backends remain supported where generated recognition or
  projections fail gates; backend selection is per qualified execution plan and reversible.**
  Do not mandate a universal lexer/CST/GLR runtime across all modes before evidence.

### 3.2 Rationale and review resolution
The independent review’s central risk is correct: a framework that nominally supports all modes
while each agent invents source/state/schema/recovery/incremental semantics is worse than a
smaller coherent core. The counter-risk is also real: schema/metadata alone cannot prove
independently hand-written parsers recognize same language; declarative grammar + generation is
proven path to scale full-syntax frontends across agents. Round 2 reached conditional agreement:
generated LR-family is preferred hypothesis for full syntax, but projection compiler correctness
is a first-class problem; generic projection cuts are rejected; existing specialized outline
stays until cut contracts + E3 gates pass. Backend selection and outline replacement are
reversible evidence-gated decisions, not foundation prerequisites.

## 4. Target architecture

```
+---------------------------------------------------------------------------+
| Language packages (independent agent ownership)                          |
|  manifest+provenance | lexical state/scanner | recognition grammar        |
|  (generated canonical source or procedural module) | syntax schema +      |
|  generated accessors | projection cut declarations | outline/fact maps |  |
|  recovery + reparse policy | fixtures/oracles/limitations                 |
+----------------------------------+----------------------------------------+
                                   | versioned contracts / deterministic gen
+----------------------------------v----------------------------------------+
| Core engine (backend-neutral)                                            |
|  checked source/span/revision/edit/included-range/embedded mapping        |
|  lexical protocol: complete state/checkpoints/goals/trivia/diagnostics    |
|  request planner: outputs/depth/regions/retention/recovery/limits         |
|  recognition backend interface: procedural events OR generated LR/GLR    |
|  transactional syntax events/sinks                                        |
|  persistent lossless syntax tree + red cursors + query/views + reclamation|
|  incremental: conservative validated regional reparse/reuse descriptors   |
|  recovery + parse-session accounting + explicit statuses                  |
|  conformance harness hooks + deterministic registry generation            |
+----------------------------------+----------------------------------------+
                                   | compatibility projections (lossless)
+----------------------------------v----------------------------------------+
| Existing public contracts: parse_outline/ParseResult | analysis::analyze |
| unified::analyze | new versioned syntax/query/incremental APIs          |
+---------------------------------------------------------------------------+
```

### 4.1 Source and coordinate model
- Canonical checked internal coordinate (`start<=end<=len`, UTF-8 boundaries); existing public
  `TextRange`/`Span` preserved via compatibility adapters without aliasing incompatible
  guarantees; validate length/boundaries before narrowing; never silently clamp invalid external.
- Batch path: borrowed contiguous `&str`, no snapshot copy, no mandatory full-source hash, no rope
  dispatch in scanning hot loop. Editing path: immutable source revision snapshot with flat-copy
  correctness prototype and interface for shared chunks; incremental benchmarks include snapshot
  creation/edit application, not just parser reuse.
- Revision identity separate from content fingerprint; source-backed trees bound to exact source
  revision and not interpretable with another source; source-backed leaves store kind/width
  without owning text; no retained snippets in trees/facts.
- `Edit` validated UTF-8/bounds/ordering/replacement; multi-edit transaction semantics explicit;
  `IncludedRange`s sorted/non-overlapping/gaps explicit; API declares yield contract (full
  physical source vs selected-range concatenation vs virtual document with gaps); embedded host/
  child mapping; lazy line/UTF-16 mapping separate from parsing.

### 4.2 Lexical infrastructure
- Operation contract: source revision + position + complete lexical state + parser lexical goal
  -> token/trivia span + next state + diagnostics + examined extent. Language-owned state may
  include indentation stacks, template/string mode, pending newline/ASI flags, regex/JSX
  eligibility, parser goal, preprocessor/embedding state; incomplete/non-comparable state marks
  region non-restartable and widens incremental reparse rather than guessing.
- Token kinds language-local generated IDs; core structural EOF/ERROR/MISSING/trivia. Full-syntax
  lexical stream partitions included source exactly (ordered non-overlapping leaves; gaps
  explicit); outline/selective may skip storing trivia but still process required trivia effects
  (e.g. doc ownership) and guarantee progress.
- Parser-directed lexing with valid terminals/lexical precedence, bounded mode stack, external
  scanner trait with deterministic scan/progress/state save-restore/equality/hash/optional
  serialization. Examined input extent (lookbehind/lookahead not consumed) reported/charged.
  Lookahead explicit/enforced and budget-charged; no silent clamp in new APIs. Cursor strategies
  (bounded streaming, lazy paged with pinned marks/rollback, buffered) chosen by measured needs.
- Balanced skip shared lexical-aware primitive (strings/comments/templates/regex/JSX/scanner,
  nested delimiters), iterative linear progressive; existing prototype must be qualified for
  production; it is skipping primitive, not checkpoint protocol. Every loop advances or consumes
  budget; lexical errors deterministic.

### 4.3 Language specification, recognition backend, and projection cuts
Separate four artifacts:
1. recognition grammar/source (accepted input/ambiguity resolution);
2. syntax schema (language-local IDs/fields/cardinalities/child validity/accessors);
3. projection semantics (output meaning/mappings/cut contracts);
4. execution policy (what is recognized/opaque/skipped/materialized/retained, entry points,
   recovery metadata, safe reparse boundaries).

```
recognition grammar/source (language-owned)
  + syntax schema/accessors (generated)
  + projection semantics + cut contracts
  + execution policy/request planner (outputs, depth, regions, retention, limits)
        -> recognition backend (procedural transactional events | generated LR/GLR)
        -> representation (streaming result | persistent lossless tree + red views/queries)
```
Manifest declares versions/
capabilities/dialects/limitations/scanner state/reparse policy/oracles/provenance.

Generated backend (preferred candidate): canonical declarative grammar validated for undefined
refs, reachable/exercised rules, nullable loops/cycles, unambiguous lexical overlap handling
(keyword/identifier/contextual/longest-match overlaps allowed with precedence), declared/resolved
conflicts still applicable, token/scanner coverage, projection cut closure, normalized CST schema
conformance. LR(1)-family tables with bounded GLR only at declared conflicts; table algorithm/
compression selected by E1 comparison against canonical LR(1) reference; compressed/uncompressed
action/goto/error/expected-token semantics tested exhaustively. Deterministic generated tables/
node/field IDs/registry with provenance digests checked in; generator dev-only; default outline
compiles only outline-plan tables. Bounded GLR cap is resource policy, not correctness: on cap
apply documented language-semantic resolution, qualified alternative backend, or explicit
ambiguity/resource status—never silent success; measure unresolved branch lifetime/retained
bytes/graph stack/deferred output.

Procedural backend (comparator/fallback/supported where evidence favors): language-owned event
parser against shared source/lexer/tree/output contracts; shared production declarations/
differential fixtures/conformance tests; schema cannot prove recognition equivalence. No keyword
arrays in generic core, no central enum edit per production; language-local stable IDs;
versioned manifest/capability/limitations/oracle adapter.

Projection cuts (outline/selective) are explicit contracts, not generic syntax deletion:
per projected production declare `Recognize | Summarize | DescendSelective | SkipCertified |
Defer | Unsupported` plus entry lexical/parser context, nested-output possibility, required
classification/summary values, documentation/trivia effects, expected terminal boundary, exit
lexer/parser context, recovery/malformed behavior, following-token dependencies, examined input
extent, failure/fallback. Generic opaque body/initializer cuts are only allowed with certified
proof preserving observables. Generator rejects incomplete cuts; failed cut retains specialized
path. Lexical decisions between Full/projected plans at shared boundaries (terminal-set driven
tokenization changes) are verified explicitly.

Gate 2 compares procedural vs generated on nontrivial real-language subset with JS/TS ambiguity
and a second structurally different language (Python layout or Rust trees): measure CPU/memory/
grammar effort/conflict burden/table+compile size/recovery/selective/incremental complexity;
failures select backend, not aesthetics. Begin second-language design/adapter feasibility during
E1.

### 4.4 Syntax events and persistent lossless tree
- Dedicated syntax event protocol separate from legacy semantic `Event`: node start/end, raw/
  composite token consumption, missing token, error/skipped region, forward parent/Pratt support,
  checkpoint/rollback/commit, diagnostics side channel. Speculative parsing must not commit
  declarations/bindings/scopes/CFG/IDs/diagnostics to irrevocable sinks; transactional event
  segments or deferred semantic actions required.
- The universal lossless representation is for full-syntax results; it is not a mandatory execution
  representation for outline/facts/selective requests. Persistent source-backed green tree:
  immutable, parent-free, position-free width nodes
  (kind,width,children/flags `contains_error`/`contains_opaque`/`context_sensitive`, field map);
  ordered tokens/trivia/missing/error/skipped leaves; optional restart descriptors. Snapshot binds
  root to source revision.
- Invariants: leaf widths + explicit missing/gaps/error coverage reproduce declared source contract
  byte-for-byte; every byte covered once; siblings ordered/non-overlapping; parent width=sum
  children; missing zero-width distinguished; opaque regions explicit flag/range/reason/deferred
  entry descriptor; full supported parse no unexplained opaque regions; revision-relative node
  identity never silently replaces legacy positional ScopeId/declaration identities.
- Red cursors stack/checked lazy offsets/parents/fields/siblings; generated typed views; queries
  match kinds/fields/captures source-ordered/read-only/bounded; no per-node heap allocation;
  missing/error/opaque query-visible.
- Layout not frozen before E2: compare immutable green nodes vs packed/chunked arena including
  traversal/destruction/edit retention/deep nesting; avoid Arc-per-node or full-arena copy per
  edit. Old generations retained by surviving snapshots/handles measured; reclamation/compaction
  strategy + physical-to-live memory bound after releasing old roots/handles. Edited green tree
  with adjusted widths/stale children is INVALID intermediate state; keep private/never expose.

### 4.5 Request planning, execution strategies, selectivity
- Requests are orthogonal dimensions: language/dialect, entry point, outputs, recognition depth/
  included regions, representation/retention policy, recovery policy, limits, optional previous
  snapshot+edits. Planner validates capabilities/unsupported and expands dependencies; no heavy
  heap planner in legacy `parse_outline`.
- Distinguish four operations: included ranges (what constitutes document/embedded unit; entry
  context matters; gaps/excluded yields explicit; edits outside ranges can invalidate embedded
  parse); recognition selectivity (rules not executed); materialization selectivity (nodes/
  events/facts not allocated); query selection (filter/traverse already-created representation—
  not selective parsing).
- Strategies: Rich Outline remains legacy streaming/specialized initially (no tree/resolver/
  token vector/hash); later projection-compiled outline evaluated under E3 cut contracts and
  exact parity/perf/zero-CST gates; if fails, specialized outline remains permanently supported.
  Syntax Full recognizes all supported productions with lossless tree; Syntax Surface makes
  bodies explicit opaque regions with descriptors; Selected Body uses verified contextual entry
  state or reports missing context; Facts profiles preserve existing Direct default/contracts,
  tree-free event extraction or measured lowering; switches gated by exact parity/oracle/perf/
  memory and facts semantic gates (all profiles, cross-profile joins, binding/CFG oracles,
  hoisting/shadowing/closures/destructuring/namespaces/forward refs, speculation rollback,
  source revision/stale handles, semantic recomputation after surrounding edits).
- Report recognition/materialization/retention selectivity independently with instrumented
  counters (lexed bytes/tokens, skipped regions, production entries, shifts/reductions/branches/
  speculation, expression/statement recognitions, lookahead/rescans, resolver ops, nodes/events,
  allocations/retained bytes). Paired scaling inputs (constant output, larger irrelevant bodies)
  must show skipped grammar recognition not scaling while outline output unchanged; lexical scan
  may remain linear. Existing deep engine proves materialization reductions, not CPU recognition
  skipping; `SelectiveIr` remains research mode.
- New API statuses `Complete/Recovered/Partial(reason)/Cancelled/Unsupported/ResourceExceeded`
  and capability/unsupported/opaque metadata; legacy `ParseResult` exact via adapters.

### 4.6 Incremental engine (conservative validated regional reparsing)
- Pipeline: (1) validate edit/revision/UTF-8/ordering/new length; (2) build new revision/checked
  mapping; (3) compute lexical damage interval expanded for adjacency/line-break/ASI/previous-
  token continuation/scanner/regex/JSX/template/indentation/preprocessor/embedded boundaries;
  (4) find trusted checkpoint with complete lexer+parser state; (5) relex until tokenization/
  context convergence at mapped boundary (fixed N tokens/token coincidence insufficient);
  (6) choose smallest language-approved/certified reparse unit; (7) reparse and verify exit/state/
  delimiter/structure/recovery; (8) path-copy subtree, sharing unchanged compatible subtrees with
  relative widths; (9) invalidate/recompute diagnostics overlapping causal/recovery region, remap
  only proven-unaffected; (10) widen to certified ancestor or full parse on uncertainty.
  "Smaller range" only if independently certified safe.
- Reuse descriptor requires: grammar/dialect/execution-policy version; old/new intervals; full
  entry parser continuation (LR stack/context, not merely top state); entry lexical mode +
  external scanner state; included-range/embedding context; examined input dependencies/
  lookahead/lookbehind; exit state/accepted nonterminal; boundary fragility/contextual dependence;
  error/ambiguity/recovery flags. FOLLOW sets are filters, not proofs. Unchanged bytes/hash alone
  never proof; non-comparable state disables reuse/widens.
- Correctness: incremental syntax equivalent to fresh full parse (lossless yield/kinds/fields/
  spans/trivia/missing/error/diagnostics/requested projections normalized only documented order/
  IDs); zero unexplained mismatch; fallback preferred over unsafe reuse. First promise syntax only;
  semantic binding/CFG incremental correctness separate gate (whole-file recompute initially;
  syntax reuse is not semantic reuse). Old snapshots immutable/valid old source; single-writer
  session; no hidden caches; edits outside included ranges invalidate embedded parse.
- Long-history memory qualification traces/limits in `CORE-CONTRACTS` C6/C8 and qualification;
  physical-to-live bound/reclamation/compaction; release old generations when snapshots dropped.
- Performance separate: report bytes relexed/reparsed, genuine reuse, allocations, fallback
  reasons, end-to-end latency incl. snapshot creation, long-history/high-water behavior; whole-
  file fallback cannot pass performance gate.

### 4.7 Error recovery, statuses, and resource accounting
- Completion contract: `Complete`/`Recovered` preserve lossless complete coverage; `Partial`
  explicitly incomplete (may cover remainder via error/opaque span with reserved capacity);
  `Cancelled`/`ResourceExceeded` do not guarantee complete tree. Reserve emergency capacity where
  practical; no silent complete claim after limit. Explicit stacks relocate depth to heap, so
  heap/nesting/traversal/destruction/scanner-recursion limits still required.
- Language-aware deterministic bounded recovery: insert missing expected token when safe; delete/
  skip bounded unexpected sequence; sync at approved boundary; preserve later declarations;
  represent unconsumed material; terminate identifiable partial/resource status. Every retry
  advances input or consumes budget; zero-width repair guard; bounded attempts/lookahead/branches/
  recovery nodes; explicit stack.
- Recovery quality measured beyond termination: unaffected declaration recall after fault, clean-
  subtree preservation outside damage, skipped bytes/tokens per fault, error-location distance
  from injected fault, time/tokens until correct sync, spurious diagnostics, incorrect missing-
  token insertions, complete/recovered/partial rates, recovery work/peak memory (median+tail);
  curated expected-recovery fixtures; legacy malformed parity preserved. Whole-file ERROR node
  satisfies yield but fails quality gate.
- Private parse-session accounting covers input/examined bytes (incl. scanner lookaround),
  tokens, parser steps/speculation, scanner/parser nesting, pending marks, ambiguity branches/
  stack states, nodes/event bytes/fact rows/retained pieces, diagnostics stored/suppressed,
  cancellation, incremental retries/fallback. Budget exhaustion deterministic status/diagnostic;
  no silent truncation/OOM. GLR caps resolution rules/explicit ambiguity status, never silent
  success; deferred output bounded/transactional.
- Diagnostics stable kind/span/expected/found/severity/deterministic order; cap with count;
  error/missing/opaque query-visible; facts/outline projection policy explicit; new statuses
  separate from legacy `ParseResult`.

### 4.8 Memory, features, dependencies, safety
- Default build only memchr/unicode-ident; outline path no token vector/CST/resolver/mandatory
  whole-source hash/input-proportional scratch; preserve outline throughput/RSS with predeclared
  paired gate (provisional no aggregate regression >5%, investigate per-language >10%; final
  thresholds from P0 controlled baseline; record bytes/s canonical units).
- Persistent tree storage compared E2; measure bytes/source/node/token, allocations, destruction,
  deep nesting, old-generation/dead-chunk retention, physical-to-live memory, reclamation/
  compaction. Facts currently category vectors of structs (not field-level SoA); preserve compact
  spans/numeric/lazy evidence/no snippets or improve with evidence; no global AST cache.
- Real feature gates (current `outline=[]` no-op audited); package includes generated artifacts;
  dependency/package/no-default/feature-combination audits; generator tooling dev-only. Safe Rust
  default; unsafe exception process.

### 4.9 Extensibility and multi-agent workflow
- Language package owns manifest+provenance, lexical state/scanner, recognition source, schema/
  generated accessors, projection cut declarations, recovery/reparse policy, fixtures/oracles,
  capabilities/limitations, generated artifacts. Language-local stable IDs; no keyword arrays in
  core/central enums/sibling dependencies/invented core types.
- Registration: agent edits own package+manifest/generated local artifacts; integration step
  deterministically aggregates registry sorted by explicit stable ID; CI verifies local+aggregate
  freshness/provenance; conflicts resolved by regeneration, never hand merge. Schema/grammar
  evolution uses versioned migrations. Validate reachability/field cardinalities/token/scanner
  coverage/obsolete conflicts/exercised productions/unmet cut dependencies/hook coverage/
  normalized CST schema conformance.
- Provider interface versioned internally before any public plugin ABI; no dynamic loading needed.
- Onboarding evidence: two real independent frontend adapters (e.g. JS/TS + Python or Rust)
  plus toy template; each can declare capabilities, generate schema/accessors, run fixtures/
  limits/recovery/incremental/conformance without core/sibling edits. Procedural backend shares
  production ownership/differential fixtures; generated derives recognition from grammar.

### 4.10 Verification by design
In-repo dev harness/xtask (no default runtime dep): Gate 0 baseline restore/repro/frozen
selections/digests/provenance/skips/independent holdout; grammar/schema/cut validation+freshness;
lossless/incremental/recovery properties+fuzz; contract parity/oracle/semantic/CFG/binding
separation; resource/budget/adversarial; performance scorecards with host state; two-pilot
onboarding. See `CORE-QUALIFICATION.md`.

## 5. Independent review disagreements and resolution

Full record `CORE-REVIEW-20261216.md`; independent memos `CORE-INDEPENDENT-REVIEW-20261216.md`.
Round 1 reviewer recommended backend-neutral hand-written/procedural-first with generated parser
only pluggable; Round 2 accepted generated LR-family as preferred full-syntax hypothesis if
genuinely compared and reversible, while rejecting generic projection cuts and unconditional
guarantees. Main resolutions:
- **Recognizer backend**: backend-neutral contracts; generated LR-family preferred initial
  hypothesis for full syntax gated by E1/Gate 2 on JS/TS + second language + pathological
  LR(1)-not-LALR/nullable/contextual/recovery cases; procedural remains supported/fallback.
- **Grammar vs projection**: schema alone doesn't prove recognition; generated derives from
  grammar; procedural requires shared production ownership/differential fixtures; projection
  cuts require explicit contracts and generated validation, not generic body/initializer cuts.
- **Outline migration**: specialized streaming outline remains first-class; projection-compiled
  outline is E3 experiment with cut/per-cut/suffix/malformed/rollback/allocation/scaling/build
  gates; failure keeps specialized outline (E3 is migration gate, not foundation kill switch).
- **Source**: checked internal model + compat adapters; batch borrowed vs editing snapshot;
  revision identity separate from hash; source-backed tree bound snapshot; no rope/hash hot path.
- **Lexing/state**: complete restartable state/parser goals/checkpoints/explicit budgeted
  lookahead/non-restartable widening; no silent clamp/guess; CRLF/U+2028/quoted_is_closed/token
  adjacency explicit contracts/tests; skip_balanced experimental until qualified.
- **Tree/incremental**: don't freeze layout; compare immutable vs packed arena; reclamation/
  compaction/physical-to-live bound; invalid edited tree private; reuse descriptor full state
  not top state; widen-or-full fallback; long-history traces; syntax-only equivalence initially,
  semantic recomputation whole-file initially.
- **Status/budget**: no unconditional complete tree; Complete/Recovered vs Partial/Cancelled/
  ResourceExceeded; explicit stack still needs heap/traversal/destruction/scanner limits; GLR cap
  must not silently succeed.
- **Verification/selectivity**: Gate 0 reproducible baseline; separate scorecards; four operations
  (included ranges/recognition/materialization/query); recognition selectivity instrumented with
  paired scaling; facts semantic/CFG/binding gates; compatibility vs language syntax separation;
  embedded yield explicit; throughput units bytes/s; no unverified claims.
- **Workflow/scope**: first core milestone narrower (source/session/contracts/scanner/recovery/
  lossless syntax/incremental/outline cut feasibility + two-language adapter; exclude broad
  migration/query language/plugin ABI/legacy removal); begin second-language adapter during E1;
  recovery before incremental; two real frontend pilots required; package include/provenance/
  feature audit.

## 6. References

- Repository/evidence paths in §2; `CORE-REVIEW-20261216.md`, `CORE-INDEPENDENT-REVIEW-20261216.md`.
- Tree-sitter docs (grammar, conflicts/precedence, external scanners, included ranges/ERROR/
  MISSING): https://github.com/tree-sitter/tree-sitter/tree/master/docs/src/
- rust-analyzer syntax architecture / rowan / event parser / incremental reparsing:
  https://github.com/rust-lang/rust-analyzer
- Roslyn incremental parser/syntax/full-fidelity recovery:
  https://github.com/dotnet/roslyn/blob/main/docs/compilers/Design/Incremental%20Parser.md
- Packrat parsing (Bryan Ford): https://bford.info/pub/lang/packrat-icfp02/
- GNU Bison LR construction/GLR semantic actions:
  https://www.gnu.org/software/bison/manual/html_node/LR-Table-Construction.html ,
  https://www.gnu.org/software/bison/manual/html_node/GLR-Semantic-Actions.html
