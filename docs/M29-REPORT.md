# M29 — System-wide Intelligence & Production Evolution Report

Status: **COMPLETED at final implementation checkpoint `849cfe4`** (pushed to
`origin/main`; baseline `e5d8d14` preserved). First closure `9f22257` (then
`20fe670`); continuation architecture/live work `dc62918`; Python PEP 695
follow-on `93c3de1`; closure audit below.
Scope, hypotheses and budget live in [M29-SCOPE.md](M29-SCOPE.md). Raw receipts
are under `.cache/m29/` (ignored, not committed).

## Research findings

1. **The analyzer had rich syntax but almost no semantic facts.** M28 checks
   relied on literal values at declarations/returns and local imported names.
   Missing statement flow, assignment state, heritage/overload metadata and
   return-expression propagation accounted for 13/13 documented limits-probe
   gaps. A sparse semantic side table over existing lossless tokens was the
   smallest shared mechanism that could close most gaps without a compiler or
   full type inference.
2. **The same token-level facts serve 11 languages.** Statement flow,
   assignments, parameter/return classification, container element categories,
   heritage headers and nullable annotations are detectable from existing
   lexical/outline structures. Compact/scale snapshots omit semantics, so the
   50k helper memory envelope is unchanged in logical retained bytes.
3. **Most remaining noise risk is resolution, not syntax.** Real corpus checks
   showed zero new findings after each iteration by requiring unique/complete
   targets, precise heritage metadata, concrete primitive categories and
   conservative guards before emitting semantic diagnostics.
4. **Repair usability was incomplete.** Checks had locations and messages but no
   machine-actionable fix. Adding a bounded `fix {range, replacement}` on
   unambiguous typos makes Pi post-edit feedback directly repairable while
   preserving the compact text format (`=>replacement`).
5. **Frontend gap documentation was stale and some modern syntax was already
   supported.** Generated Python already parsed `match`/`case`, walrus named
   expressions, triple-quoted strings and nested f-string format specs;
   generated JS already parsed optional chaining, nullish coalescing and
   destructuring/defaults. The gap fixture conflated supported match/walrus
   syntax with an invalid standalone walrus statement. True current gaps are
   `except*`/async comprehensions (Python) and tagged templates/labels/JSX/TS
   (JS). Object property alias defaults and rest parameters were genuine JS
   grammar gaps and are now closed through `grammar_codegen`.

## Implemented evolution

### Semantic facts and checks

- Bounded statement-level flow (`MissingReturn`, `UnreachableCode`) for brace
  languages and Python logical lines; conservative handling of loops, breaks,
  switch/match, try/catch and preprocessor directives.
- Assignment facts and `WrongAssignmentType`; flow-sensitive identifier
  argument/literal classification invalidated on unknown reassignment.
- Return-expression facts (identifier/call) with same-file and cross-file
  primitive return propagation and `WrongReturnType` / `MissingReturn` checks.
