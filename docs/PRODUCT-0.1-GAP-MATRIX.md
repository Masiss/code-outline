# PRODUCT 0.1 Gap Matrix — Audit Record (updated by M30 baseline, 2026-12-25)

**Type:** dated audit record (non-normative). Normative sources are the four
root documents: [PRODUCT.md](../PRODUCT.md), [DESIGN.md](../DESIGN.md),
[ARCHITECTURE.md](../ARCHITECTURE.md), [AGENTS.md](../AGENTS.md).

**Baseline:** source `849cfe4`/`93c3de1`, docs `80bf037`; M30 adds no source
changes. M30 frozen contracts/corpora/effective config:
[M30-SCOPE.md](M30-SCOPE.md); M30 baseline report and raw receipt map:
[M30-REPORT.md](M30-REPORT.md), `.cache/m30/receipts/`. Historical M5 Gate
C/F2/F3 and M13–M29 verdicts/caveats preserved.

**Status definitions:** **PASS** = contract-valid evidence for frozen scope;
**FAIL** = implementation/evidence below target or explicit contradiction;
**NOT MEASURED** = no qualification evidence matching PRODUCT contract
(including empty denominator/unrun qualification/non-independent fixtures).

## 1. PRODUCT 0.1 mandatory release-gate matrix (§8.3)

### 1.1 Language coverage — FAIL

| Gate / capability | Status | M30 evidence and gap |
|---|---|---|
| L1 Parsing (lossless syntax/tokens/ranges/diagnostics/recovery/changed ranges/incremental/mixed) | **FAIL** | On frozen 148-file corpus, all frontends pass lossless/schema/yield (0 errors), but Complete coverage is far below 99%: JS procedural 4/20 (16 Partial/opaque), JS-generated 9/20, TS 9/12, Python procedural 20/20, Python-generated 2/20, Go 4/20 (1 ResourceExceeded), Rust 12/12, C# 4/4, C 11/12, C++ 9/12, Java 11/12; Vue/Svelte 12/12 document Complete with 12/12 opaque template/style files. Default engine full syntax remains JS/TS/Python; other 8 generated subsets opt-in `grammar-dev`. |
| L2 Structural intelligence (declarations/signatures/containers/fields/outline/structural queries/captures) | **NOT MEASURED / functional PASS** | M30 current suites pass: `core_engine` 17, `query_language` 4, `core_language_regressions` 4, frontend qualification (`m7` 4, `m9` 5, `m11` 5, real-world 14) plus cross-language 2. No frozen PRODUCT L2 per-language contract/oracle exists for formal qualification. |
| L3 Lexical intelligence (scopes/bindings/symbol identities/lexical references/shadowing/definition with evidence) | **NOT MEASURED / functional PASS** | Application relationships/workspace/scenarios/runtime/intelligence suites 49 passed across 11 languages; lexical candidate evidence implemented. No independent L3 corpus/oracle/precision-recall denominator. |
| L4 Relationship intelligence (imports/exports/qualified references/usages/calls/cross-file relationships/change impact with evidence) | **NOT MEASURED / functional PASS** | Same 49 application tests including 11-language scenario coverage and cross-file impact; explicitly lexical candidate evidence, not semantic resolution; formal L4 oracle/corpus absent. |
| 11/11 frontends meet L1–L4 contracts and quality gates | **FAIL** | No language has a frozen PRODUCT L1–L4 qualification; coverage/opaque gaps above and unqualified L3/L4 quality gates. |
| L5a bounded semantic intelligence (default ON, owner decision) | **NOT MEASURED / UNQUALIFIED; M31 5 MiB gate FAIL** | M30 seeded matrix 30/30 expected confirmed findings, 0/30 clean false alerts, freshness invalidation works; 148-file corpus 76 uncertain `MissingModule`/0 certain; targeted check/semantic/flow/M29 tests pass. Formal independent qualification corpus/denominator absent. M31 audit withdrew the deferred 30.90 ms claim: full helper sync p95 2,364 ms (parse/structural/relationship/workspace synchronous); helper scale >2 MiB checks remain baseline coverage-uncertain, direct check_file 31–49 s. Default ON retained per owner; M31 open; not Qualified/Supported. |
| L5b compiler-grade semantics / LSP parity | **PENDING (not 0.1 scope)** | PRODUCT §2.1/§9 pending; no implementation/claim. |

