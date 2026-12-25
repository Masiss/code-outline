# M30 — Product Baseline & Qualification: Frozen Scope and Measurement Contracts

**Status:** frozen scope before new M30 measurements (2026-12-25). Baseline
commit: `80bf037` (docs consolidation; source identical to M29 `849cfe4` /
`93c3de1`). Owner direction confirmed from `80bf037`; no product gate is changed
by this document.

**Mission:** establish a defensible product baseline against
[../PRODUCT.md](../PRODUCT.md) 0.1 gates: standardize contracts/corpora/oracles/
denominators/effective configuration, measure L1–L4, L5a ON/OFF, parser
competitiveness, resource efficiency, adaptive resources and Pi/shared-runtime
integration; investigate known gaps; distinguish implementation failure,
contract mismatch, measurement failure and unqualified capability. No
implementation remediation before the baseline is recorded.

## Owner decisions frozen for M30

1. **Stale-edit protection is retained for source integrity** when a source
   file changed and an edit based on stale revision could write incorrectly.
   Semantic intelligence remains advisory-only. Qualification must distinguish
   (a) stale analysis/snapshot, (b) stale intelligence/result and (c) conflicting
   source edit. Concurrent-edit protection stays in place; PRODUCT/DESIGN are
   updated to reflect this decision.
2. **L5a stays default ON** in the current implementation. Qualify/test the
   existing implementation; do not disable or downgrade proactively. If product
   gates pass, qualify and keep ON; otherwise report exact failing gates/evidence.
3. **Resource targets unchanged:** 50k workspace peak/HWM ≤128 MiB; 5 MiB
   document edit p95 ≤50 ms. Determine the exact product measurement boundary
   and measure core/helper/adapter separately for attribution.
4. **Language coverage, grammar coverage and intelligence reliability targets
   unchanged.**
5. **Configuration, CLI and extensibility must serve 0.1 product outcome**
   without opening unnecessary ecosystem/infrastructure; do not drop established
   requirements.

## Effective configurations (frozen)

| Surface | Configuration |
|---|---|
| Default/legacy product | `outline` (default): legacy outline 11 languages + procedural engine JS/TS/Python |
| Core L1/L2 11-language baseline | `grammar-dev` engine frontends: procedural `javascript`/`typescript`/`python`; generated `javascript-generated`/`python-generated`/`go-generated`/`rust-generated`/`csharp-generated`/`c-generated`/`cpp-generated`/`java-generated`; component `vue`/`svelte` |
| Application/L3–L5a | `application` (helper uses `application-serde`, which implies `application`); Vue/Svelte source-map paths require `application,grammar-dev` |
| Pi helper/extension | helper default bounded profile for default behavior; explicit `--scale` for scale resource workloads; extension local `integrations/pi` with native Pi version noted per receipt |
| Parser comparative (if available) | Cached pinned Tree-sitter libs under `.cache/m5-gate-c/tslibs` (`libts_js.so`, `libts_py.so`, `libts_go.so`); same workload/host/process boundary; no new network acquisition |

## Frozen corpora and oracles

**Shared 148-file real-world corpus** (existing frozen fixtures; do not modify):
- `tests/fixtures/m6/corpus/{javascript,python,go}` — 20 files each (60)
- `tests/fixtures/m7/corpus/{typescript,rust,csharp}` — 12/12/4 files (28)
- `tests/fixtures/m9/corpus/{c,cpp,java}` — 12 files each (36)
- `tests/fixtures/m11/corpus/{vue,svelte}` — 12 files each (24)
- Total: 148 files across all 11 languages. Existing `SHA256SUMS`/`SOURCES.md`
  provenance files remain authoritative; no reselection/exclusion after results.
- Conformance fixtures `m7/conformance`, `m9/conformance`, `m11/conformance`
  and `tests/fixtures/real_world/*` are separate functional fixtures, not part
  of the 148-file coverage denominator.

**Scale corpora (existing, frozen):** `.cache/m22-scale/corpus-{1k,10k,50k}`
with manifests; `.cache/m22-scale/large-5m` (and `large-1m` for attribution).
Host state, process boundary, warm/cold policy and memory metric recorded per
receipt; single-run values carry shared-host caveat.

## Gate measurement contracts and status rules

- **PASS** requires evidence for the frozen scope and contract; **FAIL** means
  evidence shows implementation/baseline below target or explicit contradiction;
  **NOT MEASURED** means no contract-valid evidence (including unavailable
  comparison baseline, empty denominator, or non-independent sample).
- Report per language/capability/workload; aggregate cannot mask a failure.
- Empty output/no samples is not PASS (PRODUCT §4.1).
- Historical M5 Gate C, F2/F3 and M13–M29 verdicts/caveats are preserved unless
  new evidence matches their original frozen contracts.

