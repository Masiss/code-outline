# Documentation Map — code-outline (M3 baseline through M16 Pi integration/dogfooding)

Status: living documentation hierarchy established after the M3 stabilization
commit `cd13f40d7be22c52e44bc34a3bd9be775abeaef5`. M3 remains the earlier
annotated release baseline; M4 is committed, tagged `m4-generalized-framework`
at `6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0`, and pushed. The current `main` tree also contains the post-M4
core-hardening/autonomous-extension-readiness audit and the bounded M5 capability
increment (no new milestone tag or production-default change). The final M5
Gate C remediation remains OPEN / NOT PASS. M6-WP1/WP2, WP4, WP5 and the
bounded WP6 capability batch pass their scoped criteria. On the frozen WP3
60-file corpus the final candidate has 11/60 FullSyntax Complete files
(8 JavaScript, 1 Python, 2 Go), including eight newly Complete files with at
least one per language and no baseline-Complete regression, so the M6 global
coverage/reuse gate is **PASS**, and M6 is **COMPLETE** within this frozen
bounded coverage/reuse acceptance scope (project-owner accepted 2026-12-22;
annotated tag `m6-coverage-reuse-qualified`). The M7 first checkpoint
(`M7-SCOPE.md`) is **COMPLETE** within its frozen six-language acceptance scope
(project-owner accepted 2026-12-22 after finite closeout audit; annotated tag
`m7-six-language-checkpoint`): five generated frontends (JS/Python/Go/Rust/C#)
and the shared procedural TypeScript frontend qualify the six checkpoint
languages (practical M6 corpus 15/60 Complete; Rust 12/12, C# 4/4, TypeScript
9/12 real-world Complete). M8–M12 are **COMPLETE within the frozen bounded
scale scope** (`M8-M12-SCOPE.md`): the 11-language portfolio adds C, C++, Java,
Vue and Svelte, with shared package validation/declaration lexing and
`engine::mixed` embedded-region routing/source mapping. M13-A is **COMPLETE
within its bounded Core Improvement scope** (`M13-SCOPE.md`; project-owner
accepted Gate A PASS in frozen scope 2026-12-23; annotated tag
`m13-core-evolution-qualified`): H1 removes avoidable incremental lexical
tail-splice work in the shared generated edit path, with no allocation-byte/
peak or fresh-parse regression and no formal Gate C pass claim. M13-B is
**TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION**
(`M13-B-SCOPE.md`; annotated tag `m13b-architectural-evolution`). The H4
implementation-limit deviation and ambiguous compile-only sketch accounting
remain explicit; campaign-level budget compliance is not declared PASS. No full-language or
comprehensive Tree-sitter parity claim is made. M14 is **COMPLETE within its
frozen bounded application-runtime/workspace scope** (`M14-SCOPE.md`); its
measurement sequencing caveat is recorded there. M15 is **COMPLETE within its
frozen bounded Pi-integration scope** (`M15-M16-SCOPE.md`). M16 is **PARTIAL**:
Tasks 2–4 pass, but the single matched Task 1 pair failed its token-reduction
and task-success gates; the memory-targeted B workflow was unavailable. M15's
qualified implementation/closeout is committed and pushed with annotated tag
`m15-pi-integration`; M16 remains untagged. M5 remains IMPLEMENTATION READY
with Gate C/F2/F3 OPEN / NOT PASS. See qualification and roadmap.

## Reading order

1. New developer or agent: repository [README](../README.md) →
   [DEVELOPER-GUIDE](DEVELOPER-GUIDE.md) → [ARCHITECTURE](ARCHITECTURE.md).
2. Contract or behavior question: [CORE-CONTRACTS](CORE-CONTRACTS.md), then
   [QUALIFICATION](QUALIFICATION.md) for what is actually verified.
3. Change planning: [ROADMAP](ROADMAP.md), [DECISIONS](DECISIONS.md), and
   [EXPERIMENTS](EXPERIMENTS.md) before proposing a replacement or optimization.
4. Measurement or evidence question: [PERFORMANCE-METHODOLOGY](PERFORMANCE-METHODOLOGY.md),
   [EVIDENCE](EVIDENCE.md), then the cited report in
   [archive/](archive/README.md).
5. Milestone/history question: [CHANGELOG](CHANGELOG.md).

## Canonical documents and ownership

| Document | Ownership / role | Lifecycle |
|---|---|---|
| [../README.md](../README.md) | Project entry point, current milestone, feature/language summary, doc navigation | Living |
| [../AGENTS.md](../AGENTS.md) | Mandatory repository rules for coding agents and contributors | Living |
| [../MEMORY.md](../MEMORY.md) | Short agent memory pointer to authoritative docs; no independent claims | Living pointer |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Module ownership, dependency rules, dataflow, feature gates, architectural debt | Living; must match source |
| [CORE-CONTRACTS.md](CORE-CONTRACTS.md) | Normative MUST/SHOULD contracts and explicit qualification/experimental status of extensions | Normative; contract changes require source/tests |
| [DEVELOPER-GUIDE.md](DEVELOPER-GUIDE.md) | Build/test, frontend integration, debugging, grammar generation, recording findings | Living |
| [QUALIFICATION.md](QUALIFICATION.md) | Current test matrix, gate state, ignored probes, and verification summaries through M14 | Living snapshot + dated verification record |
| [M8-M12-SCOPE.md](M8-M12-SCOPE.md) | Frozen bounded M8–M12 scale gates, corpora/oracles, closeout results and non-claims | Dated scope/closeout report |
| [M13-SCOPE.md](M13-SCOPE.md) | Frozen M13 core-evolution scope, H1 experiment evidence, resource/application audits, closeout and non-claims | Dated scope/closeout report |
| [M13-B-SCOPE.md](M13-B-SCOPE.md) | Frozen M13-B research gates, R1–R9 dispositions, H1–H5 findings, pressure cases, owner exception and consolidated handoff | Dated technical qualification; accepted with owner-approved scope exception |
| [APPLICATION-INTEGRATION.md](APPLICATION-INTEGRATION.md) | M14 application runtime/workspace API, ownership boundaries, limits, evidence, plus historical M13 readiness audits | Living API design note |
| [M14-SCOPE.md](M14-SCOPE.md) | Frozen M14 acceptance gates, application workload, final evidence and limitations | Frozen scope + appended results; do not rewrite gates |
| [PI-INTEGRATION.md](PI-INTEGRATION.md) | Opt-in Pi helper, tool behavior, bounds, fallback, and troubleshooting | Living integration guide |
| [M15-M16-SCOPE.md](M15-M16-SCOPE.md) | Frozen Pi integration/dogfooding gates and evidence dispositions | M15 complete; M16 partial; frozen scope + append-only results |
| [M16B-INTERFACE-CORRECTION.md](M16B-INTERFACE-CORRECTION.md) | Frozen M16-B context-economy/tool-interface correction scope, deterministic targets, corrected prospective pair and results | Implementation + interface gates qualified; prospective token gate failed, M16 partial; owner disposition pending |
| [M16B-INTERFACE-NOTES.md](M16B-INTERFACE-NOTES.md) | Independent audit evidence for the historical M16 interface defects | Dated evidence notes; historical M16 claims unchanged |
| [M16C-INTERACTION-ARCHITECTURE.md](M16C-INTERACTION-ARCHITECTURE.md) | Frozen M16-C interaction-architecture scope (R1–R8 dispositions, unified tool, task suite, thresholds) + results | Frozen scope + appended results; implementation committed in `73fa09f`; M16 partial |
| [M16D-ADAPTIVE-ACTIVATION.md](M16D-ADAPTIVE-ACTIVATION.md) | Frozen M16-D adaptive activation scope, deterministic intent gate, frozen 5-cell results, and limits | Frozen scope + results; M16-D partial checkpoint committed `1f14f61` |
| [M16E-RETRIEVAL-COMPLETENESS.md](M16E-RETRIEVAL-COMPLETENESS.md) | Frozen M16-E qualified-name lookup, occurrence disposition, bounded activation lease, lifecycle smoke, 15-cell matched matrix, gates, closeout audit and limits | Frozen scope + results; M16-E partial checkpoint committed/pushed; no completion tag |
| [M17-LIVE-RELATIONSHIP-INTELLIGENCE.md](M17-LIVE-RELATIONSHIP-INTELLIGENCE.md) | Frozen M17 standalone live relationship intelligence: R1–R10 inventory, shared facts, lexical/call/qualified candidates, incremental equivalence/impact, Pi feedback, resources, gates and limits | Frozen scope + results; owner disposition accepted; completion tag `m17-live-relationship-intelligence` |
| [M18-CROSS-FILE-LIVE-INTELLIGENCE.md](M18-CROSS-FILE-LIVE-INTELLIGENCE.md) | Frozen M18 cross-file live intelligence: helper lifecycle wiring, passive snapshot refresh, local-target-aware cross-file candidates, added-file impact, compact feedback | Frozen scope + results; M18 completion status below |
| [M19-INCREMENTAL-INTELLIGENCE-EFFICIENCY.md](M19-INCREMENTAL-INTELLIGENCE-EFFICIENCY.md) | Frozen M19 extraction/parsed-reuse efficiency experiments, paired release probe results, accepted/rejected dispositions | Frozen scope + results; E1 rejected, E2/E3 accepted |
| [M20-LIVE-CODING-QUALIFICATION.md](M20-LIVE-CODING-QUALIFICATION.md) | Frozen finite M20 coding-agent tasks, native/baseline/candidate Pi RPC trials, correctness/feedback/tokens/resources and bounded readiness | Frozen scope + results; bounded dogfooding only |
| [M20-BONUS-ROI.md](M20-BONUS-ROI.md) | Frozen bonus E4 background indexing parsed-reuse hypothesis, paired 148-file measurement, rejection and revert | Frozen scope + result; rejected below threshold |
| [M21-SCOPE.md](M21-SCOPE.md) | M21 deep engine optimization and intelligence quality: R1 memory forensic, E5–E9 experiments, R4 harder coding suite and results | Frozen research/experiments + results |
| [M22-SCALE.md](M22-SCALE.md) | M22 adaptive scale envelope, compact/lazy index evolution, 1k/10k/50k scale, edit/cross-file latency, stress and large-file results | Frozen scope + results; achieved vs stretch gates explicit |
| [M23-SCALE-CONTINUATION.md](M23-SCALE-CONTINUATION.md) | M23 continuation: large-document Core limits, Arc ownership, fast internal source identities, profiling and results | Partial checkpoint; H1–H3 accepted, 5 MiB/50k stretch limits recorded |
| [M24-SCALE-EVOLUTION.md](M24-SCALE-EVOLUTION.md) | M24 prefix-preserving in-place incremental lexing, suffix fast path, parity tests and resource trade-offs | Partial checkpoint; H5 accepted, tree reuse/50k limits recorded |
| [M25-SCALE-EVOLUTION.md](M25-SCALE-EVOLUTION.md) | M25 verified document-invariant trivia tree reuse, middle/boundary edit tests, apply/p50/RSS results | Partial checkpoint; H6 accepted, general suffix/50k/reuse frontiers recorded |
| [M26-SCALE-EVOLUTION.md](M26-SCALE-EVOLUTION.md) | M26 parse-invariant literal reuse, early suffix convergence, representative middle non-trivia/insert/delete profile | Partial checkpoint; H7/H8 accepted, local tree/50k/import frontiers recorded |
| [M27-REPORT.md](M27-REPORT.md) | M27 localized incremental execution, in-place lex splice, 11-language live intelligence, compact workspace/relationship representation and 50k memory evidence | Frozen scope [M27-SCOPE.md](M27-SCOPE.md) + results; 50k target met, 128 MiB stretch and combined H3 relationship update cost recorded |
| [M28-SCOPE.md](M28-SCOPE.md) | M28 intelligence depth and live coding effectiveness: error-class baseline, bounded integrity checks, semantic contracts/typed receivers, Pi feedback, 11-language workflows and resource evidence | Closed at checkpoint `0983ff1`; scope/hypotheses/completion criteria and closure record; unresolved limits explicit |
| [M28-REPORT.md](M28-REPORT.md) | M28 bounded live integrity checks, semantic contracts and typed receivers, Pi feedback integration, 11-language seeded workflows, repeated live trials and resource evidence | Closed at checkpoint `0983ff1`; results and unresolved limits recorded |
| [M29-SCOPE.md](M29-SCOPE.md) | M29 system-wide intelligence and production evolution: flow/data-flow, heritage/overload/interface/container/nullability semantics, 11-frontend modern coverage, Pi repair fixes, qualification and resource evidence | Completed; objectives/gates/hypotheses/iterations and closure record |
| [M29-REPORT.md](M29-REPORT.md) | M29 findings, semantic/checker evolution, generated-frontend verification and JS grammar extension, lifecycle repair UX, performance/memory and known limits | Completed; results and unresolved limits recorded |
| [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md) | Predeclared measurement protocol and host evidence requirements | Normative core; dated appendices are preserved protocol history |
| [ROADMAP.md](ROADMAP.md) | Completed scope boundaries, remaining backlog, entry/reconsideration conditions | Living; reprioritized only with evidence |
| [CHANGELOG.md](CHANGELOG.md) | Milestone chronology from pre-campaign baseline through M3, committed M4, post-M4 hardening, M5–M12, M13-A/M13-B and M14 application-runtime closeouts | Append-only history |
| [DECISIONS.md](DECISIONS.md) | Consolidated architecture decision records and rationale | Living ADR log; superseded decisions marked |
| [EXPERIMENTS.md](EXPERIMENTS.md) | Failed/rejected/superseded/inconclusive/deferred experiment ledger | Append-only ledger; entries immutable except links/status clarification |
| [EVIDENCE.md](EVIDENCE.md) | Source checkpoints, report hashes, receipts, benchmark/qualification register | Living register for historical facts; historical measurements not rewritten |
| [archive/README.md](archive/README.md) | Index and usage rules for frozen historical reports | Frozen archive |

## Precedence and conflict resolution

When documents disagree, trust in this order:

1. Source, generated artifacts, architecture/contract tests, and reproducible
   qualification runs for the current tree.
2. [CORE-CONTRACTS.md](CORE-CONTRACTS.md) and [ARCHITECTURE.md](ARCHITECTURE.md)
   for intended normative/ownership constraints, with their explicit status
   labels.
3. [QUALIFICATION.md](QUALIFICATION.md), [EVIDENCE.md](EVIDENCE.md), and
   [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md) for verified
   behavior and measurement limits.
4. [ROADMAP.md](ROADMAP.md), [DECISIONS.md](DECISIONS.md), and
   [EXPERIMENTS.md](EXPERIMENTS.md) for rationale and future direction.
5. `docs/archive/` reports for the historical record only. Their "current",
   "working tree", "open", test counts, and file paths describe the date of the
   report and are not current project state.

The archive is byte-for-byte frozen: its original measurements, links, and
path strings are preserved as evidence. A path written as `docs/...` inside an
archive report refers to the pre-archive layout; map the filename through
[archive/README.md](archive/README.md). Raw receipts, build outputs, tarballs,
and source checkpoints are deliberately not committed to Git; they remain under
the ignored workspace cache described in [EVIDENCE.md](EVIDENCE.md).

## M5 records

- [M5 capability audit and frozen scope](archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md)
- [M5 qualification report](archive/M5-QUALIFICATION-REPORT-20261220.md)
- [Final M5 Gate C remediation result](archive/M5-GATE-C-REMEDIATION-20261222.md)
- Frozen real-world corpus manifest/licenses:
  `tests/fixtures/m5/README.md` and `tests/fixtures/m5/licenses/`.
- M5 shared query module: `src/engine/query_text/`; qualification suite:
  `tests/m5_qualification.rs`; raw receipts: `.cache/m5-20261220/receipts/`
  (ignored by Git).

## M6 records

- Current WP1–WP6 scopes and outcomes: [ROADMAP](ROADMAP.md).
- Fixed 60-file real-world corpus, provenance, and licenses:
  `tests/fixtures/m6/corpus/`.
- WP3/WP4 root-cause analysis and results: [EXPERIMENTS](EXPERIMENTS.md),
  [QUALIFICATION](QUALIFICATION.md), and [EVIDENCE](EVIDENCE.md).

## M7 records

- Status: **COMPLETE** in frozen six-language first-checkpoint scope
  (owner-accepted 2026-12-22; annotated tag `m7-six-language-checkpoint`).
- Frozen scope and gates: [M7-SCOPE.md](M7-SCOPE.md).
- New-language conformance/corpus fixtures and hashes:
  `tests/fixtures/m7/` (Rust, C#, TypeScript).
- Qualification suite: `tests/m7_frontend_qualification.rs`; results:
  [ROADMAP](ROADMAP.md), [QUALIFICATION](QUALIFICATION.md),
  [EXPERIMENTS](EXPERIMENTS.md), and [EVIDENCE](EVIDENCE.md).

## M13-A records

- Status: **COMPLETE** in the frozen bounded Core Improvement scope
  (project-owner accepted Gate A PASS 2026-12-23 after finite closeout audit;
  annotated tag `m13-core-evolution-qualified`). M5 Gate C/F2/F3 remain
  OPEN/NOT PASS; M14 had not opened at the M13-A milestone closeout. The separately authorized M14 application campaign is recorded below.
- M13-A scope, H1 tail-splice evidence, resource/application audits and
  non-claims: [M13-SCOPE.md](M13-SCOPE.md).
- M13-B final technical qualification and consolidated R1–R9/H1–H5 handoff:
  [M13-B-SCOPE.md](M13-B-SCOPE.md). Accepted with owner-approved H4 scope
  exception; do not claim full campaign-level budget compliance.
- Reproducible diagnostic probe: `examples/m13_probe.rs`; H1 runtime change:
  `src/engine/lex_incremental.rs`.
- Qualification/evidence summaries: [QUALIFICATION](QUALIFICATION.md),
  [EXPERIMENTS](EXPERIMENTS.md), [EVIDENCE](EVIDENCE.md),
  [DECISIONS](DECISIONS.md), [ROADMAP](ROADMAP.md), and
  [APPLICATION-INTEGRATION](APPLICATION-INTEGRATION.md).

## M14 application records

M14 is COMPLETE within the frozen bounded application/runtime scope; annotated
milestone tag: `m14-workspace-intelligence`. The measurement-sequencing
deviation is disclosed in the final gate record.

- Frozen gates and final M14 evidence: [M14-SCOPE.md](M14-SCOPE.md).
- User-facing API/ownership boundaries: [APPLICATION-INTEGRATION.md](APPLICATION-INTEGRATION.md).
- Current verification receipts/hashes: [QUALIFICATION.md](QUALIFICATION.md) and [EVIDENCE.md](EVIDENCE.md).

## Maintenance rules

- Update the owning canonical document instead of adding a parallel summary.
- Dated research/qualification reports belong under `docs/archive/` once their
  conclusions are reflected in the living docs.
- Do not edit frozen archive files to make historical claims match current
  architecture. Add a new decision/evidence entry and link the old report.
- Record new checks in [QUALIFICATION.md](QUALIFICATION.md), new source/report
  identities in [EVIDENCE.md](EVIDENCE.md), rejected trials in
  [EXPERIMENTS.md](EXPERIMENTS.md), and accepted direction in
  [DECISIONS.md](DECISIONS.md).
- Keep `Cargo.toml` feature defaults and public behavior out of documentation
  changes; record discovered engineering issues in [ROADMAP.md](ROADMAP.md).
