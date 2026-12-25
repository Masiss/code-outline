# Changelog and Milestone History

> **Record only (non-normative).** Historical change log; authoritative guidance is in the four root documents.

This is the consolidated milestone history from the pre-campaign outline/Phase
12 baseline through M3 stabilization, committed M4 (`6ea9bd3`, tag
`m4-generalized-framework`), the post-M4 hardening audit increment, the
bounded M5 capability increment, M6/M7 checkpoints, M8–M12 scale closeout, and
M13 core-evolution closeout. Raw
details and measurements remain in the frozen reports linked under
[archive/](archive/README.md) and are not rewritten here; evidence identities
are in [EVIDENCE.md](EVIDENCE.md).

## 2026-12-23 — M13 core-evolution closeout (bounded Core Improvement scope)

- **Status:** M13 **COMPLETE** within the frozen bounded Core Improvement scope;
  project owner accepted Gate A PASS in frozen scope 2026-12-23 after finite
  closeout audit (annotated tag `m13-core-evolution-qualified`). M5 remains
  IMPLEMENTATION READY, Gate C OPEN / NOT PASS, F2/F3 OPEN; M14 had not opened
  at the M13-A closeout; production defaults and 11-language portfolio unchanged.
- **Accepted H1:** `src/engine/lex_incremental.rs` bulk-copies unchanged tail
  lossless tokens for zero-delta edits and bulk-copies the tail checkpoint
  state arena once with checked per-checkpoint `state_start` rebasing; the
  previous per-checkpoint state copy helper was removed. Non-zero-delta edits
  retain shifted-token/checkpoint/diagnostic handling; no parser/tree/query/
  semantics change.
- **Evidence:** paired A/B (release, pinned CPU 19, 5 alternating pairs per
  generated JS/Python/Go incremental workload) edit median ratios
  0.761/0.795/0.675, p95 0.742/0.817/0.678; allocator bytes/peak unchanged
  (counting-allocator accounting, **not physical RSS**). Fresh full/outline
  paired ratios 0.987–1.016 with deterministic allocation counters identical.
  Gate A threshold met; final verification PASS (check.sh, full grammar-dev
  335 passed/0 failed/25 ignored, no-default, deslop, independent oracles,
  corpus hashes); targeted closeout audit 14/14.
- **Audits and non-claims:** M13.3 multi-language resource probe (lazy shared
  artifacts, 0 leak after session drop); M13.4 application readiness gaps and
  recommended (not authorized) M14 priorities in `APPLICATION-INTEGRATION.md`.
  Provenance limitation and allocation-vs-RSS caveat retained in
  `M13-SCOPE.md`. No formal M5 Gate C batch (0/1 used); H1 does not resolve
  peak-memory debt or constitute a Gate C pass. Mandatory stop policy active:
  remaining 5/6 experiment budget unused, no further benchmark/optimization.
- Verification/evidence: `QUALIFICATION.md`, `EVIDENCE.md`, `EXPERIMENTS.md`,
  `M13-SCOPE.md`; reproducible probe `examples/m13_probe.rs`.

## 2026-12-22 — M8–M12 overnight scale closeout (11-language bounded portfolio)

- M8: language-package token-mapping validation rejects unbound syntax token
  kinds unless a fallback binds them; shared `frontends/shared/decl_common.rs`
  declaration lexer backs C/C++/Java; existing generated packages remain fresh.
- M9: added opt-in generated C, C++ and Java subset frontends with frozen
  12-file real-world corpora, independent compiler oracles, conformance,
  recovery, incremental parity and structural-query qualification
  (`tests/m9_frontend_qualification.rs`).
- M10/M11: added `engine::mixed` embedded-region routing/source mapping/query
  routing and shared Vue/Svelte component document frontends; frozen 12-file
  Vue and 12-file Svelte corpora with independent Vue/TypeScript oracles;
  template markup/style remain explicit opaque/unsupported regions while
  embedded scripts route through JS/TS (`tests/m11_frontend_qualification.rs`).
- M12: `frontend_for_language` maps all 11 languages under `grammar-dev`
  (JS/Python/TypeScript in default); docs/evidence reconciled; application
  integration note added. M5 Gate C/F2/F3 remain OPEN/NOT PASS; no
  performance benchmark or production-default change was made.
