# M28 — Intelligence Depth & Live Coding Effectiveness Report

Status: research + implementation checkpoint. Baseline M27 `bd076f0` is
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

## Known limitations / next frontier

- Checks are lexical/structural candidates, not type checking: no arity,
  type mismatch, return-path, data-flow, macro expansion, or full inheritance
  semantics. Java/C# inherited members are intentionally not reported as
  missing; C/C++ macros/implicit declarations can mask or cause candidates.
- Go duplicate methods and Python redefinition/overload-like cases are
  intentionally not flagged; Go/Java/C# missing-import suggestions are skipped
  for implicit package/namespace visibility, relying on export/qualified-member
  checks instead.
- Scale-mode `RelationshipIndex` retains only compact name membership, so
  helper checks in scale mode are coverage-uncertain (empty items) rather than
  retaining full import/export snapshots under the memory ceiling.
- Actual agent-error reduction (live model/agent trials) is not yet measured;
  current evidence is seeded workflow detection, corpus precision, protocol/
  extension behavior, and resource measurements. A matched agent coding trial
  is the next frontier before claiming error-rate reduction.
- Full canonical `tools/check.sh` passed (exit 0, `m28-tools-check.log`):
  rustfmt, architecture rules, all clippy feature matrices, default/analysis
  tests, application/mixed/serde suites, grammar qualification (7 passed), and
  package hygiene. Final helper (32 passed) and extension (16 passed) receipts
  are `m28-helper-tests.log` and `m28-extension-tests.log`.
