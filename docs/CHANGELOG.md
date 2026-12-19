# Changelog and Milestone History

This is the consolidated milestone history from the pre-campaign outline/Phase
12 baseline through M3 stabilization. Raw details and measurements remain in the
frozen reports linked under [archive/](archive/README.md) and are not rewritten
here; evidence identities are in [EVIDENCE.md](EVIDENCE.md).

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