- Verification: see `QUALIFICATION.md` and `EVIDENCE.md`; scope/gates in
  `M8-M12-SCOPE.md`.

## 2026-12-20 — M5 bounded capability increment (implementation ready; Gate C OPEN)

- Added compiled textual S-expression structural queries in
  `engine::query_text` (named node/token patterns, fields, wildcards, captures,
  string token matches, alternation, quantifiers, dependency-free predicates,
  range filter and deterministic step/capture limits) plus
  `DocumentSnapshot/IncrementalSession::query_text`; typed query API unchanged.
- Expanded representative subsets: generated JS optional chaining/call/subscript,
  nullish coalescing/assignment and destructuring/default parameters (and
  default procedural JS optional calls); generated Python `match`/`case`
  structural subset + walrus plus default rejection of invalid standalone
  walrus; generated Go result lists/variadics/type assertions/type-switch
  marker. Regenerated all checked-in tables/package metadata and extended the
  qualification coverage corpus.
- Fixed generated-JS selective boundary scanning splitting destructuring
  declarations at pattern `}`; fresh/incremental structural parity verified.
- Added frozen 36-snippet conformance suite, 8-file licensed real-world corpus
  with manifest/SHA-256 evidence, complex/malformed/edit/projection/query
  qualification workloads (`tests/m5_qualification.rs`,
  `tests/query_language.rs`). M5 audit/report:
  `archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md`,
  `archive/M5-QUALIFICATION-REPORT-20261220.md`.
- Go function-literal/function-type expansion rejected after bounded-GLR
  ambiguity disabled session checkpoints for method items; deferred with
  evidence. No default-feature change, tag, commit/push, or competitive
  performance claim. Gate C remains OPEN (stable host/F2-F3 blocker); M5 is
  implementation ready, not COMPLETE.

## 2026-12-20 — Post-M4 core hardening and autonomous extension readiness audit

- Hardened declarative package validation at resolution/artifact boundaries:
  reject reserved extra-node id 0 and extra-token ids below
  `FIRST_CUSTOM_TOKEN`; reject recovery insertion without sync terminals or
  recovery options without insertion; validate the assembled generated
  `LanguageSpec` once in `build_package_artifacts`.
- Added `tests/package_validation.rs` (3 tests) for reserved schema ids,
  incoherent recovery policy, invalid references/manifest syntax, and extended
  checkpoint tests with cross-frontend provenance rejection before parser
  actions.
- Added extension manifest syntax/touchpoint documentation and
  `archive/CORE-HARDENING-20261220.md` classifying technical extension surfaces
  (no CODEOWNERS/access control/core locks/plugin sandbox; agents may evolve
  core under verification/review).
- Verification PASS: `tools/check.sh` 389 passed/4 ignored + qualification 7/7;
  full grammar-dev serial 301 passed/25 ignored; no-default PASS; deslop
  default/grammar-dev `ok: true`, 0 diagnostics. No new milestone tag,
  production-default change, or latency/speedup claim; F2/F3 remain OPEN.

## 2026-12-20 — M4 working tree: language packages and Go third language

- Added declarative language-package manifests (`grammars/{js,python,go}_subset.pkg`)
  and inline grammar production annotations resolved by `grammar/codegen/package/`
  into static package metadata, schema/token bindings, recovery policy, and
  flattened wrapper kinds emitted alongside tables.
- Consolidated shared generated-frontend plumbing: `frontends/generated.rs` token
  mapping, static generated package initialization/validation in
  `grammar/semantics/build.rs`, and removal of per-language duplicated binding/
  wrapper helper files for JS/Python.
- Added the third opt-in generated frontend `go-generated` with a lossless
  automatic-semicolon-insertion lexer, incremental lexing, boundary/projection
  cuts, session checkpoints, and shared generated-document orchestration.
- Resolved Go's composite-literal vs block ambiguity with an explicit bounded-GLR
  conflict on `primary` rather than relying on contextual terminal fallback
  (which is shadowed by LALR-merged block-shift lookahead in parenless control
  headers).
