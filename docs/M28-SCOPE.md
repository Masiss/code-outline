# M28 — Intelligence Depth & Live Coding Effectiveness

Status: active research and implementation. Baseline: M27 checkpoint
`bd076f0` (pushed to `origin/main`), preserving all M22–M27 contracts,
evidence, feature defaults, resource ceilings, and unresolved gates.

## Product direction

Code-outline is a lightweight, standalone, multi-language parsing and code
intelligence framework for editors, coding agents, and developer tools. Pi is
the current priority: prevent, detect, and help correct agent coding errors
with low-noise evidence across the 11 supported languages, without becoming a
full LSP or depending on zg. Neovim remains a future application.

## Research objectives

1. Establish the current error-detection envelope: which syntax, structural,
   relationship, and cross-file errors the engine and Pi extension detect,
   which realistic coding errors are missed, and why.
2. Build a conservative live-integrity layer over existing relationship and
   workspace facts: broken imports/exports, missing imports for cross-file
   symbols, unresolved references with nearby/workspace evidence, duplicate
   declarations where language semantics make them errors, and bounded
   actionable feedback.
3. Integrate findings into the Pi helper protocol and post-edit feedback so
   agents receive concise, located, low-noise warnings before compiler/tests.
4. Verify with seeded multi-language coding workflows, extension/helper
   protocol tests, false-positive checks, latency/resource measurements, and
   the canonical repository gates.
5. Reassess remaining gaps (type/signature checks, data flow, language-specific
   resolution) and record next-frontier evidence rather than hiding them.

## Baseline investigation (2026-12-24)

- Existing `parse_outline`/engine diagnostics cover syntax/recovery classes
  (`unexpected_token`, `missing_token`, `unclosed_delimiter`, `recovery`,
  `ambiguity`, etc.). `application::feedback` computes diagnostic deltas,
  structural deltas, and relationship deltas.
- Relationship snapshots already extract declarations, usages, imports, and
  exports for all 11 languages, including lexical evidence labels and
  `Unresolved`/`Ambiguous`/`ImportedCandidate` distinctions. Resolution helpers
  map imports/aliases to workspace paths for change impact.
- Missing layer: no integrity/check pass or public finding type. Broken
  import/export names, relative import paths that point nowhere, missing
  imports for unique exported workspace symbols, duplicate declarations, and
  unresolved identifiers are not reported as actionable findings. The Pi
  post-edit note currently says `syntax/outline only` and asks the agent to use
  compiler/tests for semantic verification.
- Root cause: facts exist in snapshots but are used only for delta/change-impact
  reporting; there is no consumer that validates import/export consistency or
  cross-file symbol reachability, and no protocol/extension field for bounded
  integrity findings. Scale-mode `RelationshipIndex` keeps compact membership
  only, so checks must respect bounded/on-demand source access rather than
  assuming full snapshots are always retained.

## Frozen hypotheses

- **H1 (capability gap):** A conservative integrity pass over existing
  relationship snapshots can detect broken/missing imports and exports,
  unresolved workspace symbols, and language-appropriate duplicate declarations
  across all 11 languages without new parsing or full type inference.
- **H2 (root cause/architecture):** Findings should be a first-class bounded
  application contract (`CheckFinding`/`CheckReport`) derived from existing
  import/export/usage/declaration facts, with explicit evidence and uncertainty;
  no parser or relationship storage redesign is required for bounded mode.
- **H3 (live effectiveness):** Surfacing the top findings in the Pi helper
  update response and post-edit note gives located, related-file feedback while
  keeping the existing 400-character note bound, preserving no-feedback silence
  for clean edits, and not regressing existing syntax/relationship feedback.
- **H4 (language quality):** Language-specific import/export rules must avoid
  false positives on external packages, namespace/wildcard imports, overloads,
  re-exports, and dynamic/global names. Every supported language needs positive
  and negative scenario coverage.
- **H5 (resource/contract safety):** Checks are bounded by count/bytes, add no
  dependency or feature default change, keep default/analysis/application/
  mixed/serde builds clean, and keep helper latency/memory within existing
  ceilings (50k HWM ≤160 MiB, 32 KB update not materially regressed).

## Completion criteria

1. Public bounded check API + tests for 11 languages, including positive
   detection, negative/noise cases, truncation, stale/incomplete coverage
   uncertainty, and fresh-vs-updated workspace behavior.
2. Pi helper protocol exposes checks in edit/context/outline responses (or
   equivalent bounded fields); extension post-edit feedback renders concise
   findings and stays silent on clean edits; helper and extension tests pass.
3. Seeded coding-workflow benchmark quantifies baseline vs final detection
   coverage, false-positive behavior, feedback quality, latency, and memory;
   receipts stored under `.cache/m28/receipts/`.
4. Canonical `tools/check.sh` passes, all application/helper/extension suites
   pass, and M28 report/evidence updates record results and remaining gaps.
5. Research progress and decisions are updated in this document across
   context compactions.

## Research progress log

- 2026-12-24: M27 checkpoint verified and pushed (`bd076f0`); M28 scope,
  baseline inventory, hypotheses, and completion criteria frozen. Next:
  baseline seeded-error probe and check-contract design.

- 2026-12-24 (implementation checkpoint): implemented bounded integrity checks
  (`src/application/checks.rs`), workspace check API, comment skipping for all
  slash-comment languages, language-compatible resolution, helper
  edit/context/outline `checks`, and extension rendering. Seeded 11-language
  workflow: 0/11 baseline → 11/11 typo + 11/11 missing export/import, 11/11
  clean silent; 148-file corpus 0 certain findings (74 uncertain missing
  modules from subset corpus), 85.9 ms release check pass; synthetic 37.6 KB
  check 0.61 ms; helper 50k HWM 158,832 KiB ≤160 MiB. Full test/qualification
  evidence and limitations in `docs/M28-REPORT.md`; canonical `tools/check.sh`
  exit 0 (`m28-tools-check.log`), helper 32, extension 16, live checks 6.
  Remaining frontier is type/data-flow/arity depth, scale-mode on-demand
  checks, and matched live agent trials.
