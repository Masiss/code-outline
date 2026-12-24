# M29 — System-wide Intelligence & Production Evolution

Status: **COMPLETED at final implementation checkpoint `849cfe4`** (pushed to
`origin/main`; closure documentation follows). Baseline `e5d8d14` (M28 close).
Target budget 8 hours, maximum 10 hours. Campaign start recorded
2026-12-25T00:02+07:00 (target end 08:02, hard stop 10:02); closure audit at
2026-12-25 ~06:56 (+07:00), elapsed ~6h54m wall clock (includes the pause
between continuation verification ~03:10 and this closure audit), ~1h06m of
target remaining / ~3h06m hard-cap remaining. First closure
`9f22257`/`20fe670` is preserved below.

## Product direction

Evolve the framework from bounded lexical/structural relationship candidates
toward a flow-aware, hierarchy-aware, cross-file semantic fact layer that
prevents, detects and supports repair of coding errors across the full agent
lifecycle, while keeping the core engine, explicit feature boundaries,
bounded memory/latency, and lossless contracts intact.

## Current baseline evidence (read before planning)

- `docs/M28-REPORT.md` / `docs/M28-SCOPE.md` close M28 at `0983ff1` with
  `WrongArity`, `WrongArgumentType`, `WrongReturnType`, `MissingReturn`,
  `UnexpectedReturnValue`, `WrongInitializerType`, `CallNonCallable` checks,
  sparse semantic side table (contracts/returns/declaration types/variables),
  typed receivers (local/parameter/constructor), nested JS/TS callables,
  bounded scale-mode on-demand checks and Pi helper/extension feedback.
- M28 closure records 13 explicit limits-probe gaps with 0 findings:
  partial return paths, unreachable code, assignment flow, cross-file return
  propagation, generics, overloads, interface/inheritance conformance,
  nullability, macros, unbound names, cross-file return contracts,
  Go interface satisfaction, missing member/override checks.
- Known conservative boundaries: 3,058 unresolved call candidates in the
  148-file corpus; 76 uncertain `MissingModule`; scale checks capped at
  9 files / 8 targets / 2 MiB; compact snapshots deliberately omit semantics
  and qualified member names.

## Objectives and acceptance gates

1. **Control-flow & data-flow semantics.** Add bounded flow facts and
   checks for partial return paths, unreachable statements, assignment
   type mismatches and flow-sensitive variable/argument types, with clean
   false-positive gates across all 11 languages.
2. **Hierarchy, overload & cross-file type semantics.** Resolve inherited
   members, overload sets, interface/conformance gaps and same/cross-file
   return-type propagation conservatively without noise.
3. **11-frontend depth/coverage.** Verify every new rule across all 11
   frontends with positive/negative and real-world fixtures; close
   extraction gaps discovered by probes.
4. **Lifecycle prevention/repair.** Expose stable, useful diagnostics and
   repair support through application API + Pi helper/extension; keep scale
   mode and memory ceilings (50k helper HWM <= 160 MiB).
5. **Architecture/performance.** Keep files within architecture limits,
   no retained-source growth, and no meaningful regression on M28 synthetic
   and 148-file corpus checks (bounded operation).
6. **Qualification.** Repeated 11-language seeded workflows, independent
   limits probe rerun, real corpus precision gate (0 certain false
   positives), `tools/check.sh` exit 0, helper/extension tests, evidence
   receipts in `.cache/m29/`, commit and push verified checkpoints.

## Hypotheses

- H1: A compact statement-level flow analysis over existing tokens can close
  partial-return / unreachable / assignment-flow gaps with bounded facts and
  near-zero false positives if conservative on unknown constructs.
- H2: Flow-sensitive argument classification (identifier -> known literal or
  declared type, invalidated by unknown reassignment) reduces misses without
  changing check latency or snapshot memory ceilings.
- H3: Heritage/overload metadata in the sparse semantic table enables
  inherited-member and overload-aware call checks while keeping compact index
  snapshots empty.
