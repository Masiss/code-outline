# Parser and grammar plan

## Objective

Deliver the PRODUCT L1 parser and language outcomes across the current 11
languages, preserving the ARCHITECTURE lossless, recovery, schema and
incremental-equivalence contracts.

## Current state

**Implemented broadly; formal recovery qualification remains open.** Source
contains procedural JavaScript/TypeScript/Python frontends and opt-in
`grammar-dev` frontends for the wider portfolio. M32 Gate B records ≥99% valid
corpus coverage for all 11 languages, with lossless, schema and incremental
checks passing for the frozen development corpus. These results do not close
Gate B: the Wave 8 measurement contract is approved, but recovery has residual
per-file cases and the evaluator/independent label readiness is incomplete.
Core now exposes `CoreTree::changed_ranges` in updated-tree byte coordinates;
the incremental probe compares token inventory and changed ranges as separate
dimensions. These implementation checks do not consume or qualify the formal
reserve.
See [M32 Gate B](../M32-GATE-MATRIX.md),
[Wave 5 recovery record](../research/WAVE5-RECOVERY-CLOSURE-20261228.md) and
[Wave 8 contract](../research/WAVE8-QUALIFICATION-CONTRACT-20261228.md).

## Remaining work

| Work item | State | Evidence / completion condition |
|---|---|---|
| Recovery evaluator and independent labels | Synthetic self-test passes; formal-runtime pin preflight remains blocked | Self-tests cover one-to-one kind/name/span/owner matching, the intact-actual precision denominator, fail-closed receipt joins, local Rust oracle behavior and symlink-wrapper invocation. Oracle adapters verify pinned executable and file hashes before invocation; a missing Node session path resolves only to the matching v26.8.2 binary. Python/JS/TS/Java/Vue/Svelte valid-invalid smoke pairs pass. Formal pin preflight still exposes current clang, dotnet, rustc/rustfmt hash drift and missing pinned C# compiler/reference files. No reserve materialization or run is allowed from this state. |
| Recovery and coverage residuals | Open | Resolve or retain explicit per-file failures under the frozen denominator; preserve lossless/schema status and later declaration reachability. |
| C/C++ alternate preprocessor branch declarations | C branches and C++ alternate payload retention implemented; conditional C++ headers sharing one function body are modeled | C/C++ retain alternate payloads in the lossless declaration stream; active-branch semantics remain unsupported. The C++ subset grammar now models mutually exclusive headers sharing one body as nested branch `function_definition` nodes with `group_tokens` GLR deferral, and lowering emits one declaration fact per alternate header without synthesizing braces or duplicating source. C++ conflict forks are processed shift-first so dead recursive-header branches resolve before pending branches accumulate across large namespace items, and `if`/`for`/`while`/`switch`/`catch` are keyword terminals excluded from function headers; the regenerated table removes the exposed large-file `max_glr_branches` rollbacks. The frozen generated C++ corpus passes all 12 files in canonical gate `r5`. Exposed B development L2 seed recall from the prior probe is C 150/150 positive and negative; C++ remains 144/150 and 149/150. Labels are unreviewed seeds and `formal_status` remains `NOT_MEASURED`. See [branch ADR](../adr/ADR-20270101-c-conditional-branch-declarations.md), [C++ shared-body ADR](../adr/ADR-20270101-cpp-conditional-function-bodies.md), and the [prior Gate C development receipt](../../.cache/qualification/core-0.1-dev/20270101-0737-for-header-variables/gate-c-evaluation.json), SHA-256 `04976acce052ee406399622a88275cfc6f3c447785094af83f804b5686efe8ff`. |
| Cross-frontend structural coverage | Partial; TypeScript inline object type members, accessor methods and top-level block declarations now have structural facts | `type` aliases, variable annotations and function parameter/return annotations with inline object types materialize typed member nodes, including nested members. Interface bodies use the same structured member parser and recursive `node_stream` lowering. Object-literal methods and accessors use `method_definition` name fields; top-level control-block variables lower with byte ranges, and `for` initializer declarations are structural and incremental/fresh tested. Vue embedded-script facts use the same path. Unsupported or opaque regions remain explicit and do not count as complete required coverage. |
| Incremental/fresh correctness | Localized recovered reconstruction and lexer/component recovery hardening implemented; final integrated qualification remains open | JavaScript/TypeScript, Python and Vue/Svelte component frontends own localized region diagnostics; the localized driver absorbs contiguous dirty boundary items so cross-item lookahead diagnostics are regenerated and clean prefix/suffix items remain reusable, falling back to conservative parsing if anything straddles a boundary. JavaScript lexer state encodes whether the preceding byte is `@` for repeated-at-sign diagnostics, and component incremental lex checkpoints include marker/close-tag lookahead. Component template validation emits an unexpected-token diagnostic and advances on stray tag slashes instead of stalling. Incremental lexer convergence recognizes matching EOF state when no tail remains. When the old lex document is still available and all raw tokens have positive width, localized reconstruction maps root-child byte boundaries to raw token indices instead of tree leaf counts, which preserves localization for component templates whose syntax tree subdivides raw template-content tokens; the leaf-count path remains for in-place lexing and zero-width raw tokens. Generated JavaScript and Python frontends now also opt into region-owned localization diagnostics. When a recovered edit makes one item re-parse across the old region end, the localized driver retries through end of document and keeps prefix reuse; subdivided trees (component templates, JSX/TSX) retain out-of-place lexing so raw-token boundary mapping stays available. JavaScript/TypeScript declare that their validation findings are regenerated by region-local lex/item diagnostics, so edits carrying repeated-at-sign validation findings can stay localized, with parser state reset when force-fresh applies. Recovered Python trees that preserve raw zero-width layout tokens while adding synthetic zero-width leaves retain the old lex document and align root-child boundaries by walking tree leaves against raw tokens. JavaScript/TypeScript may trim leading reused items until a prefix boundary is non-dirty and reuse-boundary safe while preserving region-owned diagnostics; clean component items are also valid prefix reuse boundaries while recovered/error items remain unsafe. Region-external lexer recovery diagnostics are accepted into localized results only when they exactly match carried old diagnostics shifted with the edit; other outside diagnostics still fall back conservatively. Generated frontends synthesize whole-document validation findings during localized reconstruction: items containing validation findings skip structural rewriting, wrapper nodes flatten to the canonical document shape only for validation-synthesizing generated frontends, and region-external validation findings must match carried shifted diagnostics. Custom per-item frontends retain their canonical top-item root wrapper; the non-canonical `core_grammar_coretree_stress` suite (8 tests, including language-neutral recovery/reuse and real-JS incremental reuse) passes on `8a1ff46`. Randomized and focused tests cover recovered/clean edit parity, lexer parity, validation findings and in-place/out-of-place checkpoint parity under canonical gate `r26`. The parser and grammar plans still require 100% parity under the frozen contract. See [recovered-region ADR](../adr/ADR-20270101-recovered-region-diagnostic-ownership.md). |
| Default versus `grammar-dev` frontend parity | Partial | Keep independently owned legacy/generated behavior explicit; do not infer parity from shared interfaces or aggregate corpus totals. |