- Added Go real-world supported/gap fixtures, frontend/session/projection tests,
  and an ignored independent `go/parser` declaration oracle. No production
  default, M3 tag, commit, or measured performance claim changed.

## 2026-12-20 — M4 working tree continuation: stateful checkpoints and artifact initialization

- Extended generated-entry checkpoint resume so trusted-suffix and verified
  full-input resumes can record new checkpoints after the prefix and share
  prefix evidence; added three-language sequential-edit and malformed-edit
  convergence tests. Deterministic resumed work fell ~29% over six edits, while
  snapshot memory/allocated bytes increased (documented trade-off).
- Emitted static `GrammarMetadata`/terminal-name tables from `grammar_codegen`,
  removed runtime full-`Grammar` construction from artifact initialization,
  moved terminal-id keys to static strings, and replaced constant-GOTO
  BTreeSet/copy-heavy discovery with sorted vectors, flat range cache, and
  scratch buffers. Generated tables shrank by 1,282 lines; artifact-init
  allocation calls fell 68-72% and peak bytes by 20-26 KiB; latency claims were
  not made on the shared host.
- Preallocated opaque projection span token vectors, reducing projected Outline
  edit allocations 17-28% without changing allocation-call counts.

## 2026-12-20 — M4 working tree allocation attribution: retained accounting, projection and incremental lex

- Replaced per-checkpoint duplicate tree-node accounting (`HashSet`/stack per
  recorded checkpoint) with session-owned reusable scratch that counts shared
  immutable `Arc<GreenNode>` nodes once across all checkpoints; removed stored
  per-checkpoint `node_bytes`. Retained checkpoint bytes at session open fell
  65-68% across JS/Python/Go and continuation edit2/edit7 allocations fell
  18-26% versus the previous continuation checkpoint with unchanged parser work
  and fresh structural parity.
- Precomputed exact output length for `collapse_token_ranges` so projected
  opaque-span token vectors no longer reserve full interior length; item
  projection allocated bytes fell 25-38% with unchanged call counts.
- Added bounded replacement-derived headroom and state-buffer capacity to
  incremental lexing, avoiding whole-document vector growth for JS small edits
  (`lex_incremental` allocations 120,703 → 41,609 bytes; `Outline.edit`
  168,448 → 78,614); Python/Go paid a small fixed reserve where no realloc was
  removed. Measured and rejected a chunked flattened-sequence snapshot
  experiment (fewer bytes, more calls/complexity) and kept the simpler unique
  accounting fix.
- Added a 128 KiB retained-accounting regression bound across the three
  generated languages. No commit, tag, default-feature, production-frontend, or
  F2/F3 formal stable-host qualification change; latency claims remain
  inconclusive on the shared host.
- M4 closeout audit added leading-trivia heap accounting and reusable
  evidence-key scratch to retained accounting, reconciled stale ignored-test
  counts, ran independent Go/Python/Tree-sitter oracles and a matched M3→M4
  consolidated probe, and recorded the final completion/disposition audit in
  `archive/M4-CLOSEOUT-20261220.md`. No new optimization campaign, M5
  implementation, commit/tag, or default-feature change was made.
- No production default, M3 tag, commit, push, or publish changed; F2/F3
  formal gates remain OPEN. Details and limits:
  `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`.

## Pre-campaign baseline (through 2026-12-17)

- **Initial crate and compatibility stacks.** Repository history starts with the
  standalone outline crate (`d84225a`), consolidates the analysis engine and
  shared core behind feature gates (`9e84b71`), and tags `v0.1.0` (`7001599`) on
  the unified JS/TS pilot. The 2026-12-16 handoff (`b4ce579`) is the last commit
  before the stabilized M3 commit.
- **Core engine foundations.** The archived design, implementation, review, and
  qualification records establish the separate core engine direction:
  immutable lossless trees, schema/request/budget contracts, incremental
  sessions/reuse, recovery/accounting, projection, and declarative LR(1)/LALR(1)
  grammar tooling. See `archive/CORE-DESIGN.md`, `archive/CORE-IMPLEMENTATION-20261216.md`,
  `archive/CORE-REVIEW-20261216.md`, `archive/CORE-INDEPENDENT-REVIEW-20261216.md`,
  and `archive/CORE-QUALIFICATION-20261217.md`.
