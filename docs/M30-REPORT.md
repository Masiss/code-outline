# M30 — Product Baseline & Qualification Report

**Status:** baseline qualification complete for the scope frozen in
[M30-SCOPE.md](M30-SCOPE.md); no implementation remediation was applied.
Baseline commit `80bf037` (source identical to M29 `849cfe4`/`93c3de1`).
Owner decisions from `80bf037` applied to PRODUCT/DESIGN and this report.
Historical M5 Gate C/F2/F3 and M13–M29 verdicts/caveats are preserved.

Raw receipts (ignored): `.cache/m30/receipts/`; probe crate (ignored):
`.cache/m30/probe/` built against the current library with
`application` + `grammar-dev`.

## 1. Environment, configuration and reproducibility

- Host: Linux, 20 logical CPUs, ~15 GiB RAM; shared host with unrelated
  `zg` (~109% CPU), Pi, browser and compiler activity. Load average was ~4–10
  during measurements; each receipt records host before/after snapshots where
  applicable. Timing values are single-run/shared-host observations, not
  scan-free hardware claims.
- Effective configs: `grammar-dev` engine frontends for the 11-language
  L1/L2 baseline; `application` for L3/L4/L5a; helper `--scale` for scale
  resource workloads; default helper bounded profile otherwise; parser
  comparative uses cached pinned Tree-sitter libs under
  `.cache/m5-gate-c/tslibs` and the frozen M5 Gate C workloads.
- Probe identities (SHA-256): `parse_probe`
  `d5c8144acb17dd496e2e6f9ce68e20cc035a434520ae061ccef6e67f73eb10b0`,
  `l1_coverage`
  `cb6a6ca8cb3a4e766fc7285407507ec790758a3c70806eb7ed3627da2629f344`,
  `l5a_eval`
  `0fb4b20b9fbad7600163d1382c2bb9af5b14b7b1deb5b1f91a18839009ea92e7`,
  `resource_boundary`
  `db79694ca0ef46e7d5d9beb4c2c213d2a306eda2558e0ea905dde40f3f633fd5`,
  Tree-sitter C harness
  `84e55842c0196cf2cdbdedea4a4f9f260c377457b2ead3bccae289234858e095`.
  Workload hashes remain those in `.cache/m5-gate-c/workloads/SHA256SUMS`.
- No source, tests, grammar, feature defaults or product gates were changed by
  M30; only documentation records (plus ignored measurement probes) changed.

## 2. Stale/conflicting-edit behavior verification and owner decision

Verified in source and tests:

| Class | Implementation evidence | Behavior |
|---|---|---|
| Stale analysis/snapshot | `src/application/runtime.rs` revision check before mutation; `tests/application_runtime.rs` (8 passed) | Stale revision request fails with `StaleRevision`; source/revision unchanged; old snapshot valid only for old source. |
| Stale intelligence/result | helper `verify`/`verify_index` (`stale_revision`/`stale_candidate`), workspace context revalidation; helper 42 protocol + 3 process passed; extension stale candidate paths passed | Stale candidate/source identity is rejected and never displayed as current; result headers carry revision. |
| Conflicting source edit | `integrations/pi/extension.ts` `tool_call`: verifies tracked document/index revisions; returns `{block:true}` on mismatch; untracked edits never blocked; extension 17 passed | Conflicting edit based on stale tracked evidence is blocked to protect source integrity; shell tools mark workspace dirty. |

PRODUCT §3.1/§3.3 and DESIGN §1.1/§1.3/§4.3 now record the owner decision:
semantic intelligence remains advisory-only; conflicting-source-edit
protection is retained and reported separately from semantic feedback-block
metrics. The previous "PRODUCT gap" note was removed. This is a verified
decision conformance change in documentation, not a product-goal weakening.

## 3. L1–L4 language baseline (148-file frozen corpus)

Corpus denominator: 148 files = JS/Python/Go 20 each (m6), TS/Rust/C# 12/12/4
(m7), C/C++/Java 12 each (m9), Vue/Svelte 12 each (m11). Receipt:
`.cache/m30/receipts/l1-l5a-baseline-fixed.txt`.

### L1 parsing coverage/invariants (grammar-dev frontends)

All 148 files for every applicable frontend passed lossless validation, schema
validation and exact lossless yield (0 errors).

