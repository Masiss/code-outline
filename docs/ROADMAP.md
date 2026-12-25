# Roadmap and Backlog — post-M3

> **Record only (non-normative).** Backlog/milestone history; PRODUCT gates live in [../PRODUCT.md](../PRODUCT.md).

Status: living backlog after M3 stabilization with committed/tagged M4
(language-package manifests, shared generated artifact/token plumbing, the third
opt-in Go subset, stateful checkpoint continuation/retention accounting, and
allocation-attribution fixes), the post-M4 core-hardening audit, and the bounded
M5 capability increment on `main` (no new milestone tag/default change). M5's
implementation/scoped qualification is recorded in
`archive/M5-QUALIFICATION-REPORT-20261220.md`. The initial stable-host batch
and final bounded remediation are recorded in
`archive/M5-GATE-C-QUALIFICATION-20261222.md` and
`archive/M5-GATE-C-REMEDIATION-20261222.md`; Gate C remains OPEN / NOT PASS,
and M5 remains implementation-ready, not complete. M6-WP1/WP2 and the bounded
WP3 audit/WP4/WP5/WP6 implementation are closed in their stated scopes; the
bounded M6 global coverage/reuse gate is **PASS** (11/60 FullSyntax Complete,
eight newly Complete files including one per language, no baseline-Complete
regressions), and **M6 is COMPLETE** within that frozen bounded scope
(project-owner accepted 2026-12-22; annotated tag
`m6-coverage-reuse-qualified`). No further M6 work package is active. The M7
first checkpoint is **COMPLETE** within its frozen six-language acceptance scope
(`docs/M7-SCOPE.md`; frozen gates PASS and closeout audit PASS; project-owner
accepted 2026-12-22; annotated tag `m7-six-language-checkpoint`). M8–M12 are
**COMPLETE within the frozen bounded scale scope** (`docs/M8-M12-SCOPE.md`):
11-language portfolio (C/C++/Java/Vue/Svelte added), shared package validation
and declaration lexer, `engine::mixed` embedded routing/source mapping, and
reconciled docs/verification; no full-language/parity or performance claim.
No further M8–M12 work package is active. M13-A is **COMPLETE within the frozen
bounded Core Improvement scope** (`docs/M13-SCOPE.md`; project-owner accepted
Gate A PASS in frozen scope 2026-12-23 after finite closeout audit; annotated
tag `m13-core-evolution-qualified`): H1 removes avoidable incremental lexical
tail-splice work with paired edit-latency evidence and no allocation-byte/peak
or fresh-parse regression; its latency results do not resolve M5 Gate C.
At the M13-A closeout, the mandatory stop policy left the remaining experiment
budget unused and did not open M14; M14 was later authorized as a separate
application/runtime campaign. Production defaults and the 11-language cap
remain unchanged. M5 Gate C/F2/F3 remain
OPEN/NOT PASS. Items
outside an explicitly authorized scope remain deferred,
preserve production defaults and contracts, and retain their
entry/reconsideration conditions in
[DECISIONS.md](DECISIONS.md) and [EXPERIMENTS.md](EXPERIMENTS.md).

## M14 application runtime and workspace intelligence (2026-12-23)

**M14 is COMPLETE within the frozen bounded application-runtime/workspace
scope** ([`M14-SCOPE.md`](M14-SCOPE.md)); the full lifecycle, workspace, analysis,
feedback, source-map, resource and portfolio gates pass. It adds the opt-in
`application` runtime and `application-serde` DTO support, an explicitly
registered bounded workspace index, revision-aware edit feedback, exact
pass-through of existing JS/TS analysis, and one-shot Vue/Svelte source-map
helpers. Two earlier measurements on superseded binaries are preserved and
excluded; exactly one post-correction release run qualifies the final source and
meets the frozen thresholds. The sequencing deviation is disclosed, not treated
as unqualified process compliance. No filesystem crawler/watcher, Pi code, LSP
protocol, persistent store, semantic resolver, default-feature change or 12th
language is introduced.

M14 is COMPLETE within the frozen scope (annotated tag
`m14-workspace-intelligence`). M5 remains IMPLEMENTATION READY, Gate C OPEN /
NOT PASS, F2/F3 OPEN. M14 resource results do not requalify M5 or compare memory
against an LSP. M15 was not opened.

## Completed baseline (do not redo without new evidence)

- Immutable lossless `GreenNode`/`CoreTree`, schema IDs/validation, request/plan
  contracts, budget/accounting, source/recovery contracts, query/facts, and
  tested incremental-session reuse.
- Canonical scalar LR/GLR reference and CoreTree semantic execution with
  derived compact/fused acceleration, context-aware table guards, and fallback.
- Whole-document clean/projected fast paths, recovered/prefix reuse and
  canonical suffix fallback; projection cut ownership and nested lexical/parser
  contexts for generated JS templates and Python f-strings.
- Post-M4 core-hardening audit: manifest/schema/recovery validation at codegen
  and artifact construction, adversarial package validation and checkpoint
  provenance tests, extension-surface classification, and verification-matrix
  assessment (`archive/CORE-HARDENING-20261220.md`); no core lock or governance
  enforcement added.
- Real-world bounded JS/Python generated frontend coverage on top of shared
  structural scanning, contextual terminal capability, projection, sessions,
  and explicit gap fixtures.
- M3 S0–S4 stabilization: unified document orchestration, immutable static
  dense artifact initialization/validation once, narrowed runtime surface with
  archived research facade, and canonical documentation/evidence.
- M4 working-tree language representation: declarative `grammars/*.pkg`
  language packages with inline production annotations, static package
  metadata/binding emission, shared generated token mapping and artifact
  assembly, and a third opt-in Go subset validated through the shared
  document/session/projection path with an independent `go/parser` oracle.
- M4 working-tree continuation: resumed generated parses retain and extend
  checkpoints across JS/Python/Go sequential edits with fresh-parse parity;
  generated artifacts initialize from zero-allocation static grammar metadata;
  constant-GOTO discovery uses compact vector/arena state; opaque projection
  span token vectors are capacity-precomputed. See
  `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`.
- M4 working-tree allocation attribution: retained checkpoint accounting counts
  shared immutable tree nodes once with reusable scratch; projection collapse
  precomputes exact token capacity; incremental lex preallocates bounded
  edit-derived headroom and state scratch. See
  `archive/M4-RETAINED-ALLOCATION-20261220.md`.
