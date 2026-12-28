# Wave 1 — Uniform Core L1/L2 Foundation (2026-12-28)

**Type:** dated development/conformance record (non-normative). Normative
sources: [PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md).
No product gate, capability lifecycle status, historical verdict or milestone
changes. **M32 remains OPEN.**

**Baseline:** Wave 0 commit `0cc9dc5`. Wave 1 changes no product contracts,
no parser-strategy mandate and no legacy outline API; it adds declaration
ownership/lowering and Core runtime integration behind existing build/config
boundaries.

## 1. Scope and finite batches

1. **Grammar/declaration ownership corrections.** C struct/union bodies now
   parse member declarations (`items` instead of opaque token groups); Go
   interface method names use declaration-name nodes; JS/TypeScript generic
   function header scanning no longer truncates at `{` inside type-parameter
   constraints; Rust shared lowering stops treating every identifier token as
   a declaration name and computes scope signatures from header tokens.
2. **L2 declaration lowering for every primary frontend (11 languages).**
   - Existing JS/TS/Python/Go/Rust lowerings kept, with Rust signature/name and
     TS generic-constraint corrections and Go signature cleanup.
   - New language-owned lowerings for C, C++, Java and C# (token-header subset
     grammars) using shared `shared/decl_tokens.rs` traversal helpers, same-line
     modifier range ownership and template/annotation boundaries.
   - Vue/Svelte document lowering delegates embedded `<script>` regions to the
     existing JS/TS Core frontends and remaps facts into document offsets;
     template/style produce no declarations.
3. **Core runtime integration for all 11 languages under `grammar-dev`.**
   `ApplicationRuntime` now routes C/C++/Java/C#/Vue/Svelte to their Core
   frontend when `grammar-dev` is built (alongside existing JS/TS/Python and
   prior Rust/Go), lowering the same facts as the Core tree and supporting
   structural queries/edits. Default `application`/`outline` routing remains
   JS/TS/Python Core + legacy outline for the other eight; `OutlineOnly` is
   never presented as Complete.
4. **Common expected-facts conformance tests.** `tests/wave1_l2_conformance.rs`
   asserts complete per-language fact inventories (kind/name/parent), exact
   name/range/signature checks on representative and nested declarations,
   UTF-8/span invariants, no body-leak facts, template/modifier ownership and
   Vue/Svelte embedded offsets. `tests/wave1_core_runtime.rs` verifies Core
   runtime backend, declaration-fact equality (name/range/signature/evidence),
   query captures and edit updates for all 11 languages.
5. **Verification gap fix using existing infrastructure.** `tools/check.sh`
   now runs the existing grammar-dev frontend conformance suites and the
   application+grammar-dev Core runtime suites (including the new Wave 1
   tests); `AGENTS.md` command description updated. No new test framework.

## 2. Conformance delta vs Wave 0 (`application,grammar-dev`)

Frozen 148-file corpus status is unchanged for the primary frontends (all
Complete/lossless/schema/yield; JS-generated alternative remains 17/3
Recovered; 0 parse errors). Delta is declaration-capability and runtime
integration:

| Language | Wave 0 lowering | Wave 1 lowering (facts on fixture) | Wave 0 runtime | Wave 1 runtime |
|---|---:|---:|---|---|
| JavaScript | yes (9) | yes (9) | IncrementalCore | IncrementalCore |
| TypeScript | yes (15) | yes (15) | IncrementalCore | IncrementalCore |
| Python | yes (4) | yes (4) | IncrementalCore | IncrementalCore |
| Go | yes (11) | yes (11) | IncrementalCore | IncrementalCore |
| Rust | yes (34, bogus names) | **yes (9, corrected)** | IncrementalCore | IncrementalCore |
| C | no | **yes (12)** | LegacyOutline | **IncrementalCore / query ok** |
| C++ | no | **yes (15)** | LegacyOutline | **IncrementalCore / query ok** |
| Java | no | **yes (16)** | LegacyOutline | **IncrementalCore / query ok** |
| C# | no | **yes (14)** | LegacyOutline | **IncrementalCore / query ok** |
| Vue | no | **yes (15, script-delegated)** | LegacyOutline | **IncrementalCore / query ok** |
| Svelte | no | **yes (15, script-delegated)** | LegacyOutline | **IncrementalCore / query ok** |
| `javascript-generated` (alternative) | yes (None on fixture) | **no lowering hook** | not selected | not selected |
| `python-generated` (alternative) | no | no | not selected | not selected |