| Frontend | Files | Complete | Recovered | Partial | ResourceExceeded | Zero-diag files | Opaque files | Diagnostics |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `javascript` (default procedural) | 20 | 4 | 0 | 16 | 0 | 19 | 16 | 4 |
| `javascript-generated` | 20 | 9 | 11 | 0 | 0 | 9 | 0 | 14 |
| `typescript` | 12 | 9 | 3 | 0 | 0 | 9 | 0 | 71 |
| `python` (default procedural) | 20 | 20 | 0 | 0 | 0 | 20 | 0 | 0 |
| `python-generated` | 20 | 2 | 18 | 0 | 0 | 2 | 0 | 190 |
| `go-generated` | 20 | 4 | 15 | 0 | 1 | 4 | 0 | 238 |
| `rust-generated` | 12 | 12 | 0 | 0 | 0 | 12 | 0 | 0 |
| `csharp-generated` | 4 | 4 | 0 | 0 | 0 | 4 | 0 | 0 |
| `c-generated` | 12 | 11 | 1 | 0 | 0 | 11 | 0 | 1 |
| `cpp-generated` | 12 | 9 | 3 | 0 | 0 | 9 | 0 | 7 |
| `java-generated` | 12 | 11 | 1 | 0 | 0 | 11 | 0 | 1 |
| `vue` | 12 | 12 | 0 | 0 | 0 | 12 | 12 | 0 |
| `svelte` | 12 | 12 | 0 | 0 | 0 | 12 | 12 | 0 |

Findings:
- Lossless/schema/range invariants hold in all observed parses.
- Grammar coverage ≥99% per language is **FAIL** for the 0.1 target: most
  default/effective frontends are far below 99% Complete (JS procedural 4/20,
  JS-generated 9/20, Go 4/20, C++ 9/12, C/Java 11/12, TS 9/12; Vue/Svelte are
  complete documents with all template/style regions opaque). Python
  procedural is 20/20 on this corpus; Rust 12/12 and C# 4/4 in their bounded
  corpora. This is a subset-corpus baseline, not full-language completeness.
- Default JS procedural is `Partial` on 16/20 practical files with 16 opaque
  files, while generated JS reaches 9/20 Complete; older M6/M7 counts
  (11/60, 15/60) described a different frozen corpus union and remain
  historical evidence.

### L2 structural intelligence baseline

- Engine structural/query suites on current source: `core_engine` 17 passed
  (lossless/full syntax, projections, queries, incremental/fresh parity,
  budgets/bounded work), `query_language` 4 passed, `core_language_regressions`
  4 passed; frontend qualification suites passed (`m7` 4, `m9` 5, `m11` 5,
  `real_world_frontend_coverage` 14, `core_grammar_cross_language` 2) —
  30 frontend/query/recovery/incremental tests.
- Verdict: L2 implementation behavior is exercised and passing in bounded
  fixture tests; a frozen PRODUCT L2 per-language contract/oracle does not yet
  exist, so formal L2 product qualification is **NOT MEASURED**.

### L3/L4 lexical and relationship intelligence baseline

- Current `application` suites passed: `application_relationships` 11,
  `application_relationship_scenarios` 6 (11-language import/alias/shadow/
  member scenarios), `application_workspace_intelligence` 5,
  `application_workspace` 13, `application_runtime` 8,
  `application_intelligence_foundation` 6 — 49 tests.
- Relationship extraction is supported across the 11 languages and returns
  lexical candidate evidence (`exact`/`suffix`/`qualified`/`ambiguous`/
  `unresolved`/`unsupported`, bindings, imports/exports, cross-file impact).
- No frozen independent L3/L4 label corpus, per-language precision/recall
  denominator, or semantic oracle exists in the repository; functional tests
  are not a substitute for PRODUCT §4.1 quality gates. L3/L4 formal gates:
  **NOT MEASURED** (implementation present, quality gates unqualified).
- Warm 148-file corpus relationship upsert measured ~479–641 ms in two runs
  (single-run host-sensitive; see L5a overhead below).

## 4. L5a bounded semantic intelligence — default ON baseline

