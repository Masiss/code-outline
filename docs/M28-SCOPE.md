# M28 — Intelligence Depth & Live Coding Effectiveness

Status: **CLOSED** at implementation checkpoint `0983ff1` (pushed to
`origin/main`), with baseline M27 checkpoint `bd076f0` preserved. All M22–M27
contracts, evidence, feature defaults, resource ceilings, and unresolved gates
are preserved; unresolved M28 limitations are recorded in the closure record
below and in [M28-REPORT.md](M28-REPORT.md).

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
  Second iteration below addresses scale-mode on-demand checks and initial live
  agent trials; type/data-flow/arity depth remains the frontier.

- 2026-12-24 (second iteration): researched missed error groups and scale/Pi
  degradation. Root-cause probe (`undefined-probe.txt`): 3,058 unresolved-call
  candidates across the 148-file corpus (Python 1,915, C 379, JS 228, Rust 227,
  Go 212, others) show generic undefined-call checks are unsafe until scoped
  binding/package resolution is retained; arity/type/data-flow/macro/inheritance
  remain explicit gaps.
- Implemented scale-mode on-demand checks: compact index paths + language
  compatible target lookup, bounded reconstruction of changed/affected files
  and resolved targets (max 9 files/8 targets/2 MiB, no retained snapshots);
  helper scale tests now detect typo and missing export. Memory unchanged:
  50k helper HWM 158,948 KiB (155.2 MiB) and 10k 34,456 KiB.
- Precision/noise: preexisting uncertain findings are filtered from automatic
  edit feedback unless their range overlaps the edit window; context/outline
  still show them. Live trial T2/T7 exposed ambiguous/truncated check summaries
  hiding a second affected file; fixed grouped path summary and shorter note;
  rerun candidate passed. Re-export validation added for JS/TS/Rust; 148-file
  corpus remains 0 certain findings (76 uncertain MissingModule from subset).
- Live agent trials (`live-trials-final.json`, model gpt-6-luna, 9 tasks x 3
  conditions = 27 trials): candidate M28 9/9 verified, baseline M27 9/9,
  native 7/9; 43/44/42 tool calls and 124,640/120,807/123,775 tokens; M28 check
  notes appeared in 3 candidate trials (T2, T7, T9); staged T9 candidate used
  5 calls/7,716 tokens vs 7/11,934 baseline and 7/11,498 native. No incremental
  error-rate reduction over M27 was demonstrated in this small single-trial
  suite; extension feedback improved correctness vs native, and check feedback
  reduced staged repair effort. Next: larger/repeated harder trials and
  scoped binding/arity architecture.

- 2026-12-24 (third iteration — intelligence foundation): researched root
  causes behind missed call/scope errors. Added first-class relationship facts
  for scoped bindings (`Parameter`/`Local`/`Catch` with declaration and scope
  ranges), callable signatures (`min_args`, `max_args`, `param_count`,
  `variadic`), declaration visibility, qualified chains, call argument counts,
  and member/container identity (including Python class-parent repair and
  nested JS/TS function/arrow binding scan). Added public
  `resolve_call_target`/`SymbolSource`/`ResolvedSymbol` resolution over
  same-file, local-shadow, import, re-export, namespace and `self`/`this`
  targets; re-export lookup now returns the originating source identity.
- Added `WrongArity` live check with signature evidence and private-target
  related ranges; fixed scale-mode target collection to recurse through both
  imports and re-export specifiers (found via live trial T13 false
  `missing_module?` feedback); optimized call checks by skipping local and
  unresolved-import resolutions. Corpus remains 0 certain findings (76
  uncertain MissingModule) and 0 WrongArity false positives; check bench
  96.6 ms / 0.71 ms synthetic (host load ~5.2), 50k helper HWM 159,016 KiB
  (155.3 MiB <=160 MiB), 10k 34,208 KiB.