- M4 closeout audit: reconciled original objectives against evidence, added
  leading-trivia heap accounting and allocation-free evidence-key scratch for
  retained accounting, fixed stale ignored-test documentation counts, ran
  independent Go/Python/Tree-sitter oracles and matched M3→M4 probe evidence,
  and recorded final dispositions in `archive/M4-CLOSEOUT-20261220.md`.
  F2/F3 stable-host gates remain OPEN; no commit/tag/default change.
- M5 capability increment: bounded textual S-expression query language
  (`engine::query_text`) with predicates/quantifiers/alternation/limits/ranges;
  generated+default JS optional chaining/nullish/destructuring/default
  parameters (including default optional-call support); generated+default
  Python match/case structural subset and valid-context walrus (invalid
  standalone walrus rejected); generated Go result lists/variadics/type
  assertions/type switch marker; incremental JS destructuring boundary fix;
  frozen 36-snippet conformance suite + 8-file real-world corpus passing 100%.
  M5 left Go function literals/function types, generics, channels/select and
  broader stdlib/full-language gaps explicitly deferred; Gate C remains open
  (formal stable-host batch 2026-12-22 NOT PASS: Go incremental ~2x, generated-JS
  peak memory ~1.43x).

The M3 scope, verification, and deliberate trade-offs are in
[archive/STABILIZATION-20261219.md](archive/STABILIZATION-20261219.md) and
[archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md](archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md).

## M13 bounded Core Improvement closeout (2026-12-23)

- **Status:** **COMPLETE** within the frozen bounded Core Improvement scope;
  project owner accepted Gate A PASS in frozen scope on 2026-12-23 after finite
  closeout audit (annotated tag `m13-core-evolution-qualified`). Mandatory stop
  policy is in effect; no further optimization/benchmark/experiment, default
  change, 12th frontend or M14 work is authorized.
- **Accepted change:** H1 in `src/engine/lex_incremental.rs` bulk-copies
  unchanged tail tokens when edit delta is zero and bulk-copies the tail
  checkpoint state arena once with checked per-checkpoint `state_start`
  rebasing; non-zero-delta edits retain the existing shifted path. No parser/
  tree/query/recovery/semantics change.
- **Evidence:** paired release A/B on pinned CPU 19 (5 alternating pairs per
  frozen generated JS/Python/Go incremental workload) met the predeclared
  >=15% median improvement threshold (ratios 0.761/0.795/0.675; p95
  0.742/0.817/0.678) with unchanged allocator bytes/peak (counting-allocator
  accounting, not physical RSS) and fresh full/outline parity ratios
  0.987–1.016 with identical deterministic allocation counters.
- **Provenance limitation retained:** one exploratory H1 diagnostic preceded
  consolidation of `docs/M13-SCOPE.md`; the Gate A threshold/acceptance rule
  was fixed before formal paired measurement and accept decision. No historical
  criterion was rewritten.
- **Audits:** M13.3 multi-language lifecycle/resource probe found lazy shared
  artifacts and zero retained leak after session drop. The M13.4 readiness
  matrix and pre-M14 recommended priorities in `docs/APPLICATION-INTEGRATION.md`
  are historical; M14 later delivered the separately authorized bounded adapter.
- **Non-claims / open debt:** M5 remains IMPLEMENTATION READY, Gate C OPEN /
  NOT PASS, F2/F3 OPEN. No formal Gate C batch was run (budget 0/1 used; JS/Go
  peak-memory blockers unchanged), and H1 incremental latency is not a Gate C
  pass. Full-language completeness, physical RSS improvement, semantic analysis
  and workspace-layer support are not claimed. Experiments used: 1/6; H2
  deferred, H3/H4 evidence-only, H5 not reopened.

## Remaining backlog

Ordering reflects expected leverage and dependencies, not an already-approved
campaign. Entry conditions are required before work starts.