Configuration: `CheckLimits::default()` (max 16 findings) via
`RelationshipWorkspace::checks` / helper live checks; OFF baseline =
relationship facts without check pass. Receipt:
`.cache/m30/receipts/l1-l5a-baseline-fixed.txt`,
`.cache/m30/receipts/l5a-overhead.txt`, and targeted test suites
`.cache/m30/receipts/l5a-pi-suites.txt`.

### Value, correctness, false alerts, freshness

| Evaluation | Result |
|---|---|
| Frozen M30 seeded matrix (30 bad/clean pairs: 10 typed languages × wrong-argument/wrong-return/missing-return; JS not in typed matrix) | Bad findings hit: **30/30** expected confirmed findings (`tp=30, fn=0`, seeded recall 100%); clean false-alert cases: **0/30** (`clean_fp_cases=0`). |
| 148-file real-world corpus | **76 findings, all uncertain `MissingModule`; 0 certain findings**; clean-edit certain false-alert baseline 0 (empty confirmed denominator: not PRODUCT PASS). |
| Freshness/invalidation | Bad TS source check findings `before=1`; same path updated to clean source `after=0`. Stale revision rejection and cache invalidation suites pass. |
| Existing targeted suites | 35 application check/semantic/flow/M29 tests passed (live checks 7, semantic contracts 8, semantic depth 10, flow 5, initializer 2, M29 qualification 3); helper 42 protocol + 3 process; extension 17 passed (current source). |
| Scale behavior | Helper `--scale` explicitly skips semantic checks for files >2 MiB (`coverage_uncertain=true`); default workspace `RelationshipLimits` caps source at 1 MiB. Direct `check_file` bypasses the helper skip. |

### Resource overhead and large-file failure

- 148-file corpus single-run measurement: relationship upsert 479.2 ms
  (first run) / 641.0 ms (second run); check pass 53.1 ms / 62.6 ms; process
  HWM ~23.5 MiB. Check pass is roughly 8–13% of the upsert-only time on this
  corpus (host-sensitive, single run).
- **5 MiB general-edit bottleneck (root cause evidence,
  `.cache/m30/receipts/resource/large-components.txt`):** on the frozen 5 MiB
  JS file (104,694 declarations, 209,388 usages), parsing is ~0.1–0.2 s and
  `WorkspaceIndex::upsert_parsed` is ~86.5 ms, but
  `relationship_snapshot` took **~52.2 s** and `check_file` took **~60.3 s**
  in single-run component measurements. Helper sync on a non-trivia
  same-length identifier edit did not finish within the 300 s probe budget;
  the helper scale path skips >2 MiB checks with coverage uncertainty, but
  relationship recomputation remains the dominant cost. This is an
  implementation scalability failure for general large-file edits, not a
  measurement-only artifact.

### Verdict for L5a

- Default ON **retained** per owner decision; do not disable during M30.
- Seeded functional baseline is strong (30/30, zero clean false alerts,
  freshness works) and existing suites pass.
- Formal PRODUCT product-gate qualification is **NOT MEASURED/UNQUALIFIED**:
  the seeded matrix is not an independent qualification corpus, the 148-file
  corpus has an empty confirmed-finding denominator (PRODUCT explicitly
  rejects treating no output as PASS), clean-edit false-alert event
  denominator/sample size is not frozen, and the 5 MiB general-edit path is a
  serious resource/scalability failure. L5a status therefore remains
  experimental/unqualified for official PRODUCT claims while default ON
  implementation behavior is preserved and measured.

## 5. Parser competitiveness baseline

### Grammar coverage

See §3 L1 table. On the frozen 148-file corpus, per-language Complete coverage
ranges from 4/20 to 20/20; the PRODUCT ≥99% representative-corpus gate is
**FAIL**. Vue/Svelte full documents are Complete only with opaque template/style
regions, not full-language grammar coverage.

### Comparative latency vs pinned Tree-sitter (current source)

Receipt: `.cache/m30/receipts/parser/summary.json` and per-child directories.
Workloads: frozen M5 Gate C full/inc workloads; cached `libts_js/py/go.so`.
Protocol: 1 warmup + 3 repeats × 100 samples per fresh child, `taskset -c 19`
(on shared host load ~6.5→5.8; single batch, host caveat). Ratios are
code-outline / Tree-sitter (mandatory PRODUCT §4.2 ≤1.00; historical M5 Gate C
≤1.10 and its separate two-advantage rule are NOT replaced).

