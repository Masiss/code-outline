# M17 — Standalone Live Incremental Code Intelligence

## Frozen scope (written before substantive implementation)

Baseline: `a078e3329b1bad570597c942371aa35ea1717f94` (M16-E partial
checkpoint; M16-D `1f14f61`). Preserve preexisting untracked
`docs/archive/HANDOFF-20261220.md`. M17 is standalone: no zg dependency,
subprocess, indexing backend, reference provider, or correctness oracle; no
Pi Lens/LSP requirement. Keep native tools, M16-D/M16-E adaptive activation
and independent Code Guard. Preserve M5 Gate C/F2/F3 OPEN, M15 COMPLETE, M16
PARTIAL, 11-language cap, production defaults and historical evidence.
M17 implementation remains uncommitted for final owner disposition; no
commit/push/tag M17; no M18/M16-F.

### Budget and accounting

Target 4 h, hard cap 6 h, reserve final 30 min for verification/handoff.
Maximum 8 substantive work packages, 6 substantive architecture experiments,
5 active candidates, 2 experiments per speculative hypothesis. Accounting
distinguishes research, diagnostic probes, compile sketches, implementation
experiments, work packages and deterministic qualification. No budget reset.
Selected WP plan (adjusted only where research requires): WP1 audit + freeze;
WP2 shared relationship contracts; WP3 lexical relationship extraction and
candidate binding across supported languages; WP4 incremental workspace
invalidation/reuse; WP5 change-impact delta; WP6 application + optional Pi
feedback integration; WP7 resource/practical qualification; WP8 verification
and handoff. Comparative model-agent trials: **0 frozen** in this campaign
(no token-superiority claim); one deterministic actual Pi edit/feedback smoke
may be run as integration qualification, not as a model comparison.

### R1–R10 research dispositions

- **R1 existing intelligence reuse (VERIFIED by source):** `parse_outline`
  exposes declarations, name/declaration/signature ranges, parent/own scope
  for all 11 languages; optional `analysis` feature has JS/TS deep facts
  (bindings, references, imports/exports, calls, CFG), but requires serde and
  is not available in the default/application leaf. `application` already has
  diagnostic/structural deltas, workspace declaration index and qualified
  lookup, document revisions and edit sync. Missing: shared relationship
  facts, lexical usage/call candidates, cross-file relationship views,
  change-impact evidence, live feedback for relationships. Reuse outline
  declaration/scope data, `structural_delta`, application edit/revision
  lifecycle; do not add a dependency on serde/analysis or duplicate the JS
  deep parser.
- **R2 shared representation:** immutable per-document `RelationshipSnapshot`
  with source length/fingerprint, bounded declaration/contains edges and
  lexical usage candidates. Facts store names and exact source ranges, never
  source text, trees, mutable pointers, or expired snapshots. Evidence is a
  typed enum, not numeric confidence.
- **R3 lexical binding:** selected supported relationship is a **lexical
  candidate**, not semantic resolution. A bare usage is `LexicalCandidate`
  only when exactly one declaration of that name exists in the same document;
  duplicates are `Ambiguous`; no declaration is `Unresolved`. Qualified
  usages match recorded container chains exact (`QualifiedCandidate`), never
  guesses first match. Parameter/local binding, shadowing and language
  scope rules are not resolved; those cases remain candidate/unresolved/
  ambiguous and are not false-confirmed.
- **R4 import/export:** module/import/export resolution and package trees are
  not implemented in M17; no import binding is fabricated. Import/export
  identifier occurrences may appear as lexical usages only with their
  explicit candidate/unresolved evidence. Unsupported language syntax is
  explicit coverage limitation.
- **R5 usage/call candidates:** request-driven lexical scan of source tokens
  for Rust, JavaScript, TypeScript, Python and Go, skipping comments/strings
  conservatively; records identifier, call (`name(` candidate), qualified
  (`Container.name` / `Container::name`) forms. Never claims semantic
  references/call graph/type resolution. Declaration-name spans are excluded.
  Other 6 languages return declaration/contains facts but explicit
  `lexical_usages=false` coverage (no fabricated usages).