| Area | Gap / issue | Evidence | Entry / reconsideration condition |
|---|---|---|---|
| Language coverage — JS | M5 closed optional chaining/nullish/destructuring/default parameters in generated+default frontends; remaining gaps are tagged templates, JSX/TypeScript syntax, full ASI/ECMAScript, and interpolated templates in the default procedural parser (generated supports nested templates) | `tests/fixtures/real_world/javascript_patterns.js`, `javascript_remaining_gap.js`, `tests/m5_qualification.rs` | Separate bounded grammar/binding/projection iteration; update contextual tables/fixtures; regenerate tables; preserve explicit gaps and full verification |
| Language coverage — Python | M5 closed generated+default match/case structural subset and valid-context walrus; remaining gaps are full pattern grammar (class/as), triple-quoted/deep nested format parsing, and full Python grammar | `tests/fixtures/real_world/python_match.py`, `python_gap.py`, `tests/m5_qualification.rs` | Same bounded grammar workflow as JS; keep unsupported constructs explicit/lossless |
| Language coverage — Go depth | M5 closed result lists/variadics/type assertions/type-switch marker; function literals/function types were rejected due GLR/checkpoint interaction; generics, channels/select, labels/goto remain gaps | `tests/fixtures/real_world/go_expanded.go`, `grammars/go_subset.gr`, `EXPERIMENTS.md` | Design LR(2)/state-split or checkpoint-safe GLR treatment with concrete evidence before adding closures/generics/channels; preserve session checkpoint parity |
| Language generality | Third-language Go subset now exercises the shared package/document/session/projection path, narrowing the earlier two-language gap; language packages remain in-tree manifests with no public plugin ABI or multi-agent isolation, and Go/schema/layout details remain language-specific where the language requires it | `src/engine/frontends/{javascript,python,go}/generated/`, `grammars/*.pkg`, `tests/go_generated_frontend.rs`, `tests/go_oracle_qualification.rs`, architecture review AL-1/AL-4 | Next step requires a concrete external/plugin isolation requirement or a fourth real language with its own independent oracle; preserve shared orchestration and do not promote generated frontends without separate scope |
| Execution architecture | Whole-document/stateless fast paths vs item/session/recovery remain conceptually split; shared ownership is deadlocked by sidecar language glue and multiple execution variants | Architecture review AL-2/AL-3; `engine/document.rs`, `grammar/semantics/`, `session.rs` | Only after an approved architecture milestone; define artifact/version ownership and scanner/mode protocol, migrate JS then Python, preserve CoreTree/schema and canonical reference |
| Resumable recovery / incremental unification | Recovered prefix reuse and session/checkpoint reuse are validated separately; ambiguous/session/candidate paths intentionally stay canonical | Recovery/session suites and receipts | Design shared reusable descriptors only with differential evidence; do not weaken fallback/status accounting |
| Structural descriptor reuse | Item structure/cuts are rescanned by independent session/projection paths where the same source spans are unchanged | Latest research ranking; generated boundary/structure scanners | Share computed descriptors only where invalidation and zero-width boundary ownership are proven; measure work counters before/after |
| Nested-context adapter | JS template and Python f-string wrappers implement similar outer-checkpoint/inner-context machinery separately | `frontends/*/generated/nested.rs` | Factor a language-neutral helper when a third nested-context consumer exists or a concrete correctness/maintenance cost is measured |
| Stateful checkpoint continuation | Resumed parses extend checkpoints (-29% deterministic resumed actions); unique-node retention accounting and projection/lex allocation fixes cut continuation edit allocations/retained bytes sharply (see latest report), while flattened sequence snapshots still clone child vectors (~30 KB on the 160-line JS edit2) and chunked snapshots were measured/rejected | `tests/m4_stateful_convergence.rs`, `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`, `archive/M4-RETAINED-ALLOCATION-20261220.md`, baseline/final probe logs | Keep bounded retention with fresh-parity and allocation evidence; revisit persistent sequence snapshots only with independent ownership/invalidation design and matched improvement; keep F2/F3 open |
| Runtime execution performance | Formal F2/F3 stable-host gates are open; semantic fusion historically at parity or slower than reference; contextual fallback overhead measured on limited host windows | [QUALIFICATION.md](QUALIFICATION.md), [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md), runtime reports in archive | Dedicated stable host with matched probes and predeclared gates; do not use single/shared-host wins to promote defaults |
| Semantic table footprint | Fused/compact semantic table remains larger than reference in some views; a sparse/compact semantic-only layout may help if semantic fusion is retained | Runtime/table reports in archive | Evidence that semantic fusion is required and its footprint is material; require exact fallback/work-counter parity |
| Generated artifact footprint | Static dense manifest avoids runtime reconstruction; emitted static grammar metadata removed runtime full-grammar construction and shrank `generated_tables.rs` (16,071 → 14,789 lines in the M4 continuation), but initialization still performs ~1,000 allocations and dense encoding growth remains; allocation attribution found no safe generic preallocation for fresh lex documents without source-biased over-reservation | M3 stabilization report, `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`, `archive/M4-RETAINED-ALLOCATION-20261220.md` | Compact dense encoding or build-time/static table ownership with same initialization/freshness/round-trip benefits and measured footprint trade-off |
| Qualification surface cleanup | `grammar::semantics::SemanticTree`/`parse_semantic*` remains a public qualification spike; moving differential tests to CoreTree snapshots was deferred | `src/engine/grammar/semantics/mod.rs`, `CORE-CONTRACTS` C13–C15, architecture review | Migrate dependent tests/examples to CoreTree snapshots first, then narrow/deprecate surface under a versioned change |
| Representation experiments | Arena/cached-schema/validation variants were not demonstrated as representation-independent wins; `SemanticTree` layout work was deferred | `EXPERIMENTS.md`, architecture review | New workload/profile evidence showing current allocations or validation dominate; separate qualification before any public storage change |
| Product-stack convergence | Legacy range-only outline, analysis facts/deep grammar, and CoreTree engine coexist; default/analysis behavior remains compatibility-bound | `src/frontends/`, `src/analysis/`, `src/engine/`, M3 review | Explicit product migration scope with before/after compatibility fixtures; do not merge for line-count aesthetics |
| Evidence durability | Raw receipts/checkpoints live only in ignored local `.cache/` (deliberately not committed); archived reports freeze historical measurements/path strings; historical M0/M1 source availability is partial | [EVIDENCE.md](EVIDENCE.md) | If durable publication is required, define an approved external artifact archive and record checksums; never commit raw receipts blindly |

## M4 closeout research disposition

Each remaining direction is explicitly assessed in
[archive/M4-CLOSEOUT-20261220.md](archive/M4-CLOSEOUT-20261220.md); deferred
items are not M4 correctness blockers. Reopen only with the stated evidence:
flattened sequence snapshot sharing needs an ownership/invalidation design and
matched retained/allocated improvement (chunking rejected in E-14); generated
artifact static table ownership/initialization reduction needs an ABI-safe
design with matched init/footprint evidence; structural descriptor reuse needs
a measured repeated-computation hotspot; nested JS/Python adapter unification
needs a third consumer or demonstrated correctness/maintenance risk; fresh-lex
preallocation needs a source-aware bound proven safe on comment/trivia-heavy
inputs; production promotion/F2/F3 needs the dedicated stable-host predeclared
qualification.

## Non-goals without a new approved scope

- Structural rewrite of the immutable tree/schema/request/budget core.
- Promoting generated frontends or fused execution to production defaults.
- Weakening architecture size limits, contract tests, qualification gates, or
  benchmark predeclarations to land a change.
- Treating shared-host exploratory timings or ignored probes as definitive
  performance/correctness evidence.
- Rewriting archived measurements or historical receipts to match newer state.

## Current milestone state and authorized M6 bounded work package (2026-12-22)

The final M5 Gate C requalification remains **NOT PASS**; see
`archive/M5-GATE-C-REMEDIATION-20261222.md`. M5 remains IMPLEMENTATION READY,
not COMPLETE. The M5 remediation budget is exhausted. No further M5 performance
work is included in the following independent scope.

### M6-WP1 — Go named function-type declarations

**Audit evidence.** The M5 corpus has one supported Go file (and one explicit
gap fixture), versus multiple JS/Python fixtures. A bounded source scan of the
installed Go 1.27.5 GOROOT (`/usr/lib/go/src`) found 189 declarations matching
`type Name func(` in 156 of 8,098 `.go` files, including `SplitFunc` in
`bufio/scan.go` and `WalkDirFunc` in `io/fs/walk.go`. This is a simple line
pattern, not an exhaustive prevalence estimate. Function types therefore have
clear real-world value. Prior M5 Go timing work did not demonstrate a path to
Gate C and is not reopened here.

