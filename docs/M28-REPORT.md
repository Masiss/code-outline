# M28 — Intelligence Depth & Live Coding Effectiveness Report

Status: **CLOSED** at implementation checkpoint `0983ff1` (pushed to
`origin/main`). Baseline M27 `bd076f0` is preserved; scope, hypotheses,
completion criteria and the closure record live in
[M28-SCOPE.md](M28-SCOPE.md). Raw receipts are in `.cache/m28/receipts/`
(ignored, not committed).

## Closure status — checkpoint `0983ff1`

- Implementation checkpoint `0983ff1` is pushed; no source changes occurred
  after it. Closure documentation is recorded in this commit.
- Completion criteria 1–5 are assessed as met in the
  [M28-SCOPE closure record](M28-SCOPE.md), with bounded-scope and evidence
  caveats stated there.
- Canonical gate: `tools/check.sh` exit 0 (`m28-tools-check-v4.log`), covering
  rustfmt, architecture rules 5, all Clippy feature matrices, default/analysis
  tests, application runtime/workspace, application+analysis adapter,
  application+mixed source maps, application-serde bounds, grammar-dev
  qualification 7, and package hygiene. Targeted application suites
  (`m28-application-tests-v4.log`): foundation 6, live checks 7, relationship
  scenarios 6, relationships 11, semantic contracts 8 passed. Helper 38
  protocol + 3 process passed (`m28-helper-tests-v4.log`); extension 17 passed
  (`m28-extension-tests-v4.log`).