- **R6 incremental maintenance:** selected **per-document recomputation with
  revision-aware cached snapshots** in a bounded relationship workspace:
  changed source recomputes only that document; unchanged file snapshots are
  reused only when path/revision fingerprint matches; file removal drops
  cache. No fine-grained scope-level incremental state or persistent
  workspace graph. Fresh equivalence is defined over normalized declaration
  and usage facts; conservative invalidation on any source change.
- **R7 live change-impact:** compare before/after snapshots using existing
  `structural_delta` semantics (`Added`, `Removed`, `SignatureChanged`,
  `ContainerChanged`, `Ambiguous`) plus conservative rename-candidate pairing
  (same kind/container and signature-without-name equal). Affected usages are
  old-target/old-name lexical candidates (or old unresolved/ambiguous usages
  for added declaration candidates), bounded/capped and labelled candidate.
  Signature/rename/removal impacts are review candidates, never compiler
  errors or semantic diagnostics. No impact for unrelated/whitespace edits.
- **R8 resources:** snapshot facts are bounded by limits (max files 64,
  max usages per file 4096, max retained bytes 8 MiB, max changes 32, max
  affected usages 64, max name bytes 256). No eager workspace parsing on
  registration; workspace upsert parses only the supplied file; no source or
  syntax tree retained in the workspace relationship cache; cleanup via
  `remove`/`clear`.
- **R9 evidence/fallback:** enum states `SyntaxFact`, `LexicalCandidate`,
  `QualifiedCandidate`, `Ambiguous`, `Unresolved`, `Unsupported`; coverage
  flags explicit (`lexical_usages`, `truncated`, cached-file scope). Compiler,
  tests or LSP remain required for semantic/type/name-resolution/borrow/macro
  correctness; no silent compiler/LSP startup.
- **R10 application/Pi integration:** shared public API lives in the
  application feature (`application::relationship`), independent of Pi. Pi
  helper uses it only during existing edit sync to add bounded relationship
  impact to automatic `edit_feedback`; extension renders one compact
  actionable note, no new model-facing tool, no new schema, no feedback for
  no-change/unrelated edits, Code Guard/adaptive lease preserved. Cross-file
  impact in the shared workspace API is limited to cached other files and
  reports `cached_other_files` coverage.

### Selected relationship facts and language scope

Frozen fact kinds: **declares** (declaration candidate with container edge =
contains), **contains** via `parent` index, **lexical usage candidate** with
`call_candidate`/`qualified_candidate` flags, and **same-document qualified
candidate**. Supported lexical candidate languages: Rust, JavaScript,
TypeScript, Python, Go; declaration/contains facts use existing outline
support for all 11 languages (unsupported lexical languages report explicit
coverage false). Qualified separator mapping: Rust `::`; JavaScript,
TypeScript, Python, Go `.` (Go package selectors not matching recorded
container chains remain `Unresolved`).

### Deterministic qualification fixtures (frozen)

Must cover: unique declaration; duplicate same-name declarations; nested
scope; parameter/local usage; shadowing risk; declaration vs call occurrence;
qualified call/reference; same-name declarations across documents; unresolved
identifier; ambiguous binding candidate; incomplete/unsupported syntax;
Unicode source; comments/strings excluded; mixed-language declaration facts
coverage; no relation for unsupported lexical languages. Edit classes:
whitespace-only, unrelated edit, local rename, declaration rename, add,
delete, signature change, scope movement, shadowing introduction, import/
export occurrence change if supported (import resolution itself unsupported),
file delete/rename, external mutation, unsupported language edit, recovery
from invalid syntax. Live impact scenarios S1–S8: signature modification;
declaration rename; declaration removal; local shadowing; import/export
occurrence modification; unrelated edit (no warning); partial/unsupported
syntax; multi-file edit sequence with revision update and bounded feedback.
Compare normalized fresh vs incremental facts and stale rejection; no stale
results.

### Gates and verification