**Frozen capability scope.** Add named function-type declarations in the
existing Go generated grammar: `type Name func(parameters) results`, covering
existing named/unnamed parameter and result forms and variadic final parameters
where the current grammar can represent them. Support these declarations in
package scope and existing type positions only as needed by the fixtures.
Function literals, generic declarations/instantiations, and broader Go syntax
remain out of scope. This is not full-Go support and does not change production
defaults.

**Representative bounded corpus.** Keep existing `go_supported.go` and
`go_gap.go`; add a small attributed real-world fixture with named function
types patterned on Go standard-library `bufio.SplitFunc` and `io/fs.WalkDirFunc`,
plus one compact fixture case for unnamed/variadic signature forms. Do not
claim broad ecosystem coverage from these samples.

**Acceptance gates.** (1) Each in-scope fixture parses with the generated Go
frontend as Complete, zero diagnostics, schema-valid and exact lossless yield
for FullSyntax, Surface and Outline. (2) Expected type declarations and source
ranges are asserted. (3) Existing Go real-world, incremental/fresh-equivalence,
resource and generated grammar qualification suites remain green; `go/parser`
accepts the fixture. (4) Generated tables are regenerated and freshness/round-
trip checked. No performance claim or Gate C waiver is implied.

**Finite budget and stop rule.** One implementation experiment, one generated
artifact pass and one full verification pass, with no more than one corrective
iteration for a concrete correctness failure. If the contract cannot be met
within that budget, record the gap and defer; do not widen to closures,
generics or another language in this work package. M6-WP1 acceptance **PASS** (2026-12-22): the generated Go grammar supports
named function-type declarations with named/unnamed parameters and results,
variadic and nested signatures. The fixture is Complete/0 diagnostics and
lossless/schema-valid at all three parse plans; Go parser declaration parity,
grammar freshness, full verification and resource/incremental tests pass. Full
M6 remains open.

### M6-WP2 — Python class-pattern subset

**Audit evidence.** A Python AST scan of all 6,601 `.py` files under the
installed Python 3.14 standard-library tree parsed all 6,601 and found 121
`MatchClass` nodes across 13 files, versus only 5 explicit `MatchAs` nodes
across 5 files. This is a bounded local corpus observation, not a Python
ecosystem estimate. Class patterns are prioritized over standalone `as`
patterns on this evidence.

**Frozen capability scope.** Extend only the generated Python grammar for class
patterns using a simple or dotted class name, positional subpatterns, keyword
subpatterns, and nesting with already supported sequence/mapping/OR patterns.
Do not claim class-pattern semantic validation (duplicate keyword names,
constructor arity, runtime binding consistency), full Python patterns, or
procedural-default structural parity in this work package.

**Representative corpus.** Add a compact fixture with simple, dotted,
positional, keyword, nested sequence/mapping/class cases, and an OR subpattern;
retain current Python supported/gap fixtures. Python's `ast.parse` is the
independent syntax oracle for the exact fixture (8 class-pattern AST nodes).

**Acceptance gates.** Generated Python FullSyntax, Surface and Outline each
must be Complete, zero-diagnostic, schema-valid and exact-lossless; assert
expected class-pattern node counts and declaration/range anchors. `ast.parse`
must accept the fixture. Existing Python generated real-world, incremental,
recovery/resource and grammar freshness suites must pass. No performance or
full-language claim is implied.

**Finite budget.** One implementation experiment, one grammar regeneration and
one full verification pass, with one corrective iteration only for a concrete
correctness failure. If acceptance fails after that bounded effort, record and
defer; do not widen to standalone `as` patterns or another Python grammar gap.

M6-WP2 acceptance **PASS** (2026-12-22): generated Python accepts the eight
class-pattern cases (including dotted names, keyword/positional forms, nested
sequence/mapping/class and OR subpatterns) as Complete with zero diagnostics,
valid schema and exact lossless yield at FullSyntax/Surface/Outline. The Python
3.14.10 AST oracle confirms eight `MatchClass` nodes; incremental edits to both
new Go and Python fixtures match fresh parse. Full matrix passes; see
`QUALIFICATION.md` and `EVIDENCE.md`. WP1 and WP2 are accepted, but M6 remains
OPEN and no full-language or cross-milestone completion claim is made.

## M6 global acceptance gate — frozen before any further work package

M6-WP1/WP2 remain individually accepted but do **not** qualify M6 as complete.
The global gate is now explicit and separate from M5 Gate C/F2/F3.

- **Baseline:** code revision `7175095` (M5 bounded implementation and Gate C
  NOT PASS record), before M6-WP1/WP2 changes. The small accepted Go
  FullSyntax opaque-region collection fastpath is semantics-preserving for the
  coverage metrics below; if its output is observable in a selected fixture,
  the corpus report must compare it explicitly.
- **Frozen corpus prerequisite:** before any further M6 implementation, freeze
  60 source files: 20 each for JavaScript, Python and Go, from pinned upstream
  release/source revisions, with license/provenance, per-file SHA-256, and at
  least four practical source categories per language. Do not select files
  after seeing candidate results. Preserve the existing M5 8-file corpus as a
  separate historical receipt; it is not the M6 corpus.
- **Baseline and candidate measurements:** for every file, record the frontend,
  status (`Complete`, `Recovered`, `Partial`, or error), diagnostics, schema
  validity, exact lossless yield and source/declaration-range checks. Use an
  independent language parser where available. Report root causes by cluster,
  not production counts.
- **Coverage gate:** at least six of 60 files must move from non-Complete to
  `Complete` with zero diagnostics (10 percentage points), including at least
  one file in each language; no baseline-Complete file may regress. Every
  Complete result must be schema-valid and exactly lossless. Remaining
  incomplete files must remain lossless with explicit diagnostics and later
  supported declarations reachable. Any deviation is a global M6 gate failure.
- **Reuse gate:** document which root-cause clusters are shared across
  frontends and implement a shared-core solution once when semantics actually
  match. The final report must show at least one cross-language reuse result or
  evidence why the corpus failures are language-specific; do not force an
  abstraction solely to satisfy this report item.