- H4: Cross-file simple type-name return propagation enables typed receiver
  resolution for factory functions without full type inference.
- H5: Pi lifecycle value increases mainly via repair-oriented findings
  (located fixes/messages), not more check kinds alone; precision stays the
  primary gate.

## Research/iteration log

### 2026-12-25 00:02 — Baseline inspection
- Read M28 scope/report, architecture, qualification, relationship/checks
  source, token/analyzer/extraction/resolution, helper/extension.
- Root causes confirmed: analyzer records only literal classification at
  declarations/returns; no statement control flow, no assignment facts, no
  heritage/overload metadata, contracts only explicit primitive annotations.
- Prioritized iteration 1: bounded flow analysis (return completeness,
  unreachable statements), assignment facts and flow-sensitive identifier
  argument types, tests across 11 languages.

### Budget log
- Start: 2026-12-25T00:02+07:00. Remaining target: 8h; hard remaining: 10h.

### Iteration 1 (2026-12-25 ~00:50) — flow analysis, assignment and identifier argument flow
- Implemented bounded statement-level control flow for brace languages and Python logical lines: definite fallthrough (partial return), unreachable statements, conservative unknown handling for switch/match, try/catch, loops with break, preprocessor directives, Go labels and Rust nested items/attributes.
- Added assignment facts (simple literal assignments, invalidation on non-literal RHS) with `WrongAssignmentType`; flow-sensitive identifier argument classification using latest assignment/initializer/declaration type (invalidated conservatively); variable facts now retain unannotated literal bindings.
- New CheckKinds/Evidence: `WrongAssignmentType`, `UnreachableCode`, `Evidence::FlowFact/AssignmentFact`.
- Tests: `tests/application_flow_analysis.rs` 5 tests across 11 languages (positive/negative, assignments, identifier argument flow with reassignment, conservative clean cases).
- Corpus precision: all findings reduced to 0 on 148-file corpus (`corpus-full5`: only MissingModule=76 unchanged; no new certain/uncertain flow findings; check benchmark ~99-112 ms within M28 range). Limits probe now closes 3/13 gaps (partial return, unreachable, assignment mismatch).

