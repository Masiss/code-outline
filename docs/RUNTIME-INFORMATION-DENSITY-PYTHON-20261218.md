# Runtime Information Density & Second Generated Frontend — Final State (2026-12-18/19)

This iteration continued directly from the semantic-representation and
runtime-representation work. Two coupled workstreams were completed:

- **A — runtime table information density:** preserve interned-cell fused
  representation while changing the JS/Python subset grammars to unambiguous
  precedence tiers, which removed ambiguity-driven table explosion and made
  canonical/LALR table construction fast enough for qualification.
- **B — second generated frontend:** complete `python-generated` as a real
  second language on the generated pipeline: layout lexer/incremental resume,
  Surface/Outline projection, selective session cut support, expanded
  representative syntax, and shared check table/semantic path.

No production default changed. All generated-frontend work remains behind the
`grammar-dev` feature; the procedural `javascript` frontend is unchanged. The
procedural `python` comparator was extended only to parse the newly covered
`not in` / `is not` comparisons so corpus parity covers it. No commit, push, or
publish was performed.

Receipts:
`.cache/code-parser-20261215/phase12-20261217/receipts/runtime-density-python-20261218/`

## A. Runtime information density and table construction

### Representation

The interned-cell fused representation remains the accepted runtime form:

- exact unpadded GOTO matrix (`nonterminals × states`) and exact cell grid
  `(states+1) × (terminals+1)` with a synthetic fallback row/column;
- `directory: Vec<u16>` maps every grid cell to an index into
  `cell_values: Vec<u64>`; each distinct execution cell (action/shift/reduce,
  error, conflict, or sparse fused chain head) is stored once;
- fused instruction chains live in a separate sparse `u64` pool reachable via
  the tagged `0xF` head cell; no padding, no `unsafe`;
- `storage_bytes()` accounts for directory + unique cell values + fused pool +
  GOTO exactly; tests assert exact accounting and equality with dense tables
  when fusion is disabled.

### Tiered grammars eliminate ambiguity-driven state/lookahead explosion

Both `grammars/js_subset.gr` and `grammars/python_subset.gr` now express
operator precedence/associativity with explicit grammar tiers instead of
ambiguous flat `expr` productions plus precedence overrides. Behavior is
unchanged for the corpus: JS `postfix → unary → multiplicative → additive →
relational → equality → logical-and → logical-or → conditional → assignment`,
arrow functions, and Python `or → and → not → comparison → bitwise →
shift → additive → multiplicative → factor → power → postfix`, including
`not in` / `is not` comparison wrappers.

Consequences are primarily **framework/generation cost and clarity**, not a
storage-only optimization:

- The former ambiguous grammars produced canonical states with large
  lookahead-split graphs (JS 1,539 / Python 1,258 canonical states; JS 561 /
  Python 598 table conflicts) and took ~7–13 s per release build and ~80 s per
  debug build; the nine-test grammar-dev qualification took ~941 s debug.
- Tiered grammars have JS 255 / Python 274 LALR states, **0 stored
  conflicts**, canonical construction now sub-second in the same release
  probe, and the full qualification suite runs in ~66 s debug (coverage subset
  11 s).
- LR canonical build was also optimized generically in
  `src/engine/grammar/lr/build.rs`: precomputed per-production/dot suffix FIRST
  sets replace repeated per-item suffix construction, and the canonical state
  lookup uses a hash map keyed by sorted item sets. State numbering and semantics
  are unchanged.

### Measured final artifact footprint

From `tiered_perf.log` (single shared-host release run; host loadavg 2.94
before / 6.97 after, 16 GiB RAM, ~2.2–2.8 GiB free; see
`host_tiered_before.txt`, `host_tiered_after.txt`):

