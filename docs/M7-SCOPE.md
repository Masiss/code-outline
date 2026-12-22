# M7 — Frontend Scaling First Checkpoint (3 → 6): frozen scope and gates

Status: frozen 2026-12-22 before M7 implementation. This document is the M7
acceptance contract; results are recorded separately in `QUALIFICATION.md`,
`EVIDENCE.md`, `EXPERIMENTS.md`, and `ROADMAP.md`. Do not redefine criteria or
corpora after observing candidate results. The hard portfolio cap remains 11
languages; M7 stops at the six-language checkpoint and does not open M8.

## Baseline and portfolio audit (frozen)

- Git baseline: `ce838782992acf284071e4e93a11e59d67e75c36` on `main`; M6 is
  COMPLETE within the frozen bounded coverage/reuse scope (tag
  `m6-coverage-reuse-qualified`); M5 remains IMPLEMENTATION READY, Gate C OPEN
  / NOT PASS, F2/F3 OPEN; production defaults remain `outline` only.
- Legacy outline provides 11 language parsers (`src/rust.rs`, `src/csharp/`,
  `src/frontends/js_ts/outline/` for JS/TS, `src/python/`, `src/go/`,
  `src/java/`, `src/c/`, `src/cpp/`, and `src/component/` for Vue/Svelte) with
  specialized legacy lexers under `src/lexer/`. These are source-range outline
  capabilities, not engine full-syntax qualification.
- Engine full-syntax frontends registered at baseline: JavaScript, Python
  (procedural), TypeScript (shared JS/TS engine scanner/parser with its own
  TypeScript spec), and grammar-dev generated JS/Python/Go. Analysis support is
  concentrated on JS/TS deep facts and Python; no M7 analysis expansion.
- Missing at baseline: engine-qualified Rust and C# (legacy outline only) and
  generated TypeScript (existing procedural TypeScript shares JS parser
  machinery instead of duplicating it). M7 adds Rust and C# to the framework
  and qualifies TypeScript through the shared JS/TS engine path.

## Frozen corpora and independent oracles

- **Existing practical coverage corpus:** the unchanged frozen M6 60-file
  corpus (`tests/fixtures/m6/corpus/SHA256SUMS`; 20 each JS/Python/Go). WP6
  final baseline is 11/60 FullSyntax Complete (JS 8, Python 1, Go 2), with all
  120 full/outline observations lossless/schema/range-valid.
- **M7 real-world corpus:** `tests/fixtures/m7/corpus/{rust,csharp,typescript}`
  with provenance in `corpus/SOURCES.md`, license copies under
  `corpus/LICENSES/`, and hashes in `tests/fixtures/m7/SHA256SUMS`: 12 pinned
  Rust crate sources, 4 pinned C# NuGet sources, and 12 pinned TypeScript
  declaration sources. Selection was frozen from locally installed pinned
  packages before any M7 candidate implementation or parser run.
- **M7 conformance fixtures:** one representative complex fixture per new
  language in `tests/fixtures/m7/conformance/{rust,csharp,typescript}`:
  Rust generics/lifetimes/traits/impl/async/enum/mod/pattern matching;
  C# attributes/generics/constraints/properties/indexers/async/records/enums/
  interfaces; TypeScript generics/interfaces/type aliases/enums/abstract
  classes/implements/iterators/async/union types/templates.
- **Independent syntax oracles:** Rust via
  `rustfmt --edition 2024 --config skip_children=true --emit stdout <file>`
  exit 0; C# via local .NET SDK Roslyn `CSharpSyntaxTree.ParseText` with
  `LanguageVersion.Preview` zero diagnostics; TypeScript via local TypeScript
  compiler API `ts.createSourceFile` parse diagnostics zero. All frozen
  real-world and conformance inputs passed these syntax oracles at freeze time
  (receipts `.cache/m7/oracle/`). Oracles establish input syntax validity, not
  parser-tree equivalence.

## Frozen gates

1. **Framework qualification (Rust, C#, TypeScript):** each language has a
   registered engine `Frontend` with a validated language spec and deterministic
   behavior; supports FullSyntax, Surface and Outline; every observation is
   exact-lossless, schema-valid, range-valid on UTF-8 boundaries, and
   deterministic across repeated parses. Conformance fixture: FullSyntax
   Complete with zero diagnostics. Real-world corpus: all observations
   lossless/schema/range-valid; FullSyntax Complete with zero diagnostics for
   at least 9/12 Rust files, 4/4 C# files, and 9/12 TypeScript files; no file
   Complete in the post-freeze baseline probe may regress. Remaining incomplete
   files must remain lossless with explicit diagnostics.
2. **Recovery, incrementality, queries:** per new frontend, malformed input is
   lossless with explicit diagnostics and a later declaration remains
   reachable; incremental edits match fresh parse structurally for all plans;
   structural queries capture language nodes/ranges. No opaque-region fallback
   is accepted for FullSyntax conformance fixtures.
3. **Existing practical coverage:** on the frozen M6 60-file corpus, move
   FullSyntax Complete from 11/60 to **>=14/60**, including at least one newly
   Complete file in **each** of JavaScript, Python, and Go, with no regression
   of any baseline-Complete file. All remaining incomplete files remain
   lossless/schema/range-valid with explicit diagnostics; all 120 observations
   keep invariants.
4. **Reuse gate:** TypeScript must reuse the JS/TS engine scanner/parser/spec
   core rather than duplicate JS language knowledge. Rust and C# must reuse
   shared generated-document/recovery/projection/session machinery; any new
   abstraction is allowed only where semantics genuinely match, with
   language-specific syntax kept explicit. Document what was reused and why.
5. **Scope/claims:** no full-language completeness, comprehensive Tree-sitter
   parity, production-default, M5 Gate C/F2/F3, or M8 claim/change. No
   performance optimization campaign or formal requalification is authorized;
   bottlenecks are recorded for M8. No feature expansion beyond the six
   checkpoint languages.

## Finite work-package budget and stop rule

One rolling backlog of at most five active candidates:
WP7.1 audit/corpus freeze (this document); WP7.2 practical JS/Python/Go
coverage; WP7.3 generated Rust; WP7.4 generated C#; WP7.5 TypeScript reuse and
integrated qualification. Each package gets one implementation pass and at
most one corrective iteration for a concrete correctness failure; full
verification runs at the checkpoint, not after every edit. Stop when the frozen
gates pass or this budget is exhausted, whichever comes first. If a frontend
blocks locally, continue with an independent authorized candidate. Record any
unmet gate explicitly; do not lower it or open a seventh language/M8.
