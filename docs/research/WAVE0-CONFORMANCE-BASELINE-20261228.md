# Wave 0 — Conformance Baseline (2026-12-28)

**Type:** dated conformance/evidence record (non-normative). Normative sources:
[PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md).
This is a development baseline, **not** formal product qualification. No product
gate, capability lifecycle status, historical verdict or milestone changes.
M32 remains **OPEN**.

**Baseline:** `research/system-wide-core` commit `2db38ad` plus this Wave 0
verification tooling (no production parser/runtime behavior changes).

## 1. Dimensions (kept distinct)

| Dimension | Meaning in this record |
|---|---|
| Language | The 11 canonical `Language` values. |
| Frontend/backend | Legacy outline parser (`parse_outline`) or an engine Core frontend id (`javascript`, `c-go...`, `vue`, etc.). Multiple engine frontends can exist for one language (JS/Python procedural + generated). |
| Build configuration | Cargo features actually compiled: default `outline`, `application`, `application,grammar-dev`. Registry presence and runtime routing differ per configuration. |
| Runtime integration | `ApplicationRuntime::with_defaults()` backend/status/declarations/query behavior in the measured build. |
| Capability availability | Declared `LanguageSpec::capabilities` + frontend methods (`declaration_lowering`, `document_regions`) + actual fixture capability. Separate from whether the parser is correct on a corpus. |
| Correctness evidence | Actual corpus/fixture parse results and existing regression/qualification suites on this source. Not an independent PRODUCT oracle. |
| Formal qualification | Frozen PRODUCT §4.1/§4.2/§8 contract with independent corpus/oracle/denominator and recorded verdict. **No new PASS here; all 11 remain without formal L1–L4 qualification evidence; M32 OPEN.** |

## 2. Build configurations measured

| Configuration | Registered engine frontends | Runtime integration observed |
|---|---|---|
| default (`outline`) | `javascript`, `python`, `typescript` | `application` not built; runtime integration not measured |
| `application` | same three | Core: JS/TS/Python; LegacyOutline (`OutlineOnly`, query unsupported): Go/Rust/C/C++/Java/C#/Vue/Svelte |
| `application,grammar-dev` | 13: `c-generated`, `cpp-generated`, `csharp-generated`, `go-generated`, `java-generated`, `javascript`, `javascript-generated`, `python`, `python-generated`, `rust-generated`, `svelte`, `typescript`, `vue` | Core: JS/TS/Python/Go/Rust; LegacyOutline: C/C++/Java/C#/Vue/Svelte |
| `analysis`, `application-serde` | not measured by this Wave 0 harness | not measured |

`legacy_language_support()` advertises full-syntax capability only for
JavaScript/Python/TypeScript; legacy `parse_outline` is nevertheless functional
for declarations on the measured corpus for all 11 languages.

## 3. Engine frontend capability declarations (measured builds)

Every built engine frontend reports the identical declared boolean set:
`full_syntax=true`, `surface_syntax=true`, `incremental=true`, `queries=true`,
`recovery=true`, `outline_projection=true`, `facts_projection=false`.
All report `declaration_lowering` presence below; `unsupported` lists are
frontend-owned but the boolean capability manifest does not distinguish
grammar-coverage depth, lowering availability, Core runtime integration or
mixed-region structure. Actual evidence must be read separately.

## 4. Current frozen-corpus correctness evidence (`application,grammar-dev`)

Corpus: frozen 148 files (`m6` JS/Python/Go 20 each, `m7` TS/Rust 12/C# 4,
`m9` C/C++/Java 12 each, `m11` Vue/Svelte 12 each). Every listed engine
frontend passed lossless/schema/lossless-yield on every applicable file
(`lossless=schema=yield=files`, parse errors 0).

