# M29 — System-wide Intelligence & Production Evolution

Status: **ACTIVE**. Baseline `e5d8d14` (M28 close). Target budget 8 hours,
maximum 10 hours. Campaign start recorded 2026-12-25T00:02+07:00
(target end 08:02, hard stop 10:02).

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