- Expanded live trials: 16-task suite (48 trials) plus 3 repeats of a
  hidden-random-caller signature-change task (T20). Main16: native 11/16,
  M27 baseline 16/16, M28 candidate 16/16; candidate 286,607 tokens vs
  baseline 288,494, 100 vs 98 calls, 7 check notes. T20 repeats: native 0/3,
  M27 baseline 0/3, M28 candidate 3/3 — candidate feedback exposed all three
  hidden caller paths while M27 cross-file feedback truncated to two. This is
  the first clear incremental error-reduction evidence for M28 over M27,
  limited to the hidden-caller/truncation task; full 16-task suite still shows
  equal correctness for baseline and candidate. Next: nested declaration
  signatures, overload/generic/type depth, and larger repeated trials.

- 2026-12-24 (fourth iteration — semantic intelligence depth): researched why
  scoped/arity checks still missed type, return, initializer, callability,
  typed-receiver and nested-callable errors. Root causes: relationship
  snapshots stored names/imports/arity/bindings but no callable contracts,
  return facts, variable type facts, typed receiver bindings, or nested callable
  signatures; compact scale index intentionally excludes qualified member usages
  from name buckets, so member signature/type edits could not discover typed
  callers in scale mode.
- Added sparse semantic side table retained only for full snapshots (contracts,
  returns, declaration types, variables; compact index snapshots stay empty),
  conservative primitive `TypeKind`/callable/return/variable facts, nested
  JS/TS callable signatures and outer-return isolation, typed receiver
  resolution through local/parameter annotations, constructor inference and
  same-file/imported class/interface members, and checks `WrongArgumentType`,
  `WrongReturnType`, `MissingReturn`, `UnexpectedReturnValue`,
  `WrongInitializerType`, `CallNonCallable` alongside `WrongArity`.
- Scale-mode candidate discovery now derives changed declaration and enclosing
  container names from the live `ParseResult`, queries the compact name index
  with `files_using_name`, and reconstructs bounded caller/target snapshots on
  demand without retaining member names (memory ceiling preserved).
- Precision boundary: 148-file corpus remains 0 certain findings (76 uncertain
  `MissingModule`), 0 new false positives; semantic probe 35/35 bad cases
  detected with 0/35 clean false findings; resolution probe 14/14 nested and
  typed-receiver cases detected. Limits probe records 13 fundamental gaps with
  0 findings (CFG/partial returns/unreachable/assignment flow/cross-file return
  propagation/generics/overloads/interfaces/inheritance/nullability/unbound
  names).
- Expanded live trials: repeated hidden-caller tasks T21 (argument type),
  T22 (typed receiver arity), T23 (typed receiver argument type) 3× each and
  visible contract-repair tasks T24/T25 2× each. Hidden total: native 0/9,
  M27 baseline 0/9, M28 candidate 9/9 (9 notes exposing all 3 caller paths);
  visible total: 4/4 in all conditions. Combined with repeated T20, candidate
  12/12 vs baseline 0/12 vs native 0/12 on hidden-caller tasks.
- Final measurements (`semantic-measurements.txt`): corpus 114.6 ms / 76
  uncertain findings / 0 certain; synthetic 37.6 KB 0.779 ms; helper HWM 50k
  141,404 KiB (138.1 MiB ≤160 MiB), 10k 31,436 KiB; retained logical bytes
  164,875,148, 0 rejected.

- Qualification: canonical `tools/check.sh` exit 0 (`m28-tools-check-v4.log`),
  extension 17 passed, helper 38 protocol + 3 process passed; architecture
  file-size guardrails preserved by splitting semantic/resolution/extraction
  modules under 600 lines.

## Closure record (2026-12-24, checkpoint `0983ff1`)

M28 is closed at implementation checkpoint `0983ff1` (pushed to
`origin/main`); this closure record and documentation follow in a separate
commit without source changes after `0983ff1`. Baseline M27 `bd076f0` remains
preserved.

### Completion criteria assessment

