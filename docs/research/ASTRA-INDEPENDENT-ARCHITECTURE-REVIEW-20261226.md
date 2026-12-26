# Independent Architecture Review — Astra (2026-12-26)

**Status:** dated research record, non-normative. Reviewed commit
`7afb426f3d1804b2052428dc67e4b24f3e801cb9`. The reviewer read all four
canonical docs and the 2026-12-26 architectural audit, inspected M31/M32
verification records and source execution paths, and ran independent probes in
`/tmp`. No repository files were modified by the review. This record preserves
the review's findings, evidence classifications, counterexamples, criticisms of
the 22 technical directions, alternative architectures and proposed research
program; it is a research input, not an implementation specification.

**Evidence legend:** `[S]` source-verified; `[X]` independent probe run by
reviewer; `[R]` repository-recorded result not re-benchmarked; `[K]` external
established knowledge; `[I]` inference from evidence; `[H]` hypothesis.

## 1. Executive verdict

Keep the foundation (losslessness, incremental parsing, recovery,
compatibility, resource control, qualification), but substantially change how
computation and intelligence are organized before expanding capability. The
reviewer would not rewrite everything, would not abandon LR/GLR, and would not
bet the product on a universal generated-grammar runtime.

Highest-priority questions:
1. Where is the source of truth for structure and meaning of a code region?
2. After an edit, exactly which information must be recomputed?
3. Which results are valid for which revision, workspace and client?

Parser algorithm only answers part of question 1. The reviewer would not start
with another LR/GLR optimization round, a full daemon, or migrating all
frontends to generated grammars. Priority is language foundation, semantic
dependency, revision ownership and representation research.

### Overall assessment
- Product goals: reasonable, ambitious, genuinely differentiated.
- Parser core: good foundation, fragmented by multiple execution paths.
- Grammar infrastructure: high research value; not proven best for every language.
- Incremental syntax: many mechanisms in the right direction; whole-pipeline cost remains concerning.
- Structural intelligence: useful capability, lacks a canonical cross-frontend model.
- Lexical/relationship intelligence: largest architectural weakness.
- Workspace 50k: bounded workloads demonstrated, general scalability not.
- Pi: useful prototype, consistency/workflow-interference issues remain.
- Neovim readiness: insufficient interactive-query, overlays and scheduling foundation.
- Multi-client: goal sound; computation/revision model insufficient.
- Extensibility: foundation exists; still heavily dependent on static source integration.
- Resource accounting: better than many research systems; does not yet reflect physical work.
- Research methodology: strong verification; needs experiments able to falsify current architecture.

## 2. Important findings beyond the 2026-12-26 audit

### 2.1 Incremental outline can diverge from fresh outline (Critical, [S][X])
`src/application/incremental.rs` fast path reuses outline for same-length
single-identifier edits outside a shared keyword list. `src/rust.rs` recognizes
`union` as a declaration keyword and the list omits it. Probe `union X { x: u32 }`
→ one-byte edit `uniox X { x: u32 }`: fresh `parse_outline` yields 0 declarations;
`incremental_outline_parse` keeps 1. Through Pi helper `--scale`, helper retained
declaration `X`, recorded `signature_changed`, advanced index to revision 2,
returned `X` with signature `uniox X` and reported
`complete_for_registered_inputs = true`.
Root cause: application owns copied language keyword/validity knowledge and
certifies reuse itself. Reuse certification must belong to the frontend/language
package/machinery derived from language definition; application only consumes
a reuse/recompute conclusion.

### 2.2 Budget exhaustion can commit a new revision (Critical, [S][X])
T6/C4 require budget-exhausted operations preserve committed state. A JS
session opened with `ParseLimits { max_tokens: 32, .. }` on `let a=1;`, then
inserting 60 `let b=2;` statements yielded status
`ResourceExceeded("max_tokens")`, revision 1→2, source bytes 9→549;
`ApplicationRuntime` returned `DocumentRevision(2)`. `session.rs` rollback branch
handles `Cancelled` then publishes source/revision/tree; `ResourceExceeded` can
follow the publish path. Existing `m31_cancellation` tests cover tight-budget
open and source-size-limit rejection, not parser-budget exhaustion on an active
session.
Deeper contract critique: editor source exists even when parsing fails. The
reviewer proposes distinguishing observed source revision, latest successful
syntax, latest complete intelligence, and failed analysis attempt. Public
transactional API may retain rollback; runtime observing actual source should
represent these honestly. Current behavior contradicts recorded T6.

