# code-outline

A source-range-based parser for code indexing outlines. It is the single
production parser for code extraction in `zg-engine`; the crate remains
independent of `zg-engine` and has only `memchr` and `unicode-ident` as normal
dependencies.

## Current state

All supported language frontends are implemented behind
`parse_outline(source, Language)`. The public API has no unsupported-language
fallback and no Tree-sitter dependency. `zg-engine` consumes the outline through
a thin adapter that owns legacy signature/documentation normalization, scope
naming, C# namespace spans, and entity range narrowing for multi-declarator
fields.

- **Rust**: modules, impls, traits, structs/unions, enums, functions, values
  (including `static mut`), aliases, outer attributes, and preceding-comment
  documentation spans. `ParsedOutline::documentation_fragments` is a side table
  of raw `OuterComment`, decoded `DocAttribute` (raw/escaped/unicode), and
  `InnerDoc` fragments with declaration owners (`None` = crate root). The
  `zg-engine` adapter decodes those fragments and attaches inner documentation
  to its owner; when a file has no separate module entity, crate-level inner
  docs are attached to the first top-level declaration. Contextual keywords
  elsewhere in expressions are not declarations; const/static initializers with
  angle tokens or balanced blocks stay bounded.
- **C**: functions, struct/union/enum aggregates and members, typedefs/aliases,
  declarators (including function-pointer typedefs), variables, and preceding
  comments as documentation spans. Postfix attributes after aggregate bodies are
  skipped instead of becoming bogus aliases.
- **C++**: namespaces, class/struct/union/enum declarations, templates and
  function template specializations (base name), common
  functions/constructors/destructors/operators/conversions, aliases/typedefs,
  linkage blocks, and preceding comments as documentation spans. It does not
  index plain fields or variables; macro prefixes are not expanded. All
  preprocessor branches are parsed without conditional evaluation, matching the
  legacy preprocessor policy; branch-split braces can surface at EOF as
  recoverable `UnclosedDelimiter` diagnostics rather than being silently hidden.
- **C#**: namespaces, types/records/interfaces/enums/delegates,
  constructors/operators/methods, properties/fields/events, indexers, and local
  functions inside method/constructor bodies (including tuple returns and
  top-level local functions). Preprocessor branches are parsed without
  evaluation. On the pinned Ricons snapshot (10,047 files / 53,236,101 bytes) it
  emits 160,315 declarations with zero diagnostics.
- **Go**: functions, methods with receivers, struct/interface type specs and
  fields, embedded interface entries, aliases, and preceding-comment
  documentation.
- **Java**: classes/interfaces/records/enums/annotations, constructors, methods,
  fields/constants, and preceding-comment documentation.
- **JavaScript/TypeScript/TSX**: exports, classes and members (field/method/accessor
  arrows, generic/async values, object-literal return types), functions,
  interfaces/type aliases/enums/namespaces/modules (`declare global` is
  transparent), templates, regex literals, and opaque JSX boundaries. JSX text,
  elements, and expression containers are skipped as one literal token;
  function/block-local declarations inside JSX callbacks are not indexed under
  the outline contract's opaque function-body policy.
- **Python**: indentation-driven classes/functions, decorators, nested
  definitions, annotations/signatures, and docstrings.
- **Vue/Svelte**: finds `<script>` blocks, parses them with the JS/TS
  frontend, and translates declaration/diagnostic ranges and scope IDs back to
  the original file. Template markup is not parsed for declarations.

Accepted limitations after Phase 8 qualification: C/C++ macro expansion,
complete template/declarator grammar, and compound namespace/out-of-line
qualified member scope aggregation; C/C++ branches are not conditionally
evaluated; Java anonymous-class and enum-constant bodies are not indexed; JS/TS
function-body locals are intentionally opaque (legacy indexed some of them);
top-level destructuring binding names in `const`/`let`/`var` patterns are
indexed (JSX expression interiors are opaque); `module.exports = ...` is represented as a
module named `exports` for CommonJS heuristic compatibility; quoted ambient
module scope paths and quoted/computed interface members are not normalized to
the TypeScript compiler spelling; Rust crate-level inner docs are attached to
the first top-level declaration when there is no module entity; Go defined
types are represented with `Alias` and embedded qualified interface type names
use the last segment; C anonymous typedef aggregate declarations have a raw
placeholder range without the alias in the signature (adapter skips the
placeholder); Vue/Svelte templates are not indexed. The `zg-engine` adapter narrows multi-declarator C/C#/Java/Go
ranges per declarator, skips C typedef aggregate placeholders shadowed by their
alias, and keeps legacy C# namespace handling. Full lossless CST output was
deferred in Phase 6; indexing uses outline mode only.

## Frozen-corpus structural audit

The Phase 3 frozen corpora under
`~/.cache/zvec-grep/code-parser-20261215/corpora/phase3-v1/` plus `zed-rust`
were audited with the internal frontend alone. Each run checks
UTF-8/range/scope/fragment-owner invariants and panics; elapsed times are
informational only, not performance qualification.

| corpus | language | files | bytes | declarations | diagnostics | invariant violations |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| linux-c | C | 27,007 | 910,947,940 | 1,278,627 | 20 | 0 |
| chromium-cpp | C++ | 7,890 | 64,243,597 | 132,169 | 12 | 0 |
| kibana-js-ts | JS/TS | 3,265 | 14,112,687 | 16,742 | 0 | 0 |
| vscode-js-ts | JS/TS/TSX | 15,326 | 248,694,661 | 372,259 | 0 | 0 |
| prometheus-go | Go | 719 | 13,537,104 | 20,719 | 0 | 0 |
| spring-java | Java | 3,512 | 18,834,383 | 46,287 | 0 | 0 |
| django-python | Python | 2,937 | 19,650,197 | 44,256 | 0 | 0 |
| element-plus-vue | Vue | 1,287 | 4,887,997 | 6,651 | 0 | 0 |
| svelte-svelte | Svelte | 9,364 | 5,964,975 | 13,758 | 0 | 0 |
| zed-rust | Rust | 1,771 | 61,759,355 | 74,621 | 0 | 0 |