Gates A architecture/reuse, B relationship capability, C incremental
correctness/equivalence, D live impact, E resource discipline, F application
usefulness, G engineering preservation, H standalone independence. Mandatory
qualification: `tools/check.sh`; full serial application,grammar-dev suite;
application-serde; no-default; application relationship tests; helper
fmt/clippy/tests/actual Pi smoke if integration changed; frozen fixture
manifests; deslop; docs links; `git diff --check`. No zg invocation/dependency;
no new frontend; no hidden scope rewrite. Any mandatory gate failure => M17
PARTIAL; no completion tag. Root `docs/` and application/API documents are
reconciled in the same final worktree (uncommitted).

---

## Results (final implementation evidence; owner disposition accepted within frozen scope)

### 1. Inventory, reuse and architectural disposition

R1 source audit found reusable `parse_outline` declarations/scopes for all 11
languages, application `structural_delta`/diagnostic deltas, workspace
qualified lookup and revision-aware document state. Optional `analysis`
(JS/TS deep facts) depends on serde and is not enabled by default; it was not
added as a dependency. No shared relationship snapshot, lexical usage/call
candidate, cross-file relationship view or live change-impact API existed.
Selected architecture (R2–R10) is the standalone application module
`src/application/relationship/`:

- `types.rs`: immutable contracts, evidence enum, limits, workspace update;
- `extract.rs`: outline declaration/contains facts, signature fingerprints,
  enclosing scope selection;
- `lexical.rs`: bounded lexical token scanner (comments/strings skipped) for
  Rust, JavaScript, TypeScript, Python and Go; declaration/contains facts
  remain available for all 11 languages with explicit lexical coverage false
  elsewhere;
- `delta.rs`: conservative snapshot-to-snapshot declaration changes,
  rename-candidate pairing, and affected usage candidates;
- `workspace.rs`: bounded per-path snapshot cache with source-fingerprint
  reuse, stale fingerprint invalidation, file deletion/clear and cached
  cross-file usage candidates.

Alternatives rejected/deferred: persistent workspace relationship graph
(no evidence of need; memory/invalidation cost); eager extraction on workspace
registration (would violate R8); semantic binding/type inference and
import/package resolution (requires resolver/package semantics beyond scope;
shadowing/local parameters remain candidate/unresolved rather than
false-confirmed); textual occurrence tool (duplicates native grep and was
deferred in M16-E); new model-facing tool/schema (no need; automatic feedback
is sufficient). Existing parsing, declaration kinds, qualified scope-chain
semantics, diagnostic/structural feedback and Pi adaptive lease are reused/
preserved; no frontend or core grammar was changed.

### 2. Supported relationship facts and certainty contracts

- **Declares**: `RelationshipDeclaration` with name/kind, exact name,
  declaration and signature ranges, signature fingerprint excluding name,
  parent/contains edge and `SyntaxFact` evidence. This is syntactic outline
  data, not semantic symbol resolution.
- **Contains**: parent declaration index edges, bounded by existing outline
  scope structure.
- **Lexical usage candidate**: identifier token not in comments/strings or a
  declaration name span, with exact byte range, innermost enclosing
  declaration, `UsageForm` (Identifier/Call/Qualified/QualifiedCall) and
  evidence:
  - `LexicalCandidate`: unique same-document declaration with that name;
  - `QualifiedCandidate`: recorded container chain exactly matches qualifier
    (`::` Rust, `.` JS/TS/Python/Go); no chain match → `Unresolved`;
  - `Ambiguous`: multiple declarations/candidates; never picks first;
  - `Unresolved`: no declaration candidate (local/external/unsupported or
    package selector);
  - `Unsupported`: lexical scanning unavailable for the language.
- `RelationshipCoverage` records `lexical_usages`, declaration/usage
  truncation and `parse_uncertain` (outline diagnostics). Compiler/tests/LSP
  remain required for types, name resolution, borrow, macros, dispatch,
  overloads and package resolution.
- **Limits**: max 8192 declarations/file, 4096 usages/file, 256-byte names,
  64 cached files, 8 MiB retained logical bytes, 1 MiB source, 32 changes,
  64 affected usages; explicit truncation/errors. No source/tree is retained.

