# M28 — Intelligence Depth & Live Coding Effectiveness Report

Status: third-iteration research + implementation checkpoint. Baseline M27 `bd076f0` is
preserved; scope, hypotheses, and completion criteria live in
[M28-SCOPE.md](M28-SCOPE.md). Raw receipts are in `.cache/m28/receipts/`
(ignored, not committed).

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

## Known limitations / next frontier

- Checks are lexical/structural candidates, not type checking: no type
  mismatch, return-path, data-flow, macro expansion, overload/generic
  resolution, or full inheritance semantics. Java/C# inherited members are
  intentionally not reported as missing; C/C++ macros/implicit declarations can
  mask or cause candidates. Nested JS/TS function bindings are retained, but
  nested declarations/signatures are not yet synthesized for arity checks;
  Python unbound class-method arity is skipped; spread/keyword/generic call
  shapes are conservative (`None`/unknown). Bindings are bounded per file and
  reconstructed on demand in scale mode rather than persisted in compact
  index. Live trials remain small (one model; T20 is the only repeated
  distinguishing task); full-suite correctness is equal for M27 and M28.
- Go duplicate methods and Python redefinition/overload-like cases are
  intentionally not flagged; Go/Java/C# missing-import suggestions are skipped
  for implicit package/namespace visibility, relying on export/qualified-member
  checks instead.
- Scale-mode checks now reconstruct bounded snapshots on demand; resolution is
  bounded to registered compact-index paths/targets (Go/Java/C# cross-file
  target resolution may be conservative when workspace paths are incomplete),
  and large edited files >2 MiB skip semantic checks with coverage uncertainty.
- Live trials are small (9 tasks, one trial per condition, one model); native
  and M27 baseline were not universally successful, but incremental M28 error
  reduction over M27 was not established. Larger repeated trials and scoped
  binding/arity/data-flow depth remain the next frontier.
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
