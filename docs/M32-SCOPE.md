# M32 — Core Completeness, Intelligence & Consolidation Scope (frozen before remediation)

**Baseline:** `b36cb17` (M31 audited/paused; M30 product baseline source in
`docs/M30-REPORT.md`). Normative docs: `PRODUCT.md`, `DESIGN.md`,
`ARCHITECTURE.md`, `AGENTS.md`. Raw receipts are ignored under `.cache/m32/`.
Campaign start 2026-12-25T17:19Z. Owner correction 2026-12-26T04:51Z: budget is
8 h target active execution / 10 h maximum active execution, not wall-clock
time; old 2026-12-26T03:19Z deadline is canceled. Track verified active time in
[ACTIVE-EXECUTION-LEDGER.md](M32-ACTIVE-EXECUTION-LEDGER.md). M31 and M32 gate
matrices remain separate; neither milestone closes until its own mandatory gates
PASS.

## 1. Frozen gate matrix

### Gate B — Grammar completeness (per language, 11 languages)
Corpus contract: ≥100 valid source files from ≥3 independent codebases per
language; ≥50 malformed-source cases; ≥100 incremental edit sequences. Corpus
and construct/oracle manifest must be frozen before remediation measurements.
Current M30 148-file corpus is kept as regression, not sufficient for Gate B.

| Metric | Mandatory | Stretch |
|---|---:|---:|
| Grammar coverage per language | ≥99% | 100% |
| Mixed-language coverage | ≥99% | 100% |
| Lossless reconstruction | 100% | 100% |
| Schema validity | 100% | 100% |
| Incremental/fresh equivalence | 100% | 100% |
| Error recovery | ≥Tree-sitter | exceed baseline |

Partial/opaque regions are not Complete. Supported frontends include Vue/Svelte
template/style within the mixed-language contract.

### Gate C — Intelligence L2–L4 (per language and capability)
Minimum 100 positive and 100 negative/ambiguous cases per tier per language;
independent oracle covering nested scopes, shadowing, aliases, imports/exports,
cross-file dependencies, realistic edits. Per-language/per-capability reporting;
aggregate cannot hide a FAIL.

| Metric | Mandatory | Stretch |
|---|---:|---:|
| Structural precision / recall | ≥99% / ≥99% | ≥99.9% / 100% |
| Scope/binding precision / recall | ≥99% / ≥90% | ≥99.9% / ≥98% |
| Symbol resolution precision / recall | ≥99% / ≥90% | ≥99.9% / ≥98% |
| Relationship precision / recall | ≥90% / ≥95% | ≥98% / ≥99% |
| Affected-location recall | ≥95% | ≥99% |
| Clean-edit false-alert rate | ≤1% | ≤0.1% |
| False-confirmed resolution / stale results | 0 / 0 | 0 / 0 |

### Gate D — L5a qualification
Current L5a implementation qualifier on an independent frozen corpus (ON/OFF,
correctness, usefulness, freshness, resource overhead). Confirmed precision
≥99% (stretch ≥99.9%), detection recall ≥90% (stretch ≥98%), clean-edit
false-alert ≤1% (stretch ≤0.1%), evidence correctness and verified repair
validity 100%. No default/capability promotion without evidence; L5b remains
pending.

### Gate E — Tree-sitter competitiveness
Pinned comparator, equivalent coverage/computation, ≥3 paired batches, same
environment, sufficient samples for p95, no best-run selection. Mandatory ratio
≤1.00 for full parse median/p95, incremental median/p95, peak memory, query
latency; stretch ≤0.50 / ≤0.70 respectively. Error recovery ≥ baseline.
Historical qualification results are preserved unless new evidence changes the
verdict under their original contract.

### Gate F — Core consolidation
Audit all 11 frontends; review duplicated machinery, representation, execution,
dependency boundaries, intelligence computation; consolidate shared
abstractions only where evidence supports, and explain intentionally separate
paths. Must preserve language independence, extensibility and resource gates.

### Gate G — Integrated regression
Qualification on final integrated source (M31+M32): canonical checks, full
serial suites, helper/extension tests, current contracts, and remeasurement of
resource gates after affected implementation changes (no stale PASS reuse).

## 2. Baseline / current verdicts (before M32 remediation)

- M30 L1 148-file corpus: lossless/schema 148/148; Complete/Partial/Recovered
  coverage incomplete for several generated/legacy frontends (notably legacy
  `javascript` partial/opaque 16/20; generated frontends recovered files;
  component Vue/Svelte complete but opaque template/style regions). Gate B is
  NOT MEASURED under the new 100-file/3-codebase contract; baseline is below
  mandatory coverage for multiple languages.
- M30 L2–L4/L5a: functional suites exist; independent ≥100-case-per-tier
  per-language oracle/label set does not yet exist, so formal Gate C/D are
  NOT MEASURED. Existing M30 evidence: seeded L5a TP 30/30, clean fp 0 but
  corpus findings 76/76 uncertain; not a formal Gate D PASS.
- Gate E: historical M30 JS/Python/Go ratios recorded; no current 3-batch
  paired run on final integrated source; other languages not measured.
- Gate F/G: pending implementation audit/final source.

## 3. Execution and status rules

- Freeze corpus manifests, oracles, denominators, effective configuration and
  measurement contracts before measurement; do not lower gates, shrink scope,
  swap corpora or use regression fixtures as product qualification.
- Keep M31/M32 matrices current after each verified checkpoint; a blocked
  research direction does not end the campaign.
- Commit/push verified checkpoints only. Report unimplemented/unqualified gates
  honestly (FAIL / NOT MEASURED / blocker).