| Pair | Full median ms (CO / TS) | Full median ratio | Full p95 ratio | Inc median ms (CO / TS) | Inc median ratio | Inc p95 ratio |
|---|---:|---:|---:|---:|---:|---:|
| JS `javascript` / TS | 1.686 / 6.312 | **0.267** | 0.263 | 0.018 / 0.294 | **0.062** | 0.061 |
| JS `javascript-generated` / TS | 2.916 / 6.312 | **0.462** | 0.465 | 0.238 / 0.294 | **0.808** | 0.582 |
| Python `python` / TS | 3.683 / 11.794 | **0.312** | 0.299 | 0.080 / 3.019 | **0.027** | 0.028 |
| Python `python-generated` / TS | 6.673 / 11.794 | **0.566** | 0.551 | 0.249 / 3.019 | **0.083** | 0.111 |
| Go `go-generated` / TS | 3.649 / 6.801 | **0.537** | 0.531 | 0.099 / 0.108 | **0.919** | 0.966 |

All measured full/incremental median and p95 ratios meet PRODUCT §4.2 ≤1.00
on this workload for JS/Python/Go. Outline projection medians are also below
Tree-sitter full parse (ratios 0.162–0.290; capability comparison only, not a
full-syntax claim). Caveats: shared-host noisy conditions, single batch,
only 3 of 11 languages; peak-memory ratio, structural-query latency,
error-recovery-rubric comparison, and the other 8 languages are **NOT
MEASURED**. Historical M5 Gate C remains **OPEN / NOT PASS** for its original
frozen contract/thresholds; M30 does not rewrite it.

## 6. Resource efficiency baseline (§5.2)

Receipts: `.cache/m30/receipts/resource/*.json`,
`.cache/m30/receipts/resource/helper-10k-edit-current.txt`,
`.cache/m30/receipts/resource/large-components.txt`. Host load/snapshots are
stored with the receipts. Single-run shared-host caveat applies.

| Metric | Target | Current M30 measurement | Verdict |
|---|---:|---:|---|
| Idle helper | ≤16 MiB | 3,064 KiB = 2.99 MiB RSS/HWM | **PASS** |
| Workspace 1k files | ≤32 MiB | 8,364 KiB = 8.17 MiB HWM (577.6 ms; 1000 indexed/0 rejected) | **PASS** |
| Workspace 10k files | ≤64 MiB | 32,296 KiB = 31.54 MiB HWM (9.66 s; 10k/0 rejected) | **PASS** |
| Workspace 50k files (helper `--scale`) | ≤128 MiB | **144,032 KiB = 140.66 MiB HWM** (34.07 s; 50k indexed/0 rejected; retained logical 164,875,148 B) | **FAIL** |
| 50k attribution: application `WorkspaceIndex` only | (attribution) | **133,716 KiB = 130.58 MiB HWM**; parse 3.04 s, index 11.89 s; same retained logical bytes | app layer alone **>128 MiB**; helper adds ~9.82 MiB |
| 50k attribution: compact `RelationshipIndex` only | (attribution) | 17,316 KiB = 16.91 MiB HWM; retained 6,474,718 B; 7,313,505 remote usages | compact index alone low; workspace declarations dominate |
| General edit p95 (10k workspace) | ≤10 ms | current helper edit-bench p95 **0.844 ms** (p50 0.723; 220 samples) | **PASS** |
| Cross-file impact p95 (10k) | ≤20 ms | current edit-bench-cross p95 **10.22 ms** (p50 3.54; max 13.92; truncated at 8) | **PASS** |
| 5 MiB edit p95 — frozen M22 append/trivia distribution | ≤50 ms | current helper edit-bench p50 25.40 ms, **p95 42.63 ms**, max 48.03 ms (20 samples; RSS 312,696 KiB) | **PASS for this distribution only** |
| 5 MiB edit p95 — same-length identifier general edit | ≤50 ms | core p95 **23.41 ms**, application p95 **23.17 ms** (20 samples); helper sync unresolved (timeout >300 s); component `relationship_snapshot` 52.2 s and `check_file` 60.3 s | **FAIL at helper/general application path**; core/application edit path fits 50 ms |
| Memory growth after 100k edits | ≤5% | reused valid M22 evidence: 1k×100k and 10k×10k 0 B/0% RSS growth (M22 receipts; no source change invalidating growth property) | **PASS (historical evidence reused)** |