### 1.2 Grammar and parser competitiveness — FAIL / partial NOT MEASURED (§4.2)

| Gate | Mandatory | Status | Evidence |
|---|---:|---|---|
| Grammar coverage | ≥99% representative corpus per language | **FAIL** | M30 148-file per-frontend table in M30-REPORT §3: only Python procedural 20/20, Rust 12/12, C# 4/4 reach 100% in their bounded corpora; JS/Go/C++/C/Java/TS/generated/Python-generated and opaque Vue/Svelte far below 99%. |
| Full parse median latency / baseline | ≤100% | **PASS (JS/Python/Go) / NOT MEASURED (8 languages)** | M30 current-source matched Tree-sitter batch: full median ratios JS procedural 0.267 / JS-gen 0.462, Python procedural 0.312 / Py-gen 0.566, Go-gen 0.537; shared-host caveat; 300 samples/config. Other 8 languages no pinned baseline. |
| Full parse p95 latency / baseline | ≤100% | **PASS (JS/Python/Go) / NOT MEASURED (8)** | Ratios 0.263/0.465, 0.299/0.551, 0.531 on same batch. |
| Incremental edit median / baseline | ≤100% | **PASS (JS/Python/Go) / NOT MEASURED (8)** | Ratios JS 0.062/0.808, Python 0.027/0.083, Go 0.919. Historical M5 Gate C mixed/less favorable old-source evidence remains OPEN for its own contract. |
| Incremental edit p95 / baseline | ≤100% | **PASS (JS/Python/Go) / NOT MEASURED (8)** | Ratios 0.061/0.582, 0.028/0.111, 0.966. |
| Peak memory / baseline | ≤100% | **NOT MEASURED** | No matched current-source peak-memory comparison; M5 historical memory blockers unchanged. |
| Structural query latency / baseline | ≤100% | **NOT MEASURED** | No current-source matched query benchmark vs Tree-sitter; M5 historical query evidence preserved separately. |
| Error recovery quality | ≥baseline | **NOT MEASURED** | Lossless recovery suites pass, but no frozen error-recovery rubric compared with Tree-sitter baseline. |
| Incremental/fresh equivalence | 100% | **PASS (tests) / formal all-language scope unmeasured** | M30 frontend suites (`m7` 4, `m9` 5, `m11` 5, real-world 14, cross-language 2) and `core_engine` 17 pass on current source; M29 full grammar-dev 347 passed/25 ignored remains valid (source unchanged). |
| Lossless reconstruction | 100% | **PASS (tests/corpus scope)** | M30 148-file corpus: lossless_ok/schema_ok/yield_ok all 148/148 per applicable frontend (0 errors). |

M5 Gate C remains historically **OPEN / NOT PASS**; F2/F3 **OPEN**. M30
comparative batch is a new baseline against PRODUCT §4.2 mandatory ≤1.00 for
measured JS/Py/Go workloads; it does not rewrite historical Gate C.

### 1.3 Intelligence reliability — NOT MEASURED (§4.1)

