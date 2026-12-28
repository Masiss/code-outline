# M32 Gate F — Core Consolidation Audit (2026-12-26)

**Status:** **IN PROGRESS / OPEN** — implementation audit checkpoint, not a Gate F PASS.
Scope frozen by `docs/M32-SCOPE.md` §1 Gate F. This is a dated record; canonical
guidance remains in `ARCHITECTURE.md` / `AGENTS.md`.

## 1. Registry and implementation families

Registry (`src/engine/registry.rs`) exposes 13 entries for 11 product languages:
JavaScript has legacy `javascript` plus grammar-dev `javascript-generated`;
Python has legacy `python` plus grammar-dev `python-generated`; the other
languages have one entry (TypeScript uses the legacy JS/TS parser with the TS
scanner; Vue/Svelte use the shared component frontend with embedded JS/TS).

| Language / entry | Full-syntax implementation | Shared ownership / boundaries |
|---|---|---|
| C (`c-generated`) | Generated LALR entry + C lexer/frontend; shared generated document and item paths | `frontends/c`, `frontends/shared/{simple_generated,decl_scan,decl_common}`, `document/generated` |
| C++ (`cpp-generated`) | Generated LALR entry + C++ lexer/frontend; shared generated document and item paths | `frontends/cpp`, same shared generated machinery |
| C# (`csharp-generated`) | Generated LALR entry + C# lexer/frontend | `frontends/csharp`, generated document/item adapters |
| Go (`go-generated`) | Generated LALR entry + Go lexer/frontend; item boundary scanner | `frontends/go`, shared generated document/item adapters |
| Java (`java-generated`) | Generated LALR entry + Java lexer/frontend | `frontends/java`, generated document/item adapters |
| JavaScript (`javascript`, `javascript-generated`) | Legacy procedural parser on the shared JS/TS scanner; optional generated LALR frontend under `grammar-dev` | `frontends/javascript/{lexer,core,parser,generated}`, `frontends/shared`, shared JS scanner `engine/js_lex` |
| TypeScript (`typescript`) | Same procedural JS parser with `TsLexer` token surface; no generated TypeScript grammar | `frontends/javascript` parser + `types.rs`, `parser/{primary,expr,decl,declare,arrow,stmt}` |
| Python (`python`, `python-generated`) | Legacy procedural parser; optional generated LALR frontend with nested f-string/template expansion | `frontends/python/{parser,generated}`, shared generated document/item adapters |
| Rust (`rust-generated`) | Generated LALR entry + Rust lexer/frontend | `frontends/rust`, shared generated document/item adapters |
| Vue / Svelte (`vue`, `svelte`) | Shared component lexer/document item parser + shared template markup parser; embedded JS/TS routed through `engine/mixed` | `frontends/component/{lexer,parser,template,mod}`, `frontends/vue`, `frontends/svelte` |

## 2. Consolidation applied during M31/M32 work

- Shared mixed-language template markup: `frontends/component/template.rs` is used
  by both Vue and Svelte, produces lossless nested component elements and
  diagnostics, and removes the previous opaque template node path.
- Shared component lexer bounds fix: malformed trailing `<` no longer indexes
  past the source; component malformed corpus is now lossless/schema 60/60.
- Shared generated-document validation hook: `GeneratedDocumentLanguage::
  validation_diagnostics` is default-empty in `document/generated.rs`; Go adds
  a contextual trailing-operator check so malformed Go is reported Recovered
  rather than silently Complete, without duplicating the whole document driver.
- Shared cursor capability: `TokenCursor::consume_clearing_opaque_kind` lets the
  legacy JS parser accept template surface tokens while retaining the canonical
  cursor/trivia/accounting contract.
- Procedure/type/arrow/declare responsibilities were split into `types.rs` and
  `parser/{arrow,declare}.rs` to keep JS/TS modules inside architecture size
  limits without copying cursor or schema machinery.
- JS grammar-dev coverage: generated JS grammar/package and JS terminal map were
  extended for modern operators, control flow, declarations, classes, and
  templates; grammar qualification corpus was expanded to cover every reachable
  production and mapped scanner terminal.

## 3. Residual duplication / debt (must be resolved or explicitly owned before PASS)

1. **Go grammar precision**: the current `go_subset.gr` uses permissive token-group
   atom rules. It achieves 108/108 valid coverage, but accepts too much malformed
   structure; the added validation hook is only a targeted diagnostic guard. A
   precise Go error/recovery grammar is required for Gate B error-recovery parity
   and Gate F close.
2. **JavaScript/TypeScript dual stacks**: legacy `javascript`/`typescript` and
   generated `javascript-generated` are intentionally separate (default vs
   grammar-dev research) but duplicate JS grammar surface and template handling.
   TypeScript has no generated grammar; legacy types are surface-typed tokens.
   Keep separate until a single production representation decision; document
   parity differences (legacy template is one supported surface token, generated
   parses interpolation pieces).
3. **Python dual stacks**: legacy and generated Python remain separate parsers with
   different indentation/f-string implementations; both pass 108/108 valid and
   incremental equivalence, but shared recovery policy is still duplicated.
4. **Component style embedding**: Vue/Svelte template markup is parsed, while
   embedded style bodies remain explicit unqualified region descriptors; embedded
   scripts route through JS/TS. Mixed-language Gate B metrics are measured, but
   style grammar qualification is not claimed.