Boundary conclusion: PRODUCT's "document edit p95" must cover general
(non-trivia) edits, not only trivia/append edits. At the full helper/service
boundary, general 5 MiB edits fail catastrophically (~52 s relationship
extraction; helper sync timeout). Core session and application runtime edit
paths themselves are ≤23.5 ms p95, so the root cause is in relationship/
intelligence recomputation (and check pass on direct 5 MiB snapshots), not the
core edit path. 50k memory failure is led by application workspace declaration
storage (130.58 MiB) plus helper overhead (~9.8 MiB), both above the 128 MiB
target when combined/measured at helper boundary.

## 7. Adaptive resources (§5.3) baseline

| Requirement | Baseline evidence | Status |
|---|---|---|
| Configurable hard ceilings respected | `ParseLimits`/`RuntimeLimits`/`IndexLimits`/`RelationshipLimits`/`CheckLimits` used; `application_runtime`/`workspace` limit tests pass; `core_engine` budgets/bounded work test passes | **PASS in tested paths** (no global user budget/config surface yet) |
| Background analysis must not block UI | No background analysis worker exists; all operations request-driven/in-process or helper IPC | **N/A / PASS for current architecture** (no background path to block) |
| 0 resource-exhaustion crash/deadlock/silent corruption | Explicit statuses (`ResourceExceeded`, `LimitExceeded`, truncated/coverage flags) tested; no crash found; however 5 MiB helper general edit exceeded practical latency (>300 s timeout) | **PARTIAL / FAIL on latency exhaustion**; correctness invariants held in tested budgets |
| 0 undeclared partial results | Opaque/coverage/truncation flags tested; helper scale >2 MiB marks `coverage_uncertain` | **PASS in tested paths** |
| Unneeded tasks can be cancelled/reclaimed | Client close/document close releases session/source/accounting (runtime/workspace tests); no cooperative parser cancellation token/API exists (`ParseStatus::Cancelled` status only) | **FAIL / NOT MEASURED for active cancellation**; reclamation on close is tested |
| Recover capability when resources allow | New runtimes/sessions with higher limits work; no runtime budget-raise/recovery API tested | **NOT MEASURED** |

## 8. Pi and shared-runtime integration baseline

- Current Pi helper/extension suites on source: helper **42 protocol + 3
  process tests passed**; extension **17 tests passed** (stale block, stale
  reconcile, post-edit feedback, adaptive activation, batch/scale registration,
  live checks). Receipts: `.cache/m30/receipts/l5a-pi-suites.txt`.
- Stale classification is implemented and verified (§2); owner-approved
  conflicting-source-edit protection is documented in PRODUCT/DESIGN.
- Shared runtime target: the extension launches one per-session/per-project
  helper subprocess; there is no shared daemon/service, no multi-client
  workspace sharing, no version-conflict protocol and no Neovim adapter.
  PRODUCT §5.1/§6.2 official-integration targets remain **FAIL / NOT
  MEASURED** (and are not core 0.1 release gates).
- Pi product gate §3.3: **NOT MEASURED** — required ≥55 tasks/≥5 per 11
  languages/3 runs/≥2 models/real workspaces/independent oracle was not run;
  M20/M28/M29 small single-model trials remain bounded evidence only.

## 9. Root causes and ranked remediation proposals

No remediation implementation is performed in M30; proposals are ordered by
mandatory-gate impact, dependency coupling and expected ROI.