- **Historical exploration boundaries.** Early direct-codegen and closure/kernel
  experiments did not close E1 F2/F3 performance gates; procedural frontends
  remained production defaults while generated/CoreTree work stayed opt-in.
  Negative results and their conditions are recorded in
  [EXPERIMENTS.md](EXPERIMENTS.md).

## 2026-12-18 — Semantic representation research

- Clean whole-document execution moved beyond the per-item driver; prepared
  borrowed/owned input, recovered/prefix reuse, sequence flattening, inline
  reduction specialization, and semantic table decoding were investigated.
- Zero-copy borrowed input traded small latency cost for lower allocation/peak
  memory; recovered whole-document validation and canonical suffix fallback were
  added with parity checks.
- Consolidated closeout baseline: `archive/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md`;
  research rationale: `archive/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md`.

## 2026-12-18 — Runtime representation, generality, and second language

- Interned compact/fused runtime tables reduced storage substantially, but
  exposed execution trade-offs: recognition fusion stayed fast while semantic
  fusion was near parity or slower than reference, and grammar-tier actions
  increased on unchanged common workloads.
- Added/qualified the Python generated subset frontend and a second-language
  generality fixture alongside generated JS; expanded differential/recovery and
  session checkpoints; identified expanded-corpus projection/session gaps.
- Reports: `archive/RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md`,
  `archive/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md`,
  `archive/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md`,
  `archive/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md`.

## 2026-12-19 — M0/M1/M2 comparison and contract closure

- Froze a consolidated comparison checkpoint and benchmarked M0/M1/M2 on common
  and expanded workloads; recorded host-drift/noise limits and non-additivity of
  separate experiment ratios. Report:
  `archive/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md`.
- Follow-up closed expanded projection/session contract gaps: grammar-aware JS
  boundary scanning, Python layout continuation, cut-driven projection rewrite
  with exact zero-width token ownership, borrowed whole-document projected fast
  path, and in-place transparent reductions. Valid expanded fixtures became
  Complete/0 diagnostics/lossless on initial and post-edit session paths.
  Matched common-workload medians improved versus the prior window, but remain
  host-conditioned. Report: `archive/CONSOLIDATED-FOLLOWUP-20261219.md`.

## 2026-12-19 — Transparent-tail cache and initial real-world coverage

- Added a lazy fixed-size transparent-tail cache on the parser stack; paired
  same-process measurements showed faster semantic entry parsing for JS and
  Python 24–31 KB workloads. Applying cache after every node reduction was
  measured slower and rejected. Report:
  `archive/CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md`.
- Added Python modern syntax coverage and initial JS literal/regex/template
  work; later structural work superseded the initial template limitation with
  nested interpolation support. No production default changed.

## 2026-12-19 — Modern JavaScript subset and contextual grammar cleanup

- Extended generated JavaScript coverage (imports/exports, object/array spread,
  async/await, arrows, function/class expressions, for-of, contextual keywords)
  and fixed a boundary-scanner bug exposed by named imports.
- Removed duplicated statement-expression grammar towers and table growth before
  generalizing contextual terminal resolution. Report:
  `archive/CONSOLIDATED-REAL-WORLD-JS-20261219.md`.

## 2026-12-19 — Contextual terminals capability and Python modern coverage

- Made `contextual PRIMARY FALLBACK [...]` a grammar/table/runtime capability:
  validation/round-trip, compact fallback storage plus primary bitmask, and
  context handling across canonical/GLR/fused/compact/F3 semantic paths, with
  reference fallback where needed. A semantic-profile regression caught and
  fixed a missed F3 spike path.
- Added bounded Python modern constructs (async/await, `try`/`with` clauses,
  decorators, lambda, tuple/dict unpacking, contextual `type`, annotations, etc.)
  and reduced duplicate JavaScript grammar tables. Report:
  `archive/CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md`.

## 2026-12-19 — Shared structural scanning and nested interpolation

- Unified JS/Python item-boundary and cut detection into one scan per item;
  Python gained a shared `structure.rs` owner; projection rewrite consumes cuts
  without rescanning.