- Unresolved limitations are accepted explicitly and remain recorded in
  [Known limitations / next frontier](#known-limitations--next-frontier) and
  the scope closure record: no CFG/data-flow/type inference (13 limits-probe
  gaps), 3,058 unbound-call candidates, 76 uncertain `MissingModule` findings,
  syntactic-only typed receiver resolution, bounded/heuristic scale discovery,
  and constructed/one-model live trials with no general error-rate claim.
  Historical M5/M16/M17–M22/M27 unresolved gates are unchanged.

## Research findings

### Baseline error-detection envelope

Before M28, the engine surfaced syntax/recovery diagnostics, structural deltas,
and relationship deltas/cross-file candidates. Semantic coding mistakes were
missed: seeded usage typos, broken named imports/exports, missing relative
modules, and duplicate declarations produced zero parser diagnostics and zero
relationship-delta findings across all 11 languages
(`baseline-seeded.jsonl`: 0/11 languages detected; baseline relationship facts
still contained unresolved usages but no consumer reported them).

Two root causes were identified beyond the missing check pass:

1. The lightweight lexical scanner skipped `//` comments only for JS-like
   languages, so Rust/Go/Java/C#/C/C++ comments became usage tokens and polluted
   typo/import evidence. Fixed for every slash-comment language.
2. Import-to-path matching did not filter target language compatibility, so
   Python/Rust imports could match unrelated Go/C/JS files with the same stem.
   M28 check resolution now enforces language compatibility; existing
   relationship resolution can be hardened separately if needed.

### Implemented live-integrity layer

- `src/application/checks.rs`: bounded `CheckReport`/`CheckFinding` API with
  `CheckKind` (`MissingModule`, `MissingExport`, `MissingImport`,
  `PossibleTypo`, `DuplicateDeclaration`), explicit evidence, uncertainty,
  related file/range, and suggestions. `RelationshipWorkspace::checks(path, limits)`
  exposes the pass over existing snapshots.
- Language-aware rules:
  - named/default/namespace/whole-module imports and explicit exports;
  - relative JS/TS/Vue/Svelte/Python/C/C++ module resolution;
  - C/C++ included-header symbol candidates;
  - qualified namespace/package member checks for JS-like and Go, conservative
    Java/C# typo hints (inherited members are not modeled);
  - same-directory unique exported-symbol missing-import candidates for
    explicit-import languages (JS/TS/Vue/Svelte/Python/Rust);
  - unique one-edit typo suggestions from imports/declarations/included or
    imported targets, with builtin/method/dunder/private-name filtering;
  - duplicate declarations only where language semantics make the check safe
    (Rust top-level functions/values/aliases; JS/TS/Vue/Svelte top-level
    classes/values; Python/Go/Java/C#/C/C++ intentionally excluded due
    redefinition/overload/method semantics).
- Pi helper: `checks` is included in edit feedback, `context`, and `outline`
  responses as bounded items (max 8, truncation/coverage flags). Default
  bounded mode performs real checks; scale compact mode reports coverage
  uncertainty rather than retaining extra import/export state (recorded
  limitation).
- Pi extension: post-edit notes render compact check counts/samples with
  location, suggestion and related path within the existing 400-character
  bound; clean edits with no diagnostics/structural/relationship/check
  findings remain silent. Context/outline formatters show check summaries.

## Qualification evidence

- Seeded 11-language workflow (`workflow-current.jsonl`): clean scenario
  11/11 with no findings; usage typo detected 11/11; missing export/import
  detected 11/11. `current-seeded-checks.jsonl` confirms all 11 languages
  detect the typo mutation; baseline was 0/11.
- Frozen 148-file real-world corpus (`corpus-checks6.txt`/`check-bench.txt`):
  0 certain findings (74 uncertain `MissingModule` findings expected because
  the corpus is a subset of multi-file projects). Check pass: 85.9 ms release
  for all 148 files (~0.58 ms/file); synthetic 37.6 KB file with 149 targets:
  0.61 ms mean per check.
- Helper resource ceilings (`helper-scale-m28.jsonl`): 10k helper HWM
  34,228 KiB (≤64 MiB); 50k helper HWM 158,832 KiB (155.1 MiB ≤160 MiB) with
  50,000/50,000 indexed and 0 rejected; no retained-memory regression.
- Test suites: `application_live_checks` 6 passed; relationships 11,
  scenarios 6, workspace 13, runtime 8; helper 32 passed; extension 16 passed.
- Feedback quality checks: extension note stays ≤400 chars and includes
  `missing_export`/`possible_typo` samples with related paths; clean edits
  return no note; helper protocol test verifies export-rename feedback and
  typo feedback in sync and context.

## Second iteration — scale mode, noise, re-exports, live trials

### Root-cause research: missed error groups

- `undefined-probe.txt` measured 3,058 unresolved unqualified call candidates
  across the 148-file corpus (Python 1,915, C 379, JS 228, Rust 227, Go 212,
  Java 10, Svelte 25, TS 9, Vue 9). Most are valid calls through package
  visibility, local bindings/parameters, or methods that relationship snapshots
  intentionally do not retain; a generic undefined-call checker would be
  noisy. The next architectural enabler is a compact scoped-binding/call-target
  representation or on-demand binding analysis, not another name filter.
- Arity/signature, type mismatch, return-path, data-flow, macro expansion, and
  full inheritance checks remain unimplemented and are documented as gaps.

### Scale-mode degradation fixed

- Added `RelationshipIndex::paths()`/`language()`, public import resolver
  export, and helper `scale_checks`: scale mode reconstructs snapshots only for
  the edited/affected files and bounded resolved targets (max 9 files, 8
  targets, 2 MiB each), using compact-index paths and language-compatible
  resolution; nothing is retained, so 50k memory remains within ceiling.
- Helper scale tests cover typo detection and cross-file missing export; final
  50k helper HWM 158,948 KiB (155.2 MiB ≤160 MiB), 10k 34,456 KiB.

### Feedback noise and precision

- Automatic edit feedback now suppresses preexisting uncertain findings unless
  their range overlaps the edit window; context/outline still expose them.
  Test `live_checks_filter_preexisting_uncertain_noise_on_unrelated_edits`
  covers unrelated vs import-line edits.
- Live trials exposed a real feedback-quality defect: initial M28 check summary
  repeated identical ranges without finding paths and pushed affected file
  paths past the 400-character cap, causing candidate T2/T7 failures while
  M27 baseline passed. Fixed grouped check summary with external paths and
  shorter note; candidate reruns passed T2/T7/T9.
- Re-export validation (`export { name } from` / `export * from` / Rust
  `pub use`) added; 148-file corpus remains 0 certain findings (76 uncertain
  MissingModule due subset corpus), release check pass 141.4 ms under host load
  ~7.3 (synthetic 37.6 KB check 1.00 ms).

### Live agent trials

Model `openai-codex/gpt-6-luna`, 9 tasks × 3 conditions = 27 trials
(`.cache/m28/receipts/live-trials-final.json`; raw logs v2/v3):

| Condition | Verified | Tool calls | Total tokens | Check notes |
|---|---:|---:|---:|---:|
| native | 7/9 | 42 | 123,775 | 0 |
| M27 baseline extension | 9/9 | 44 | 120,807 | 0 |
| M28 candidate extension | 9/9 | 43 | 124,640 | 3 |

- Native failed multi-file hidden-caller rename/staged tasks (T2/T7); both
  extension conditions passed. T9 staged missing-export candidate used
  5 calls / 7,716 tokens vs baseline 7 / 11,934 and native 7 / 11,498.
- M28 did **not** demonstrate incremental correctness reduction over M27 in
  this small single-trial suite: both extensions were 9/9; candidate had similar
  calls/tokens (+3.2% tokens vs baseline). T2/T7 candidate needed more calls
  than baseline after check feedback; T3/T4/T9 used fewer. A larger repeated,
  harder task suite is required to establish incremental error reduction.

## Third iteration — scoped intelligence foundation and callable resolution

### Root causes addressed

The earlier 3,058 unresolved-call probe was not a checker-filter problem: the
relationship layer did not retain scoped bindings, callable arity, visibility,
qualified receiver chains, or the originating source identity of re-exports.
Outline declarations also omit nested JS/TS functions, Python class ranges can
be header-only, and the analyzer lost receivers after parenthesized/call
expressions. These gaps produced both false positives and missed arity errors.

### Foundation changes

- `RelationshipDeclaration` now carries `SymbolVisibility`, `CallableSignature`
  (min/max/param count/variadic), and `member`/container identity;
  `RelationshipUsage` carries qualifier chains and syntactic argument count;
  snapshots carry bounded `RelationshipBinding` facts
  (`Parameter`/`Local`/`Catch`, declaration and scope ranges, limit 2,048/file,
  coverage flag) and account for them in retained bytes.
- Analyzer: nested JS/TS function and arrow parameters and function names are
  collected with body scope ranges; `self`/`this`/`Self` chains are preserved;
  parenthesized/call receiver expressions become explicit `<expr>` qualifiers
  instead of false unqualified calls; Python newline calls and C `(void)` /
  unspecified signatures are handled conservatively; Python header-only class
  parents and Go method receivers are classified as members.
- New public resolution API (`resolve_call_target`, `SymbolSource`,
  `ResolvedSymbol`, `ResolvedCallTarget`) resolves local shadowing, same-file
  declarations, imports, re-exports (returning the originating file/declaration
  identity), namespaces and `self`/`this` methods with evidence and uncertainty.
- Checks consume the foundation: new `WrongArity` findings use signature facts
  with related target ranges; missing-export findings expose private target
  ranges from visibility facts; local-binding and unresolved-import calls skip
  resolution work. Scale-mode target collection recurses through imports **and**
  export/re-export specifiers, fixing a false `missing_module?` feedback bug
  found in T13; extension check summary shows up to three grouped samples.

### Precision, performance and resource evidence

- 148-file corpus: **0 certain findings**, 76 uncertain MissingModule; **0
  WrongArity false positives** after resolving corpus edge cases (Python
  methods/unbound calls/newline calls, Go methods, JS getters, C `(void)`).
- Check bench (`foundation-measurements-v2.txt`, host load ~5.2): 96.6 ms full
  148-file corpus pass; 0.71 ms synthetic 37.6 KB check; 16.7 MB HWM. The
  prefilter reduced the synthetic check from 43.8 ms to 0.71 ms.
- Helper scale (`helper-scale-foundation.jsonl`, host load 6.2–7.6): 50k HWM
  159,016 KiB (155.3 MiB ≤160 MiB), 10k 34,208 KiB, retained logical bytes
  unchanged at 164,875,148. New snapshot facts are reconstructed on demand for
  bounded scale checks and are not retained in the 50k compact index.
- Tests: foundation suite 6 passed; live checks 7; helper 35; extension 16;
  canonical gate receipt `m28-tools-check-v3.log` (exit 0).

### Expanded live agent trials

Main suite (16 tasks × 3 conditions = 48 trials, model gpt-6-luna;
`live-trials-final-v3.json`):

| Condition | Verified | Tool calls | Total tokens | Check notes |
|---|---:|---:|---:|---:|
| native | 11/16 | 87 | 258,743 | 0 |
| M27 baseline extension | 16/16 | 98 | 288,494 | 0 |
| M28 candidate extension | 16/16 | 100 | 286,607 | 7 |

Hard five-task subset (T10/T11/T12/T13/T17): native 3/5, baseline 5/5,
candidate 5/5; 29/32/33 calls; 86,128/102,892/104,369 tokens; candidate check
notes on staged arity changes (T10/T11). Candidate and baseline both solve the
visible-task subset; M28 tokens are similar/slightly lower overall.

**Distinguishing hidden-caller task T20** (3 repeats per condition, random
caller names `mango.js`/`quartz.js`/`zebra.js`, no visible test file;
`.cache/m28/receipts/live-t20-run1..3/`):

| Condition | Verified | Tool calls | Total tokens | Check notes |
|---|---:|---:|---:|---:|
| native | 0/3 | 21 | 63,774 | 0 |
| M27 baseline | 0/3 | 36 | 98,163 | 0 |
| M28 candidate | 3/3 | 39 | 109,972 | 3 |

M28 `wrong_arity=3` feedback exposed all three hidden caller paths; M27
baseline `cross_file_candidates=6` truncated to the first two paths and missed
`zebra.js`; native had no feedback. This is the first clear incremental
error-reduction result for M28 over M27, scoped to the hidden-caller/truncation
task. T13 also exposed and fixed the scale-mode re-export false-module bug
during the study.

## Fourth iteration — semantic contracts, typed receivers and control-flow boundaries

### Root-cause research

The third iteration gave the engine scoped bindings, arity and public
resolution, but live checks still could not reason about value types, return
contracts, initializer compatibility, callable-valued variables, typed
receivers or nested callable signatures. The relationship snapshot had no
callable contracts, return facts, declaration/variable type facts or binding
receiver type names. Scale mode had a second structural limit: compact index
name buckets exclude qualified member usages by design, so changing a class
method signature/type produced no candidate files even though same-file typed
resolution existed; keeping member names in the index would threaten M27
memory ceilings.

A limits probe (`limits-probe.jsonl`) confirms the remaining boundary: 13
cases (partial return paths, unreachable code, assignment flow, cross-file
return propagation, generics, overloads, interface/inheritance conformance,
nullability, macros, unbound names) still produce 0 findings without CFG,
type inference or workspace type graphs.

### Foundation changes

- Added sparse `RelationshipSemantics` (callable contracts, return facts,
  declaration type facts, variable facts) to full snapshots only; compact
  index snapshots keep the side table empty. Split semantic types/extraction
  into `relationship/types/semantics.rs` and
  `relationship/extract/semantics.rs`.
- Conservative primitive `TypeKind` (`string`/`number`/`bool`/`void`/
  `unknown`) with literal-only inference and permissive unknown/void handling;
  bool/number implicit conversion only for Python/C/C++. Added syntactic
  callable return/parameter type parsing, return facts (including bare `return`
  and `return;`), declaration type facts, variable annotation/literal
  initializer facts, binding receiver type names and callable variable facts.
- Nested JS/TS function/arrow callable signatures are extracted and bound to
  nested ranges; outer return facts are isolated from nested callables and
  closure bodies. Typed receiver resolution handles local/parameter type
  annotations, constructor inference, same-file members and imported
  class/interface members across typed languages.
- Added live checks `WrongArgumentType`, `WrongReturnType`, `MissingReturn`,
  `UnexpectedReturnValue`, `WrongInitializerType`, `CallNonCallable` (in
  addition to `WrongArity`) with related target/declaration ranges and evidence.
- Helper scale mode now discovers candidate callers for member changes by
  collecting the changed declaration and enclosing container names from the
  live `ParseResult` and querying `files_using_name` on the compact index;
  bounded on-demand snapshot reconstruction remains within existing
  `MAX_CHECK_ITEMS`/source limits and retains no member names.
- Optimized return-rule evaluation by grouping returns once and iterating
  contracts (O(C+R)); callable contract lookup uses binary search.

### Precision, performance and resource evidence

- Semantic probe (`semantic-probe-current.jsonl`): 35/35 bad cases detected
  (argument/return/initializer/callability/non-callable across typed
  languages), 0/35 clean false findings.
- Resolution probe (`resolution-probe-current.jsonl`): 14/14 nested-callable
  and typed-receiver arity cases detected.
- Limits probe (`limits-probe.jsonl`): 13/13 documented fundamental gaps still
  yield 0 findings; recorded as explicit limits, not silent passes.
- 148-file corpus (`corpus-checks16.txt`): 0 certain findings; 76 uncertain
  `MissingModule` (subset imports), no new false positives from semantic rules.
- Helper scale test added for typed receiver member signature changes
  (`scale_mode_member_signature_change_checks_typed_receiver_callers`).

### Expanded live agent trials

Five new tasks were run with the same model (`gpt-6-luna`) and three
conditions: `native` (no extension), `baseline_m27` (`bd076f0` extension and
helper), and `candidate_m28` (current extension and helper). Hidden-caller
tasks T21–T23 were repeated 3× each; visible repair tasks T24–T25 were repeated
2× each. Tokens below sum `totalTokens` from each trial JSON (the harness AGG
line also sums component fields, double-counting `totalTokens`; use result
files for this table).

| Task (repeats) | native | M27 baseline | M28 candidate |
|---|---:|---:|---:|
| T21 hidden argument-type callers (3) | 0/3 | 0/3 | **3/3**, 3 notes |
| T22 hidden typed-receiver arity (3) | 0/3 | 0/3 | **3/3**, 3 notes |
| T23 hidden typed-receiver argument type (3) | 0/3 | 0/3 | **3/3**, 3 notes |
| **Hidden-caller total (9 each)** | **0/9** | **0/9** | **9/9** |
| T24 nested-callable repair (2) | 2/2 | 2/2 | 2/2 |
| T25 visible contract repair (2) | 2/2 | 2/2 | 2/2 |
| **Visible repair total (4 each)** | **4/4** | **4/4** | **4/4** |

Hidden-caller resource totals (9 trials per condition): native 53 tool calls
/ 74,545 tokens; M27 baseline 75 / 112,938; M28 candidate 107 / 142,901 with 9
check notes. Candidate consumes more calls/tokens because after feedback it
repairs all three hidden callers; baseline/native stop after editing `src/a.py`
and fail verification. Candidate notes exposed all three paths
(`src/mango.py`, `src/quartz.py`, `src/zebra.py`) with `wrong_argument_type`
(T21/T23) or `wrong_arity` (T22). Visible tasks T24/T25 passed 4/4 in every
condition (candidate 8 calls / 13,908 tokens), showing no regression but not
distinguishing conditions.

Combined with the repeated T20 hidden-random-caller arity trial from the third
iteration (candidate 3/3, baseline 0/3, native 0/3), M28 now has repeated
evidence on four hidden-caller tasks (T20–T23): candidate 12/12 vs M27 baseline
0/12 vs native 0/12. This remains a constructed-task result; broader
coding-error-rate reduction is not claimed.

### Final precision, performance and resource measurements

Single-run measurements (`semantic-measurements.txt`; host load 4.55 before /
6.33 after, unrelated `zg` process at ~106% CPU):

- 148-file corpus: 114.580 ms check pass, 76 findings (all uncertain
  `MissingModule`), no new certain findings.
- Synthetic 37,615-byte file: 0.779 ms mean check pass; check bench HWM
  19,088 KiB.
- Helper scale mode: 10k HWM 31,436 KiB (30.7 MiB, elapsed 5,381 ms); 50k HWM
  141,404 KiB (138.1 MiB ≤ 160 MiB ceiling, elapsed 25,620 ms), retained
  logical bytes 164,875,148, 0 rejected files. Memory remains within the M27
  ceiling; this single run measured lower than the prior 159,016 KiB run and is
  reported without claiming a deterministic reduction.


## Known limitations / next frontier

- Checks remain lexical/structural rather than full type checking. Primitive
  annotated/literal contracts, return presence/value compatibility, variable
  initializer compatibility, callability, typed receiver members and nested
  JS/TS callable signatures are now covered, but CFG/path-completeness
  (partial returns), unreachable code, assignment flow, cross-file return
  propagation, generics/overloads, interface/inheritance conformance,
  nullability, macro expansion and unbound-name resolution are not. The limits
  probe records 13 such cases with 0 findings; the unbound-call probe (3,058
  candidates) remains an architecture gap. Java/C# inherited members are
  intentionally not reported as missing; C/C++ macros/implicit declarations
  can mask or cause candidates; Python unbound class-method arity is skipped;
  spread/keyword/generic call shapes are conservative (`None`/unknown).
- Typed receiver resolution is syntactic: local/parameter type annotations and
  literal constructor inference, same-file or imported class/interface
  members. It does not track reassignment/data-flow, aliases through arbitrary
  expressions, or inferred return types. Scale-mode candidate discovery uses
  changed declaration and enclosing container names in the compact name index,
  so member changes can add bounded extra callers for same-named containers and
  can miss callers reachable only through aliases or unindexed names; it stays
  bounded to 8 affected paths/targets and skips >2 MiB files with uncertainty.
- Go duplicate methods and Python redefinition/overload-like cases are
  intentionally not flagged; Go/Java/C# missing-import suggestions are skipped
  for implicit package/namespace visibility, relying on export/qualified-member
  checks instead.
- Scale-mode checks now reconstruct bounded snapshots on demand; resolution is
  bounded to registered compact-index paths/targets (Go/Java/C# cross-file
  target resolution may be conservative when workspace paths are incomplete),
  and large edited files >2 MiB skip semantic checks with coverage uncertainty.
- Live trials remain small and use one model; repeated hidden-caller tasks
  now show clear M28 error-reduction over M27/M26, while visible repair tasks
  remain equal across conditions. General coding-error-rate reduction beyond
  these constructed tasks is not established. CFG/data-flow/type-graph depth
  remains the next frontier.
- Full canonical `tools/check.sh` passed for the second iteration (exit 0,
  `m28-tools-check-v2.log`): rustfmt, architecture rules, all clippy feature
  matrices, default/analysis tests, application/mixed/serde suites, grammar
  qualification (7 passed), and package hygiene. Final application live checks
  (7 passed), helper (34 passed), and extension (16 passed) receipts are
  `m28-helper-tests-v2.log` and `m28-extension-tests-v2.log`; first-iteration
  receipts remain `m28-tools-check.log`, `m28-helper-tests.log`,
  `m28-extension-tests.log`.
- Third-iteration canonical gate `m28-tools-check-v3.log`: full
  `tools/check.sh` result recorded after the foundation changes; foundation 6,
  live checks 7, helper 35, extension 16 passed (`m28-foundation-tests.log`,
  `m28-helper-tests-v3.log`, `m28-extension-tests-v3.log`).

- Fourth-iteration canonical gate `m28-tools-check-v4.log`: full
  `tools/check.sh` exit 0 (rustfmt, architecture rules 5, all clippy feature
  matrices, default/analysis tests, application/mixed/serde suites including
  semantic contracts 8, grammar qualification 7, package hygiene); extension
  17 passed (`m28-extension-tests-v4.log`), helper protocol 38 + process 3
  passed (`m28-helper-tests-v4.log`).