| Gate | Mandatory | Status | Evidence |
|---|---:|---|---|
| Confirmed finding precision | ≥99% | **NOT MEASURED** | M30 148-file corpus has 0 certain findings/76 uncertain `MissingModule`; PRODUCT says empty denominator/absence of output is not PASS. |
| Error detection recall | ≥90% | **NOT MEASURED** | M30 seeded matrix 30/30 (100%) but seeded/dev-derived, not frozen independent qualification; unbound identifiers/implicit Go interface remain unchecked. |
| Relationship candidate recall | ≥95% | **NOT MEASURED** | M28/M29 limits probe 11/13; no frozen L3/L4 recall oracle/denominator. |
| Relationship candidate precision | ≥90% | **NOT MEASURED** | Lexical candidates conservative/uncertain; no independent precision label set. |
| Clean edit false-alert rate | ≤1% | **NOT MEASURED** | M30 clean seeded controls 0/30 and corpus 0 certain; event denominator/sample size/independent corpus not frozen. |
| False-confirmed symbol resolution | 0 in qualification set | **NOT MEASURED** | No independent qualification set/oracle defining denominator. |
| Stale results presented as current | 0 | **PASS (implementation/tests)** | Application runtime stale revision rejection, helper `stale_revision`/`stale_candidate`, result revision headers; tests 8 runtime + 42 helper pass. |
| L3/L4 per-language quality gates | Mandatory scope | **NOT MEASURED** | Requires frozen per-language contracts/corpora/oracles/sample sizes. |

### 1.4 Resource efficiency — FAIL (§5.2, core mandatory)

| Metric | Mandatory | Status | Latest evidence |
|---|---:|---|---|
| Idle engine memory | ≤16 MiB | **PASS** | M31 current helper 3,340 KiB = 3.26 MiB HWM (M30: 3,064 KiB). |
| Workspace 1k files | ≤32 MiB | **PASS** | M31 current helper 8,072 KiB = 7.88 MiB HWM, 1000 indexed/0 rejected (M30: 8,364 KiB). |
| Workspace 10k files | ≤64 MiB | **PASS** | M31 current helper 28,508 KiB = 27.84 MiB HWM, 10k indexed/0 rejected (M30: 32,296 KiB). |
| Workspace 50k files | ≤128 MiB | **PASS (M31)** | M31 current helper `--scale` HWM 122,844 KiB = 119.96 MiB; application `WorkspaceIndex` alone 113,124 KiB = 110.47 MiB; 50k indexed/0 rejected. Stretch ≤64 MiB unmet (M31-GATE-MATRIX). |
| General edit p95 | ≤10 ms | **PASS** | M31 current 10k helper general edit-bench p95 0.638 ms (p50 0.482, 220 samples); stretch ≤3 ms PASS. |
| Cross-file impact p95 | ≤20 ms | **PASS** | M31 current 10k edit-bench-cross p95 8.06 ms (p50 2.35; truncated at 8); stretch ≤5 ms unmet. |
| 5 MiB document edit p95 | ≤50 ms | **FAIL (M31 audit)** | Full-capability helper sync p95 2,364.33 ms (p50 2,063.79; 20 representative edits) with baseline M30 coverage: parse p95 116.77 ms, structural 216.56 ms, relationship 1,859.13 ms, workspace 255.53 ms; core 28.59 ms/app 29.42 ms. Prior deferred 30.90 ms claim rejected (next refresh p95 473.73 ms and no structural/relationship delta). Helper scale >2 MiB checks remain baseline skipped/coverage_uncertain; direct check_file 31–49 s. |
| Memory growth after 100k edits | ≤5% | **PASS (M31 remeasured)** | M31 current 1k×100k edit stress: RSS/HWM 8,036 KiB at warm and all checkpoints through 100k (0% growth); stretch ≤1% PASS. |
| Measurement contract/boundary | Required | **PASS (M30 standardized)** | M30-SCOPE freezes corpora/effective config/boundary; M30-REPORT records app/helper/core attribution. |

Proposed multi-client thresholds (§5.2, idle CPU/second client/connect cycles)
remain **NOT MEASURED** and are explicitly Proposed, not mandatory release
gates. Adaptive resource management §5.3: **PASS for cancellation/recovery
contract (M31)** — `CancelToken` cooperatively cancels parser budgets,
incremental/application edits, relationship extraction and checks while
preserving committed state; budget failure preserves prior state and larger
budget/retry recovers (5 M31 tests). User-facing adaptive configuration/UX
remains unimplemented (§6.4).