### 3. Incremental equivalence and live change-impact behavior

- Workspace recomputes only the changed source; unchanged source is reused by
  fingerprint and revision (`recomputed=false`, delta empty), file removal
  drops cache, external mutation fails `matches_source` and requires upsert.
  No stale snapshot is reused for changed source.
- Deterministic edit suite (`tests/application_relationships.rs`, 6 tests)
  covers the frozen fixtures: unique/duplicate/nested declarations,
  parameter/local usage and shadowing, declaration-name-span exclusion,
  qualified call/reference candidates, unresolved/ambiguous identifiers,
  Unicode, comments/strings exclusion, import/export occurrence changes,
  syntax recovery, unsupported-language edits, and mixed-language workspace
  facts for all 11 languages (lexical support true for Rust/JavaScript/
  TypeScript/Python/Go; explicit false and empty usages for C/C++/C#/Java/
  Vue/Svelte). Fresh equivalence checks cover whitespace-only, unrelated
  comment, signature change, declaration rename/add/remove, scope/container
  move, local variable rename, local shadowing, invalid/partial syntax and
  recovery, external mutation, file delete/rename, and same-name declarations
  across documents. Bounded delta/cross-file/extension feedback assertions
  cover truncation flags and the ≤400-char note; helper coverage includes a
  10-rename bounded `relationship_delta` (8 items + `changes_truncated=true`).
  Parameter/local binding usages remain lexical candidates or unresolved; no
  false semantic binding is claimed. Import/export occurrences have no module
  resolution.
- Example before/after: `fn helper(x: i32) -> i32 { x + 1 }` +
  `fn caller() -> i32 { helper(1) }` → rename `helper` to `assist` yields
  `Renamed(helper->assist)` with affected usage candidate `helper` (call) at
  its exact byte range; signature change yields `SignatureChanged` and
  affected call candidate; removed declaration yields `Removed` and affected
  old call candidates; unrelated/whitespace edits yield empty delta; local
  shadowing addition yields no declaration-impact warning. Added declaration
  only surfaces previously unresolved/ambiguous same-name candidates. All
  impact findings are review candidates, never compiler errors.
- Cross-file impact in `RelationshipWorkspace` consults cached other files
  only, reports `cached_other_files`, caps candidates and flags truncation;
  no full workspace scan and no persistent graph. Pi owns only same-file
  automatic feedback (below).

### 4. Application and Pi integration

`code_outline::application::{relationship_snapshot, relationship_delta,
RelationshipWorkspace}` is independent of Pi and serde (serde derives only
under `application-serde`). Existing adaptive lease and Code Guard are
preserved. Helper `sync` adds compact `relationship_delta` (≤8 changes/
affected candidates) to `edit_feedback`. Extension post-edit feedback renders
one compact relationship note only when affected usages or rename/ambiguous
changes are actionable; unrelated/no-change edits append nothing; total note
remains bounded ≤400 chars, no new model-facing tool/schema and no extra
agent turn. On the first native edit without prior tracked evidence, the
extension lazily captures pre-edit context for relationship comparison;
failure to capture never blocks native edit. Native read/grep starts no
helper.

Actual pinned Pi 1.10.0 edit smoke: workspace `src/rel.js` had `helper` and
caller; prompt asked native edit rename to `assist` and update call. Active
tools were `read, edit` (no `code_outline` schema). Model made `read` then
`edit`, task file changed correctly, and the edit tool result (394 chars)
included `relationship: renamed:helper->assist; affected_usage_candidates=1
[helper@41] (lexical candidates, not semantic resolution)`. Exit 0; no extra
model turn.

### 5. Resource measurements (probe, standalone)

