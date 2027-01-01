# Core 0.1 readiness plan

## Objective

Meet the mandatory Core 0.1 outcomes and gates in [PRODUCT.md §§2, 4, 5 and
8.3](../../PRODUCT.md). This plan summarizes readiness across the workstreams;
it does not repeat their detailed work items.

## Current state

**In progress; no overall Core 0.1 qualification.** The tracked code checkpoint is
`8a1ff46` (`fix: restrict localized root-wrapper flattening to generated validation`). Source and tests contain a broad
engine, application and integration implementation, and the `grammar-dev`
profile routes Core frontends across the current 11-language product scope.
Implementation availability is uneven and does not establish equal language
quality.

These assessments use the tracked baseline and dated records. The working tree
contains only watcher-generated `.zvec-grep` index churn left uncommitted. The
current handoff records the scoped verification and ownership boundary.

The qualification records keep M31 and Wave 7 verdicts scoped to their recorded
sources. M32 and Core 0.1 are reported separately under the approved Wave 8
contract. M32 currently records Gate B OPEN, Gate C NOT MEASURED, Gate D as a
partial pilot, Gate E as development measurement only, Gate F OPEN, and current
Gate G OPEN/NOT MEASURED. Those M32 states do not substitute for a Core 0.1
qualification result. See [M32 gate matrix](../M32-GATE-MATRIX.md) and the
[qualification index](../qualification/README.md).

| Concern | State | Owning plan |
|---|---|---|
| L1 syntax, recovery and incremental correctness | Broad frozen-corpus coverage exists; formal recovery gate remains open | [Parser and grammar](parser-and-grammar.md) |
| Production-profile frontend availability | 3/11 languages route to Core without `grammar-dev`; the other eight use `OutlineOnly`. Their generated Core frontends remain opt-in qualification/research surfaces under ARCHITECTURE §2.1, so production 11-language readiness is not established. | [Parser and grammar](parser-and-grammar.md), [Consolidation](consolidation-and-extensibility.md) |
| L2–L4 reliability | Runtime producers and consumers exist; independent contract-sized evidence is incomplete | [Intelligence](intelligence.md) |
| Parser competitiveness and resource targets | Development evidence exists; formal comparative status is not established | [Performance and resources](performance-and-resources.md) |
| Consolidation and extensibility | Bounded package loader exists; Gate F and integrated readiness remain open | [Consolidation and extensibility](consolidation-and-extensibility.md) |
| Standalone parser/CLI | PRODUCT target; [`Cargo.toml`](../../Cargo.toml) has no installed binary target. PRODUCT §8.3 does not state a separate CLI release gate | This overview; command/interface scope remains subject to approved product scope |

## Applicability by release scope

| Work | Core 0.1 | M32 | Pi 0.2 |
|---|---|---|---|
| L1–L4 quality | Mandatory | Gates B/C in frozen M32 scope | Inherits qualified Core capability |
| Parser competitiveness and resource targets | Mandatory | Gate E and applicable integrated resource evidence | Inherits Core outcomes |
| Consolidation | Mandatory | Gate F | Inherits Core outcomes |
| Integrated correctness/regression | Mandatory | Gate G | Inherits Core outcomes plus Pi integration evidence |
| L5a qualification | Conditional: only capabilities claimed as qualified; not full L5a coverage | Gate D is mandatory for M32 | As required by Pi capability scope |
| Pi product gate | Not applicable | Not applicable | Mandatory |

M32 completion is not a proxy for Core 0.1 completion. Pi 0.2 does not make
the Pi product gate a Core 0.1 or M32 blocker.

## Current development priorities

- L1–L4 correctness and end-to-end consumer consistency.
- Recovery and structural/query coverage gaps.
- Comparative performance and resource bottlenecks.
- Qualification-tooling alignment and independent evidence readiness.

Revise priorities when evidence changes the bottleneck. This list does not
prescribe a fixed execution sequence.

## Remaining cross-system work