- **Scope and claims:** no full-language or comprehensive Tree-sitter parity
  claim. Gate C/F2/F3 remain separate and open; M6 cannot waive or modify them.

WP1/WP2 finite budgets are consumed and closed. WP3 is complete, and the
bounded WP4/WP5 experiments are closed below. Any later M6 work package must
be independently scoped from corpus evidence; do not reset or transfer consumed
budgets, and do not automatically open M7.

### M6-WP3 — Corpus freeze and failure-root-cause baseline (audit only)

**Status:** COMPLETE (2026-12-22); global coverage gate remains OPEN / NOT PASS.
The predeclared corpus contains 60 pinned files (20 each for JavaScript,
Python, and Go; four categories/language) with upstream provenance, licenses,
and SHA-256 hashes under `tests/fixtures/m6/corpus/`. One baseline sweep
(`7175095`) and one candidate sweep (`9a82f91`) were run with the same
range-aware probe. Candidate combines WP1/WP2 and the accepted M5 Go
FullSyntax traversal skip; do not interpret their delta as an isolated WP1/2
causal measurement.

- FullSyntax Complete/zero-diagnostic count is **1/60 in both** revisions; no
  file transitions to Complete, so the frozen global coverage gate is not met.
  Candidate FullSyntax diagnostics: JS 49 (unchanged), Python 420 (unchanged),
  Go 666 (baseline 688). All 120 observations per revision have exact
  lossless yield, valid schema, and zero invalid node ranges. The lone Complete
  file is Go `errors/errors.go`; 20/20 JS and Python, and 19/20 Go, remain
  Recovered.
- Dominant clusters are frontend-specific: generated Python lacks same-line
  suites (a concrete early `dataclasses.py` error covers the remaining file);
  generated JS lacks several real class-member forms (notably async methods,
  initialized/private fields) and the corpus shows async/arrow expressions in
  assignment contexts; generated Go lacks embedded interface/type forms,
  channel types, and bracketed generic type applications. The current grammars
  do support some related syntax (e.g. JS arrows and Go switch statements), so the
  cluster labels are narrow and do not claim these keywords are universally
  unsupported. No shared-core fix is justified by the observed root causes.
- Independent language tools accepted all 20 files/language: Node `--check`,
  Python `ast.parse`, and Go `go/parser`. These verify source syntax validity,
  not code-outline tree parity or full-language support. This is one
  stratified sample from npm, CPython stdlib, and Go stdlib, not a random or
  comprehensive ecosystem corpus.
- **WP4 frozen:** one generated-Python grammar experiment adds a one-line suite
  containing exactly one `simple_stmt NEWLINE`, matching procedural behavior.
  It has a focused correctness regression, one candidate sweep on this same
  frozen corpus, and no performance work. Its predeclaration is recorded in
  `docs/EXPERIMENTS.md` and `.cache/m6-wp4/FREEZE.md`; WP3's corpus and
  comparison remain unchanged.

### M6-WP4 — Generated Python same-line suite (one experiment)

**Status:** ACCEPTED within WP4; the M6 global coverage gate remains OPEN /
NOT PASS. Baseline is `9a82f91`; the
corpus and baseline receipt remain the WP3 freeze. Add only the generated
Python production `simple_stmt NEWLINE` as a one-line suite. The focused test
must cover one-line `if`/`else`, `class`, and `def` with Complete/zero
diagnostics, schema validity, and exact lossless yield. One candidate sweep must
show that the `dataclasses.py` error beginning at byte 5537 no longer swallows the rest of
the file and that `FrozenInstanceError` is reachable; inspect any newly
surfaced diagnostics. JS/Go and baseline-Complete status/structural invariants
must not regress. No performance work, no second experiment, no M5
requalification, and no changes to the frozen WP3 real-world corpus. The exact
predeclaration is retained in
`.cache/m6-wp4/FREEZE.md`; after this single bounded experiment no new WP opens
automatically.

**Outcome:** The single candidate sweep met WP4's local acceptance criteria.
On the unchanged 60-file corpus, the prior `dataclasses.py` `error` spanning
bytes 5537-71537 disappeared; `FrozenInstanceError` and the later `_tuple_str`
function are reachable. This file remains Recovered: FullSyntax diagnostics
rose from 2 to 35 as previously hidden unsupported constructs became visible;
those new errors were inspected and all tree/range/lossless/schema invariants
hold. No other file's status or diagnostic count changed, JS/Go were unchanged,
and no baseline-Complete file regressed. The global Complete count remains 1/60,
so this is not an M6 global-gate pass. No benchmark was run.


### M6-WP5 — Generated JavaScript automatic semicolon insertion

**Status:** ACCEPTED within the frozen WP5 scope; the M6 global coverage gate
remains OPEN / NOT PASS. The unchanged WP3 60-file corpus and existing WP4
candidate receipt are the comparison baseline. This package adds optional
package-manifest ASI metadata and a parser-state-aware zero-width semicolon
path in the shared generated-entry runtime, applies it only to the opt-in
generated JavaScript subset, and updates safe semicolonless top-level item
boundaries for session/fresh structural parity. No grammar-default or
production-default change is made.

The focused tests cover line-break insertion, `}`/EOF, continuation tokens,
restricted `return`/`break`/`continue`, invalid line-broken/bare `throw`, arrow
and assignment-RHS syntax, same-line missing separators after object literals,
imports, and semicolonless top-level declarations/expressions. Valid multiline
assignment/prefix-update RHS forms remain continuations; a prefix update on the
next line after a completed expression starts a new statement.
Incremental Outline edit parity is checked against a fresh parse; the tested
trees remain Complete, schema-valid, range-valid, and exactly lossless. Package
validation also rejects missing terminator declarations, self/duplicate entries,
and conflicting restricted boundary classifications.

On the frozen 60-file corpus, FullSyntax Complete rises from **1/60 to 3/60**;
the two new Complete files are JavaScript (`utilities/cmd-list.js` and
`utilities/validate-lockfile.js`). JS FullSyntax diagnostics fall from **49 to
23**, and 141 additional non-error top-level nodes are visible across 19 JS
files; 17/20 JS files improve in status or diagnostic count. Python and Go
results are unchanged. All 120 current file/plan observations remain exact-lossless,
schema-valid, and range-valid. The global gate still requires six new Complete
files including one per language, so WP5 does not pass it.