Final receipt `.cache/m17-20261223/resource_probe.json` (last line; previous
line preserved from the same probe binary before final standalone run) and
`.cache/m17-20261223/resource_probe_host.log`: 32,360-byte Rust source, 800
declarations, 2,400 usages, snapshot retained logical bytes 319,254;
cold extraction 50.34 ms, repeated extraction 47.85 ms/op (100), fresh delta
107.75 ms (two extractions), 109.48 ms repeated; workspace cold 60.45 ms,
unchanged-source reuse **0.214 ms/op** (59 runs), changed update 64.43 ms,
alternating updates 57.21 ms/op (40 updates); retained bytes stable
319,254; probe process VmRSS/VmHWM 5,424 kB, PSS 3,467 kB (time maxrss
4,892 kB). Host state immediately before/after: loadavg 8.03/7.47, 15.2 GiB
RAM with ~2.5 GiB available, rustc ~174% and zg ~114% CPU on a shared noisy
host; single-run measurements, no speedup/memory-reduction claim against any
external engine. `RelationshipWorkspace` bounds and cleanup are
deterministic-tested.

### 6. Gate status and limits

| Gate | Status | Evidence / limits |
|---|---|---|
| A architecture/reuse | **PASS** | R1–R10 dispositions, reuse outline/scope/delta contracts, no duplicate parser/analysis stack, no frontend added |
| B relationship capability | **PASS (frozen scope)** | declares/contains + lexical/call/qualified candidate facts, 5-language lexical support, all 11 declaration coverage, adversarial duplicate/shadow/import/unicode/comments tests; semantic binding/package resolution explicitly out of scope |
| C incremental correctness | **PASS (per-document scope)** | fresh vs incremental snapshot/delta equivalence, revision/fingerprint reuse, stale invalidation, file removal/rename, bounds; no fine-grained intra-file/scope-level cache |
| D live impact | **PASS (candidate evidence)** | S1–S8-style edits/signature/rename/removal/add/container/shadowing/unrelated/partial/cross-file; no compiler-error or call-graph claims; import/export semantic impact deferred |
| E resource discipline | **PASS** | explicit limits, truncation, no source/tree retained, bounded workspace; measured; retained-byte limit enforced |
| F application usefulness | **PASS (bounded)** | shared standalone API; actual Pi native edit smoke with compact feedback; no new tool/schema; Code Guard/adaptive lease preserved; no comparative practical-task trial (0 frozen), so broad agent utility is not claimed |
| G engineering preservation | **PASS** (final verification receipts in `docs/EVIDENCE.md`) | `tools/check.sh`, full serial suites, helpers fmt/clippy/tests, extension tests, actual Pi smoke, frozen fixture manifests, deslop default/grammar-dev, docs links, `git diff --check` |
| H standalone independence | **PASS (VERIFIED by source/deps)** | no zg import/call/dependency; no subprocess in library; no Pi/LSP requirement for shared API |

M17 is accepted/qualified **for the frozen supported scope above**; the
unimplemented/deferred areas (semantic lexical/type binding, import/package
resolution, fine-grained intra-file incremental state, cross-file Pi cache,
and comparative practical agent trials) are explicit limitations, not
redesigned gates. No zg, no new frontend, no M16 gate changes. Historical
M15 COMPLETE/M16 PARTIAL/M16-D/M16-E evidence and M5 Gate C/F2/F3 OPEN are
preserved.

### 7. Owner disposition and budget audit

Owner accepted the M17 implementation within this frozen architectural scope
subject to final audit. The audit confirms: lexical usage facts remain
candidates (not semantic bindings); incremental state is per-document
recomputation with cached reuse; Pi automatic relationship feedback is
same-file only; no comparative model-agent qualification was run (0 frozen
trials; one deterministic actual Pi integration smoke); no full cross-file
live intelligence or LSP replacement is claimed. Verification covers all
frozen mandatory items and the missing deterministic fixture/truncation,
frozen-manifest, deslop, and final source-identity checks were added before
closeout. Budget compliance: 8 planned substantive work packages and 6
represented deterministic fixture groups, no speculative optimization
experiments, no budget reset, 0 comparative model-agent trials and one
integration smoke; active work completed within the 4h target / 6h hard cap
and final verification reserved separately. Completion tag:
`m17-live-relationship-intelligence`.
