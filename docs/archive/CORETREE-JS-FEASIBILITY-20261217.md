# Stage 3 — direct CoreTree feasibility on the JavaScript schema

**Decision (2026-12-17): feasible for the tested JS expression subset with a
small generated-parser scaffold; no `GreenNode` representation change is
required.** This is not evidence that a full JS grammar, recovery-enabled
executor, GLR parser, or incremental session is ready for production.

## Target and binding

- Real schema: the registered `javascript` frontend `LanguageSpec`, schema
  version 1, obtained from `Engine::frontend("javascript").spec()`.
- Generated grammar: `js_expr_stage3`, 6 productions, 7 terminals, 10 LALR
  states, zero conflict cells. It recognizes identifier/number `+` expressions
  and expression statements terminated by `;`.
- Binding: `GrammarSchemaBinding` maps JS `IDENT`, `NUMBER`, punctuation, and
  whitespace/comment token kinds; productions map to the real `PROGRAM`,
  `EXPRESSION_STATEMENT`, `BINARY_EXPRESSION`, `IDENTIFIER`, and `NUMBER` kinds;
  left/right expression fields use the JS schema's `FIELD_LEFT`/`FIELD_RIGHT`,
  and the statement expression uses `FIELD_VALUE`. `ERROR` plus `ERROR`/`MISSING`
  token flags are schema-validated through `RecoveryBinding`.
- The direct scaffold uses an LR state/value stack, transparent reductions,
  pending leading/trailing trivia, and bottom-up `Arc<GreenNode>` creation.
  `TOP_ITEM` is applied by an explicit scaffold rule because the current binding
  does not encode production node flags. The field/flag corrections were found
  by the first production-tree parity failure; the failed attempt is preserved
  in the receipt.

## Split parity evidence

For 3, 8, 32, and 128 operands, each direct tree was schema-validated and
lossless-validated, and its complete walk signature (kinds, fields, flags,
spans, token kinds/flags/spans) exactly matched the registered JS production
frontend. The runtime LR reference also returned `Complete`; widths and raw
`token_count` matched the source and JS lossless token stream. The smallest case
contains a block comment and trailing line comment, so trivia routing was
exercised as well as whitespace.

For malformed `alpha + ;`, the generated runtime and production JS frontend
both report `Recovered`. The direct subset builder rejects the reduction path:
the `RecoveryBinding` proves the error/missing schema mapping is representable,
but recovery-to-CoreTree construction is not integrated. This is a known gap,
not a parity claim.

The grammar has no GLR conflict cells. An `Arc::clone` of the built root keeps
pointer identity and changes the strong count `1 -> 2 -> 1`; this demonstrates
basic completed-root sharing only, not branch-local stack/pending-child sharing
under GLR. No incremental reuse session or external descriptor validation was
run. These are Stage 4–5 work, not implied by the valid-subset parity result.

## CoreTree cost sample

Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/coretree-js-feasibility-20261217/`
(run `attempt-003-final`; pinned to CPU 19). One run, no timing decision is
based on it. At 128 operands (766 source bytes, 510 lossless tokens):

| Metric | Result |
|---|---:|
| Direct tree nodes / depth | 257 / 130 |
| `CoreTree::retained_bytes()` | 20,480 B |
| Direct-path allocator calls / realloc calls | 1,415 / 281 |
| Allocated bytes during direct parse | 151,182 B |
| Live allocation delta / peak extra | 24,592 B / 60,606 B |
| Direct parse + validation elapsed | 93,406 ns |
| Reduction child entries | 766 |
| Peak pending trivia entries | 1 |

The counters cover the whole direct builder call (stack, token/trivia and
reduction scaffolding as well as node allocations); retained bytes are the
CoreTree estimate and exclude allocator/Arc control-block overhead. Each child
entry contributes to the width fold in the scaffold and to `GreenNode::new`'s
`token_count` fold. Walk-derived absolute spans matched the production parse,
but their cost was not isolated. Arc and boxed-child allocations were not
separated by allocator site. The one-run timings are host-sensitive.

Before the run: CPU19 `powersave` at ~1.74 GHz, load average 0.49/2.63/4.32,
CPU/memory/I/O PSI `avg10` 0%; ~5.52 GB available memory. Full before/after
host and process snapshots, and per-process samples, are included in the
receipt. Source SHA-256 is recorded in attempt metadata.

## Gaps and next decision

- At Stage 3, there was no measured GLR fork/discard cost for this real schema;
  Stage 4 now has a bounded GLR-style ownership scaffold, not a parser.
- At Stage 3, no incremental descriptor collection/validation, snapshot
  lifetime, or splice measurement existed. Stage 5 now exercises the real
  production JS session protocol; generated-grammar reuse remains open. See
  `docs/CORETREE-JS-STAGE45-20261217.md`.
- Recovery mapping is validated, but missing/error artifact creation and
  malformed-tree parity require an executor recovery hook.
- Per-site `Arc`/`Box` allocations and isolated width/token-count/walk timing
  remain unmeasured; collected allocator totals include scaffold/validation.
- Current binding omits per-production flags; an explicit lightweight scaffold
  rule supplied `TOP_ITEM` for this JS case. Generalized flag metadata must be
  evaluated only if another target proves the scaffold is not light enough.

**Stage 3 outcome:** the selected target proceeded to bounded Stage 4–5
experiments, documented in `docs/CORETREE-JS-STAGE45-20261217.md`. Keep full
GLR/recovery and generated-grammar reuse limits explicit. Do not freeze a
representation or integrate a production F3 path from these results alone.
