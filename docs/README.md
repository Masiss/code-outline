# Documentation Map — code-outline (M3 baseline + M4 closeout-ready working tree)

Status: living documentation hierarchy established after the M3 stabilization
commit `cd13f40d7be22c52e44bc34a3bd9be775abaef5`. M3 remains the last annotated
release baseline, and the current working tree contains the post-M3 M4
language-package, Go third-language, stateful-checkpoint-continuation, and
static-artifact-metadata, retained-accounting, projection, and incremental-lex
allocation-attribution work plus the final architecture/evidence audit report
without an M4 tag or commit.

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
| [QUALIFICATION.md](QUALIFICATION.md) | Current test matrix, gate state, ignored probes, M3 and M4 working-tree verification summaries | Living snapshot + dated verification record |
| [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md) | Predeclared measurement protocol and host evidence requirements | Normative core; dated appendices are preserved protocol history |
| [ROADMAP.md](ROADMAP.md) | Completed scope boundaries, remaining backlog, entry/reconsideration conditions | Living; reprioritized only with evidence |
| [CHANGELOG.md](CHANGELOG.md) | Milestone chronology from pre-campaign baseline through M3 and M4 working tree | Append-only history |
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