This is a bounded subset, not complete ECMAScript ASI. A known deferred case is
the special same-line semicolon insertion after `do ... while (...)` inside a
function body; Node accepts that syntax while generated JavaScript currently
recovers. The frozen WP5 tests do not cover this case. No performance benchmark
or M5 Gate C/F2/F3 requalification was run. Frozen scope:
`.cache/m6-wp5/FREEZE.md`; raw probe/oracle/check receipts are under
`.cache/m6-wp5/receipts/`.


### M6-WP6 — Bounded multi-language capability batch

**Status:** ACCEPTED; the frozen M6 global coverage/reuse gate is **PASS**
within the bounded subset (2026-12-22), and M6 is **COMPLETE** in this frozen
bounded coverage/reuse scope (project-owner accepted 2026-12-22; annotated tag
`m6-coverage-reuse-qualified`). Baseline is the WP5 candidate
(`3/60` FullSyntax Complete: JS 2, Python 0, Go 1) and the unchanged frozen
WP3 60-file corpus; no production default or M5/Gate C/F2/F3 state changed.

The batch addressed three independent frontend capability families:

- **JavaScript:** expression assignments accept function/class/arrow forms;
  class members cover static/async methods, getters/setters, initialized and
  private fields/methods; optional `catch {}` binding and computed object keys
  are accepted. This reuses the shared package/wiring and preserves lossless/
  incremental semantics.
- **Python:** parameters accept positional-only `/`, bare `*`, `*args`, and
  `**kwargs` with annotations/defaults; assignment targets use expression
  lists (attribute/subscript/tuple/list targets) with annotations and
  augmented assignments; conditional expressions, set literals, call generator
  expressions and starred arguments, and list/tuple/argument/import trailing
  commas are accepted. The generated Python fallback also hoists zero-width
  layout boundary tokens left by prefix recovery so later top-level function
  declarations remain reachable.
- **Go:** type expressions accept qualified type atoms (`pkg.Type`), channel
  types, embedded/pointer/qualified fields and embedded interface elements.
  Go package metadata now enables the existing shared package-declared
  automatic-semicolon policy for omitted semicolons before `}`; the generated
  Go runtime also receives the package policy (cross-language reuse with the
  WP5 ASI core).

On the unchanged corpus, FullSyntax Complete moves **3/60 → 11/60**
(+8: 6 JavaScript, 1 Python, 1 Go; per-language 8/1/2). FullSyntax diagnostics
move JS 23→16, Python 453→283, Go 666→443; Outline diagnostics move JS
22→8, Python 207→87, Go 386→193. There are 422 additional non-error top-level
nodes (7 JS across 7 files, 133 Python across 20 files, 282 Go across 19 files)
and no baseline-Complete regressions. One incomplete Go file (`common.go`)
shows higher diagnostic count (15→24) because earlier barriers no longer hide
later diagnostics; it remains lossless, schema-valid, range-valid, and
Recovered. All 120 plan/file observations retain exact lossless yield, valid
schema, and valid ranges; the single pre-existing Python Outline
`Partial("generated_projection_token_mapping")` observation is unchanged.
No benchmark, M5 requalification, or corpus expansion was performed.

Deferred/not included: Go function literals, generic type instantiation and
type-union terms; Python slices, annotated attribute targets and full
formatted-string conversions/format specs; JavaScript decorators/JSX/TS and
the WP5 `do ... while` ASI special case. No full-language parity claim is made.
Raw probe, oracle and verification receipts are under
`.cache/m6-wp6/receipts/`.


## M7 first checkpoint (3 → 6): implementation and closeout (2026-12-22)

Frozen scope and acceptance gates: [M7-SCOPE.md](M7-SCOPE.md) (frozen before
implementation against M6 closeout commit `ce83878`; not revised after seeing
results). The checkpoint stops at six languages: JavaScript, Python, Go, Rust,
C#, TypeScript. It makes no full-language, comprehensive Tree-sitter parity,
production-default, M5, or M8 claim.

- **Framework coverage (WP7.1–WP7.5):** Rust and C# now register opt-in
  generated engine frontends (`rust-generated`, `csharp-generated`) under
  `grammar-dev`; TypeScript is qualified through the existing shared JS/TS
  engine scanner/parser/spec core. All three new qualification languages
  support FullSyntax, Surface and Outline with schema-valid, exact-lossless,
  range-valid deterministic observations; all 182 final probe observations
  satisfy the invariants.
- **New-language real-world corpus (31 files):** Rust 12/12 FullSyntax
  Complete, C# 4/4 Complete, TypeScript 9/12 Complete (3 recovered with
  explicit diagnostics, same Complete set as baseline), and each conformance
  fixture Complete with zero diagnostics. TypeScript conformance changes from
  baseline `Partial("opaque_unsupported_syntax")` to Complete.
- **Existing practical coverage (unchanged frozen M6 60-file corpus):**
  FullSyntax Complete moves **11/60 → 15/60** (JavaScript 8→9, Python 1→2,
  Go 2→4): four newly Complete files with at least one in each language and
  zero baseline-Complete regressions. FullSyntax diagnostics fall JS 16→14,
  Python 283→192, Go 443→278. All 120 practical observations remain
  lossless/schema/range-valid; incomplete files retain explicit diagnostics.
- **Capability families added for practical coverage:** JS `in`/`instanceof`,
  object keyword keys/for-in forms and shared JS/TS parser fixes; Python
  chained assignment targets, `del`, slice forms, tuple/list/attribute/subscript
  for-targets, and adjacent string/f-string concatenation; Go type/declaration
  grammar and lexer additions guided by the frozen diagnostics.
- **Recovery, incremental and query gates:** recovery remains lossless with
  explicit diagnostics and reachable later declarations; incremental edits
  match fresh parsing structurally across plans; structural queries capture
  new-language nodes/ranges. FullSyntax conformance fixtures do not use the
  opaque-region projection path.