Generated frontends remain bounded syntax subsets, not full compiler ASTs or
Tree-sitter parity claims. Vue/Svelte template markup is structured, while some
style dialects remain explicit region descriptors and are not qualified as
structured style syntax. Unparsed headers/expressions can remain lossless token
groups. These boundaries must be scored per required construct and region, not
hidden by overall language coverage.

The audit found earlier known-gap bullets for Python parenthesized context
managers and JS/TS tagged templates are stale: current source and regression
tests contain support for those cases. This establishes those fixtures, not
complete syntax-family support. See [Python statement parsing](../../src/engine/frontends/python/parser/stmt.rs),
[JS expression parsing](../../src/engine/frontends/javascript/parser/expr.rs)
and [core language regressions](../../tests/core_language_regressions.rs).
Track remaining language gaps from current source and evidence rather than
copying old lists.

## Dependencies

Formal Gate B tooling must match the approved frozen contract before reserve use.
Shared
frontend changes depend on the concrete grammar, lexer or recovery cause; no
fixed implementation algorithm is prescribed by this plan.

## Completion evidence

Use frozen corpora, independent labels/oracles and the qualification process in
[AGENTS.md](../../AGENTS.md). Record source identity, corpus, per-language
results, receipt path and SHA-256 in the qualification record. The focused
current-source development checks for parser, generated frontends, L2 facts,
exposed Gate C and architecture are in
[`focused-checks.json`](../../.cache/qualification/core-0.1-dev/20270101-0737-for-header-variables/focused-checks.json),
SHA-256 `d4b92cc796888871963b9bc74a15a7f0314ec9d797eee9ff1c7e07d72aa10e62`.
This receipt is development evidence and is not a formal PASS.