| Grammar | States × terminals | Grid cells | Unique cells | Directory B | Dict values B | GOTO B | Fused total B | Dense B | Compact B | Fused / dense | Fused / compact | Semantic B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `js_subset` | 255 × 67 | 17,085 | 428 (2.51%) | 34,816 | 3,424 | 26,520 | **64,760** | 122,208 | 33,040 | 0.530× | 1.96× | 65,312 |
| `python_subset` | 274 × 79 | 21,646 | 713 (3.29%) | 44,000 | 5,704 | 35,072 | **84,776** | 157,718 | 32,264 | 0.537× | 2.63× | 85,436 |

Notes:

- Absolute fused bytes are larger than the earlier narrower grammars because
  the language coverage (especially operators/statements/classes/layout) and
  resulting state/production grids are larger; the **density ratio** relative to
  dense remains ~0.53× and the grid still has only 2.5–3.3% unique cells.
- Directory IDs dominate (`u16` per grid cell). Bit-packing IDs to the observed
  ~10–11 bits is the next density step if directory storage becomes the
  bottleneck; it would add unpack cost and is not adopted without an execution
  win. The current representation keeps lookup simple (two dependent loads) and
  exact accounting.
- Fused semantic metadata is tracked separately (65–85 KB) for semantic action
  decoding; its accounting includes fused program metadata and is reported
  rather than folded into the action/GOTO storage claim.

## B. Generated Python frontend — completed capability slice

Implemented under `src/engine/frontends/python/generated/` and registered as
`python-generated` (grammar-dev only):

- **Schema/binding:** generated table from `grammars/python_subset.gr`, own
  node/field schema and binding including new comparison wrapper node
  `generated_comp_op`; unmapped token fallback preserves losslessness and
  recovery.
- **Layout and incremental lexing:** lossless layout normalizer over the
  procedural Python lexer inserts layout `NEWLINE`/`INDENT`/`DEDENT` tokens
  while keeping blanks/comments/newlines as trivia; CRLF, bracketed multiline
  continuations and backslash continuations are covered. Incremental edits
  reuse the unchanged token prefix when the state before the edit is stable
  (layout depth/line state + EOF dedent count), otherwise re-lex; measured edit
  case re-lexes ~3.4% of source bytes on average.
- **Projection:** Surface/Outline are implemented, not fail-closed. Selective
  projection parses only the visible header/cut regions, replaces body content
  with explicit opaque regions (`ProjectionCut`), keeps exact byte losslessness
  and schema validity, and is applied through both stateless document/item paths
  and incremental session state (`parse_item_plan` hook). FullSyntax remains the
  default and is unchanged.
- **Expanded representative syntax:** multi-item imports, dotted names,
  aliases, dict/list/comprehension forms, with/except/else/finally, assert/raise,
  augmented operators, chunked/ternary expressions, keyword args, classes/bases,
  and comparison operators including `not in` / `is not`. Corpus coverage
  exercises every reachable production and scanner terminal.
- **Incremental sessions:** generated Python now supports projected Outline
  session open/apply-edit parity with fresh parsing, alongside FullSyntax
  checkpoint reuse; session fallback reasons remain observable and reset works.

### Measured behavior

`tiered_perf.log` (single shared-host release run, same window as footprint):

- Generated Python vs procedural Python FullSyntax:
  - 1,084 B: generated 390,418 ns vs procedural 173,034 ns (**2.26×**);
  - 17,344 B: generated 6,283,907 ns vs procedural 2,657,461 ns (**2.36×**).
  - Generated allocates slightly less total bytes (75,508 vs 79,705 B at
    1,084 B; 1,143,988 vs 1,206,145 B at 17,344 B); peak extra is identical in
    this probe.
- Generated Python incremental session edit (177 B source, 32 edits):
  incremental 16,702 ns vs fresh 53,981 ns (**0.309×**, ~3.2× faster),
  average lexed bytes 6 (3.4% of source), average reused nodes 1.
- Generated JS vs procedural JS FullSyntax:
  - 653 B: generated 227,577 ns vs procedural 97,092 ns (**2.34×**);
  - 10,448 B: generated 3,292,099 ns vs procedural 1,746,299 ns (**1.89×**).
  - Generated total allocation is lower (50,467 vs 53,110 B; 744,937 vs
    780,550 B). The richer tiered grammar adds semantic/reduction work versus
    the earlier narrow subset; generated JS remains slower than the procedural
    comparator. This is an honest baseline, not a parity claim.