| Language | Engine frontend (build gate) | Files | Complete/Recovered/Partial/Resource | Opaque files | Diagnostics |
|---|---|---:|---|---:|---:|
| JavaScript | `javascript` (default) | 20 | 20/0/0/0 | 0 | 0 |
| JavaScript | `javascript-generated` (grammar-dev) | 20 | **17/3/0/0** | 0 | 3 |
| TypeScript | `typescript` (default) | 12 | 12/0/0/0 | 0 | 0 |
| Python | `python` (default) | 20 | 20/0/0/0 | 0 | 0 |
| Python | `python-generated` (grammar-dev) | 20 | 20/0/0/0 | 0 | 0 |
| Go | `go-generated` (grammar-dev) | 20 | 20/0/0/0 | 0 | 0 |
| Rust | `rust-generated` (grammar-dev) | 12 | 12/0/0/0 | 0 | 0 |
| C | `c-generated` (grammar-dev) | 12 | 12/0/0/0 | 0 | 0 |
| C++ | `cpp-generated` (grammar-dev) | 12 | 12/0/0/0 | 0 | 0 |
| Java | `java-generated` (grammar-dev) | 12 | 12/0/0/0 | 0 | 0 |
| C# | `csharp-generated` (grammar-dev) | 4 | 4/0/0/0 | 0 | 0 |
| Vue | `vue` (grammar-dev) | 12 | 12/0/0/0 | 0 | 0 |
| Svelte | `svelte` (grammar-dev) | 12 | 12/0/0/0 | 0 | 0 |

The 3 Recovered JS-generated files are the previously observed npm config/query/
verify-signatures shapes; they are explicit recovery evidence, not Complete
coverage. All corpus fixtures are parseable in default builds only for
JS/TS/Python; the other eight require `grammar-dev`.

### Legacy outline corpus evidence (all 11 languages, current source)

| Language | Legacy corpus result | Declarations | Diagnostics |
|---|---|---:|---:|
| JavaScript | 20/20 files ok | 399 | 0 |
| TypeScript | 12/12 files ok | 549 | 1 |
| Python | 20/20 files ok | 2063 | 0 |
| Go | 20/20 files ok | 1932 | 0 |
| Rust | 12/12 files ok | 198 | 0 |
| C | 12/12 files ok | 38 | 0 |
| C++ | 12/12 files ok | 95 | 1 |
| Java | 12/12 files ok | 151 | 0 |
| C# | 4/4 files ok | 6 | 0 |
| Vue | 12/12 files ok | 55 | 0 |
| Svelte | 12/12 files ok | 143 | 0 |

Legacy outline and Core frontends therefore both produce declarations, but the
inventories are not equivalent by construction (see §6).

## 5. Fixture capability, lowering, incremental, query and runtime evidence

Fixture per language is the existing conformance/real-world fixture:
`javascript_supported.js`, `m7/.../representative.ts`, `python_supported.py`,
`m9` C/C++/Java representative, `m7` C#/Rust representative, `go_supported.go`,
`m11` Vue/Svelte representative. All engine frontends parsed their fixture
`Complete/0 diagnostics`; appending a newline through `IncrementalSession`
matched fresh parse (`match`) for every built frontend; every built frontend
returned query nodes.

| Language | Engine frontend | Query nodes | Declaration lowering (facts on fixture) | Runtime backend / declarations / query (`application,grammar-dev`) | Runtime in `application` only |
|---|---|---:|---|---|---|
| JavaScript | `javascript` | 126 | yes (9) | IncrementalCore / 9 / ok(126) | IncrementalCore |
| JavaScript | `javascript-generated` | 131 | **yes (None)** | not selected by runtime | not built |
| TypeScript | `typescript` | 102 | yes (15) | IncrementalCore / 15 / ok(102) | IncrementalCore |
| Python | `python` | 134 | yes (4) | IncrementalCore / 4 / ok(134) | IncrementalCore |
| Python | `python-generated` | 146 | **no** | not selected by runtime | not built |
| Go | `go-generated` | 149 | yes (11) | IncrementalCore / 11 / ok(149) | LegacyOutline / 11 / unsupported |
| Rust | `rust-generated` | 39 | yes (34) | IncrementalCore / 34 / ok(39) | LegacyOutline / 10 / unsupported |
| C | `c-generated` | 21 | **no** | LegacyOutline / 14 / unsupported | LegacyOutline |
| C++ | `cpp-generated` | 29 | **no** | LegacyOutline / 13 / unsupported | LegacyOutline |
| Java | `java-generated` | 32 | **no** | LegacyOutline / 21 / unsupported | LegacyOutline |
| C# | `csharp-generated` | 26 | **no** | LegacyOutline / 16 / unsupported | LegacyOutline |
| Vue | `vue` | 8 | **no** | LegacyOutline / 15 / unsupported | LegacyOutline |
| Svelte | `svelte` | 9 | **no** | LegacyOutline / 15 / unsupported | LegacyOutline |