- Container element categories (`Array<T>`, `T[]`, list/tuple/set wrappers,
  `Vec<T>`, `[]T`, Java/C# boxed primitives) so mismatched array literals are
  detected without claiming generic inference.
- Heritage extraction (`extends`/`implements`, C#/C++ colon, Python bases) and
  overload candidate sets; inherited-member lookup, `WrongArity`,
  `WrongArgumentType`, `MissingInterfaceMember`, `IncompatibleOverride` and
  conservative `MissingMember`.
- Conservative nullable member-access facts (`PossibleNullAccess`) for explicit
  TS/Vue/Svelte union-null and Python `Optional` annotations, skipped under
  guards, optional chaining, concrete initializers or prior assignment.
- Bounded `CheckFix` metadata in application checks, helper protocol, and Pi
  post-edit/context formatting (`=>replacement`) for unambiguous typo repairs.
- Hot-path optimizations: binary-search token/function/return lookups and skip
  return-expression resolution when expected return type is unknown.

### 11-frontend coverage and generated frontends

- Added positive/negative flow, assignment, argument, return, container,
  heritage, overload, nullability and repair tests across all 11 languages
  (JavaScript, TypeScript, Python, Rust, Go, Java, C#, C, C++, Vue, Svelte).
- Generated frontends: added `python_match.py`, `python_modern2.py`,
  `javascript_patterns.js`, `javascript_modern2.js` to lossless full/projection
  and incremental-parity qualification; replaced stale `python_gap.py` content
  with real gaps (`except*`, async comprehension).
- Extended `grammars/js_subset.gr` with object-pattern property alias defaults
  and rest parameters; regenerated `src/engine/grammar/generated_tables.rs`
  with `grammar_codegen` (JS states 503, conflicts 1 unchanged).
- Updated `README.md` capability table to match verified support and gaps.

### Lifecycle / Pi integration

- Application API `CheckFinding.fix`; helper protocol compact output keeps
  `suggestion`/`fix` and exposes fix data for consumers.
- Pi extension renders `=>replacement` in check summaries and tests verify the
  fix can be applied end-to-end to clear a typo.
- Helper tests now cover new flow/heritage/nullability findings in default and
  scale profiles, plus lifecycle repair application.

## Qualification evidence

- `tests/application_semantic_depth.rs`: 10 passed (return propagation across
  typed languages, cross-file contracts, overloads, inheritance/interface/
  overrides/missing member, containers, nullability, conservative clean cases).
- `tests/application_flow_analysis.rs`: 5 passed.
- `tests/application_m29_qualification.rs`: 3 passed — repeated 11-language
  bad→repair→recheck workflows (3 cycles each), 14 independent semantic tasks
  including both cross-file update orders, and the 148-file real-world corpus
  precision gate (zero certain findings; uncertain `MissingModule` <= 76).
- Limits probe: **11/13** M28 gaps now produce findings (remaining: unbound
  identifier and Go interface satisfaction; see limitations).
- Corpus: zero non-`MissingModule` findings; 76 uncertain `MissingModule`
  unchanged across check probe/qualification.
- Generated frontend coverage: 14 passed (`real_world_frontend_coverage`),
  including new Python/JS modern fixtures, projections and incremental edits.
- Helper: 41 protocol + 3 process tests passed; extension: 17 passed.
- Canonical gate: `tools/check.sh` exit 0 (`.cache/m29/qualification/check.log`):
  rustfmt, architecture rules 5, all Clippy feature matrices `-D warnings`,
  default/analysis/application/mixed/serde tests, grammar-dev qualification
  7 passed in 280.70 s, package hygiene. Full grammar-dev suite (`cargo test --features grammar-dev --
  --test-threads=1`) exit 0: 347 passed, 0 failed, 25 ignored
  (`.cache/m29/qualification/grammar-dev-full.log`); no-default check exit 0.

## Performance and memory

Host state: before measurements load average 4.20/4.40/4.12 with two `cc1plus`
at ~100% CPU; after load 8.42/5.57/4.55 with two `cc1plus` ~100% and shared
`zg` ~106%; measurements are single paired runs and noisy.

- 148-file corpus checks (two paired old/new runs): 111.874→116.090 ms (+3.8%)
  and 116.353→126.345 ms (+8.6%); synthetic 37,615-byte file checks
  0.725→0.743 ms (+2.5%) and 0.774→0.807 ms (+4.3%). Full-snapshot HWM roughly
  18.9→20.1 MiB (+~6%) due to added semantic facts; flag likely within host
  noise, small bounded regression, not a demonstrated speedup.
- Helper scale memory ceilings preserved: 10k HWM 31,436→31,716 KiB (+0.9%),
  50k HWM 141,404→141,624 KiB (+0.16%, 138.3 MiB <= 160 MiB); retained logical
  bytes unchanged (10k 31,799,968; 50k 164,875,148; zero rejected).
- Scale helper elapsed time was measured once under higher host load
  (5.99 s/10k, 44.9 s/50k vs M28 5.38 s/25.6 s); no throughput claim is made.

## Known limitations / next frontier

- **Unbound identifier** remains intentionally unchecked: conservative
  correctness requires builtin/global/module/star-import knowledge; a local
  typo check already exists and a naive rule would create false positives.
- **Go interface satisfaction** remains open for implicit satisfaction: the
  limits fixture has no value assigned/passed to an interface, so flagging
  struct/interface pairs without a usage site would be unsound. Future work
  should check explicit interface assignments/parameters only.
- No general CFG path-sensitive narrowing, full generics/type inference,
  variance/override type-system, macro preprocessing or cross-module symbol
  resolution; facts remain conservative bounded observations.
- Check-time corpus latency is bounded but ~4–9% slower in noisy paired runs
  with full snapshots; compact helper memory is essentially unchanged.
- Generated frontend gaps remain: tagged templates/labels/JSX/TS (JS),
  `except*`/async comprehensions/PEP 695 type parameters (Python), and full
  Go expression/type/generic grammar.

## Closure record

Implementation objectives 1–6 are met within the documented conservative
boundaries. Historical M5/M16/M17–M22/M27/M28 unresolved gates and limits are
unchanged. This report and [M29-SCOPE.md](M29-SCOPE.md) close M29 at the
verified checkpoint once committed and pushed.

---

# Continuation after verified checkpoint `20fe670`

The first closure above is retained as historical evidence (it still lists
gaps that the continuation later closed). After reassessing scale and
lifecycle behavior, the campaign continued without resetting the global time
budget; scope/hypotheses/progress are in [M29-SCOPE.md](M29-SCOPE.md).

## Additional evolution

- **Shared workspace path index** (`relationship/path_index.rs`): candidate
  path generation for exact relative JS/Python imports and bounded
  basename/parent-directory keys for all 11 languages, always verified by
  `import_resolves_to`. Used by bounded workspace resolution, active update
  impact, workspace resolution scope and reverse dependency lookup; compact
  scale index stores path-key membership in bounded retained bytes.
- **Bounded workspace intelligence**: incremental path/usage/import/export
  indexes, same-directory export symbol index with incremental exclusion,
  scoped check evaluation over transitive dependency snapshots, content-
  addressed check report cache keyed by own source, dependency-scope content
  signatures, directory export fingerprint and check limits, and semantic
  snapshot reuse for tail-trivia edits.
- **Reverse dependency lifecycle propagation**: `RelationshipWorkspace::
  dependent_paths` returns verified importers of a changed path; the bounded
  Pi helper includes reverse dependents (bounded by `MAX_CHECK_ITEMS`) in
  post-edit live-check scope. Cross-file heritage findings are marked certain
  when the resolved target snapshot is complete (instead of unconditionally
  uncertain), so actionable imported-interface/override findings are not
  filtered as unrelated noise.
- **Scale helper sharing**: scale checks reuse a per-request snapshot cache
  across checked paths and use compact indexed target resolution.
- **Python generated frontend depth**: `except*` variants and async
  comprehensions added to `python_subset.gr`; regenerated tables via
  `grammar_codegen` (Python 526 states, 94 terminals, 314 productions,
  0 conflicts). Coverage fixture includes `except*` without/with `as` and
  async comprehension; `python_modern2.py` exercises projection cuts and
  incremental edits; `python_gap.py` now documents the genuine PEP 695
  type-parameter gap. Shared path/dependency indexes are documented as
  bounded architecture, not a full type system.

## Additional qualification evidence

- Workspace intelligence suite (`tests/application_workspace_intelligence.rs`)
  covers 11-language scoped-vs-baseline resolution equivalence, alias/dir/
  suffix dependency discovery, cache invalidation on own/dependency/export
  changes, trivia reuse and reverse dependents.
- Python grammar/frontend: `real_world_frontend_coverage` 14 passed;
  `corpus_coverage_reaches_all_reachable_productions_and_scanner_terminals`
  passed for regenerated Python (runtime ~34 s).
- Helper suite: 42 protocol + 3 process tests passed, including new
  `bounded_live_checks_surface_hidden_interface_and_return_dependents`
  asserting post-edit feedback lists `missing_interface_member=stop` in the
  unmentioned importer and `wrong_return_type=wrap` after exporter edits.
- Actual Pi workflow trials (`.cache/m29/live/`, ignored raw receipts):
  three hidden-dependent interface/return-contract tasks run twice each plus
  one explicit nullable-fix control run once (7 trials/condition), same
  extension and model, native vs M29 checkpoint vs continuation candidate:
  - Hidden-dependent tasks (6 trials/condition): native **0/6**, M29
    checkpoint **4/6** (missed imported-interface member when only hidden
    implementation needed updating), continuation candidate **6/6** (later
    two binding-chain tasks raise this to 8/8 hidden; see below).
  - Explicit nullable control (1 trial/condition): all three conditions
    **1/1**, candidate produced no false check-note-driven edits.
  - The candidate's new reverse-dependency note was the only condition that
    surfaced `missing_interface_member:stop` at `src/quartz.ts` after editing
    `src/contract.ts`; the model read that note and added the method (4 tool
    calls vs 2 for native/checkpoint). Return-contract tasks also exposed
    `wrong_return_type` chains (A→B→consumer) and all conditions that received
    notes repaired the chain. Trial counts are small and single-model; no
    broad model-quality or speed claim.

## Additional measurements (single runs, shared noisy host)

Host load average ~4–5 with unrelated `zg` at ~106% CPU during measurements.

- Bounded workspace scaling probe (`workspace_scale`, 51→801 JS files):
  indexing is linear **0.985→13.955 ms** (previous quadratic probe
  801 files ~435 ms); average scoped checks **0.012 ms/file** (previous
  ~1.2 ms/file); edit upsert 0.026–0.031 ms; bounded rename impact 0.081–0.392
  ms with affected list capped/truncated at 64.
- Scale helper 10k corpus single paired runs (checkpoint vs continuation):
  edit-bench p50 **0.333→0.350 ms** on the final-source run (+0.017 ms, +5.2%;
  an earlier continuation run measured 0.416 ms under the same noisy host),
  memory RSS 31,788→32,256 KiB (+468 KiB, +1.5%); context-mem 10k RSS
  31,668→32,164 KiB (+496 KiB, +1.6%). Sub-millisecond latency with no
  speedup claim; memory remains well below the 160 MiB helper ceiling;
  path-key membership accounts for the small retained increase. No
  concurrency/parallel claim.

- Final canonical gate after the initializer-flow follow-on:
  `tools/check.sh` exit 0 (qualification 298.63 s), architecture/clippy/test
  matrices clean; final full serial grammar-dev suite 347 passed / 25 ignored /
  0 failed; helper 42 protocol + 3 process tests; extension 17 passed;
  no-default check exit 0; `git diff --check` clean.

## Remaining frontier

Shared workspace resolution/caching now covers the measured scaling and
incremental-check gaps; remaining high-value work is conservative unbound/
import-completeness modeling, full cross-module type inference, richer
frontend grammars (full JS/TS labels/JSX/tagged templates, Python match
guards/parenthesized context managers, full Go/C++/Java/C# subset boundaries),
and larger repeated workflow samples across models/edits. Python PEP 695 was
closed later (see follow-on section). These are not hidden by the continuation
evidence.

## Follow-on capability: initializer/assignment call type flow

After the continuation measurements, type propagation was extended one layer
without new semantic side tables: `VariableFact.initializer_range` now also
captures simple identifier/call initializer shapes, and check rules resolve
those shapes through existing guarded usage facts with bounded recursion
(depth 4). This makes these conservative cases work across files and through
the workspace check cache:

- `const x: number = value()` where `value(): string` → `WrongInitializerType`
- `let x: number = 1; x = value()` → `WrongAssignmentType`
- `const y = value(); return y` in a function declared number where
  `value(): string` → `WrongReturnType`
- Matching Python `y = value(); return y` and Go `y := value(); return y`
  cases, with clean matching-type controls; cross-file exporter changes
  invalidate cached dependent reports.

`tests/application_initializer_flow.rs` (2 tests) added; existing semantic
contracts/depth/flow/M29 qualification/workspace intelligence suites passed
(5/2/3/8/10/5 tests in the targeted batch), including the 148-file corpus
precision gate. Two binding-chain actual Pi tasks repeated across conditions:
native 0/2, checkpoint 2/2 (2 check notes, lexical cross-file candidate),
candidate 2/2 (4 check notes, explicit `wrong_return_type` at the hidden
binding). Across all continuation live trials (5 hidden tasks, 8 hidden
trials/condition; 1 nullable control trial/condition): native **1/9**
(control only), checkpoint **7/9** (6/8 hidden + control), candidate **9/9**
(8/8 hidden + control); raw receipts remain ignored under `.cache/m29/live/`.

## Follow-on frontend depth: Python PEP 695 type parameters

The documented Python PEP 695 gap was closed after the initializer-flow
follow-on: grammar support for type parameter lists on functions (ordinary
and async), classes (with/without bases), and `type` aliases, including
bounds, defaults, bound+default, trailing comma, `*Ts` and `**P` defaults.
`grammar_codegen` regenerated tables (Python 564 states, 94 terminals, 113
nonterminals, 330 productions, 0 conflicts); qualification coverage exercises
every new production; `python_modern2.py` adds generic function/class/type
alias fixtures with projection and incremental edit checks. `python_gap.py`
now tests a genuine remaining gap (match guards); frontend coverage 14 passed
and grammar coverage passed (36.49 s). README capability/gap text updated. Final canonical
gate (qualification 298.63 s) and full serial grammar-dev suite (347 passed,
25 ignored, 0 failed) passed after this change.


## Final closure audit at `849cfe4` (2026-12-25)

Final implementation checkpoint `849cfe4` is pushed to `origin/main`; this
closure audit reconciles the whole campaign (first closure `9f22257`, verified
checkpoint `20fe670`, continuation `dc62918`, PEP 695 `93c3de1`) against the
original six acceptance gates. Sealed receipts remain ignored under
`.cache/m29/` and `.cache/m29/qualification/closure-envelope.txt` is the raw
final-envelope receipt.

### Acceptance gate reconciliation

1. **Control-flow & data-flow semantics — MET (bounded).** Flow facts/checks
   (`MissingReturn`, `UnreachableCode`, `WrongAssignmentType`), flow-sensitive
   argument classification, initializer/assignment/return expression type
   chains (bounded recursion depth 4) pass targeted and 11-language suites;
   no full CFG/path-sensitive narrowing or full type inference.
2. **Hierarchy, overload & cross-file type semantics — MET (bounded).**
   Heritage/interface/override/overload/member checks and same/cross-file
   return/initializer propagation pass; cross-file heritage findings are
   certain only when target snapshots are complete; module/generic limits
   remain explicit.
3. **11-frontend depth/coverage — MET with documented gaps.** All 11
   languages pass repeated positive/negative/repair qualification; generated
   Python closed `except*`, async comprehensions and PEP 695; generated JS
   earlier closed alias defaults/rest params; real-world frontend coverage 14
   pass and grammar coverage passes; remaining gaps: Python match guards and
   parenthesized context managers, JS labels/JSX/TS/tagged templates, Go/other
   bounded subsets.
4. **Lifecycle prevention/repair — MET.** `CheckFix`, actionable helper/Pi
   post-edit feedback, reverse-dependent check scope and hidden-dependent
   workflow evidence pass (helper 42 protocol + 3 process, extension 17;
   combined actual Pi trials native 1/9, checkpoint 7/9, candidate 9/9, small
   single-model sample). Final 50k helper HWM **144,152 KiB = 140.8 MiB**
   (<=160 MiB gate), retained logical bytes **164,875,148 unchanged**, zero
   rejected files; 10k HWM 32,272 KiB and retained bytes 31,799,968.
5. **Architecture/performance — MET with recorded trade-offs.** Final
   `tools/check.sh` (incl. architecture rules, Clippy matrices, package
   hygiene) exit 0; no retained source text; final bounded workspace
   51→801 files indexing 0.915→11.983 ms, scoped checks 0.009–0.012 ms/file,
   bounded rename impact truncated at 64; final 148-file corpus checks
   42.174 ms / 0 certain findings (76 uncertain MissingModule unchanged) and
   synthetic big-file checks 0.098 ms; final check HWM 23,136 KiB (+~3 MiB vs
   first closure) and helper 50k HWM +2.5 MiB are the honest memory trade-offs;
   helper edit p50 0.333→0.350 ms (single noisy run) remains sub-millisecond.
6. **Qualification — MET.** Final `tools/check.sh` exit 0 (qualification
   298.63 s); final full serial grammar-dev 347 passed / 25 ignored / 0
   failed; targeted application/helper/extension/no-default checks pass;
   148-file corpus zero certain false positives; limits probe 11/13;
   repeated 11-language workflows and 14 independent tasks pass; all
   checkpoints pushed and working tree clean.

### Final bottlenecks / remaining frontier

- Resolution remains bounded lexical/import-candidate based: unbound
  identifiers and implicit Go interface satisfaction stay intentionally
  unchecked; 76 uncertain `MissingModule` in the 148-file corpus; no
  re-export/star-import/full module graph.
- No full CFG, path-sensitive narrowing, generics/type inference, variance or
  macro modeling; cross-file expression propagation is shallow (simple
  identifier/call shapes, depth 4) and property/constant type inference is
  limited.
- Resource limits: workspace impact truncates at 64 affected paths; scale
  compact snapshots intentionally omit semantics; check caches bounded; full
  snapshot HWM +~3 MiB on the corpus and 50k scale helper +2.5 MiB vs first
  closure are accepted costs, still within helper ceiling; host was shared
  (load ~2.1→3.8 during final envelope run, `zg` ~107% CPU), so single-run
  latency numbers are not throughput claims.
- Frontend gaps above and small single-model Pi trial sample are documented
  limits, not claims of general model quality.
- Budget at closure: elapsed ~6h54m wall clock from 00:02 (includes session
  pause), target 8h / hard cap 10h remaining ~1h06m / ~3h06m; no further
  research branch is opened.
