# PRODUCT 0.1 Gap Matrix — Audit Record (2026-12-25)

**Type:** dated audit record (non-normative). Normative sources are the four
root documents: [PRODUCT.md](../PRODUCT.md), [DESIGN.md](../DESIGN.md),
[ARCHITECTURE.md](../ARCHITECTURE.md), [AGENTS.md](../AGENTS.md).

**Baseline audited:** source at `93c3de1` / M29 closure checkpoint `849cfe4`
(docs close `e1bf247`), working tree unchanged except documentation
consolidation. No source, test, grammar or feature-default change was made; no
new milestone was opened. Evidence cited below is the repository's existing
record (raw receipts remain ignored under `.cache/`).

**Status definitions:**
- **PASS** — contract-valid evidence exists for the frozen scope.
- **FAIL** — known implementation gap or evidence explicitly below the
  PRODUCT target.
- **NOT MEASURED** — no qualification evidence matching the PRODUCT contract
  (including empty denominator, unrun qualification, or non-representative
  probes); absence of findings is not PASS.

## 1. PRODUCT 0.1 mandatory release-gate matrix (§8.3)

### 1.1 Language coverage — FAIL

PRODUCT requires 11/11 current frontends to meet L1–L4 contracts and
corresponding quality gates.

| Gate / capability | Status | Evidence and gap |
|---|---|---|
| L1 Parsing (full lossless syntax, tokens/ranges/diagnostics/recovery/changed ranges/incremental/mixed) | **FAIL** | Default engine has full syntax only for JS/TS/Python; other 8 languages are legacy range outline in default and opt-in generated bounded subsets under `grammar-dev` (`src/engine/registry.rs`, `ARCHITECTURE.md` §1/§6). Vue/Svelte template/style are explicit opaque regions. |
| L2 Structural intelligence (declarations/signatures/containers/fields/outline/structural queries/captures) | **FAIL** | Legacy outline covers 11 languages as ranges but is not a lossless/schema-qualified L2 contract; generated subsets remain bounded (`M6` 11/60 FullSyntax Complete; `M8-M12-SCOPE.md` explicit subset non-claims; `M29-REPORT.md` documented frontend gaps). |
| L3 Lexical intelligence (scopes/bindings/symbol identities/lexical references/shadowing/definition with evidence) | **NOT MEASURED** | Application relationship layer has lexical/import/binding facts across 11 languages (M27), but no PRODUCT-qualified per-language L3 contract/oracle/precision-recall evidence; M29 limits probe records unresolved frontier (11/13 gaps closed). |
| L4 Relationship intelligence (imports/exports/qualified references/usages/calls/cross-file relationships/change impact with evidence) | **NOT MEASURED** | Same as L3: lexical candidate relations exist across 11 languages (M17–M29), explicitly not semantic resolution and not qualified against a frozen per-language L4 oracle/corpus. |
| 11/11 frontends meet L1–L4 contracts and quality gates | **FAIL** | No language meets a frozen PRODUCT L1–L4 qualification; known frontend gaps (Python match guards/parenthesized context managers; JS/TS labels/JSX/TS/tagged templates; bounded Go/C/C++/Java/C#/Rust subsets; opaque Vue/Svelte template/style). |
| L5a bounded semantic intelligence | **NOT MEASURED / policy gap** | `application::check_file` and Pi helper live checks implement conservative rules (M28/M29), but no independent L5a qualification; current helper/Pi exposes them automatically without opt-in (see owner decisions). |
| L5b compiler-grade semantics / LSP parity | **PENDING (not 0.1 scope)** | PRODUCT §2.1/§9 pending; no implementation/claim. |

### 1.2 Grammar and parser competitiveness — FAIL / NOT MEASURED (§4.2)

| Gate | Mandatory | Status | Evidence |
|---|---:|---|---|
| Grammar coverage | ≥99% representative corpus per language | **FAIL** | Frozen M6 60-file practical corpus: 11/60 FullSyntax Complete at M6 close (M7 15/60); M8–M12 corpus coverage is bounded subset scope; explicit gaps in M29. Not a 99% coverage result. |
| Full parse median latency / baseline | ≤100% | **NOT MEASURED** | No contract-valid Tree-sitter comparison at PRODUCT scope; M5 Gate C remains OPEN/NOT PASS and F2/F3 OPEN; M27/M28/M29 timings are non-comparative/single runs. |
| Full parse p95 latency / baseline | ≤100% | **NOT MEASURED** | Same; historical M5 Gate C remediation did not pass. |
| Incremental edit median / baseline | ≤100% | **NOT MEASURED** | Same; M5 historical Go-generated incremental median/p95 missed frozen thresholds; no valid PRODUCT baseline qualification. |
| Incremental edit p95 / baseline | ≤100% | **NOT MEASURED** | Same. |
| Peak memory / baseline | ≤100% | **NOT MEASURED** | Same; M5 historical peak-memory blockers unchanged. |
| Structural query latency / baseline | ≤100% | **NOT MEASURED** | No qualified comparative query benchmark against pinned baseline. |
| Error recovery quality | ≥baseline | **NOT MEASURED** | Recovery/lossless suites pass, but no frozen error-recovery rubric compared to Tree-sitter baseline. |
| Incremental/fresh equivalence | 100% | **PASS** | Suites cover fresh/session parity, randomized edits, plain/checkpoint/recovered/projection paths; `tools/check.sh` + full grammar-dev serial suites pass at M29 (347 passed/25 ignored; default/analysis/application suites). Scope: tested suites, not a frozen all-language formal corpus. |
| Lossless reconstruction | 100% | **PASS** | Lossless/schema/range tests and real-world fixtures assert exact lossless yield across tested plans/languages; M27–M29 additions retain parity. Scope: tested suites/corpora, not a full-language qualification. |

M5 Gate C (competitive performance qualification) remains **OPEN / NOT PASS**;
historical F2/F3 gates remain **OPEN** per `docs/QUALIFICATION.md` and
`docs/M29-REPORT.md`. PRODUCT §4.2 mandatory thresholds are not auto-closed by
later milestone work.

### 1.3 Intelligence reliability — NOT MEASURED (§4.1)

| Gate | Mandatory | Status | Evidence |
|---|---:|---|---|
| Confirmed finding precision | ≥99% | **NOT MEASURED** | M29 148-file corpus had 0 certain findings and 76 uncertain `MissingModule`; PRODUCT explicitly says no output/empty denominator is not gate evidence. No frozen independent precision corpus per language. |
| Error detection recall | ≥90% | **NOT MEASURED** | M29 repeated 11-language workflows and 14 independent tasks are functional tests, not frozen recall measurement with oracle/denominator. Known unchecked limits (unbound identifiers, implicit Go interface satisfaction). |
| Relationship candidate recall | ≥95% | **NOT MEASURED** | M28/M29 limits probe closes 11/13 gaps; unbound/interface/module graph remain unchecked; no frozen recall corpus per language. |
| Relationship candidate precision | ≥90% | **NOT MEASURED** | Lexical candidates are explicitly conservative/uncertain; no frozen precision measurement on independent corpus. |
| Clean edit false-alert rate | ≤1% | **NOT MEASURED** | Small repeated/single-model trials (M29 9 trials/condition; M28 small set) do not meet frozen event/sample-size qualification; no denominator freeze. |
| False-confirmed symbol resolution | 0 in qualification set | **NOT MEASURED** | No independent qualification set/oracle defining denominator; "0 in a corpus without confirmed findings" is not qualification evidence. |
| Stale results presented as current | 0 | **PASS** | Application runtime rejects stale revisions and tests failure atomicity; helper verifies tracked revisions/candidates; returned snapshots carry exact revision. Scope: implementation/tests, not formal 11-language qualification. |
| L3/L4 per-language quality gates | Mandatory scope | **NOT MEASURED** | Requires frozen per-language contracts/corpora/oracles/sample sizes (PRODUCT §9 still lists these as needed detail). |

### 1.4 Resource efficiency — FAIL (§5.2, core mandatory)

| Metric | Mandatory | Status | Evidence |
|---|---:|---|---|
| Idle engine memory | ≤16 MiB | **PASS** | M22 idle helper 3.19 MiB RSS / 1.28 MiB PSS (helper-process proxy; no standalone engine-only measurement). |
| Workspace 1k files | ≤32 MiB | **PASS** | M22 1k helper 9.81 MiB RSS / 7.89 MiB PSS. |
| Workspace 10k files | ≤64 MiB | **PASS** | M22 53.52 MiB RSS; M27 34,248 KiB; M28/M29 30.7–31.5 MiB. All below 64 MiB. |
| Workspace 50k files | ≤128 MiB | **FAIL** | M27 162,052 KiB = 158.25 MiB; M28 155.1 MiB; M29 140.8 MiB (all pass only the historical ≤160 MiB helper ceiling, not PRODUCT 0.1 ≤128 MiB). |
| General edit p95 | ≤10 ms | **PASS** | M22 frozen 10k normal-edit p95 0.253 ms (p50 0.191 ms); M29 single noisy p50 0.350 ms, no regression in tested scope. |
| Cross-file impact p95 | ≤20 ms | **PASS** | M22 10k cross-file impact p95 2.471 ms; M27/M29 bounded impact probes remain well below. |
| 5 MiB document edit p95 | ≤50 ms | **FAIL** | Helper/application 5 MiB p95 143–144 ms (M23/M24/M25; M26/M27 single-run profiles show improved representative edits but helper p95 evidence remains >50 ms). Core representative probe 17.4–33.2 ms (M27) is not the helper/service+adapter metric; PRODUCT requires service+adapter cost. |
| Memory growth after 100k edits | ≤5% | **PASS** | M22 stress: 1k×100k 0 B/0% RSS growth; 10k×10k 0% growth (single run). |
| Measure boundary/coverage per frozen rule | Required | **FAIL** | Historical helper ceiling 160 MiB and PRODUCT target 128 MiB differ; current evidence uses 160 MiB ceiling. No 0.1 resource qualification with PRODUCT §5.2 frozen workload/criteria. |

Adaptive resource management (§5.3): **NOT MEASURED** — API/runtime limits,
truncation flags and scale profiles exist, but no frozen verification of
configurable hard ceilings, background blocking, exhaustion crash/deadlock,
cancellation/reclamation or recovery across all mandatory cases. Proposed
multi-client thresholds (§5.2, idle CPU/second client/connect cycles) are
**NOT MEASURED** and are explicitly Proposed, not mandatory release gates.

### 1.5 Consolidation and extensibility — FAIL / NOT MEASURED (§8.1, §6.3)

| Gate | Status | Evidence |
|---|---|---|
| Audit 100% current frontends; shared machinery consolidated or justified | **NOT MEASURED** | M12 bounded 11-language framework audit and M8–M12 shared infrastructure closeout exist, but no PRODUCT §8.1 audit record covering every frontend with shared-vs-specialized evidence. |
| Generic core independent of specific frontend; language semantics not in core without reason | **PASS** | Architecture guards: engine cannot import legacy/frontends; shared generated orchestration; `tests/architecture_rules.rs` + `tools/check.sh`. Scope: structural rule enforcement. |
| New frontend does not require editing generic core | **NOT MEASURED / FAIL** | In-tree package manifests share generated infrastructure, but no external/out-of-tree package path; generated frontends remain in-tree and opt-in. |
| New abstraction has multi-frontend value/extensibility evidence | **NOT MEASURED** | Shared generated/session/projection paths used by multiple frontends, but no PRODUCT §8.1 evidence package comparing alternatives/value. |
| 100% regression gates continue passing; no performance/resource regression | **PASS (tests) / FAIL (targets)** | `tools/check.sh` and full grammar-dev suites PASS at M29; resource targets 50k/5 MiB still FAIL (above), so "no performance/resource gate regression" is only true within historical ceilings, not PRODUCT 0.1. |
| Package-based extensibility mandatory gates (§6.3): add language without core edits, complete toolchain/docs, independent validation, distribution without full rebuild, faulty package isolated, unused package no computation, versioned non-locking contracts | **FAIL** | `grammars/*.{gr,pkg}` in-tree manifests + build-time codegen only; no public plugin ABI, no out-of-tree distribution/fault isolation, no multi-agent package isolation (`ARCHITECTURE.md` C10; ROADMAP explicitly records this gap). Open plugin ecosystem is Pending; package-based mandatory gates apply to the current package ecosystem scope. |

### 1.6 Correctness and reliability — PASS (regression scope)

| Gate | Status | Evidence |
|---|---|---|
| 100% current regression gates | **PASS** | M29 final `tools/check.sh` exit 0; full serial grammar-dev 347 passed/25 ignored/0 failed; helper 42 protocol + 3 process; extension 17; no-default check; targeted application suites. |
| Losslessness / fresh equivalence | **PASS** | Covered by suites/fixtures and incremental randomized/parity tests; see §1.2 scope caveats. |
| No stale results / silent corruption / crash in qualification scope | **PASS** | Revision rejection, failure atomicity, detached DTOs, explicit statuses/limits and tests; no known crash/corruption finding in recorded scope. |
| 0 source modified by code-outline | **PASS** | Library/tools do not write workspace source; Pi extension only reads/reports and runs edit hooks (current hook blocks stale edit but does not mutate source). |
| 0 blocking of coding workflow | **FAIL** | Current Pi `tool_call` returns `{block:true}` for stale tracked edit/write (`extension.ts`), contradicting PRODUCT §3.1/§3.3. |

### 1.7 Internal stability (qualitative core gate)

**PASS within current implementation scope / NOT MEASURED against PRODUCT 0.1.**
Core has explicit contracts, immutable-tree/schema/request/budget/fallback
invariants, dependency guardrails and passing regression suites; however 11/11
language contracts and PRODUCT resource/parser gates are not met or not
measured. PRODUCT requires no public API compatibility at 0.1; current public
API/feature defaults are stable but pre-0.1.

## 2. Other PRODUCT mandatory contracts (applicable beyond the 0.1 matrix)

| Contract | Status | Evidence / gap |
|---|---|---|
| §3.1/§3.2 advisory-only, change-centric Pi; no edit blocking; evidence states | **FAIL** | Evidence states/revisions implemented; stale-edit blocking current conflict; Pi change-centric behavior only bounded single-model trials. |
| §3.3 Pi product gate (0.2) | **NOT MEASURED** | Requires ≥55 tasks, ≥5 per language ×11, ≥3 runs/task/condition, ≥2 models, real workspaces, independent oracle; M20/M28/M29 use small single-model/selected tasks. |
| §5.1 shared runtime / single service / multi-client isolation/lifecycle | **FAIL (target for official long-lived integrations; not a 0.1 core gate)** | Current Pi launches a per-session helper subprocess (`integrations/pi-helper`); no shared daemon/service, multi-client workspace sharing or version-conflict protocol. No Neovim adapter. |
| §6.1 adoption/migration mandatory narrative; numeric thresholds Proposed | **NOT MEASURED** | No adoption/migration qualification; numeric thresholds explicitly Proposed (not release gates). No compatibility adapter required by PRODUCT. |
| §6.2 distribution/integration scenarios | **FAIL / NOT MEASURED** | Embedded library has no system installation requirement (PASS); standalone engine/CLI installation, install Pi then Neovim (not implemented), shared runtime/version-conflict scenarios are unimplemented/unmeasured; PRODUCT says multi-client/Neovim not required for core 0.1. |
| §6.4 configuration | **FAIL** | No official user config file/settings; only Cargo features and helper `--root`/`--scale`; no documented 100% option registry, invalid-config UX, shared integration config or full observability UX. No auto-download PASS (no network/package download code). |
| §7.1 privacy/local-first | **PASS** | Runtime dependencies and source audit show no network/telemetry; operation local/offline; no cross-workspace state in runtime/index; no persistent cache exists (so no stale/corrupt cache path, but user cache controls are also unimplemented if cache is added). |
| §7.2 platform | **PASS (Linux only) / NOT MEASURED (others)** | Linux development/verification is current evidence; macOS/Windows/WASM/mobile not implemented/qualified and not claimed. |

## 3. Audit conclusions and owner decisions required

### Confirmed gaps (implementation vs agreed PRODUCT)

1. **Stale-edit blocking contradicts advisory-only product behavior.**
   `integrations/pi/extension.ts` `tool_call` returns `block: true` on stale
   tracked source; historical M15/M20 treated that as a gate, while PRODUCT
   §3.1 forbids blocking edits and §8.9 explicitly names stale-edit blocking as
   a behavior to audit. **Owner decision:** change implementation to refuse
   stale intelligence/request a refresh without blocking the coding action, or
   explicitly approve a PRODUCT exception and record it. Do not silently
   reinterpret either side.
2. **L5a semantic checks are exposed by default before independent
   qualification.** Application `check_file` and Pi helper `live_checks_json`
   run on sync/context/post-edit; PRODUCT §2.1/§8.2 says L5a is conditional and
   experimental unless independently qualified, and §8.9 explicitly flags
   default semantic capability for audit. **Owner decision:** qualify L5a
   independently, mark/gate it experimental/opt-in, or decide a different
   status.
3. **0.1 resource targets are not met at two boundaries.** 50k workspace peak
   (140.8–158 MiB measured) exceeds PRODUCT 0.1 ≤128 MiB; 5 MiB helper/service
   edit p95 (~143–144 ms) exceeds ≤50 ms, while M27 core representative edits
   are 17–33 ms. PRODUCT says 50k ≤128 MiB remains the 0.1 target and historical
   160 MiB ceiling does not change it. **Owner decision:** keep targets as
   written and schedule remediation/qualification, or explicitly revise target
   scope; clarify/confirm the 5 MiB metric boundary (core vs helper/service+
   adapter) if the current helper measurement is not the intended workload.
4. **Language coverage is far from 11/11 L1–L4.** Default engine full syntax is
   JS/TS/Python; generated 11-language frontends are bounded opt-in subsets;
   Vue/Svelte template/style are opaque; L3/L4 have lexical candidate
   implementations but no product-qualified contracts. **Owner decision:**
   confirm the exact per-language L1–L4 contracts, corpora, oracles and
   qualification scope (PRODUCT §9 already lists this as needed detail) before
   any 0.1 coverage campaign.
5. **Parser/product comparative qualification is missing.** M5 Gate C and F2/F3
   remain OPEN/NOT PASS; §4.2 comparative median/p95/memory/query/recovery gates
   are NOT MEASURED. **Owner decision:** define/publish the formal 0.1
   qualification window and predeclared corpus/method (or explicitly defer
   parser stretch/competitive qualification while keeping mandatory gates).
6. **Standalone CLI and product configuration/cache UX are absent.** PRODUCT
   lists standalone parser/CLI as a user surface and requires official
   configuration; current tree has library/examples and helper flags only.
   **Owner decision:** confirm whether a standalone CLI is required for 0.1 or
   later, and when the official configuration/cache UX becomes required.
7. **Package-based extensibility mandatory gates are not met.** In-tree
   manifests/codegen only; no public package distribution/isolation. PRODUCT
   says open plugin ecosystem is pending, but §6.3 mandatory gates apply to the
   package ecosystem scope. **Owner decision:** confirm whether 0.1 must satisfy
   external package distribution/isolation or only in-tree language packages
   (and record the qualification scope accordingly).

### Historical gates preserved (not changed by this audit)

- M5 Gate C **OPEN / NOT PASS**; F2/F3 **OPEN**.
- M13-B owner-approved scope exception; M14 measurement-sequencing caveat; M15
  complete within frozen scope; M16 partial/untagged; M16-B/C/D/E partial
  checkpoints; M20 bounded readiness only; M22–M29 frozen-scope checkpoints and
  explicit limitations preserved.
- No historical evidence/qualification status was rewritten or promoted.

## 4. Four-document consistency check

After consolidation (verified by link/ownership check):

- **PRODUCT.md** retains the owner-approved product goals/gates; only its
  status metadata was updated from "needs owner review before repository" to
  owner-approved canonical spec. No numeric target, gate, scope or pending
  boundary changed.
- **DESIGN.md** owns behavior/interfaces/UX, distinguishes current vs target vs
  unqualified, and records current implementation mismatches (stale blocking,
  default L5a checks) as gaps rather than target decisions.
- **ARCHITECTURE.md** owns current architecture/modules/contracts and states
  current routing/limits; old `docs/ARCHITECTURE.md` and
  `docs/CORE-CONTRACTS.md` are redirects, with their active contracts folded
  into ARCHITECTURE C1–C19. Detailed old `docs/APPLICATION-INTEGRATION.md`,
  `docs/PI-INTEGRATION.md`, `docs/DEVELOPER-GUIDE.md` are redirects to the four
  sources; historical content remains in git history and milestone records.
- **AGENTS.md** owns commands/qualification/execution and points to the four
  sources; historical records under `docs/` are explicitly non-normative.
- **Docs map/READMEs** point to the four sources; `README.md` was rewritten to
  stop duplicating stale milestone/feature claims.

Remaining cross-document tension is intentional and reported: PRODUCT target
(advisory-only, L5a conditional, 128 MiB/50 ms, 11/11 L1–L4, config/CLI/package
gates) vs current implementation/evidence (recorded as FAIL/NOT MEASURED above).
Those are owner decisions in §3, not silently resolved by documentation.