Wave 0 `application`/default builds remain unchanged in behavior; only
`grammar-dev` builds gain the uniform 11-language Core runtime/lowering path.

## 3. Alternative frontend assessment

| Implementation | Role | Evidence/cost | Wave 1 disposition |
|---|---|---|---|
| `javascript` (procedural) | Primary JS runtime/diagnostics | 20/20 frozen corpus, full lowering (9 facts fixture), Core runtime | Invested |
| `typescript` (procedural) | Primary TS runtime/diagnostics | 12/12, lowering (15), Core runtime | Invested |
| `python` (procedural) | Primary Python runtime/diagnostics | 20/20, lowering (4), Core runtime | Invested |
| `go-generated` / `rust-generated` | Primary Go/Rust engine | 20/20 and 12/12, lowering (11/9), Core runtime | Invested |
| `c/cpp/java/csharp-generated` | Primary C/C++/Java/C# engine | 12/12/12/4 Complete, new lowerings/runtime | Invested |
| `vue` / `svelte` component | Primary component engine | 12/12 documents, script-delegated lowering/runtime | Invested |
| `javascript-generated` | Opt-in grammar research alternative | 17 Complete/3 Recovered; lowering returns None on supported fixture; not runtime-selected; grammar/codegen/test maintenance | Kept opt-in; removed misleading lowering hook; no parity investment |
| `python-generated` | Opt-in grammar research alternative | 20/20 Complete; no lowering; not runtime-selected; grammar/codegen/test maintenance | Kept opt-in; no parity investment |

The two generated alternatives remain useful for grammar-machinery
qualification (`core_grammar_qualification`, `generated_frontend_coverage`)
but are not product runtime paths; promoting them requires explicit owner
direction and evidence.

## 4. Architecture trade-offs and inconsistencies

1. **Shared schema lowering vs language-owned header lowering.** Go/Rust keep
   schema `name` field node lowering. C/C++/Java/C# grammars model headers as
   ordered token lists; Wave 1 intentionally did not force AST/schema
   uniformity. Shared `decl_tokens.rs` helpers were validated across C/C++/
   Java/C# header families; language modules own name/kind/span policy.
   Consequence: declaration facts exist, but C/C++/Java/C# name fields remain
   token-owned rather than queryable schema `name` node fields.
2. **Modifier/attribute ownership.** Generated lexers keep modifiers,
   annotations and directives as trivia outside item nodes. Wave 1 widens
   fact ranges/signatures over same-line modifier keywords (for example C
   `typedef unsigned long`, C# `public sealed`, Java `public final`, C++
   `const` trailing qualifier is retained in signature), but the Core tree
   item node still excludes leading trivia modifiers/attributes. Fact ranges
   and tree node ranges therefore differ; a future representation decision
   could move modifiers into item ownership or expose a separate modifier span.
3. **Vue/Svelte declaration ownership.** Document nodes do not synthesize an
   embedded script AST; lowering delegates to the JS/TS Core frontend and
   remaps spans. This preserves script-language ownership and avoids duplicating
   JS/TS declaration logic, at the cost of parsing the script payload again
   when a caller separately materializes `engine::mixed` regions or uses
   `diagnostics_only` summary paths. Consolidation candidate: reuse mixed/
   document embedded parse results once rather than duplicate script parse.
4. **Runtime build-feature boundary.** All-11 Core runtime is enabled only
   under `grammar-dev`; default `application` maintains JS/TS/Python Core plus
   legacy outline for eight languages. This avoids silently changing default
   product-facing backend/declaration behavior before formal qualification and
   exposes the remaining promotion gap explicitly.