### 2.3 Syntax facts misidentify parameters / miss declarators (High, [S][X])
`src/engine/facts.rs` maps node kind names to roles and takes the first descendant
identifier. Valid JS `export default function(x) {return x;}` parses Complete but
`extract_syntax_facts` names both `export` and `function` as `"x"`. `const a=1, b=2;`
yields only one variable fact named `a`. Lossless tree + Complete parser is not
enough for accurate structural intelligence. Fact extraction needs declaration
sites, field roles, binding patterns and cardinality owned by language packages,
not more generic heuristics.

### 2.4 Query budget is per matcher invocation, not total request (High, [S][X])
`query_text/mod.rs` creates `MatchState` per tree item/root. Query `_ @x`,
`max_steps=1`, on `let a=1;` returns `Ok(12 captures)`; `max_steps` bounds only
one matcher invocation. Range filter walks full tree then skips outside range;
interactive viewport queries still traverse the whole document. `repeat_choices`
uses recursive backtracking and child matching allocates offset vectors; needs
adversarial testing before interactive use.
Direction: one total work budget per request, optional local matcher bounds,
interval-aware seek/prune traversal, cancellation during traversal/matching, and
separate inspected-node/candidate-root/backtracking measurements.

### 2.5 Pi can block a valid edit due only to cache eviction (High, [S][X][I])
Open/sync `x.rs`, keep disk content unchanged, open eight more documents, verify
`x.rs` revision: `verify` returns `stale_revision`; `verify_index` returns
`current: true`. Helper caps eight live documents and evicts old document in
`service.rs`; extension returns `block: true` when verify throws. Thus eviction
can block an edit although disk source is unchanged (helper results verified;
blocking inferred from extension source, not run end-to-end in Pi).
Ownership issue: distinguish real source change, analysis-state eviction requiring
source identity revalidation, and unavailable/unverifiable helper state.
Source-integrity evidence must be independent of parser cache lifetime.

### 2.6 Workspace lookup can omit valid results due to execution order (High, [S][X])
33 JS files with `function foo() {}`; helper returns 32 candidates with
`truncated=true`, omitting file 33. Extension applies `path` filter after
receiving the already-limited candidate list, so `symbol=foo, path=f32.js` can
return empty despite an exact declaration in that file. `workspace/index/query.rs`
collects/sorts references before truncation; `coverage()` scans all file entries
to count rejected files. Order should be constrain → match → rank → limit →
materialize, not match → sort → limit → materialize → constrain. Fix computation
model before micro-optimizing hash tables.

### 2.7 Workspace freshness insufficient for negative results (High, [S][X][I])
Changing disk file `function f() {}` to `function g() {}` then issuing direct
helper `search` without changed-path notification: search `g` misses; coverage
says complete for registered inputs; search `f` finds old candidate and refreshes
file; next search `g` finds it. Helper revalidates found candidates, not new
candidates in unrefreshed files. Explicit-registration library behavior is
consistent; Pi Git refresh partly compensates but does not guarantee detection of
external checkout/reset/branch switch/clean restoration. Index completeness,
input freshness and discovery completeness are distinct properties.

## 3. Performance evidence and hidden costs