### 1.5 Consolidation and extensibility — FAIL / NOT MEASURED (§8.1, §6.3)

| Gate | Status | Evidence |
|---|---|---|
| Audit 100% current frontends; shared machinery consolidated/justified | **NOT MEASURED** | M12 bounded audit/shared infrastructure exists; no PRODUCT §8.1 formal evidence package. |
| Generic core independent of specific frontend | **PASS** | Architecture tests prevent engine legacy/frontend imports; shared generated orchestration; M30 suites/grammar-dev pass. |
| New frontend does not require editing generic core | **NOT MEASURED / FAIL** | In-tree manifests only; no out-of-tree package path. |
| Abstraction multi-frontend value evidence | **NOT MEASURED** | Shared generated paths across languages, but no PRODUCT §8.1 alternatives/value record. |
| Regression gates continue passing; no perf/resource regression | **PASS (regression) / M31 OPEN** | `tools/check.sh` exit 0 at `331097d` (root source unchanged); audited helper 42+3 and extension 17 pass; full serial grammar-dev exit 0 (66 suites, 347 passed/0 failed/25 ignored); full serial application exit 0 (64 suites, 283 passed/0 failed/2 ignored). Mandatory 5 MiB gate remains FAIL; M31 not closed. |
| Package-based extensibility mandatory gates (§6.3) | **FAIL** | In-tree `grammars/*.{gr,pkg}` build-time codegen only; no public plugin ABI/out-of-tree distribution/fault isolation/versioned package contracts; open plugin ecosystem pending. |

### 1.6 Correctness and reliability — PASS (regression scope)

| Gate | Status | Evidence |
|---|---|---|
| 100% current regression gates | **PASS** | M31 `tools/check.sh` exit 0 on current source; helper 42+3 tests; architecture rules 5; M31 cancellation/budget recovery 5; see `QUALIFICATION.md` M31 entry. |
| Losslessness / fresh equivalence | **PASS** | M30 148-file corpus lossless/schema/yield 148/148; frontend/incremental parity suites pass. |
| No stale results / silent corruption / crash in qualification scope | **PASS** | Revision rejection/failure atomicity/detached DTOs/status/limits tests; stale classes verified in M30. |
| 0 source modified by code-outline | **PASS** | Library/extension never writes source; stale protection blocks edits, does not mutate. |
| Semantic feedback blocking | **PASS** | Semantic intelligence advisory; blocking is conflicting-source-edit protection per owner decision M30 and reported separately. |

### 1.7 Internal stability (qualitative core gate)

**IN PROGRESS / NOT MEASURED against PRODUCT 0.1.**
Contracts/guardrails hold; M31 50k/10k/memory/cancellation gates pass, but the
5 MiB general-edit mandatory gate FAIL after audit (deferred shortcut rejected),
so M31 remains open. Language coverage, grammar coverage and intelligence
reliability gates remain unmet or unmeasured (§1.1–1.3, §1.5).

## 2. Other PRODUCT mandatory contracts (applicable beyond the 0.1 matrix)