| Priority | Gap / root cause | Evidence | Proposed remediation | Dependency / ROI |
|---|---|---|---|---|
| P0 | 5 MiB general helper/application edit >50 ms (and >300 s in helper sync); relationship extraction ~52 s; direct `check_file` ~60 s on 104k declarations/209k usages | `large-components.txt`, helper-edit timeout, resource_boundary core/app pass | Add name/indexed resolution and bounded candidate windows for relationship extraction; avoid per-usage full-declaration scans/typo candidate distance across all declarations; add explicit large-file fast path/coverage cap in general (not only scale) helper path; verify core/app edit remains fast | Independent of 50k storage; high mandatory-gate ROI; touches relationship/check code, must preserve candidate/evidence/freshness contracts |
| P0 | 50k helper HWM 140.66 MiB >128 MiB (application index alone 130.58 MiB; helper overhead ~9.8 MiB) | helper-50k/app-index-50k/relationship-50k JSON | Reduce declaration/name storage retained by `WorkspaceIndex` (compact/columnar or tiered representation; avoid duplicate legacy/relationship structures in scale helper); target ≤128 MiB at helper boundary with app headroom | Depends on workspace/index representation; medium-high refactor risk, high gate impact |
| P1 | Grammar coverage ≥99% far below target: JS procedural 4/20 Complete (16 Partial/opaque), JS-generated 9/20, Go 4/20, C++ 9/12, C/Java 11/12, TS 9/12; Vue/Svelte opaque template/style | L1 table | Close high-frequency frontend gaps per language and decide acceptable opaque/mixed-region semantics; freeze/fill representative corpus gaps; keep lossless invariants | Depends on frontend/grammar work; medium ROI toward 0.1 coverage |
| P1 | L5a formal qualification lacks independent corpus/oracle/denominator; 148-file corpus has 0 certain findings | l5a_eval + suites | Freeze an independent qualification label set across 11 languages and error categories (with clean controls, event denominator, freshness cases); run precision/recall/false-alert gates against it without changing seed 30 | Low code dependency, high qualification clarity; keep default ON in meantime per owner |
| P1 | Parser comparative qualification only JS/Py/Go latency; memory/query/recovery and 8 languages missing; grammar coverage fails | parser summary + L1 table | Acquire/pin Tree-sitter grammars for remaining 8 languages; extend matched workloads for memory/query/recovery rubric; predeclare host/harness; keep historical M5 Gate C separate | External baseline dependency; medium-high effort, needed for §4.2 full pass |
| P2 | CLI/configuration/cache UX absent; package extensibility out-of-tree not implemented | gap matrix §2/§3 | Define minimal 0.1 CLI/config contract serving product outcome (no unnecessary ecosystem expansion); clarify in-tree package scope vs external distribution; add tests/documentation | Product-scope dependency; moderate effort; requirement clarity first |
| P2 | Adaptive cancellation API absent; no cooperative parse/task cancellation; direct large-check path can run ~60 s | source search + large-components | Add cooperative cancellation/bounded background-free task checks and verify explicit status/reclamation without corrupting results | Depends on core/application budget API; medium effort, needed for §5.3 |
| P3 | Shared runtime/multi-client/Neovim absent; Pi gate sample absent | Pi suites/source | Defer until 0.2/Pi qualification window; design shared service separate from core 0.1 | Not a 0.1 core release gate; low immediate ROI |

## 10. Updated product-level qualification matrix (summary)

See [PRODUCT-0.1-GAP-MATRIX.md](PRODUCT-0.1-GAP-MATRIX.md) for row-level
details. Headline changes from the pre-M30 audit:

- Stale-edit blocking: **decision applied**, verified as conflicting-source-edit
  protection; semantic feedback blocking remains 0; no longer an open PRODUCT
  contradiction.
- L5a default ON: seeded baseline **30/30 TP, 0 clean FP, freshness works**;
  formal independent qualification **NOT MEASURED/UNQUALIFIED**; 5 MiB general
  path **FAIL** (scalability root cause recorded).
- Grammar coverage: **FAIL** with measured 148-file per-frontend table.
- Parser comparative latency on JS/Py/Go (full/inc median+p95): **PASS ≤1.00**
  on current M30 batch; overall §4.2 **FAIL/NOT MEASURED** due coverage,
  unmeasured memory/query/recovery and remaining 8 languages; historical M5
  Gate C preserved.
- Resource 5 MiB p95: **PASS** for frozen trivia/append distribution
  (42.63 ms) and core/application general same-length edit (23.4/23.2 ms), but
  **FAIL** for kind/general helper sync (thousands of times target; root cause
  relationship extraction). 50k HWM **FAIL** (140.66 MiB helper / 130.58 MiB
  app index >128 MiB). Idle/1k/10k/10k-edit/cross-edit/100k-growth: **PASS**
  with stated scope/caveats.
- L1/L2/L3/L4: lossless/schema/range invariants and functional suites pass;
  formal L1/L2/L3/L4 PRODUCT coverage/quality gates remain **FAIL/NOT
  MEASURED** because coverage/independent corpora/oracles are incomplete.