Vue/Svelte `Frontend::document_regions` reports 3 regions on the conformance
fixture (template/script/style); Core `opaque_regions` on the frozen corpus is
empty (template markup is structured as `COMPONENT_TEMPLATE_ELEMENT`; style/
embedded payload details remain separate representation/reporting concerns).
`javascript-generated` has a lowering implementation wired but
`declaration_facts_from_tree` returned `None` on the supported fixture;
`python-generated`, C/C++/Java/C#/Vue/Svelte have no lowering.

## 6. Important architectural inconsistencies and product gaps

1. **Build-configuration/backend skew (largest gap).** The uniform 11-language
   Core frontend surface exists only under `grammar-dev`; default and
   `application` builds register only JS/TS/Python Core frontends, and
   `application` silently falls back to `LegacyOutline/OutlineOnly` for eight
   languages. Runtime declaration/query behavior changes by build feature, not
   by language contract.
2. **L2 declaration-lowering skew.** Core declaration lowering exists for JS/
   TS/Python/Go/Rust, but JS-generated returns `None` on a supported fixture
   and Python-generated/C/C++/Java/C#/Vue/Svelte have none. C/C++/Java/C#
   grammars still bury declaration names in generic token lists instead of
   schema `name` field nodes, so the shared lowerer cannot be reused without
   grammar contract work. Enabling Core runtime for them before lowering would
   regress declaration quality versus legacy outline.
3. **Dual declaration inventories.** Legacy outline and Core facts differ on
   the same fixtures (e.g. Rust 10 vs 34 declarations); switching backend
   changes L2 output. A conformance contract must state expected declaration
   coverage per language and test it, rather than treating legacy parity as an
   implicit oracle.
4. **Coarse capability metadata.** All 11 engine specs advertise the same
   boolean capability flags (`full/surface/incremental/queries/recovery/outline
   = true`, `facts=false`), while actual grammar depth, lowering, runtime
   backend and mixed-region support differ substantially. Capability
   availability cannot be inferred from the spec boolean set alone.
5. **Mixed-region documentation vs current implementation.** Current source
   parses Vue/Svelte template structure and reports 3 regions, but historical
   ARCHITECTURE/gap text describes template/style as opaque; Core runtime still
   routes Vue/Svelte through legacy outline with query unsupported.
6. **Verification coverage gap.** The canonical `tools/check.sh` gate runs
   default/analysis/application suites and release `core_grammar_qualification`,
   but does **not** run the grammar-dev frontend suites
   (`m7`/`m9`/`m11`/`real_world_frontend_coverage`/`generated_frontend_coverage`/
   `language_grammar_expansion`/`m13b_pressure`). A stale Python gap fixture
   (match guards now supported) therefore survived the prior canonical run; it
   was corrected during this Wave 0 to a genuine remaining gap (`as` pattern in
   `tests/fixtures/real_world/python_gap.py`) and `real_world_frontend_coverage`
   now passes 14/14. This is a process/verification risk, not a new product gate.
7. **Historical coverage evidence is stale vs current source.** M30's baseline
   recorded JS procedural 4/20 and JS-generated 9/20; current source measures
   20/20 and 17/3 on the same frozen corpus, and TypeScript is 12/12 rather
   than 9/12. Historical verdicts remain unchanged; a fresh frozen qualification
   run is required before any PRODUCT gate status changes. No formal PASS is
   claimed here.
8. **Remaining grammar-representation gaps.** JS-generated still recovers 3
   frozen-corpus files; generated C/C++/Java/C# model bodies/headers as
   balanced token groups rather than full expression/statement structure; Go
   and Vue/Svelte have explicitly bounded subset features.

## 7. Formal qualification status (unchanged)

All 11 languages: **NOT MEASURED / no formal L1–L4 PRODUCT qualification** for
the current source in this record. Historical M30 gap matrix remains historical
(L1 FAIL, L2/L3/L4 functional/NOT MEASURED, L5a unqualified); M31 historical
resource gate closure is unchanged; **M32 remains OPEN**. The matrices above
are development conformance evidence only: same-process fixture tests and
frozen development corpora, not independent frozen qualification corpora/
oracles/denominators.

## 8. Existing suites rerun for Wave 0 evidence