5. **Generated table ownership**: all generated frontends share
   `src/engine/grammar/generated_tables.rs` (exempt from size limit, checked for
   freshness). Regenerating one grammar currently rewrites all packages; package
   hygiene/digest checks are covered by `core_grammar_qualification`.
6. **Canonical LR(1) test cost**: the debug canonical LR(1) build for the expanded
   JS grammar is much slower than LALR generation; one isolated run was stopped
   after 10 minutes before the final rerun. This is test/tooling cost, not a
   product representation change, and must be accounted for in Gate G timing.

## 4. Evidence checkpoint

- Gate B current valid/malformed/incremental summary:
  `.cache/m32/receipts/gate-b-all3.json` (all 13 entries valid lossless/schema
  100%; all 11 languages ≥99% complete without opaque; incremental 100%).
- Component/mixed qualifiers: `tests/m11_frontend_qualification.rs` (5 pass),
  `tests/core_language_regressions.rs` (4 pass), `tests/m5_qualification.rs`
  (5 pass after Go malformed guard).
- Architecture/size guardrail: `tests/architecture_rules.rs` (5 pass);
  default suite `cargo test` passes; featureless `cargo check
  --no-default-features` passes.

**Gate F verdict:** NOT PASS / OPEN. The audit and shared-hook cleanup are
recorded, but the residual items above (especially precise Go recovery and dual
legacy/generated ownership) require evidence and consolidation decisions.
## 5. Late Gate G/F findings (2026-12-26 after full serial grammar-dev run)

- **Go structured node contract regression (OPEN):** the Gate B Go coverage
  rewrite uses permissive token-group rules (`group_tokens`/`line_tokens`) to
  accept the frozen 108-file corpus (108/108 Complete, lossless/schema 108/108,
  incremental 108/108). Full serial grammar-dev qualification exposed that the
  same rewrite does not emit structured Go syntax nodes required by
  `real_world_frontend_coverage`: `import_spec` (expected 1, got 0), `type_spec`
  (expected 5, got 0), `struct_type`, `interface_type`, `composite_literal`,
  `for_statement`, `switch_statement`, and spec nodes. Two tests fail across
  fixtures `go_supported.go` and `go_function_types.go`. A restored structured
  Go grammar was explored with grouped parameters/result modes and generic
  composites, passing the fixture structure tests but dropping Gate B Go coverage
  to 42/108 Complete (2 ambiguous, 12 GLR branch-cap, 52 Recovered); it was not
  kept because Gate B valid coverage is mandatory. Precise structured Go grammar
  with token-group fallback remains the main Gate F blocker.
- **Fused dispatch for expanded grammars (FIXED):** removing the global
  `production_count <= 255` guard and checking only the individual fused
  production IDs restored fused semantic dispatch for the 360-production JS
  grammar; `core_grammar_coretree_frontend` 9/9 passes. Canonical LR(1) model
  table now has 6,147 states, above the compact 12-bit state capacity (4,096),
  so the model test asserts exact reference fallback when unsupported instead of
  claiming fused support; LALR production tables remain supported (max 736 states).
- **Go fast/item validation parity (FIXED):** Go item-path FullSyntax now applies
  the same validation diagnostics/recovered stamping as the document fast path;
  `go_generated_frontend` 6/6 passes.
- **Package reserved-id test fixture update:** JS package extra-node IDs shifted;
  test now mutates `extra-node 62` to reserved id 0; `package_validation` 5/5
  passes.


## 6. Wave 4–5 consolidation update (2026-12-28)

- Shared recovery machinery consolidated under `frontends/shared`:
  `recovery_tokens.rs` owns unmatched synthetic-closing-token completion;
  `simple_recovery.rs` owns structural block salvage, synthetic close retry,
  member-wrapper recovery and mapping-safe fallbacks for C/C++/C#/Java/Rust;
  `simple_scan.rs` owns shared brace/semicolon item scanning; and
  `document/generated_validation.rs` owns all-trivia validation recovery.
  Go/JS generated frontends reuse `recovery_tokens`; Python generated uses a
  language-owned indentation-aware salvage module (`python/generated/recovery.rs`).
- Legacy JS/TS full-syntax arrow/method/function-expression bodies now parse
  structurally through `javascript/parser/body.rs` with a scratch event buffer,
  while summary/projected plans retain the compact raw-block optimization. This
  removes the nested-declaration query blind spot for legacy JS/TS without
  changing projection behavior.
- Out-of-tree registration/validation evidence added in
  `tests/runtime_generality_second_language.rs`: an independent external
  `TinyFrontend` registers in `FrontendRegistry`, participates in directory
  lookup and shared-driver parsing, duplicate ids are rejected, an external
  invalid spec is rejected while existing entries remain intact, and builtins
  are not mutated by a separate registry instance. Generated-package codegen
  artifacts remain crate-internal (`build_package_artifacts` is
  `pub(crate)`), and no runtime package loader/distribution format exists yet.
- Residual Gate F blockers unchanged in substance: precise structured Go
  grammar/error recovery (improved envelopes do not replace precise grammar),
  dual legacy/generated JS/TS/Python ownership, unqualified component style
  embedding, generated-table package monolith/test cost, and out-of-tree
  generated package distribution/validation API. The latter requires an owner
  decision on package format/loading/version contract and cannot be invented
  locally without changing the product packaging scope. Gate F remains
  **OPEN / NOT PASS**.