### L1 parsing baseline
- Metric per language on the 148-file corpus: file count, `Complete` /
  `Recovered` / `Partial` / `Unsupported` / `ResourceExceeded`, diagnostics,
  lossless yield, schema/range validity, opaque-region count.
- Effective oracle: existing lossless/schema/range invariants + frontend
  conformance/qualification suites; PRODUCT grammar coverage ≥99% is evaluated
  against the frozen corpus denominator per language.

### L2 structural intelligence baseline
- Existing engine outline/projection/query suites and per-language fixture
  tests; record pass/fail and missing independent L2 contract/oracle where
  applicable.

### L3 lexical and L4 relationship intelligence baseline
- Effective implementation: `application` relationship workspace/snapshot over
  the 148-file corpus plus seeded 11-language scenario tests; record
  declarations/usages/imports/exports/coverage/uncertainty and scenario results.
- Precision/recall and false-confirmed counts require a frozen independent
  qualification label set/oracle; existing functional tests are not a substitute
  where no denominator/labels exist. Record measured baseline and mark formal
  gates NOT MEASURED where the contract is not met.

### L5a bounded semantic intelligence (default ON)
- Effective config: `CheckLimits::default()` (max 16 findings) via
  `RelationshipWorkspace::checks` / helper `live_checks_json`; ON = current
  default, OFF = no check pass (relationship facts only).
- Frozen evaluation inputs: existing seeded bad/clean cases across 11 languages
  (application semantic/flow/M29 tests), 148-file corpus false-alert baseline,
  freshness/invalidation tests, and resource overhead measurement of check pass
  vs relationship-only baseline.
- Report TP/FN/FP/uncertain, clean-edit false alerts, stale/fresh behavior and
  latency/memory overhead; formal PRODUCT gates still require independent
  qualification corpus and frozen denominator.

### Parser competitiveness (§4.2)
- Grammar coverage: 148-file frozen corpus per language using effective
  frontends; record denominator and Complete counts.
- Comparative latency/memory/query/recovery vs Tree-sitter: only where a pinned
  baseline and harness are available. JS/Python/Go cached libs may be used for a
  current-source comparison with host capture; other 8 languages are NOT
  MEASURED unless a pinned baseline is present. M5 Gate C historical result is
  not requalified.

### Resource efficiency (§5.2)
- Primary boundary per PRODUCT: helper/application process HWM/peak (and
  separately core engine/application index where measurable for attribution):
  idle, 1k, 10k, 50k workspace; normal edit p95, cross-file impact p95, 5 MiB
  document edit p95, 100k edit growth.
- Measure current source for primary gap points (50k HWM, 5 MiB p95) plus
  core/application/helper component attribution; reuse M29/M27 current-source
  evidence where it remains valid and record exact scope. No lowering to the
  historical 160 MiB ceiling: 50k target is ≤128 MiB; 5 MiB p95 target ≤50 ms.

### Adaptive resources (§5.3)
- Check explicit limits/configurability, hard-ceiling behavior, no background
  UI blocking (no background worker currently), exhaustion without crash/
  deadlock/silent corruption, explicit coverage/truncation, cancellation/
  reclamation and recovery. Record FAIL/NOT MEASURED where APIs/cases are absent.

### Pi and shared-runtime integration (§3, §5.1, §6.2, not a 0.1 core gate)
- Run existing helper protocol/process and extension suites on current source;
  classify stale analysis vs stale result vs conflicting source edit from source
  and tests; record single-session helper boundary, absence of shared daemon/
  multi-client runtime, and available evidence vs PRODUCT targets. Pi product
  gate (55 tasks/11 languages/2 models/3 runs) remains NOT MEASURED unless the
  required sample is actually run.

## Execution order (frozen)

1. Update PRODUCT/DESIGN stale-edit decision only after verifying implementation
   stale analysis/result/conflict behavior.
2. Run baseline probes/suites for L1–L4/L5a/parser coverage and existing
   adaptive/Pi tests; preserve raw receipts under `.cache/m30/`.
3. Run/attribute resource measurements (50k HWM and 5 MiB p95 boundaries).
4. Evaluate L5a ON/OFF and known gaps; update
   `docs/PRODUCT-0.1-GAP-MATRIX.md`, `docs/M30-REPORT.md`,
   `docs/QUALIFICATION.md`, `docs/EVIDENCE.md`, `MEMORY.md`.
5. No remediation changes to library behavior in M30 unless a measurement
   infrastructure defect is required; remediation proposals are recorded with
   impact/dependency/ROI.