| Suite group | Result |
|---|---|
| Grammar-dev targeted (`core_engine` 17, `core_language_regressions` 8, `generated_declaration_lowering` 2, `generated_frontend_coverage` 9 + 1 ignored, `go_generated_frontend` 6, `language_grammar_expansion` 5, `m11` 5, `m13b_pressure` 3, `m7` 4, `m9` 5, `query_language` 4, `real_world_frontend_coverage` 14) | 82 passed, 0 failed, 1 ignored |
| Application (`intelligence_foundation` 6, `mixed` 1, `relationship_scenarios` 6, `relationships` 14, `runtime` 9, `semantic_contracts` 8, `workspace` 13) with `application,grammar-dev` | 57 passed, 0 failed |
| Qualification-dev (`core_fixture_qualification` 2, `core_grammar_cross_language` 2, `m5_qualification` 5) | 9 passed, 0 failed |
| Release `core_grammar_qualification` (freshness/roundtrip, coverage, LR/GLR/procedural valid corpora, pathological/malformed) | 7 passed, 0 failed |
| Canonical `tools/check.sh` on final Wave 0 state (rustfmt, architecture rules, full clippy matrix, default/analysis/application/adapter/mixed/serde suites, release grammar qualification, package hygiene) | exit 0 |

Not rerun in Wave 0: full serial `cargo test --features grammar-dev`, full
serial application/Pi/helper integration sweep, analysis/SDK integration
suites beyond canonical targets. Those remain separate regression/gate checks;
their absence here is not counted as PASS.

## 9. Proposed next development batch (evidence-driven, not implemented here)

**Wave 1 candidate: uniform Core L2 declaration-fact conformance across 11
languages, then Core runtime enablement where parity is verified.**

Rationale: all 11 have a Core frontend with clean frozen-corpus parse evidence,
incremental fixture parity and query support under `grammar-dev`; the dominant
mismatch is declaration lowering/runtime skew (§6.1–§6.3). Recommended order:

1. Define a minimal schema declaration contract for generated grammars
   (declaration/name fields, container/field nodes; body representation may
   remain language-specific) and apply it first to C/C++/Java/C# and
   Python-generated where names/structure are currently hidden; fix
   JS-generated lowering returning `None` on its supported fixture.
2. Add one reusable declaration-facts conformance test suite across all 11
   using existing fixtures/corpora and the existing shared lowerer interface
   (no new parser strategy mandate); record per-language declaration coverage
   and known intentional omissions rather than assuming identical counts.
3. Enable Core runtime backend per language only after lowering conformance
   tests pass, and keep legacy outline fallback explicit; separately address
   Vue/Svelte embedded/mixed declaration ownership (script region vs document).
4. Companion verification hardening: wire the existing grammar-dev frontend
   qualification suites into a reproducible regression command/gate so future
   grammar work cannot silently leave stale gap fixtures.
5. Defer deeper JS/TS performance, L3/L4 semantic relationships, and full
   template CSS/markup work until the uniform L2 contract is verified.

## 10. Reproduction and receipts

Harness (minimal new tooling, no library API changes):

```sh
cargo run --quiet --example wave0_conformance_matrix \
  > .cache/wave0/default-outline.md
cargo run --quiet --features application --example wave0_conformance_matrix \
  > .cache/wave0/application.md
cargo run --quiet --features application,grammar-dev \
  --example wave0_conformance_matrix > .cache/wave0/application-grammar-dev.md
```

Raw receipt hashes (ignored `.cache/wave0/`):

- `default-outline.md` sha256 `9629513aafd42652c3f90fde631828cf2c9896fdd250622a3667aaf4d48d2342`
- `application.md` sha256 `1b6b151fc430b4206b52125f7e594c8441d2549548e93483f9245f60a55b6f60`
- `application-grammar-dev.md` sha256 `4e7ca8192f43473e540562f6c41960c4992889d45e28d140587ccb87a699a8b6`
- `qualification-release.log` sha256 `5728cc55e450ca51ede5488ddbb4aa0bfd2add21ba11929e77b03f0c260e20d4`
- `suites-application.log` sha256 `faefa5c68f41bf4e30f06b7536b5f93854350bd24fcc8a07e635887399b9bf2c`
- `suites-grammar-dev.log` sha256 `b773705a2d9c7ee8b4c4ce3606c1bd7478507c23a8d3ed9376e793c28b34c0bc`
- `suites-qualification-dev.log` sha256 `e15f071305a46d5fdbdc09bde1296516b1c2f40863a44e2d455657276f936336`
- `tools-check.log` sha256 `00609c576990a542b8124bf8f512021dbfa3661bb31154abf30d52b17b2e0fea` (exit 0)