- Added restartable outer-token / non-restartable inner-context handling for
  JavaScript nested template interpolation and Python nested f-string
  interpolation, with fixture/differential coverage. No demonstrated speedup
  was claimed on the shared noisy host. Report:
  `archive/CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md`.

## 2026-12-19 — Architecture review and S0–S4 stabilization

- Froze the reviewed checkpoint
  `6d5fbb8be0d28f5f98dfbcb9e2380c52fd8336ca51b35becaec6ef7a9511df70`
  and produced the comprehensive architecture review/plan in
  `archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md`.
- Implemented approved stabilization within the existing tree/schema/request/
  budget baseline:
  - **S1:** shared document orchestration and validated-entry context, preserving
    distinct whole-document/item/session/recovery strategies where needed.
  - **S2:** static dense manifest/artifact initialization, immutable artifact
    validation once, release built-ins collecting opaque regions while
    debug/external paths retain full validation.
  - **S3:** canonical scalar LR/GLR/CoreTree semantics as truth; fused tables
    guarded by source table digest with reference fallback; non-canonical
    variants behind the hidden `grammar::research` archive facade.
  - **S4:** narrowed public/internal surfaces and updated architecture docs.
- Final verification: `tools/check.sh` exit 0 (389 passed, 0 failed, 4 ignored;
  grammar qualification 7/7); full grammar-dev tests exit 0 (288 passed, 0
  failed, 21 ignored); `--no-default-features` pass; deslop default/grammar-dev
  pass. Cold artifact initialization improved; matched timing mostly
  neutral-to-slightly faster (no speedup claim; one JS median higher within
  overlapping ranges). Full report:
  `archive/STABILIZATION-20261219.md`.
- **Git milestone:** commit
  `cd13f40d7be22c52e44bc34a3bd9be775abeaef5` (`feat: consolidate and stabilize
  parser framework`), annotated tag `m3-stabilized-framework` (tag object
  `0b0cc2a907fe18f228cd4d8955bc6edf6ac1e844`), pushed to `origin/main`.

## Post-M3 — Project knowledge consolidation (documentation only)

- Archived dated reports under `docs/archive/` byte-for-byte; established
  canonical living docs for architecture, contracts, development, qualification,
  methodology, roadmap, changelog, decisions, experiments, and evidence.
- Updated root README, agent instructions, and project memory to point at the
  canonical hierarchy; retired stale living state claims without altering
  runtime source, grammars, tests, feature defaults, historical receipts, or
  archived measurements.
- Remaining gaps/entry conditions are recorded in [ROADMAP.md](ROADMAP.md).


## 2026-12-22 — Final M5 Gate C remediation; M6-WP1/WP2 accepted

- Ran the one bounded final Gate C requalification batch on the frozen
  workloads/method. Gate C remains **OPEN / NOT PASS**: Go generated incremental
  median/p95 1.956x/1.602x, JS generated peak-memory delta 1.562x, and Go
  generated memory delta 1.1105x. No threshold or default changed; M5 is not
  COMPLETE. See `archive/M5-GATE-C-REMEDIATION-20261222.md`.
- Final diff audit rejected/reverted the unproven M5 Go incremental and JS
  dense/fused-memory experiments; retained only the evidence-backed conservative
  Go FullSyntax opaque-region walk skip. M5 remains IMPLEMENTATION READY, Gate C
  OPEN / NOT PASS, F2/F3 OPEN.
- Independently completed M6-WP1 Go named function types and M6-WP2 Python
  class-pattern subset under frozen scopes. Both pass their scoped correctness
  gates and post-disposition verification; M6 as a whole remains open, not
  complete. A separate 60-file/20-per-language corpus gate is frozen in the
  roadmap before another M6 work package.

## 2026-12-22 — M6-WP3 corpus audit and WP4 Python same-line suites

- Added a frozen, licensed 60-file npm/CPython/Go real-world corpus with source
  provenance and independent syntax-oracle receipts. The bounded sample is not
  comprehensive language coverage or proof of Tree-sitter parity.
- The one baseline/candidate corpus audit found 1/60 FullSyntax Complete files
  on each revision and no new Complete files; the M6 global coverage gate
  remains OPEN / NOT PASS.