5. **Diagnostics-only summary lowering.** `ApplicationRuntime::diagnostics_only`
   with declaration-lowering collection does not produce a shared artifact for
   a TypeScript generic function fixture (`export async function run<T extends
   { id: string }>...`) although full-tree lowering/Core runtime pass; summary
   item parse/lowering fallback needs a focused fix in a later batch. Normal
   Core runtime retains trees and is verified for all 11.
6. **Capability metadata remains coarse.** All 11 specs still advertise the
   same boolean `Capabilities`; Wave 1 facts/runtime/runtime-mode availability
   is verified by tests and build configuration, not derivable from the spec
   flags alone.

## 5. Remaining gaps

- Rust struct fields and enum variants are not declaration facts (Rust grammar
  groups field/variant bodies as flattened tokens).
- C/C++/Java/C# enum members and C/C++ preprocessor declarations are not
  declarations; C/C++/Java/C# type names are not schema `name` node fields
  (facts are lowerer-owned).
- Python class attributes / module variable bindings are not Core declaration
  facts (existing Python lowerer covers function/class declarations only).
- JS/TS lowering covers top-level declarations/class members, not nested local
  function/class declarations inside bodies.
- Vue/Svelte template/style do not contribute declarations; only script blocks
  do (style remains an unsupported language region).
- Diagnostics-only summary lowering gap for TypeScript generic functions.
- Formal PRODUCT L1–L4 qualification remains **NOT MEASURED/unqualified**; no
  frozen independent corpus/oracle/denominator was added. M32 OPEN; M30/M31
  historical verdicts unchanged.
- No performance/resource optimization was attempted in Wave 1; lowering adds
  bounded work (and Vue/Svelte script parse) whose costs need measurement
  before resource-gate claims.

## 6. Verification

- `tests/wave1_l2_conformance.rs`: 10 passed (exact expected inventories and
  exact span/signature checks for all 11 primary frontends).
- `tests/wave1_core_runtime.rs`: 1 passed (Core runtime backend, fact parity,
  query and edit updates for all 11).
- Grammar-dev frontend/qualification targeted suites (real-world,
  generated_frontend, m7, m9, m11, go_generated_frontend, m13b_pressure,
  language_grammar_expansion, generated_declaration_lowering, wave1_l2,
  core_fixture_qualification, m5_qualification, package_validation,
  core_grammar_contextual_terminals): all passed (1 ignored manual benchmark).
- Application suites under `application,grammar-dev` (all 16 application_*
  integration targets, including runtime/workspace/relationships/live checks/
  research regressions): 120 passed, 0 failed.
- Release `core_grammar_qualification`: 7/7 passed after regenerated tables.
- Clippy `-D warnings` across feature matrix and architecture rules passed.
- Canonical `tools/check.sh` (updated to include the grammar-dev frontend and
  application+grammar-dev Core runtime suites): **exit 0** on final source
  (`.cache/wave1/tools-check.log` sha256
  `f3777b8893bb9b0b80a33a60c6a22b528475cf8b29b44a54d7742de8e1630f8b`);
  Wave 0 harness rerun under `application,grammar-dev`:
  `.cache/wave1/matrix-application-grammar-dev.md` sha256
  `5c7cfb7368440e3c48b81a03d237510055c77514314ab657fc72b8802658e29e`.

## 7. Proposed next batch (evidence-driven, not implemented)

Wave 2 candidate: **close declaration-ownership gaps and consolidate embedded/
summary paths before deeper L3/L4 work.** Priorities from evidence:
1. Parsed member facts for Rust fields/enum variants and C/C++/Java/C# enum
   members; Python class attributes/module bindings; decide whether schema
   `name` field nodes for C/C++/Java/C# are required for query parity or
   language-owned lowering is the accepted contract.
2. Reuse embedded script parse results between document declarations and
   `engine::mixed`/diagnostics summary paths; fix diagnostics-only summary
   lowering for TypeScript generic functions.
3. Keep deep optimization/L3/L4 semantics gated on this uniform L2 contract;
   no product-gate/milestone change without owner direction and formal
   qualification evidence.