These are the Phase 3 frozen audit receipts; Phase 6/7 fixes changed a few
declaration counts (final Phase 7 metrics: Linux 1,277,471; Chromium 132,169;
Java 46,424; total 2,170,158). Phase 8 added top-level JS/TS destructuring
bindings: element-plus-vue 7,469; svelte-svelte 14,738; kibana-js-ts 16,773;
vscode-js-ts 372,371 declarations on the same selected files. The 20 Linux-C and 12 Chromium-C++ diagnostics are `UnclosedDelimiter` at EOF
where parse-all preprocessor branches contain braces split across `#if`
branches; they are structural diagnostics, not invariant failures or panics.
Raw JSON/TSV summaries are in
`~/.cache/zvec-grep/code-parser-20261215/verification/phase3-corpus-audit-final-v1/results/`.

## Verification, integration, and performance

- 98 crate tests pass; strict Clippy (`-D warnings`), package formatting, and
  `deslop-please code-outline` pass. The normal dependency tree is only `memchr`
  and `unicode-ident`. Phase 7 fuzzing (1.5M deterministic cases across 3 seeds)
  found and fixed Rust block-comment EOF bounds and Go malformed grouped
  type/var/const non-progress loops, with regression tests; final fuzz has
  0 panics/invariant/parse errors. Phase 7 also fixed two quadratic scans
  (Rust UTF-8 identifier validation, C/C++ doc predecessor search) and Java
  record/field recovery bugs; Phase 8 fixed JS/TS destructuring and a non-null
  assertion line-continuation swallow; see the Phase 7/8 reports under
  `~/.cache/zvec-grep/code-parser-20261215/phase7-20261216/`.
- A 13-corpus legacy golden differential gate from Phase 3 is under
  `~/.cache/zvec-grep/code-parser-20261215/verification/golden-diff-v1/`. Phase 4
  then compared the integrated `zg-engine` extraction output against the legacy
  golden outputs across the same 13 corpora; the report is
  `~/.cache/zvec-grep/code-parser-20261215/verification/phase4-golden-integrated-v1/REPORT.md`.
  Rust has 0 old-only entities with exact matched ranges; C# has 0 old-only and
  0 non-fallback new-only; Python has 0 old-only. Residuals remain classified by
  language as legacy fallback/over-indexing, raw-span representation, or accepted
  limitations.
- Phase 4 production dependencies no longer include Tree-sitter. The only
  remaining Tree-sitter dependency is a test-only dev-dependency for the
  unrelated RAG-candidate research fixture under
  `zg-engine/src/extraction/tests/rag_candidate/`.
- Phase 7 receipts are under
  `~/.cache/zvec-grep/code-parser-20261215/phase7-20261216/`: paired all-13
  extraction (1,418.3 MB / 83,302 files) improved wall **232.63 s -> 17.70 s
  (13.14x)**, parser sum 157.57 s -> 5.33 s (29.6x), legacy fallbacks
  13,497 -> 0, and peak sampled PSS was lower on all 13 corpora. The
  13-corpus parser-only harness runs at ~181 MB/s aggregate (3-repeat receipt);
  Linux-C 0.91 GB scales 1.81 s -> 0.30 s at 16 threads (6.11x). C/C++ Clang
  reference was not a valid full-grammar oracle with stripped includes, and
  JS/TS destructuring was closed in Phase 8 (element-plus-vue recall 87.20% ->
  97.95%, svelte 93.02% -> 99.65%); residual misses are parent-scoped
  function-body/quoted members and ambient module spellings.
- Phase 5 receipts are under
  `~/.cache/zvec-grep/code-parser-20261215/measurements/phase5-20261216/`.
  Paired full-corpus extraction improved wall throughput 17.2x (Ricons C#),
  9.3x (zed Rust), and 15.3x (Chromium C++), with smaller peak sampled PSS on all
  three; standalone parser-only throughput was 214-333 MB/s. A paired
  mixed-language indexing E2E improved wall time 6.77s -> 4.89s (1.38x) while
  indexing more entities; see the plan and Phase 5 report for host-state
  caveats and the noisy full-Ricons stress run.
- The crate emits byte ranges and scope IDs; it does not build a syntax tree or
  own source text. It is not published to crates.io; `cargo publish --dry-run`
  and standalone-consumer packaging checks are recorded in the Phase 6 section
  of the plan.

## Unified JS/TS frontend pilot (2026-12-16)

The crate now has one feature-gated package layout and a single canonical
JS/TS lexical engine under `src/frontends/js_ts/lex/`:

- default feature `outline`: streaming rich outline parsing (no token vector,
  canonical streaming adapter);
- feature `analysis`: deep fact engine and unified profile facade; legacy
  tokenizers remain test-only conformance oracles;
- outline and deep grammars live under the JS/TS language frontend and share
  lexical semantics plus grammar predicates in `src/grammar.rs`.

The pilot preserved exact outline output on 18,591 VSCode/Kibana files and exact
deep facts/diagnostics on 9,631 JS/TS files (only private-identifier token
counts changed), passed 10k malformed-input fuzz cases, and kept outline
throughput within noise of baseline while eliminating the legacy duplicate
lexer. Full single-grammar parser unification was deferred because the measured
rich-contract and streaming-token gap requires a large rewrite; see
`docs/PILOT-UNIFY-JS-20261216.md` for receipts, measurements, and the staged
next step.