- M6-WP4 added one generated-Python `simple_stmt NEWLINE` suite alternative.
  The old `dataclasses.py` recovery barrier no longer hides the
  `FrozenInstanceError` class and later declarations, though that file remains
  Recovered and newly visible unsupported constructs increase its diagnostic
  count. No JS/Go behavior changed, and all corpus observations remain
  schema-valid and lossless.
- No performance benchmark, M5 requalification, threshold change, or default
  parser change was made. M5 Gate C and F2/F3 remain open; M6 is not COMPLETE.


## 2026-12-22 — M6-WP5 generated JavaScript ASI

- Added opt-in package-declared, parser-state-aware automatic-semicolon
  handling to the generated grammar runtime, including restricted/forbidden and
  non-terminating boundaries, and safe semicolonless top-level item boundaries
  for session/fresh Outline parity. Differential malformed-input regressions
  cover redundant explicit terminators and incomplete assignment RHS cases.
- On the fixed 60-file corpus, FullSyntax Complete improved from 1/60 to 3/60,
  JS diagnostics fell 49 → 23, and 141 additional non-error top-level nodes
  became reachable across 19 JavaScript files. Python and Go were unchanged.
- Preserved exact lossless/schema/range invariants for all 120 observations.
  M6 global gate remains OPEN / NOT PASS; M5 Gate C/F2/F3 remain open.
- No benchmark, threshold change, or production-default change. Full ECMA-262
  ASI is not claimed; same-line nested do-while ASI remains deferred.

## 2026-12-23 — M13-B architectural evolution (owner-approved scope exception)

- **Status:** **TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION**; annotated tag `m13b-architectural-evolution`. H4 v1 remains rejected; H4 v2 is accepted technically despite exceeding the stricter frozen H4 implementation limit. Two compile-only sketch classifications remain unpredeclared; campaign-level budget compliance is not declared PASS.
- H3 removes the duplicated checkpoint byte offset and adds checked `LexDocument::checkpoint_byte_offset`. H4 v2 enables one schema-bound Go function-literal pressure case through a file-item/block-statement split, with no added GLR cell and restored parser checkpoints. H5 adds production/source-line context to unresolved grammar-build diagnostics.
- Final verification: `tools/check.sh` and the full serial grammar-dev suite pass; no-default and deslop checks pass. M5 remains IMPLEMENTATION READY, Gate C OPEN / NOT PASS, F2/F3 OPEN. No formal Gate C requalification, physical-RSS improvement, semantic/workspace layer, new default, or 12th frontend is claimed.
- Consolidated R1–R9/H1–H5 handoff and evidence: [`M13-B-SCOPE.md`](M13-B-SCOPE.md).

## 2026-12-23 — M14 application runtime/workspace (COMPLETE)

- **Status:** M14 is COMPLETE within the owner-accepted frozen bounded scope;
  annotated tag `m14-workspace-intelligence`. The measurement-sequencing
  deviation remains disclosed; this is not unqualified process compliance.
- Added opt-in `application`/`application-serde`: revisioned document lifecycle
  with existing Incremental Core for JavaScript/TypeScript/Python and explicitly
  `OutlineOnly` legacy fallback for the other eight portfolio languages.
- Added explicit 11-language workspace declaration candidates with bounded
  paths/files/names/results/context. Duplicate names remain candidates, not a
  resolution. Context retrieval revalidates the complete caller-visible
  candidate against the canonical index record, rejecting caller-tampered name,
  range or evidence fields; rejected updates invalidate old path facts.
- Reused revision-tagged JS/TS analysis and one-shot Vue/Svelte source-map
  mapping. No new resolver, filesystem watcher, persistent store, Pi extension,
  LSP protocol, default-feature change or 12th language.
- Corrected final probe: 148 files / 2,374,855 bytes / 5,629 declarations;
  757,972 estimated logical retained bytes; 91.640 ms cold index, 1.711 µs
  lookup p95, 8.669 µs 1 KiB edit p95, and 9,278-byte 32-candidate response.
  Process samples: max RSS/`VmHWM` 6,996 KiB, max sampled PSS 5,112 KiB; no
  allocator-byte accounting was collected. These are not LSP comparisons.