Reviewer flags documentation conflict: ARCHITECTURE/DESIGN still described
47.69 ms as current-source M31 PASS while M31-GATE-MATRIX and
M32-FINAL-VERIFICATION record final current implementation measurements:
idle HWM 3.34 MiB; 1k 8.06 MiB; 10k 28.41 MiB; 50k 122.42 MiB; 10k general edit
p95 0.90 ms; cross-file p95 10.77 ms; 5 MiB core edit 22.58 ms; application
23.79 ms; helper **52.05 ms**; cold first sample 673.10 ms. Host was noisy; this
does not prove stable regression, but 47.69 ms cannot be called current verified
PASS. 128 MiB / 50k ≈ 2.62 KiB per file average total budget with only ~5.58 MiB
headroom; full future capability (semantic bindings, multi-client overlays, rich
dependency evidence, Neovim caches, full L1–L4 for 11 languages) cannot be assumed
to fit. Helper scale still skips semantic checks >2 MiB with explicit uncertainty;
5 MiB workload does not prove full intelligence in budget.

Hidden costs behind incremental reuse: `Edit::apply` allocates/copies full new
`String` before incremental lexing; helper reads full file, finds minimal edit,
keeps source, syncs runtime, calculates source identity. Optimizing reparse token
count alone may not improve end-to-end latency. Source representations worth
comparing: contiguous String/Arc<str>, gap buffer, piece table, rope/B-tree,
immutable chunks. Hypothesis: contiguous for small files/one-shot, chunked
immutable or piece tree for large active documents; lexer must consume segmented
source without flattening each parse.

## 4. Fundamental architecture deviations

1. Too many owners of language knowledge: legacy outline, core procedural,
   generated, deep analysis, relationship extraction, application runtime can
   reparse/reinterpret same source at different precision. This is
   language-knowledge duplication, more serious than LOC duplication.