| Contract | Status | Evidence / gap |
|---|---|---|
| §3.1/§3.2 advisory-only semantic intelligence; source-integrity blocking; evidence states | **PASS (decision conformance)** | Owner M30 decision applied: semantic feedback advisory, conflicting-source-edit protection retained; stale analysis/result/conflicting-edit classes verified by source/tests; Pi functional behavior bounded to small trials. |
| §3.3 Pi product gate (0.2) | **NOT MEASURED** | Requires ≥55 tasks/≥5 per 11 languages/3 runs/≥2 models/real workspaces/independent oracle; M20/M28/M29 small single-model trials insufficient. |
| §5.1 shared runtime/single service/multi-client | **FAIL (official long-lived integration target; not 0.1 core gate)** | Current Pi launches per-session helper subprocess; no shared daemon/service, multi-client sharing/isolation or version-conflict protocol; no Neovim adapter. |
| §6.1 adoption/migration narrative; numeric thresholds Proposed | **NOT MEASURED** | No adoption/migration qualification; proposed numbers not mandatory gates. |
| §6.2 distribution/integration scenarios | **FAIL / NOT MEASURED** | Embedded library needs no system install (PASS); standalone engine/CLI installation, Pi+Neovim shared runtime/version conflict unimplemented/unmeasured (outside core 0.1 requirement). |
| §6.4 configuration | **FAIL** | No official user config file/settings; only Cargo features and helper `--root`/`--scale`; no full option registry/invalid-config UX/shared settings/observability UX. No auto package download PASS. |
| §7.1 privacy/local-first | **PASS (current source audit)** | No network/telemetry code/dependencies; local/offline; in-memory isolated runtime; no persistent cache exists; cache controls unimplemented pending decision. |
| §7.2 platform | **PASS (Linux only) / NOT MEASURED (others)** | Linux evidence only; macOS/Windows/WASM/mobile not qualified/claimed. |

## 3. M30 conclusions and remaining owner/product clarifications

1. **Stale-edit protection decision closed:** conflicting-source-edit blocking
   retained; semantic intelligence advisory; PRODUCT/DESIGN updated after
   source/test verification. Three stale classes are distinct and tested.
2. **L5a default ON:** baseline strong on seeded tests (30/30, 0 clean false
   alerts, freshness works) but formal PRODUCT qualification **NOT MEASURED**
   without an independent frozen corpus/oracle; keep ON per owner, do not call
   Qualified until independent gate runs. 5 MiB general-edit scalability is a
   concrete FAIL requiring remediation.
3. **Resource targets kept:** 50k 140.66 MiB helper/130.58 MiB app >128 MiB
   FAIL; 5 MiB general helper edit FAIL (>52 s relationship extraction) while
   core/app edit 23.4/23.2 ms PASS; frozen append/trivia helper 42.63 ms PASS.
   Boundary is now explicit and attributed.
4. **Parser competitiveness baseline established where available:** JS/Py/Go
   full/incremental latency ratios all ≤1.00 current-source batch; grammar
   coverage and 8 remaining languages/memory/query/recovery gates still
   FAIL/NOT MEASURED; historical M5 Gate C/F2/F3 unchanged.
5. **L1–L4:** lossless/schema/range invariants and functional suites pass;
   coverage and independent L3/L4/L5a quality-gate corpora/oracles remain
   missing. Exact per-language contracts/corpus scope still needs owner
   confirmation before formal 0.1 coverage qualification.
6. **CLI/config/extensibility/shared runtime:** unchanged structural gaps.
   M30 defined minimal remediation directions in M30-REPORT §9 consistent with
   owner direction (serve 0.1 outcome; no unnecessary ecosystem expansion).

## 4. Four-document consistency check

- **PRODUCT.md** retains owner-approved goals/gates; M30 applied only the
  owner-confirmed stale-edit distinction and status note; no numeric target,
  gate or pending boundary lowered.
- **DESIGN.md** records current/target/unqualified behavior, three stale
  classes, conflicting-source-edit exception and L5a default-ON qualification
  state.
- **ARCHITECTURE.md** owns current architecture/modules/contracts; updated
  with M30 measured current limits/root causes (5 MiB relationship/check
  bottleneck, 50k memory attribution, language routing).
- **AGENTS.md** owns commands/qualification/process and points to the four
  sources; M30-SCOPE/REPORT and gap matrix are records, not parallel guidance.
- All Markdown relative links checked (0 broken across top-level docs); no
  source changes in M30; historical records untouched except append-only
  M30 entries.