### Iteration 2 (2026-12-25 ~01:30) — return propagation, overloads, heritage
- Return expression facts (`ReturnExprKind::Identifier/Call`) + inferred primitive return contracts; return checks resolve identifier flow and same-file/cross-file call contracts (closes same-file and cross-file return-contract gaps). Conservative on compound expressions and Go comparison returns.
- Overload candidate sets (`ResolvedCallTarget::Overloads`) for same-file/qualified/typed-receiver/member imports; checks accept any arity/type-compatible candidate and report `WrongArity`/`WrongArgumentType` only when none matches (Java/C#/C++).
- Heritage extraction for class/interface headers (extends/implements/C#/C++ colon/Python bases), heritage-aware member lookup across local/imported bases (closes inherited-member arity gap), interface conformance `MissingInterfaceMember` (closes interface implementation gap), `IncompatibleOverride` arity/parameter/return compatibility (closes override gap), and conservative `MissingMember` for `this`/`self` calls with fully resolved heritage (closes missing-member gap).
- Corpus precision remains 0 flow/return/heritage findings (`corpus_full`: only 76 uncertain MissingModule unchanged). Limits probe closes 9/13 cases (remaining: generic containers, nullability, unbound names, Go interface satisfaction).
- Tests: `tests/application_semantic_depth.rs` 7 tests (return propagation across typed 10 languages, cross-file contracts, overloads, inherited methods, interface conformance, overrides, missing member, cross-file heritage, conservative compound expressions).

### Iteration 3 (2026-12-25 ~01:00) — container element types and resolution hardening
- Added primitive container/array annotation classification (`Array<T>`, `T[]`, `list`/`List`/`Sequence`/`Set`, `Vec<T>`, `[]T`, Java/C# `List`/`Collection` and boxed primitives) while keeping nested/compound containers `Unknown`.
- Propagated array-literal element categories into function argument checks; `WrongArgumentType` now catches scalar-vs-array element mismatches across supported languages without claiming generic inference.
- Added `tests/application_semantic_depth.rs` container coverage and retained clean conservative cases.

### Iteration 4 (2026-12-25 ~01:35) — nullable access and repair-oriented lifecycle
- Added `NullableAccessFact` with conservative annotation parsing (TS/Vue/Svelte `T | null/undefined`, Python `Optional[T]`) and `PossibleNullAccess` checks; guards, optional chaining, concrete initializers and prior assignments suppress the diagnostic.
- Added machine-actionable `CheckFix {range, replacement}` for unambiguous typos; helper protocol emits `fix` and Pi post-edit/context feedback renders `=>replacement`; helper/extension tests verify applying the fix clears the finding.
- Optimized hot paths: binary-search token/function/return-expression lookups, skip return-expression resolution for unknown expected returns, removed per-check heritage clone.
- Limits probe now closes 11/13 M28 gaps (remaining: unbound identifier, Go interface satisfaction); corpus remains zero certain false positives with 76 uncertain `MissingModule`.

### Iteration 5 (2026-12-25 ~01:50) — 11-frontend coverage and generated frontend evolution
- Probed generated Python/JS frontends and found documentation stale: Python `match`/`case`, walrus expressions, triple-quoted strings and nested f-string format specs already parse; JS optional chaining/nullish/destructuring/defaults already parse.
- Added `python_match.py`, `python_modern2.py`, `javascript_patterns.js` and `javascript_modern2.js` to lossless full/projection and incremental-parity qualification; replaced stale `python_gap.py` with actual gaps (`except*`, async comprehension).
- Extended JS grammar with object-pattern property alias defaults and rest parameters; regenerated tables via `grammar_codegen` (503 states, 1 unchanged conflict), verified with the grammar-dev real-world coverage suite (14 passed).
- Updated `README.md` generated-frontend capability table and gap list to verified behavior.

### Iteration 6 (2026-12-25 ~02:00) — qualification, lifecycle tests, performance/memory
- Added `tests/application_m29_qualification.rs`: repeated 11-language bad→repair→recheck workflows (3 cycles), independent 14-task semantic suite with both cross-file update orders, and 148-file corpus zero-certain-false-positive gate (all 3 passed).
- Helper coverage: added end-to-end fix repair test, flow/heritage/nullability context checks and scale-mode schema coverage (41 protocol + 3 process tests passed); extension tests 17 passed with fix rendering.
- Measurements recorded in `.cache/m29/qualification/measurements.txt`: paired check benchmark +3.8–8.6% corpus / +2.5–4.3% synthetic under noisy host load, full-snapshot HWM ~+6%; helper 10k/50k HWM +0.9%/+0.16% (141,624 KiB = 138.3 MiB <= 160 MiB), retained logical bytes unchanged, no throughput claim from single noisy run.
- Canonical gate `tools/check.sh` and closure recorded in `docs/QUALIFICATION.md`, `docs/EVIDENCE.md` and [M29-REPORT.md](M29-REPORT.md).

## Closure record

- Status: **COMPLETED** at implementation checkpoint `9f22257` (pushed to
`origin/main`); baseline `e5d8d14` preserved.
- Acceptance gates: (1) control-flow/data-flow facts/checks delivered; (2) heritage/overload/interface/return/container semantics delivered conservatively; (3) all 11 languages covered and generated-frontend support expanded/verified; (4) `CheckFix`/Pi repair lifecycle delivered and helper scale ceilings preserved; (5) architecture size/clippy gates and bounded performance verified; (6) repeated/independent/corpus/helper/extension qualification and evidence receipts recorded.
- Explicit remaining limits: unbound identifier (requires builtin/module/global model), implicit Go interface satisfaction (requires usage site), no full CFG/type inference/macros, bounded check latency overhead and documented generated-frontend gaps.
- Budget: elapsed ~1.1h of 8h target; remaining budget not required to stop at gate completion. Historical unresolved gates unchanged.

---

# M29 continuation after verified checkpoint `20fe670` (2026-12-25 ~01:33)

The first M29 closure is retained as an earlier verified checkpoint; the
campaign continues without resetting the global 8h target / 10h hard budget.

## Reassessment and root causes

The M29 semantic/checker layer closed 11/13 limits-probe gaps, but scaling
probes and code audit exposed architectural debt that the capability expansion
made urgent:

1. **Workspace resolution was all-pairs.** `RelationshipWorkspace::checks`
   handed every snapshot to `check_file`; `resolved_targets` and resolution
   helpers scanned all targets per import/usage; cross-file impact on
   `upsert` scanned all snapshots. Measured active workspace upsert scaling
   was quadratic (50→801 files: ~2.6→435 ms indexing; average check
   ~0.02→1.2 ms/file). Scale `collect_target_paths` likewise scanned every
   compact index path per import, and reconstructed shared target snapshots
   repeatedly per check file.
2. **Checks and dependency invalidation were recomputed from scratch.** Every
   helper `sync`/`context` call reran checks for primary/affected files even
   when own source, dependency closure and same-directory export surface were
   unchanged. A changed file only propagated checks to
   `cross_file_affected` lexical usages, not all reverse importers (interface
   or cross-file contract edits in imported files could miss dependent files).
3. **Intelligence facts were fragmented across layers.** Bounded workspace,
   compact scale index and helper document runtime kept separate path/name/
   behavior indexes; bounded workspace had no incremental path/usage/index
   caches and lacked the trivia-tail semantic reuse already present in the
   compact index.
4. **Frontend gaps were partially stale.** Generated Python still rejected
   `except*` and async comprehensions while match/walrus/triple/f-string
   support was verified; generated JS now supports object alias defaults and
   rest params from the first continuation.

## Continuation frontiers and hypotheses

- **F1 Unified workspace path/dependency index (bounded + compact):** shared
  candidate key derivation verified by authoritative `import_resolves_to`;
  suffix/basename/directory keys replace all-path scans in both bounded and
  scale resolution. *H:* candidate lookup preserves exact resolution results
  while making check/index cost independent of unrelated workspace files.
- **F2 Scoped resolution + incremental recomputation:** check targets limited
  to transitive dependency closure, same-directory export facts served by an
  incremental export index, cached reports content-addressed by own/dependency
  signatures and directory export fingerprint; bounded semantic snapshot
  reuse for tail-only trivia edits. *H:* repeated edits/checks avoid
  rescanning/reparsing unrelated files with no correctness loss.
- **F3 Lifecycle coherence:** reverse import dependents propagated into helper
  live-check scope; scale checks share bounded snapshot cache and path index;
  Pi helper/extension continue to surface machine-actionable findings/fixes.
  *H:* post-edit feedback catches cross-file contract/interface breakage in
  hidden dependents that old lexical-impact propagation missed.
- **F4 11-frontend depth:** close concrete generated Python gaps (`except*`,
  async comprehensions) with grammar/codegen/coverage/projection/incremental
  qualification and accurate documented gap list.
- **F5 Actual Pi workflow qualification:** repeated native vs M29 checkpoint
  vs candidate trials on hidden-dependent interface/return-contract tasks
  (plus clean no-op/repair controls), measuring verify rate, tool calls,
  notes and tokens; no broad model-quality claim.

## Continuation progress log

### Iteration 7 (2026-12-25 ~02:10) — workspace intelligence architecture
- Added shared `relationship/path_index.rs`: exact relative candidate paths
  for JS/Python plus compact basename/parent-dir key lookup for all 11
  languages, verified by `import_resolves_to`; candidate superset equivalence
  tested against full path scans.
- Evolved `RelationshipWorkspace` with `WorkspaceKnowledge`: incremental path
  index, same-directory export/symbol index, usage-name/import-key indexes,
  content-addressed check report cache (`checks_cached`) with hit/miss
  observability and dependency-scoped checks; active upsert now consults
  candidate indexes instead of scanning all snapshots; tail-trivia semantic
  reuse added to bounded active updates.
- Evolved `RelationshipIndex` with compact path-key membership table (bounded
  retained accounting) and `resolve_import_targets`; helper scale checks now
  share bounded snapshot cache across checked files and use indexed resolution.
- Added workspace reverse dependency API `dependent_paths`; bounded helper
  includes reverse dependents in live-check scope. Added
  `tests/application_workspace_intelligence.rs` (scoped-vs-baseline
  equivalence across 11 languages, cache invalidation, alias dependency
  discovery, trivia reuse).
- Measured workspace probe: upsert indexing 801 files ~12.8 ms (linear vs
  435 ms quadratic before); average scoped checks ~0.011 ms (vs ~1.2 ms);
  rename impact bounded by max affected entries.

### Iteration 8 (2026-12-25 ~02:20) — Python generated frontend depth
- Added `except*` variants and async comprehensions (`ASYNC FOR`) to
  `python_subset.gr`; fixed field annotations, regenerated tables via
  `grammar_codegen` (Python 526 states / 314 productions / 0 conflicts).
- Added fixture coverage in `python_modern2.py` (except*/async comprehension)
  with projections/incremental edits; replaced `python_gap.py` with genuine
  remaining PEP 695 type-parameter gap; updated README gap description.

### Iteration 9 (2026-12-25 ~02:05) — actual Pi workflow trials
- Built M29 hidden-dependent tasks (imported interface method added in
  `contract.ts` with unmentioned `quartz.ts` implementation; TypeScript and
  Python return-type contract changes cascading through hidden callers).
- Two repeats × three hidden tasks × three conditions (`native`,
  `checkpoint_m29`, `candidate_m29`) plus explicit nullable control:
  native 0/6, checkpoint 4/6, candidate 6/6; control 1/1 each.
- Candidate reverse-dependency check notes were the differentiator for the
  imported-interface task; cross-file heritage findings now certain only when
  target coverage is complete. Raw receipts `.cache/m29/live/`.

### Iteration 10 (2026-12-25 ~02:10) — performance qualification
- Final workspace scale probe 51→801 files: index 0.985→13.955 ms linear,
  avg checks 0.012 ms/file, bounded rename 0.392 ms at 801 files.
- Scale helper 10k single paired runs (noisy shared host): final-source edit
  p50 0.333→0.350 ms (+0.017 ms; earlier continuation run 0.416 ms), RSS
  +468 KiB; context-mem RSS +496 KiB. No speedup claim; memory well below
  ceiling.
- Split workspace check/cache methods into `workspace/checks.rs` to stay under
  the repository's 600-line review budget; architecture module boundary kept
  private to the workspace owner.

### Iteration 11 (2026-12-25 ~02:25) — initializer/assignment expression type flow
- Extended simple variable facts to retain a bounded initializer expression
  span for identifier/call shapes (not only literals) without adding new
  semantic tables; existing guarded usage facts supply the resolved call/
  identifier shape.
- Check-layer type resolution now follows bounded (depth 4) initializer and
  assignment expression chains: WrongInitializerType catches cross-file call
  return mismatches; WrongAssignmentType and WrongReturnType follow
  `const y = value(); return y` chains, including cached workspace checks
  invalidated by exporter contract changes. Conservative: only concrete
  unique resolved types are used; unknown/ambiguous expressions stay clean.
- Added `tests/application_initializer_flow.rs` (TS/Python/Go/JS cases, clean
  controls, cross-file cache invalidation). Existing semantic/flow/M29
  qualification/corpus precision suites all passed; 148-file corpus still has
  zero new certain findings. Two more live binding-chain tasks (TS/Python):
  native 0/2, checkpoint 2/2 with 2 check notes, candidate 2/2 with 4 check
  notes (explicit wrong_return_type at hidden binding before editing).
  Cumulative continuation live trials: 5 hidden tasks (8 hidden trials/
  condition) + 1 nullable control trial: native 1/9, checkpoint 7/9,
  candidate 9/9. Final canonical gate exit 0 (qualification 288.12 s);
  helper 42+3, extension 17, no-default clean; full serial grammar-dev
  347 passed / 25 ignored / 0 failed.

### Iteration 12 (2026-12-25 ~02:45) — Python PEP 695 type parameters
- Closed the documented Python generated-frontend gap: type parameter lists on
  `def` (including async), `class` (with/without bases) and contextual `type`
  aliases, supporting bounds, defaults, bound+default, trailing comma, `*Ts`
  and `**P` defaults. Invalid bound forms on `*Ts`/`**P` are intentionally not
  accepted.
- Regenerated tables via `grammar_codegen` (Python 564 states, 94 terminals,
  113 nonterminals, 330 productions, 0 conflicts); coverage corpus exercises
  every new production; fixture `python_modern2.py` adds generic
  function/class/type alias with projections and incremental edits.
- `python_gap.py` now documents match guards as a genuine remaining gap;
  `real_world_frontend_coverage` 14 passed; grammar coverage passed (36.49 s). Final canonical gate qualification 298.63 s and full
  serial grammar-dev suite 347 passed / 25 ignored / 0 failed after PEP 695.


## Final closure audit — 2026-12-25, checkpoint `849cfe4`

Implementation checkpoint `849cfe4` (pushed to `origin/main`) contains the
first M29 closure (`9f22257`/`20fe670`), the continuation architecture/live
work (`dc62918`) and the Python PEP 695 frontend follow-on (`93c3de1`).
Original acceptance gates reconciled:

| Gate | Final status | Evidence / limits |
| --- | --- | --- |
| 1. Control/data-flow semantics | Met conservatively | `MissingReturn`, `UnreachableCode`, `WrongAssignmentType`, flow-sensitive arg types, initializer/assignment/return expression chains; semantic/flow tests and 11-language qualification pass; no full CFG/narrowing. |
| 2. Hierarchy/overload/cross-file types | Met conservatively | Heritage/interface/override/overload/member checks, return propagation, initializer/assignment call chains; cross-file heritage certain only when target snapshot complete; no generics/full inference. |
| 3. 11-frontend depth/coverage | Met with listed gaps | 11-language positive/negative/repair workflows pass; generated Python `except*`/async comprehensions/PEP 695 closed; frontend coverage 14 pass; grammar coverage pass; remaining Python match guards/parenthesized with, JS labels/JSX/TS/tagged templates, Go/other subset gaps documented. |
| 4. Lifecycle prevention/repair + envelopes | Met | `CheckFix`, helper/extension post-edit feedback, reverse dependency propagation, hidden-dependent findings; helper 42 protocol + 3 process, extension 17; final 50k helper HWM 144,152 KiB (140.8 MiB <=160 MiB), retained logical bytes unchanged, zero rejected files. |
| 5. Architecture/performance | Met with trade-offs | File limits/architecture rules and Clippy matrices pass; no retained source text; final workspace 801-file indexing 11.983 ms check avg 0.012 ms, bounded rename impact capped at 64; 148-file checks 42.174 ms / synthetic 0.098 ms with 76 uncertain only; final check HWM 23,136 KiB (+~3 MiB vs first closure) and scale helper 50k HWM +2.5 MiB are recorded trade-offs, sub-millisecond helper edits unchanged in order. |
| 6. Qualification | Met | Final `tools/check.sh` exit 0 (qualification 298.63 s); full grammar-dev 347 passed/25 ignored/0 failed; targeted application suites, helper/extension, no-default clean; 148-file corpus zero certain findings; limits probe 11/13; receipts under `.cache/m29/`; checkpoints pushed. |

Remaining bottlenecks/frontiers: conservative lexical resolution (unbound
identifier and implicit Go interface satisfaction intentionally unchecked;
76 uncertain `MissingModule` in corpus), no full CFG/type inference/generics/
macros, initializer propagation only simple identifier/call shapes depth 4,
scale checks compact/no semantics, bounded impact truncation at 64, and small
single-model repeated Pi workflow samples (9 trials/condition). These are
accepted limits, not hidden failures.
