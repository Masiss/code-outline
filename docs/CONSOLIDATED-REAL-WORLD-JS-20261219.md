# Real-World JavaScript Coverage Expansion and Architecture Validation
(2026-12-19)

**Scope.** Continues the frozen transparent-tail/projection checkpoint in
`docs/CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md`. This iteration
prioritizes real-world JavaScript coverage, contextual statement/expression
boundaries, projection/session/recovery correctness, and uses the grammar
expansion to expose execution/tooling bottlenecks rather than only increasing
production/test counts. M2 and prior receipts remain baseline artifacts.

## 1. What was added (real-world JavaScript capability)

The generated `javascript-generated` subset (`grammars/js_subset.gr`,
production/codegen tables, generated token mapping, semantic binding and
projection boundary scanner) now accepts all of the following as `Complete`
with zero diagnostics and lossless Full/Surface/Outline trees:

- **Imports**: side-effect (`import "pkg";`), default, named specifiers with
  aliases, namespace (`import * as ns`), combined default+named, combined
  default+namespace, empty named list, and multiple specifiers.
- **Exports**: `export const/let/var`, `export function`, `export async
  function`, `export class`, `export default expr;`, named specifier lists
  including `as` aliases and empty lists, and `export * from "pkg";`.
- **Object literals**: empty, identifier/string/number keys, shorthand
  properties, `...spread` properties, multiple entries and trailing commas;
  arrays gain `...spread` and trailing commas.
- **Functions/classes in expressions**: anonymous function expressions,
  async function expressions, anonymous class expressions with optional
  `extends` and class members; async function declarations.
- **Async/await and arrows**: `await` unary expressions in async bodies;
  arrow functions with single identifier, empty/parenthesized and
  multi-parameter heads, expression or block bodies, and `async` variants.
- **For-of**: `for (const entry of items) statement`.
- **Generated scan/evaluation table**: 464 LALR states (baseline 257), 77
  terminals (69), 77 nonterminals (52), 246 productions (140), one
  precedence-resolved conflict, zero unresolved conflicts.

Added real-world fixture `tests/fixtures/real_world/javascript_modern.js`
exercises imports/exports, object spread, async/await, async arrows,
function expressions, class expressions, for-of, regex, and nested control
flow. Permanent tests (`tests/real_world_frontend_coverage.rs`) verify:

- Full `Complete`, zero diagnostics, lossless/schema-valid exact token
  inventory for the modern fixture.
- Semantic binding counts: 3 `IMPORT_STATEMENT`, 4 `EXPORT_STATEMENT`, 1
  `FUNCTION_EXPRESSION`, 1 `CLASS_EXPRESSION`, 2 `ARROW_FUNCTION`, 2
  `OBJECT`, 2 `SPREAD_ELEMENT`, 4 `PROPERTY`, 1 `FOR_STATEMENT`.
- Surface/Outline `Complete` lossless projections with exactly 4
  `OPAQUE_REGION` cuts (exported function/async function, class method,
  class-expression method), preserving imports/exports/object/expression
  nodes and reducing steps versus FullSyntax.
- Full and Outline incremental edits inside object properties, function
  expressions, imports, for-of heads, spreads and arrows match fresh parses
  byte/tree-for-tree with reused nodes and no fallback.
- Malformed modern prefix (`export const broken = ;`) recovers losslessly,
  reports explicit non-Complete status/diagnostics, and still parses the
  following `export function after()`.
- Existing `javascript_gap.js` remains explicitly lossless-but-not-Complete
  in FullSyntax because interpolated template tokens remain opaque; the
  tree-sitter differential still records it as a remaining capability gap.

### Deliberate boundaries / non-claims

- Contextual keywords `as`, `from`, `of`, `async`, `await`, `import`,
  `export` are reserved tokens in this generated subset; using them as
  property names/identifiers (e.g. `obj.from`) is not yet supported.
- Anonymous function/class expressions are supported; named function/class
  expressions share the declaration token sequence and are still rejected by
  the LALR grammar. Object methods, destructuring, optional chaining, nullish
  coalescing and interpolated template expressions remain explicit gaps.
- Template interpolation is still represented by one opaque `TEMPLATE` token
  and FullSyntax reports `Partial("opaque_unsupported_syntax")` (existing
  contract); Surface/Outline projection behavior is unchanged.

## 2. Correctness findings from grammar expansion

### 2.1 Boundary scanner bug exposed by named imports

Adding named imports immediately exposed an incremental item-boundary defect:
`generated/boundary.rs` treated a balanced `{...}` at top level as the end of
a simple statement when the next token was not `;`. For
`import { readFile as loadFile } from "node:fs";` the first item ended at the
closing import brace, leaving `from "node:fs";` as a separate malformed item.
Whole-document fast parsing was Complete, but every item-driven/session parse
opened as `Recovered` with 2 diagnostics (spans 0..31 and 32..47).

Fix: `import` statements scan to their explicit semicolon in the boundary
scanner (named import braces are followed by `from "..."`). After the fix,
modern fixture Full and Outline sessions open `Complete`, apply edits inside
objects/imports/for-of/function-expression/arrow constructs with 12 reused
nodes, match fresh trees, and report no fallback.