- **Reuse gate:** TypeScript reuses the JS/TS shared scanner/parser/spec core
  (targeted fixes remain shared, not duplicated). Rust and C# share the new
  `simple_generated` document/item/session/recovery orchestration and the
  existing generated-document, projection, checkpoint and registry machinery;
  language lexers, schemas, packages and cut markers remain explicit. The
  shared abstraction covers brace/semicolon item framing and projection only.
- **Verification:** `tools/check.sh` **PASS** (`397 passed / 0 failed / 4
  ignored`; format, architecture, Clippy default/analysis/grammar-dev,
  default/analysis tests, grammar qualification, package hygiene);
  serial full `cargo test --features grammar-dev -- --test-threads=1`
  **323 passed / 0 failed / 25 ignored**; `cargo check --no-default-features` **PASS**.
  `tests/m7_frontend_qualification.rs` covers conformance, recovery,
  incremental parity and structural queries for the three new frameworks;
  `tests/core_grammar_qualification.rs` includes all five generated table
  modules and added grammar-coverage fixtures.
- **Status/closeout:** frozen M7 gates **PASS within scope**, finite closeout
  audit **PASS**, and project owner accepted **M7 COMPLETE** within the frozen
  six-language first-checkpoint scope (2026-12-22; annotated tag
  `m7-six-language-checkpoint` on the final closeout commit). Frozen criteria
  in `docs/M7-SCOPE.md` were not changed after candidate results. M5 remains
  IMPLEMENTATION READY / Gate C OPEN / NOT PASS / F2/F3 OPEN; production
  defaults remain `outline`; M8 is not opened. Details and limitations:
  [QUALIFICATION.md](QUALIFICATION.md), [EXPERIMENTS.md](EXPERIMENTS.md),
  [EVIDENCE.md](EVIDENCE.md).
- **Generated vs shared procedural frontends:** the five generated frontends
  are `javascript-generated`, `python-generated`, `go-generated`,
  `rust-generated`, and `csharp-generated` (all opt-in under `grammar-dev`).
  TypeScript is the shared procedural/engine frontend registered as
  `typescript` on `javascript::typescript_frontend()` over the JS/TS core; it
  is not a sixth generated frontend. Framework qualification does not imply
  Pi/application readiness or production-default promotion.

## M8–M12 bounded scale closeout (2026-12-22)

Frozen scope, acceptance gates, corpus/oracle provenance, closeout results and
explicit non-claims: [M8-M12-SCOPE.md](M8-M12-SCOPE.md). Summary:

- **M8 package/shared lexing:** token-kind coverage validation in package
  resolution rejects unbound syntax tokens unless bound by fallback; shared
  declaration lexer `frontends/shared/decl_common.rs` is used by C/C++/Java.
- **M9 three new generated subset frontends:** `c-generated`,
  `cpp-generated`, `java-generated` under `grammar-dev`; conformance all plans
  Complete/0 diagnostics; frozen 12-file corpora per language all document
  invariants, FullSyntax Complete 12/12 each; recovery/incremental/schema and
  structural query gates pass (`tests/m9_frontend_qualification.rs`).
- **M10 mixed-language infrastructure:** `engine::mixed` (`parse_mixed`,
  `MixedDocument`, `map_selected_span`, `query_document`, `query_embedded`)
  exposes embedded regions, source maps, query routing and propagated limits.
- **M11 Vue/Svelte component frontends:** shared component lexer/parser with
  document structure nodes and explicit template/style opaque descriptors;
  frozen 12-file Vue and 12-file Svelte corpora all documents invariant-valid
  and FullSyntax Complete 12/12 each (embedded scripts: Vue 10/12 Complete,
  Svelte 12/12, incomplete ones carry explicit diagnostics); boundary/attribute/
  content edits converge and reroute (`tests/m11_frontend_qualification.rs`).
- **M12 consolidation:** `frontend_for_language` maps all 11 languages under
  `grammar-dev`; docs/evidence reconciled; verification matrix in
  `QUALIFICATION.md`.
- **Unchanged debt:** M5 Gate C/F2/F3 remain OPEN/NOT PASS; no performance
  benchmark, optimization or M13 expansion was performed. No full-language or
  Tree-sitter-parity claim is made.

### M8 bottleneck evidence handed off (existing findings only; no M8 implementation)

- **Grammar conflicts, ambiguity and branch caps:** final codegen reports
  `js_subset_lalr` conflicts=1 and `go_subset_lalr` conflicts=1; Python, Rust
  and C# report 0 (`.cache/m7/codegen_all.err`). The rejected broad Rust
  expression/GLR attempt hit unresolved conflicts and branch-cap failures
  before replacement by a deterministic subset grammar; the earlier Go
  function-literal/type ambiguity led to disabling checkpoint reuse rather than
  weakening contracts (ADR-017). M8 should study conflict/ambiguity causes,
  bounded GLR branch-cap behavior and whether deterministic subset expansion or
  targeted conflict resolution can widen coverage without weakening fallback
  or incremental reuse.
- **Shared frontend machinery:** `frontends/simple_generated.rs` (493 lines)
  already shares brace/semicolon item framing, generated-document, recovery,
  session/checkpoint and projection wiring for Rust/C#, while TypeScript
  shares the procedural JS/TS core under `javascript`. Lexers, schemas,
  packages, cut policies, E1 mapping and coverage fixtures remain
  language-specific (M7 qualification caught missing JS `in`/`instanceof` and
  Python `DEL` mappings); one pre-existing Python Outline observation remains
  `Partial("generated_projection_token_mapping")`. M8 should assess
  package-derived token/cut mapping and shared frontend interfaces where
  semantics genuinely match, without duplicating JS knowledge or weakening
  no-opaque FullSyntax conformance.
- **Authoring productivity and generated-table footprint:** M7 closed five
  packages in about 118 minutes. Final five-module codegen produces dense
  tables totaling 1,299,870 bytes and `generated_tables.rs` changed by roughly
  20.7k lines; the grammar qualification suite takes about 246–276 s.
  Coverage-fixture and mapping edits were needed alongside grammar changes.
  M8 should study codegen/table size, refresh latency, static initialization
  footprint and authoring feedback cost before adding more languages or
  grammar scope.
- **Incremental execution:** M7 TS incremental lexing now routes through the
  shared `TsLexer`, and M7 incremental parity tests pass across plans, but no
  M7 latency benchmark was run. Existing M5 Gate C remains OPEN / NOT PASS
  (for example `go-generated` incremental median/p95 1.956x/1.602x against
  Tree-sitter); M8 needs matched evidence before any optimization or promotion.