- Verification on the final source: `tools/check.sh`, full serial
  application+grammar-dev suite (**355 passed, 0 failed, 25 ignored**),
  no-default check, corpus manifests, independent oracles and zero-diagnostic
  deslop all pass. Two earlier process runs on superseded binaries are preserved
  and excluded; exactly one post-correction release run qualifies. M5 remains
  IMPLEMENTATION READY, Gate C OPEN / NOT PASS, F2/F3 OPEN. M15 was not opened.

## 2026-12-23 — M15 Pi integration and M16 finite dogfooding closeout

- **M15 COMPLETE within frozen bounded scope:** added the opt-in Pi TypeScript
  extension and Rust JSONL helper, bounded workspace/context/search/verify
  tools, revision-aware native edit guard and automatic syntax-only feedback.
  Final gates include real Pi execution, helper/client lifecycle tests, exact
  frozen corpus manifests, one-host cold/warm resources, `tools/check.sh`, the
  complete serial `application,grammar-dev` suite, and independent Go/Java/
  Vue/Svelte oracles. No feature default, LSP, semantic resolver, or persistent
  service was introduced.
- **M16 PARTIAL:** tasks 2–4 passed. The single matched Task 1 pair failed the
  frozen token-reduction and no-lower-task-success gates; the memory-targeted
  Pi Lens workflow was unavailable. No second pair or LSP-parity claim is made.
- The M14 measurement-sequencing deviation remains disclosed without an
  unqualified process-compliance claim. Preliminary M15 probe receipts remain
  preserved and excluded. The M15 closeout is committed and pushed under
  annotated tag `m15-pi-integration`; M16 remains partial and untagged. Full
  gates and hashes: [M15-M16-SCOPE.md](M15-M16-SCOPE.md) and
  [EVIDENCE.md](EVIDENCE.md).


## 2026-12-23 — M18 cross-file live intelligence and M19 efficiency

- **M18 COMPLETE:** wired the bounded relationship workspace into the Pi
  helper index/edit/refresh/delete lifecycle, filtered cross-file candidates
  to local-target-free usages, added added-file impact and compact cross-file
  automatic feedback, and verified automatic Code Guard with the retrieval
  tool inactive. Completion tag `m18-cross-file-live-intelligence`.
- **M19 COMPLETE within frozen experiments:** accepted indexed relationship
  extraction ranges (4.7x repeat extraction, 3.8x delta, 2.7x workspace
  changed update) and shared parsed-outline reuse (27% helper sync reduction);
  rejected and reverted E1 after its quadratic hypothesis was disproven.
  Memory retained bytes unchanged; no parser/grammar/default changes.


## 2026-12-23 — M20 live coding qualification

- **M20 COMPLETE within frozen finite scope:** 6 representative Rust/JS tasks
  (cross-file signature, rename/repair, removal, shadow/import, unrelated edit,
  mixed multi-turn session) verified under native Pi, M17 baseline and final
  candidate: 18/18 correctness. Candidate automatic feedback surfaced 6
  cross-file candidate notes, stayed silent on unrelated edits and did not
  report the shadowed file; retrieval tool remained inactive and stale Code
  Guard was verified. Metrics include tool calls/turns/tokens/latency/RSS;
  bounded dogfooding readiness only, no LSP comparator or broad claim.


## 2026-12-24 — M21 deep engine optimization & intelligence quality

- R1 forensic cleared M20 memory outliers (not reproducible; +~5 MiB helper child and ~1.5 MiB extension overhead; 148-file retained 7.1 MB / helper 14.2 MiB RSS).
- E7 accepted (Core declaration parse cache; warm JS context -61%); E8/E8b rejected and reverted (1–3%/1.6% below threshold).
- E5/E6 accepted (qualified/member cross-file filter; explicit local-binding evidence; fixture false positives removed, positives preserved); E9 accepted (distinct-path cross-file display).
- R4 harder 6-task Pi suite: initial 5/6 each condition exposed H1 feedback display defect; after E9 candidate follow-up passed H1 and exposed hidden file; candidate removed H2/H3 false positives, H5 silent; historical M5/M16 gates unchanged.


## 2026-12-24 — M22 adaptive scale-driven architectural evolution (partial primary checkpoint)