## Correctness and contract verification

All of the following passed in the final verified tree:

- `tests/generated_frontend_coverage.rs`: 4 tests — expanded JS/Python corpora
  parse Complete, lossless, schema-valid and diagnostic-free; malformed input
  recovers to later declarations without losing bytes; JS function/method
  projection cuts; Python suite/class-body projection cuts (including
  selective drop of class body while retaining method signatures).
- `tests/python_generated_frontend.rs`: 7 tests — procedural completion
  agreement, document fast-path vs canonical exact parity, layout
  CRLF/continuation/multiline cases, incremental layout resume parity,
  FullSyntax session edit parity/reset, Surface/Outline projection contract,
  and Outline incremental session edit parity (7 passed, 2 ignored manual
  probes).
- `tests/core_grammar_qualification.rs`: all 7 tests pass with this tree
  (checked-in tables fresh/roundtrip, deterministic builds, corpus coverage,
  malformed never silently Complete, both LR tables and procedural parser valid
  corpora, model/pathological grammars, GLR ambiguity/branch cap).
- `tests/core_grammar_kernel_v0.rs` (5), `core_grammar_compact.rs` (3),
  `core_grammar_stage6_qualification.rs` (7) pass under `grammar-dev`.
- `tools/check.sh`: PASS (format, architecture rules, clippy default/analysis/
  grammar-dev `-D warnings`, default + analysis tests, grammar-dev
  qualification, package-list hygiene) — see `receipts/.../check_sh.log`.
- Full `cargo test --features grammar-dev -- --test-threads=1`: **273 passed,
  0 failed, 18 ignored** (ignored are existing manual/oracle probes); log
  `all_grammar_tests.log`.
- `deslop-please` default and grammar-dev both report `ok` (default notes one
  pre-existing stale `.deslop-allow` entry; allowlist not modified).
- `cargo check --no-default-features` and `cargo fmt --check` pass.
- The expanded Python comparison corpus also required procedural comparator
  support for `not in` / `is not` in `e1_procedural/py.rs`; generated Python,
  procedural Python, and both LR tables now agree on Complete status for the
  corpus.

## Residual scope and next steps

1. **A:** The fused directory lookup adds a dependent load; end-to-end
   semantic/full-tree overhead is not a storage-only win. Next step only if
   profiles show it matters: bit-packed directory IDs or row-default/exception
   layout, evaluated jointly by storage, lookup, cache locality, and end-to-end
   timing.
2. **B:** Python remains a representative subset (no async/lambda/try-star/
   full string prefix semantics); generated Python and JS still trail their
   procedural comparators in FullSyntax wall time. Their shared layout,
   projection, document fast-path and session mechanisms are now exercised by
   two real languages, so future optimization can target the shared semantic
   construction/runtime path rather than a single JS-only path.
3. Production defaults and public contracts remain unchanged; procedural JS
   is untouched and procedural Python gained only the compound-comparison
   corpus parity noted above. The second generated frontend remains
   `grammar-dev`-gated pending a deliberate promotion decision.


## Post-iteration consolidated checkpoint (2026-12-19)

A reproducible checkpoint and three-milestone comparison (Phase 12 baseline,
frozen consolidated baseline, current tree) is recorded in
`docs/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md`, with source archives,
manifests, raw receipts and historical reference hashes under
`.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-milestones-20261219/`.
The benchmark found the interned runtime footprint win (~60% JS, ~83–87%
stress), an execution trade-off (recognition fusion speedup 2.05× → ~1.15×,
semantic fused ~6% slower than reference), grammar-tier action inflation
(+54% steps / +88% reductions on unchanged common source), and expanded
projection/session contract gaps (`observed_contract_gaps.log`) for follow-up.
No implementation optimization or production default changed during the
benchmark window.