### 2.2 Grammar ambiguity and table/tooling footprint bottleneck

LALR parsing of statement-start block `{...}` versus object-literal
expression requires preventing object literals at statement starts; arrow
`=> {}` block versus expression had the same ambiguity. The chosen exact
grammar introduces a `stmt_*` expression tower for statement-start
expressions plus full-expression towers for RHS/arguments. This keeps zero
unresolved conflicts but has a measurable architecture cost:

| Metric | Prior JS subset | Expanded JS subset |
|---|---:|---:|
| LALR states | 257 | 464 |
| Terminals | 69 | 77 |
| Nonterminals | 52 | 77 |
| Productions | 140 | 246 |
| Dense table bytes | 125,228 | 287,300 |
| Compact table bytes | 34,160 | 62,492 |
| Codegen module bytes | 52,825 | 98,217 |

A precedence-flattened binary-expression experiment reduced states only
464→454 while creating 339 precedence-resolved conflicts; it was reverted
in favor of the explicit grammar with one resolved conflict. The real
bottleneck is context-sensitive `{` (block/object/arrow-block) and
statement-start expression shape, not operator precedence levels.

**Architecture priority for the next iteration:** introduce an explicit
contextual brace/lexer mode (or parser-state-aware terminal selection) so
statements can use one expression tower, eliminating ~200 transient states
and roughly halving generated table/codegen footprint while preserving
contextual correctness and session checkpoint suffix mapping.

## 3. Verification

- `tools/check.sh`: **PASS** (`verify_check_sh.log`,
  `verify_check_sh.exit=0`): rustfmt, architecture rules, Clippy
  default/analysis/grammar-dev with `-D warnings`, default/analysis tests,
  grammar qualification (7 passed, 115.73s), package-list hygiene.
- Full `cargo test --features grammar-dev -- --test-threads=1` on final
  source: **281 passed, 0 failed, 21 ignored** (`verify_all_grammar_tests.log`,
  `verify_all_grammar_tests.exit=0`).
- `cargo check --no-default-features`: PASS.
- `deslop-please` default and grammar-dev: PASS (`deslop_please: ok`); the
  generated table long-file requires the explicit `.deslop-allow` entry, and
  generated binding was split into `binding.rs`, `production_binding.rs`,
  and `wrapper_kinds.rs` to keep review-band size and avoid a module cycle.
- `cargo test --features grammar-dev --test core_grammar_qualification --
  --test-threads=1`: 7 passed, 0 failed.
- `cargo test --features grammar-dev --test real_world_frontend_coverage --
  --test-threads=1`: 6 passed, 0 failed.
- `cargo test --features grammar-dev --test generated_frontend_coverage --
  --test-threads=1`: 6 passed, 1 ignored.
- `cargo test --features grammar-dev --test core_grammar_coretree_frontend
  --test core_grammar_coretree_stress --test core_grammar_session_checkpoint
  --test core_grammar_stage6_checkpoint -- --test-threads=1`: all passed
  (9 + 8 + 3 + 3 tests).
- Tree-sitter differential (CLI 0.26.9 + cached JS/Python 0.25.0 parser
  libraries, `differential_table.txt`): all five fixtures accepted by
  Tree-sitter; `javascript_modern.js` generated Full `Complete`/0 diag/
  lossless and Outline `Complete` with 4 projection cuts;
  `javascript_gap.js` Full `Partial("opaque_unsupported_syntax")`/0 diag/
  lossless and Outline Complete/0 cuts; existing Python fixtures unchanged.
- Grammar codegen freshness/digests verified by qualification suite.

## 4. Rolling ROI ranking (updated)

| Priority | Opportunity | Evidence / why now | Next action |
|---|---|---|---|
| 1 | Contextual brace/lexer mode to remove duplicated JS statement-expression tower | Expanded JS grammar is 464 vs 257 states, compact 62.5 KB vs 34.2 KB, codegen 98 KB vs 52.8 KB; debug table build ~13s; binary flattening only saved 10 states | Design contextual `{` terminal/mode state with checkpoint-safe suffix mapping; re-run modern fixtures, sessions, projection and table footprint |
| 2 | Modern Python real-world coverage | Python gap fixture still has annotations, async/await, yield from, tuple/dict unpacking, f-strings; JS now covers import/export/spread/async/arrows/for-of | Extend Python grammar/binding/layout/projection and corpus/procedural reference incrementally |
| 3 | Remaining JS real-world gaps | Tree-sitter accepts template interpolation, object methods, optional chaining, destructuring; generated subset explicit Partial/Recovered | Add next high-frequency syntax group with contextual keywords/identifiers support rather than only reserved-keyword variants |
| 4 | Projection cuts and session reuse for modern expressions | Modern Outline cuts only 4 function/method bodies; function expressions/arrows/object bodies remain full syntax; session reuse 12 nodes | Declare/measure cuts for high-size function/class expressions or shared document reuse without hiding observable declarations |
| 5 | Runtime semantic/fused dispatch and table footprint | New grammar changes table shape; common workload attribution should be re-measured after contextual table reduction | Re-run consolidated matched benchmark after priority 1, then revisit semantic decode/dispatch ROI |

No commit, push, or merge performed.