1. Close work applicable to the Core 0.1 mandatory rows in the matrix above,
   preserving PRODUCT gates and ARCHITECTURE contracts. M32-only and Pi-only
   work remains in its own scope and is not automatically a Core blocker.
2. Reconcile qualification evaluators with the frozen Wave 8 contract before
   any formal reserve is consumed. The frozen contract remains unchanged. The
   development evaluator now matches declarations one-to-one by normalized kind,
   name, span and derived owner chain, and computes precision from matched actual
   intact declarations. Receipt joins now reject duplicate, missing and extra
   sample paths instead of silently collapsing them. `holdout_probe` now includes
   token inventory and changed ranges in its incremental/fresh predicate and
   reports each dimension. Focused synthetic evaluator checks pass. Full
   adapter execution now verifies exact command and oracle-file hashes. The
   vanished Node session path resolves to the same pinned v26.8.2 binary from
   its versioned fnm installation, and valid/invalid smoke pairs pass for
   Python, JavaScript, TypeScript, Java, Vue and Svelte. Full pin preflight and
   `selftest.py` remain blocked by changed clang/dotnet/rustc/rustfmt hashes and
   missing pinned C# compiler/reference files. No reserve receipt was read or
   changed during this checkpoint.
3. Freeze and run only the independent evidence allowed by the applicable
   contract. Keep per-language, per-capability and per-workload results
   separate; no aggregate or historical PASS closes a current gate.

## Dependencies and completion evidence

Parser, intelligence and performance work can proceed in parallel only when
their evidence and build resources do not conflict. Gate F consolidation may
depend on fixes in those plans. Current completion evidence is owned by each
plan and by the qualification records; this overview adds no PASS claim.

The canonical `tools/check.sh` gate exits 0 on source checkpoint `8a1ff46`
(run `r26`), including rustfmt, architecture rules, all seven Clippy profiles,
default/analysis/application/application-serde suites, grammar-dev
conformance, application+grammar-dev conformance, the 7-test release grammar
qualification and package-list hygiene. Log receipt:
[`.cache/core01-gate-20270101-r26.log`](../../.cache/core01-gate-20270101-r26.log),
SHA-256 `2cdee168ae720769a22f198ed906cfb4ee5f1b1459e8ac1b861098db4c1cfe2e`.
This receipt covers `a89d33a` (fact-stage work and mixed region reuse),
`0f39da1` (localized recovered reconstruction and lexer/component recovery),
`7dc4d41` (component localized-region raw token boundary mapping), `2dcc001`
(generated JS/Python localized recovery), `ad24d53` (reparse through suffix on
region-boundary overrun), `5d2ee45` (retain old lex document for subdivided
trees), `763ad3c` (Clippy reborrow fix), `8b9e363` (JS/TS region-owned
validation findings), `599a5ba` (recovered zero-width Python token alignment),
`6a77a85` (JS/TS safe prefix-boundary trimming), `dd53fd7` (clean component
prefix reuse boundaries), `d1f3f1a` (carried region-external lexer recovery
diagnostics), `1ac51ad` (bounded C++ GLR pending branches and control header
exclusion), `e143b49` (package grammar metadata reclamation), `b6408b1`
(generated validation-finding localization), `4d9347d` (owned package runtime
metadata), `9596ba5` (owned language specs and automatic-semicolon metadata)
and `8a1ff46` (generated-only localized root-wrapper flattening); earlier
passing receipts remain under `.cache/core01-gate-20270101-r9.log` through
`r25` (`r24` was an intermediate failed Clippy run superseded by `r25`).
The bounded Pi source-integrity change `b8a9785` remains verified by its
helper/extension suites and helper Clippy outside the canonical crate graph.
These receipts do not establish a formal qualification PASS or change the
untouched Wave 8 reserve status.

## Review triggers

Review this plan when a mandatory gate changes state under its frozen contract,
an owner-approved scope or contract changes, or a workstream finds evidence
that changes the current bottleneck or dependency order.