- **Memory and retention:** no M7 performance/memory measurement was made.
  Existing evidence records a generated-JavaScript peak-memory delta of
  1.431x in the M5 Gate C batch, and retained-byte accounting is logical/live
  storage rather than RSS (M4). The ~1.30 MB dense table total, generated
  entry/session state and checkpoint retention costs need matched M8
  measurement and allocation attribution before design changes.
- **Application priority:** current evidence supports structural outline,
  diagnostics, incremental parity, queries and precise ranges for the bounded
  qualification scope, not full-language completeness, comprehensive
  Tree-sitter parity or Pi application readiness. Three TypeScript real-world
  files remain recovered with explicit diagnostics and 45/60 practical
  JS/Python/Go files remain incomplete.


## M13-B architectural evolution (2026-12-23; owner-approved scope exception)

M13-A remains COMPLETE in its bounded scope. M13-B is **TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION**, with annotated tag `m13b-architectural-evolution`. H3 removes redundant checkpoint-offset storage; H4 v2 qualifies one Go function-literal capability, factors file items from block statements and restores parser checkpoint resumes; H5 adds source-aware unresolved-conflict diagnostics. The final serial suite passes 339 tests (25 ignored, 0 failed). The frozen one-implementation H4 cap was exceeded; two earlier compile-only sketches have unpredeclared experiment classification. Campaign-level budget compliance is not declared PASS. M5 Gate C remains OPEN / NOT PASS, F2/F3 remain OPEN; no formal Gate C batch, 12th frontend, default change or M13-C was opened. M14 was not opened at this historical M13-B closeout; a separate M14 campaign followed.

## 2026-12-23 status — M15/M16

M15 is **COMPLETE within the frozen bounded Pi-integration scope**. The
extension/helper, stale guard, frozen workspace, resource gate, regressions,
independent oracles, and docs passed; see [M15-M16-SCOPE.md](M15-M16-SCOPE.md).
M16 is **PARTIAL**: Tasks 2–4 passed, but the one Task 1 matched pair did not
meet its token-reduction or task-success gates, and the memory-targeted B
workflow was unavailable. The M14 measurement-sequencing caveat remains
explicit. The qualified M15 closeout is committed and pushed under annotated
tag `m15-pi-integration`; M16 is partial and has no completion tag.

Reopen M16 only with the required Pi Lens/memory target available and a new
frozen, resource-sampled matched pair that can test the existing token and
task-success thresholds; do not infer parity from syntax feedback. M5 Gate C,
F2 and F3 remain OPEN / NOT PASS. No new M17 work is implied by this closeout.


## 2026-12-24 status — M22 adaptive scale evolution

M22 is **PARTIAL**: it passed the frozen primary scale envelope for the 11-language lexical
relationship engine: 1k/10k-file workspaces, 1 MiB file edit within the 50 ms
max, 10k cross-file impact p95 within target, 100k-edit accelerated stability,
and explicit scale/coverage/incomplete reporting. Stretch limits remain open:
50k-file RSS 243 MiB (target 128 MiB, below 256 MiB max) and 5 MiB file edit
p95 426 ms / 475 MiB RSS (explicit limitation); no coverage reduction or
language/dependency/default change was used to claim targets. See
[M22-SCALE.md](M22-SCALE.md). Historical M5 Gate C / F2 / F3 remain
OPEN / NOT PASS; no new milestone is implied by this closeout.


## 2026-12-24 continuation — M23 scale evolution (partial)

M23 is **PARTIAL**: H1–H3 passed frozen acceptance criteria and reduced
5 MiB helper edit p95 from 426.20 ms / 475.25 MiB to 144.34 ms / 384.28 MiB
with Complete incremental reuse, plus 10k/1 MiB/50k registration improvements;
stretch ceilings remain unmet (5 MiB latency/memory, 50k RSS 243 MiB) and no
completion tag exists. Remaining ranked candidates: in-place append lexer,
O(edit) reuse/root rebuild, 50k workspace columnar/name-index redesign, and
explicit import-alias binding facts. See
[M23-SCALE-CONTINUATION.md](M23-SCALE-CONTINUATION.md). Historical M5/M16 and
M17–M22 qualification debt unchanged.


## 2026-12-24 — M24 prefix-preserving lex checkpoint (partial)

M24 accepted H5 in-place prefix-preserving JS/TS lexing: isolated 5 MiB lex
60.16 -> 0.011 ms, helper 5 MiB p50 112.77 -> 79.65 ms, RSS 384.28 ->
307.68 MiB, with 11 incremental-lex tests and canonical check required.
Remaining ranked frontiers: direct tree reuse for token-identical edits,
suffix span merge appends, columnar 50k representation, explicit import-alias
binding facts; M24 PARTIAL, no tag. See
[M24-SCALE-EVOLUTION.md](M24-SCALE-EVOLUTION.md).


## 2026-12-24 — M25 trivia tree reuse checkpoint (partial)

M25 accepted H6 verified direct tree reuse for trivia-only document-invariant
edits: 5 MiB marker apply ~50 -> 0.7–2.7 ms, helper p50 79.65 -> 25.06 ms,
RSS 307.68 -> 300.86 MiB, middle comment/code and randomized fresh-equivalence
tests pass. Remaining: changed-boundary suffix-span replacement, localized
general reuse/tree reconstruction, 50k columnar representation, explicit
import-alias binding facts. M25 PARTIAL, no tag; see
[M25-SCALE-EVOLUTION.md](M25-SCALE-EVOLUTION.md).


## 2026-12-24 — M26 parse-invariant literal reuse and suffix convergence (partial)

M26 accepted H7/H8: middle literal edits reuse verified tree directly and
same-length suffix lexing converges early; 5 MiB middle number 76.18 -> 6.75 ms,
identifier 130.11 -> 61.66 ms while insertion/deletion remain 107–115 ms.
Remaining: localized non-trivia insertion/deletion tree reconstruction, 50k
columnar representation, explicit relationship import/qualified binding facts.
M26 PARTIAL, no tag; see [M26-SCALE-EVOLUTION.md](M26-SCALE-EVOLUTION.md).