1. **Met (bounded scope).** Public bounded `application::checks` API and
   workspace/scale checks exist with positive/negative, truncation, stale and
   incomplete-coverage uncertainty, and fresh-vs-updated workspace tests across
   all 11 languages (`application_live_checks` 7, `application_intelligence_foundation`
   6, `application_semantic_contracts` 8, `application_relationship_scenarios`
   6, `application_relationships` 11 passed).
2. **Met.** Pi helper exposes `checks` in edit/context/outline and scale
   on-demand paths; extension renders concise located feedback and stays silent
   on clean edits. Helper 38 protocol + 3 process tests passed; extension 17
   tests passed.
3. **Met with explicit limits.** Seeded 11-language workflow moved from 0/11
   baseline detection to typo/missing import/export detection; 148-file corpus
   has 0 certain findings (76 uncertain `MissingModule`); semantic probe 35/35
   bad detected and 0/35 clean false; resolution probe 14/14; repeated
   hidden-caller trials T20–T23 candidate 12/12 vs M27 baseline 0/12 vs native
   0/12; visible repair T24–T25 4/4 in all conditions; final measurements:
   corpus 114.6 ms, synthetic 0.779 ms, helper HWM 50k 141,404 KiB (138.1 MiB
   ≤160 MiB) and 10k 31,436 KiB, retained logical 164,875,148, 0 rejected.
4. **Met.** Canonical `tools/check.sh` exit 0 (`m28-tools-check-v4.log`):
   rustfmt, architecture rules 5, all Clippy feature matrices, default/analysis
   tests, application runtime/workspace, application+analysis adapter,
   application+mixed source maps, application-serde bounds, grammar-dev
   qualification 7, package hygiene; targeted application/helper/extension
   suites passed; report/evidence updated.
5. **Met.** Research progress, decisions and receipts were recorded across the
   four iterations in this scope, `M28-REPORT.md`, and `EVIDENCE.md`.

### Unresolved limitations accepted at closure

- **No CFG/data-flow/type inference:** `limits-probe.jsonl` records 13
  fundamental gaps with 0 findings — partial return paths, unreachable code,
  assignment flow, cross-file return propagation, generics, overloads,
  interface/inheritance conformance, nullability, macros and unbound names.
- **Unbound-name resolution remains unsafe at scale:** the baseline probe found
  3,058 unresolved-call candidates across the 148-file corpus; generic
  undefined-call checks are not enabled.
- **Checks remain conservative lexical/structural candidates:** 76 uncertain
  `MissingModule` findings remain in the subset corpus; no certain false
  positives were observed, but uncertainty is explicit rather than eliminated.
- **Typed receiver resolution is syntactic:** local/parameter annotations and
  literal constructor inference only; no reassignment flow, alias propagation
  or inferred cross-file return types. Nested signatures cover JS/TS; Python
  unbound class-method arity is skipped; Java/C# inherited members are
  intentionally not reported as missing; C/C++ macros/implicit declarations and
  spread/keyword/generic call shapes remain conservative.
- **Scale mode is bounded and heuristic:** checks reconstruct at most 8 affected
  paths / 8 targets / 2 MiB on demand; >2 MiB edits skip semantic checks with
  uncertainty; candidate discovery by changed declaration/enclosing container
  names can miss alias-only callers or include extra same-named containers;
  qualified member names remain excluded from the compact index by design.
- **Live effectiveness evidence is constructed and limited:** one model and
  small task sets; T20–T23 establish hidden-caller error reduction while
  visible T24–T25 are equal across conditions; general coding-error-rate
  reduction is not claimed. Candidate used more tool calls/tokens (hidden
  totals 107/142,901 vs M27 75/112,938 vs native 53/74,545 `totalTokens`)
  because it repairs all hidden callers after feedback.
- **Product boundary unchanged:** Pi is the priority; Neovim remains future;
  no full LSP parity or zg dependency is introduced. Historical M5/M16/M17–M22
  and M27 unresolved stretch/qualification gates remain unchanged.