- Added compact `RelationshipIndex` lazy cross-file storage and compact
  `WorkspaceIndex` metadata/index packing; default bounded application
  contracts remain unchanged.
- Added explicit `--scale` Pi helper profile (50k files, 5 MiB source, 40 MiB
  live window, 8 LRU live documents), batched extension registration beyond
  512 paths, and explicit incomplete/rejected refresh coverage reporting.
- Optimized large/trivia-tail edits with verified metadata fast paths,
  correctness-guarded structural delta, relationship name reuse and parsed
  outline reuse; preserved explicit truncation and lexical-candidate limits.
- Final measurements: 10k files 53.52 MiB RSS / 3.15 s, normal edit p95 0.253 ms,
  cross-impact p95 2.47 ms, 1 MiB edit p95 40.10 ms, 100k-edit stress 0% RSS
  growth; 50k files accepted 243.19 MiB RSS (target 128, under 256 max), 5 MiB
  edit p95 426 ms / 475 MiB remains an explicit stretch limitation. See
  [M22-SCALE.md](M22-SCALE.md).


## 2026-12-24 — M23 scale continuation (partial checkpoint)

- Accepted H1: scale-only Core limits allow 5 MiB documents to complete
  incremental state (104,694 reused nodes) instead of ResourceExceeded.
- Accepted H2: helper source/parsed Arc ownership removes legacy parse/source
  clones during refresh.
- Accepted H3: fast internal source identities, skipped redundant passive
  relationship indexing in sync and Arc-identical structural delta; public
  relationship FNV snapshot fingerprints remain unchanged.
- Final results: 5 MiB edit p95 426.20 -> 144.34 ms and RSS 475.25 ->
  384.28 MiB; 1 MiB p95 40.10 -> 33.60 ms; 10k edit p95 0.253 -> 0.137 ms;
  10k cross p95 2.471 -> 1.737 ms; 50k 243.16 MiB / 16.86 s; stress 0% RSS
  growth. H4 compact name-index experiment rejected/reverted (50k RSS
  191,776 -> 194,184 KB, helper 243.2 -> 251.4 MiB from reallocation
  high-water retention). M23 PARTIAL: 5 MiB still exceeds stretch
  latency/memory and 50k remains above 128 MiB target; no tag. See
  [M23-SCALE-CONTINUATION.md](M23-SCALE-CONTINUATION.md).


## 2026-12-24 — M24 prefix-preserving incremental lexing (partial)

- Added JS/TS in-place prefix-preserving lexing for EOF append and
  same-length suffix-equal edits; general incremental/fresh paths remain the
  fallback. Isolated 5 MiB marker lex 60.16 -> 0.011 ms; helper 5 MiB p50
  112.77 -> 79.65 ms and RSS 384.28 -> 307.68 MiB. M24 PARTIAL: p95 5 MiB
  unchanged due two changed-boundary samples, 50k RSS and tree reconstruct
  frontier remain; see [M24-SCALE-EVOLUTION.md](M24-SCALE-EVOLUTION.md).


## 2026-12-24 — M25 trivia tree reuse (partial)

- Added verified direct immutable-tree reuse for document-invariant
  trivia-only edits (binary-search trivia overlap, parser-state guard, exact
  ambiguity/diagnostic/region/status preservation). 5 MiB marker apply
  ~50 -> 0.7–2.7 ms; helper p50 79.65 -> 25.06 ms, RSS 307.68 -> 300.86 MiB;
  1 MiB p50 18.64 -> 11.27 ms. M25 PARTIAL: changed-boundary p95 and 50k/
  import/tree-reuse frontiers remain; see
  [M25-SCALE-EVOLUTION.md](M25-SCALE-EVOLUTION.md).


## 2026-12-24 — M26 literal reuse and suffix convergence (partial)

- Extended verified direct tree reuse to parse-invariant same-length JS/TS
  number/string/regex literal edits; added early relex convergence for
  same-length in-place suffix validation. Middle 5 MiB number edit 76.18 ->
  6.75 ms; identifier 130.11 -> 61.66 ms; insertion/deletion remain ~107–115 ms
  general path. M26 PARTIAL; see [M26-SCALE-EVOLUTION.md](M26-SCALE-EVOLUTION.md).