2. Application owns frontend work: keyword classification, incremental outline
   syntax heuristics, lexical token interpretation, per-language import resolution
   dispatch (e.g. `relationship/resolve.rs` JS/Python/Rust/Go/C/C++/Java/C#),
   some semantic interpretation. As languages grow application can become a
   second frontend portfolio. Guardrails prevent import-direction violations but
   not knowledge copied across layers.
3. `CoreTree` carries too much intelligence expectation: keep immutable,
   position-free, parent-free, lossless, subtree-sharing, reparsable/queryable
   properties, but CST is not ideal representation for every workload. Separate
   **syntax representation** from **observable language facts** interfaces.
   Workload representation candidates: syntax tree/range index for highlight and
   structural query; declaration summaries for outline workspace; scope/binding
   tables for lexical lookup; symbol relationships/occurrence postings for rename
   impact; module/interface summaries for import resolution; callable contracts
   for arity checks; dependency evidence/semantic differences for change impact.

## 5. Critique of the 22 technical directions

| # | Direction | Verdict | Critique/proposal |
|---:|---|---|---|
| 1 | Canonical language foundation, selective execution | Keep, clarify | Canonical applies to language meaning and observable results; not mandatory single execution pipeline. |
| 2 | Declarative-first hybrid parsing | **Substantially revise (ARCH-02)** | Prioritize declarative schema/contracts/language metadata; parser implementation chosen by language evidence. Generated/procedural/hybrid compete experimentally. Owner decision ARCH-02: shared machinery preferred, no declarative-first default; language packages own knowledge/observable behavior. |
| 3 | Shared intelligence machinery, language-specific semantics | Keep | Generic algorithms consume language-layer data; avoid growing central semantic switch. |
| 4 | Minimal adaptive computation | Revise | Avoid premature generic engine; need adequate dependency/invalidation model first. Owner baseline ARCH-04: file summaries + semantic differences; finer tracking only with benefit evidence. |
| 5 | Composable regions, unified logical views | Keep conditionally | Unified view should be virtual composition, not a mega-tree of all embedded languages. |
| 6 | Working-set-centric intelligence | Substantially revise | Working set governs materialization; discovery, reverse dependencies and candidate retrieval still need broad workspace coverage. Never silently drop affected locations. |
| 7 | Expose actual resource costs | Keep | Measure early per stage/workload; don't make detailed profiling permanent production overhead. |
| 8 | Algorithmic efficiency first | Keep | Includes data movement, locality, allocation, IO; evaluate parallelism on total workload and tail latency. |
| 9 | Package-first extensibility | Revise | Prioritize package ownership and independent validation; defer ABI/dynamic execution framework until evidence. |
| 10 | Workload-oriented data representation | Keep, limit | Experiment per workload; control number of representations and conversion cost. |
| 11 | Evolving parsing algorithms | Keep | LR/GLR is one baseline; don't treat it as universal correctness standard for every parser family. Note: procedural JS/TS/Python are also production execution strategies, not LR/GLR. |
| 12 | Composable intelligence primitives | Keep conditionally | Extract primitive only after multiple language implementations prove need; avoid universal semantic ontology. |
| 13 | Revision consistency and semantic continuity | **Substantially revise (ARCH-13)** | Separate source revision, artifact revision and semantic identity; no global stable syntax ID required, but identity sufficient for relinking. Owner decision ARCH-13: separate observed source revision from successful analysis revision; source integrity independent of parser cache; retain transactional rollback where APIs need; never publish stale intelligence as current. |
| 14 | Selective intermediate representations | Merge with 10 | Same representation/computation-cost research goal. |
| 15 | Correct grammar first | Revise | Study grammar correctness, recovery, incremental behavior and structure extraction together. |
| 16 | Error-tolerant parsing across entire source | Keep strongly | Add local validity/reliability per region to preserve intelligence outside affected region. |
| 17 | Compact facts, selective materialization | Keep strongly | Add interface summaries, dependency evidence and candidate indexes with sufficient recall. |
| 18 | Native default, ordered LSP/native providers | Reject linear interpretation | Provider selection needs capability, authoritative evidence, snapshot compatibility and conflict policy. |
| 19 | Progressive workspace discovery | Keep strongly | Represent freshness, discovery coverage, indexing coverage and resolution coverage separately. |
| 20 | Embeddable core, shared runtime | Keep | Shared service sensible for official clients; don't let service architecture invade parser core. |
| 21 | Long-lived research branches | Keep conditionally | Research needs consolidation checkpoints and deletion criteria. |
| 22 | System-wide problem-driven research | Keep strongly | Add falsifiable hypotheses, deletion criteria, opportunity-cost assessment. |

General note: the 22 directions mix architectural invariants, product
constraints, research hypotheses and process decisions. E.g. revision
consistency is an invariant; declarative-first is a falsifiable choice. Putting
them at equal status risks predetermined conclusions. Longer term organize into
shorter principles while preserving owner product decisions and invariants.

## 6. Parser algorithms worth researching

LR/GLR is not the whole production strategy: procedural JS/TS/Python use
recursive/precedence parsing; generated C-family/Rust/Go/Java are grammar-dev.
In `coretree_parser.rs` conflicts fork by cloning branch containing multiple
vectors/parser states/semantic values/recovery information. Ambiguity cost
depends on stack depth, semantic materialization and branch lifetime, not only
conflict/state count.

Options: current LALR + bounded GLR as baseline; IELR/selective state splitting
(promising for canonical-LR state explosion; accepted language equivalence does
not guarantee equivalent tree/recovery/performance); recursive descent + Pratt
(strong candidate); generated recursive descent; deterministic parser with
localized generalized parsing (promising for TS/C++); GLR graph-structured stack
if profiling shows branch cost; PEG/packrat low priority; Earley/GLL as
oracle/special experiment; region-based parsing across families.

Preferred model [H]: shared language foundation with multiple parser strategies
chosen per language package (JS/TS: RD+Pratt+bounded speculation; Python:
indentation-aware scanner + deterministic/procedural; Go: generated deterministic
LR+contextual classification; Rust: RD or generated hybrid; C/C++: contextual
parsing/local ambiguity; Java/C#: deterministic generated or RD; Vue/Svelte: host
structure parser + composable embedded parsing). No fixed assignment yet.
Cross-family correctness oracle must include language spec, independent
conformance corpus, expected structural output, losslessness, diagnostics/recovery,
semantic facts and incremental/fresh equivalence—not replication of LR
execution details.

## 7. Better computation model

Move from pipeline to computation based on artifacts and dependencies: source
revision → language frontend → syntax tree / file summary / local bindings →
resolution/impact/checks. These are logical products; fusion into one traversal
is fine.

Incremental intelligence is most importantly **semantic difference**: body edit
changing `x * 1.1` to `x * 1.2` may preserve declaration identity/exported name/
callable contract and many downstream resolutions, while return-value/body
dependents still invalidate. Small edit adding required parameter can invalidate
many callers. Track dependency on the actual information portion consumed.
Inspired by rustc red-green dependency tracking: recompute local products,
compare observable outputs; if equivalent preserve dependents, else invalidate
affected dependencies. Don't start with a Salsa-equivalent engine.

**Negative dependencies:** unresolved `import { foo }` must be revisited when a
new export appears; similarly new declaration making lookup ambiguous, new local
shadowing binding, new file affecting module resolution, export alias changes,
project config changes, embedded scope changes. Dependency model records
conditions a lookup depended on, including absence of candidates. Could use
namespace/module export-set versions or grouped lookup keys rather than storing
every failed lookup.

## 8. Organizing language intelligence

M32 Gate C pilot cross-file affected recall: TS 32/32, Python 32/32, Java 0/32.
`relationship/index/storage.rs` excludes qualified usages from many matching
paths without import/alias evidence—conservative for precision, systemic recall
limit. Example `A a = new A(); a.f(1);` could use local binding `a` → declared
type `A` → candidate declaration `A` → member `f` → callable contracts without
compiler-grade overload resolution. Avoid ad-hoc per-language dot/self/name
rules; they improve benchmarks while further dispersing language knowledge.

Minimal experiment primitives: Declaration, Scope, Binding, Reference,
Import/export, Member ownership, Callable contract, Dependency evidence,
Coverage. Not all 11 languages need same semantic model; generic core shares
lookup/indexing/graph traversal/invalidation; language frontend owns semantic
rules. Keep Confirmed/Candidate/Unknown, but retain detailed evidence internally
(syntax/binding/module/receiver/dispatch); don't collapse to one confidence score
without calibration.

## 9. Representation, memory and caching

Keep immutable lossless syntax; compare source representations (chunked
immutable/piece tree for large active docs, contiguous for small). For green
nodes, no evidence yet to replace `Arc<GreenNode>` globally. Candidates: packed
contiguous nodes, indexed arena, chunked persistent arena, event stream, compact
summary arrays. Single monolith arena can retain dead memory; per-node allocation
overhead can hurt hot paths. Hypothesis: small immutable pages with packed node
records, relative child refs, width/aggregate metadata, page-level ownership; but
avoid compaction/forwarding/GC complexity if it becomes large machinery.

Workspace logical residency tiers: Cold = file identity/language/declarations/
module-export summaries/compact candidate postings; Warm = scope/bindings/selected
occurrences/relationship evidence; Hot = source/tokens/CST/checkpoints/active
queries/detailed intelligence. May use simpler structures than three subsystems.
Fundamental trade-off: exact exhaustive low-latency references over arbitrary
unbounded workspace cannot coexist with fixed memory budget, no persistent data,
no re-reads and instant queries. Keep defined workload targets and disclose
behavior beyond scope.

## 10. Pi, Neovim, shared runtime and providers

Shared runtime but not one shared mutable document state: Pi may see disk
revision D10 while Neovim has unsaved buffer B17; unsaved Neovim edits can affect
dependents. Represent workspace base (disk revisions) + client views (buffer
overlays), with per-request execution on a specified view (workspace identity,
base generation, overlay mapping, language/config generation). Share grammar
tables, syntax tree/file-local facts/module summary/diagnostics only when source,
version, project interpretation and semantic context match; same source can mean
different intelligence under different C/C++ flags, TS config or Rust features.

Minimal scheduling baseline: interactive reads prioritized; per-view mutation
sequence; immutable snapshots for concurrent reads; cancel superseded requests;
coalesce duplicate computation by identity; bounded background indexing yielding
resources. Single-writer + concurrent immutable readers may suffice initially;
measure before sharding/lock-free/actor framework.

Neovim needs continuous edits, viewport queries, changed ranges, versioned
diagnostic deltas, frequent cancellation, unsaved buffers; don't design it as
calling Pi helper API per keystroke. Simulate Neovim workload client during core
research without implementing plugin/release scope change.

Provider direction 18 is strongly critiqued: linear native→LSP→fallback is
insufficient. Provider contract needs capability, applicable language/project,
revision compatibility, evidence semantics, availability, cost; user configures
preferences/fallback per capability. Native `Unknown` may warrant another
provider; a native `Candidate` may still warrant authoritative provider; an LSP
result from old revision cannot be used just because higher priority. Native
remains default; use client-authorized LSP results in Neovim instead of assuming
a new server is launched.

## 11. Lessons from related systems

- Tree-sitter: learn incremental subtree reuse, context-sensitive reuse
  validation, localized ambiguity, error tolerance, changed ranges, editor APIs,
  grammar/query ecosystem; don't copy ABI/grammar constraints/tree shape/query-as-
  semantics/single parser family.
- rust-analyzer: parser events independent of CST storage, syntax/semantics
  ownership separation, stable file summaries across body edits, explicit project
  context, on-demand computation, API boundary; don't copy compiler-scale HIR,
  keep-everything-in-RAM, full LS complexity, or query infra before dependency
  granularity is understood.
- clangd: separate active authoritative results from broad background coverage,
  composable indexes, change-scaled work, storage-independent queries; don't
  copy eager compiler-grade indexing/thread pools without evidence.
- Roslyn: immutable snapshots and project/document model for concurrent
  consumers; keep lighter than full solution graph.
- rustc incremental: prevent dirty inputs causing unnecessary downstream
  computation when outputs unchanged; don't default to compiler-scale persistent
  query database/stable hashing infrastructure.
- GNU Bison: separate grammar correctness, table construction, conflict
  resolution, generalized execution, diagnostics; state explosion doesn't disprove
  all declarative grammar approaches.

## 12. Machinery to remove/merge/defer

High-priority removal/replacement candidates:
- Application-level syntax keyword heuristics → frontend reuse certification.
- Generic first-descendant identifier fact extraction → declaration/binding roles.
- Repeated outline parsing on Core documents → shared language facts when parity proven.
- Workspace-wide coverage scan per lookup → incremental coverage counters.
- Sort all candidates before bounded lookup → early filter/bounded selection.
- Duplicate source validation reads → verified request snapshot where appropriate.
- Cache eviction treated as stale edit → separate source-integrity evidence.
- Multiple revision namespaces without linkage → explicit source/artifact identity.
- Repeated live-check work discarded → request-local computation reuse (e.g.
  helper `context` calls `update_document` discarding result then calls
  `live_checks_json`, while `update_document` may already call it; measurable cost).

Keep research-only until promoted/removed deliberately: alternative parsing
kernels, compact fused execution variants, SemanticTree spike, alternative table
encodings, generated specialized parser implementations, experimental storage
backends. Prefer frozen experiment/removal when no new evidence.

Do not build yet: universal compiler-like semantic IR, full generic incremental
framework, universal plugin ABI, third-party sandbox infra, distributed indexing,
custom general-purpose DB, global stable syntax node ID, persistent cache for
every intermediate result, heuristic dynamic adaptive scheduler, new parser
generator before bottleneck confirmed.

## 13. Four alternative architectures

A. Continue consolidation of current architecture (low migration risk, leverages
existing tests/benchmarks; risk of stage-local optimization and multiple language
knowledge sources). Keep as baseline.
B. Universal generated parser architecture (consistent onboarding/tooling; risk
of forcing C++/TS/Python/embedded languages into one execution model, escape
hatches/runtime complexity). Research candidate, not sole target.
C. Language-specific parsers with shared syntax/intelligence contracts (each
package chooses parser strategy; core owns source/representation interfaces/
common algorithms/runtime contracts; strong for specialization; risk ecosystem
inconsistency and duplicated machinery within frontends). **Strongest parser
architecture candidate.**
D. Demand-driven intelligence with summaries, overlays and dependency tracking
(computation around snapshots/requested artifacts/summaries/semantic deps; fits
Pi/Neovim/multi-revision/selective materialization; risk invalidation correctness
and query-framework bloat). **Strongest system architecture candidate.**

Recommendation: combine C + D, use A as baseline, B as one parser strategy that
may win for many languages.

Target ownership model (not a requirement for four crates/subsystems):
- Core primitives: source/edits, coordinates, lossless representation contracts,
  traversal, events, budgets/cancellation, source maps, generic reuse mechanics,
  common parsing algorithms.
- Language package: scanner, grammar, contextual classification, recovery,
  construct boundaries, scope rules, extraction/lowering, import interpretation,
  reuse validity, capability limitations; implementation may be generated,
  handwritten or hybrid.
- Intelligence layer: lookup, indexing, candidate retrieval, invalidation,
  evidence composition, resolution algorithms, change impact, bounded checks.
- Shared runtime: source acquisition, workspace discovery, active views,
  operation ordering, artifact sharing, scheduling, cache eviction,
  revision-aware publication, failure recovery.
- Integration: Pi feedback policy; Neovim viewport/presentation/interaction.
  Integrations do not re-own parser/resolver/semantics.

## 14. T1–T10 addenda and tensions

Suggested clarifications: T1 track duplicate knowledge and conversion cost; T2
include negative lookup and project configuration; T3 extend equivalence to
outline/facts/relationship/intelligence; T4 separate logical accepted work from
actual speculative/discarded work; T5 include workspace view, overlay, dependency
generations; T6 distinguish observed source from committed analysis; T7 measure
live/retained/dead memory and allocator effects; T8 fallback may change evidence
and must keep provenance; T9 request-wide budgets include traversal/embedded
workloads; T10 record why alternatives were rejected and deletion criteria.

T4/speculative parsing: `document.rs` clones budget for speculative parse and
only commits on success; logical semantics reasonable, but physical work still
consumes CPU/memory; keep logical budget while adding actual work accounting.

T6/rejected index update: `WorkspaceIndex` can replace entry with `Rejected` and
remove old facts when new source exceeds limits; valid correctness because old
facts no longer represent current source, but tensions with wording that rejected
operations preserve all index state. Distinguish failed transaction before source
acceptance vs source changed with derived intelligence unavailable vs successful
invalidation publication with coverage incomplete. Owner must resolve contract.

## 15. Proposed research program (research inputs, not a mandatory checklist)

R1 correctness of computation: differential testing incremental outline vs
fresh, grammar-aware mutations, malformed edits, cancellation/resource exhaustion
at each stage, index rejection/recovery, cache eviction, same-content revisions,
external changes, query step/capture/recursion limits.
R2 actual system cost by stage: wall/CPU/allocated/peak live/copied/hashed/tokens/
nodes/candidates/files reread/speculative discarded/cache reuse/physical memory
after churn; workloads including no-op request, body-only edit, signature change,
changed export interface, high fan-out rename.
R3 language foundation experiment (TS, Python, Go, then Java/C++): compare
current, shared scanner+declaration lowering, canonical parser with selective
outputs, specialized outline with equivalence contract; rejection criteria for
shared machinery (forced full tokenization for outline, small-file regression,
many language flags in core, worse recovery, little duplication reduction).
R4 parser algorithm experiment: current LALR/LR+bounded GLR, IELR/selective state
splitting, specialized RD/Pratt, deterministic+localized ambiguity; evaluate
grammar development effort, generation time, artifact size, state/conflict
distribution, branch lifetime, cloned bytes, diagnostics, structural accuracy,
incremental reuse, query/facts compatibility—not only full-parse latency.
R5 representation experiments separated into source storage and syntax/facts
storage; tiny/typical/large/5 MiB files, 100k edits, long history, churn, drop all
snapshots, memory after reclamation.
R6 intelligence dependency experiment: full-file recomputation vs file summaries/
interface comparison vs scope-level invalidation vs fine-grained tracking; private
body edits, signature changes, receiver/member rename, added/removed declaration,
shadowing, imports, previously unresolved names, re-exports, cycles, config
changes. Choose simplest granularity giving overall efficiency (owner baseline
ARCH-04: summaries + semantic differences first).
R7 large workspace matrix: 1k–100k+ files, language mix, symbol distribution,
dependency shape, discovery cold/warm/partial/interrupted, edit types; measure
negative lookup latency and false-negative behavior; compare compact in-memory
index, summary-first, compact name postings/on-demand verification, tiered
residency, persistent read-only segments only if evidenced.
R8 multi-client simulation with in-process runtime prototype and two simulated
clients: Pi only, Neovim only, same/different revisions, unsaved dependency,
conflict scope, disconnect reclaim, eviction false-conflict, package/version
mismatch, background indexing vs typing. Decide IPC/daemon/locking/install only
after computation model validated.

Priority by impact: (1) fresh equivalence/revision publication; (2) language
knowledge ownership; (3) canonical declaration/binding facts; (4) end-to-end
computation accounting; (5) semantic summaries/invalidation; (6) workspace query
planning/freshness; (7) source representation/data movement; (8) parser algorithm
comparison; (9) multi-client views/scheduling; (10) memory layout/retention;
(11) package distribution/validation; (12) provider/LSP integration.

## 16. Decisions recommended to owner (and owner responses)

1. Redefine canonical language foundation from one canonical parsing machinery to
   canonical definition of observable language behavior; allow multiple execution
   strategies with evidence.
2. Demote declarative-first from architectural principle to research hypothesis;
   keep declarative schema/package metadata/grammar tooling as important product
   capability; allow procedural parsers to win per language family.
   **Owner decision ARCH-02 (2026-12-26):** shared machinery preferred, but no
   declarative-first default; generated/procedural/hybrid/algorithms compete by
   experiment; language packages own language knowledge and observable behavior.
3. Put intelligence dependency on par with incremental syntax; separate research
   direction for semantic differences, negative dependencies and downstream
   invalidation.
   **Owner decision ARCH-04 (2026-12-26):** choose file-level summaries and
   semantic differences as research baseline; investigate finer dependency
   tracking only with benefit evidence.
4. Separate source identity from parser cache. **Owner decision ARCH-13
   (2026-12-26):** separate observed source revision from successful analysis
   revision; source integrity independent of parser cache; keep transactional
   rollback contracts where APIs need them; never publish stale intelligence as
   current.
5. Separate working set from workspace coverage; working set governs retention/
   materialization, global discovery/candidate indexes govern findability; never
   silently omit affected locations.
6. Replace provider linear ordering with capability-aware evidence policy
   (native-first/user-configured, plus snapshot compatibility/authority/conflict
   semantics).
7. Evaluate architecture by ability to remove machinery: what computation/knowledge
   copy/capability/memory/maintenance cost does an abstraction add or remove, and
   under what future evidence would it be deleted?

## 17. Final review conclusion

Keep Rust native-first, embeddable parser, immutable lossless syntax,
conservative incremental reuse, explicit evidence/uncertainty, language packages,
shared runtime for official integrations, local-first/resource discipline and
independent qualification. Change ownership of language semantics, incremental
intelligence computation, revision/publication model, workspace query planning,
frontend/intelligence/application boundaries, parser algorithm selection, and
semantic facts/dependency evidence. No reason for full rewrite or abandoning
LR/GLR; insufficient evidence to bet on universal generated grammar runtime.
Most promising architecture: small core, language frontends with specialization
latitude, intelligence computed from actual dependencies, shared runtime sharing
immutable artifacts by workspace view.

**Review work status:** read-only review/probes; no source/docs modified by
reviewer; working tree clean; no tool/check matrix/formal benchmark rerun.
Performance numbers quoted from existing evidence. New architecture options are
research proposals, not qualified/owner-approved implementation specifications.
