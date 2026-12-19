# Consolidated Structural-Consolidation and Nested-Context Iteration — 2026-12-19

## Scope and baseline

This iteration starts from the reproducible M2 checkpoint and the follow-up
contextual-terminal/Python-modern checkpoint recorded under
`.cache/code-parser-20261215/phase12-20261217/receipts/contextual-terminals-and-python-modern-20261219/`.

Two engineering threads were advanced:

1. Remove duplicated structural scanning between top-level item boundaries,
   selective projection cuts, whole-document projection, and incremental
   session item parsing in both generated frontends.
2. Validate nested lexical/parser context with real workloads: JavaScript
   template interpolation and Python f-string interpolation, including nested
   interpolations, brace-bearing expressions, escaped delimiters, projection,
   and incremental edit parity/tail reuse.

No commit or push was made.

## 1. Shared structural scanning

### JavaScript (`src/engine/frontends/javascript/generated/`)

- `boundary.rs` now owns both item-boundary scanning and projection-cut
  discovery. `CutDetector` is fed from `StatementScanner::take`, so one token
  walk produces `ItemStructure { end, cuts }`.
- `projection.rs` no longer scans for cuts; `projected_input` consumes the
  precomputed cuts. Whole-document cut discovery runs the same detector over
  the token stream.
- Template segment tracking in `StatementScanner` makes interpolation bodies
  non-structural for the outer statement scanner and cut detector. Inner
  object braces, semicolons, or keywords inside `${...}` no longer terminate or
  misclassify an outer item.

### Python (`src/engine/frontends/python/generated/`)

- New `structure.rs` owns `decorated_target_index`, `definition_head`,
  `scan_item`, `raw_item_end`, and `cut_ranges` (single recursive
  block/statement descent).
- `layout.rs` now owns only layout normalization and incremental lexing.
- `projection.rs` owns only token collapse and tree cut-field rewriting and
  accepts cuts produced by `structure::scan_item`.
- `generated/mod.rs` computes the item end and selective projection cuts in one
  structural scan per item; whole-document projection uses the same scanner.

## 2. Nested lexical/parser context

### JavaScript template interpolation

- New `javascript/generated/nested.rs` wraps the incremental base lexer. A
  template lexeme with interpolation is segmented into head/middle/tail tokens
  around recursively tokenized expression tokens.
- Outer token boundaries preserve the base lexer's restartable checkpoints;
  inner segment checkpoints are non-restartable (horizon at the enclosing
  template end), so edits inside a template restart at the template boundary
  and converge with tail reuse.
- Grammar additions: `TEMPLATE_HEAD`, `TEMPLATE_MIDDLE`, `TEMPLATE_TAIL` and
  `template` / `template_chunks` rules. No-substitution templates remain the
  existing single `TEMPLATE` token.
- Generated schema adds `GENERATED_TEMPLATE_CHUNK`; production bindings build
  `TEMPLATE_LITERAL` nodes recursively.
- Qualification corpus, token mapper, and procedural comparator include nested
  templates; template tokens are no longer opaque in the generated frontend.

### Python f-string interpolation

- New `python/generated/nested.rs` wraps `LayoutLexer` with the same
  segmentation/checkpoint model. Expressions are tokenized with
  `LayoutLexer::start_expression` (`PyLexer::start_at`); nested f-strings and
  braces in expressions are handled recursively.
- `FSTRING_HEAD`, `FSTRING_MIDDLE`, `FSTRING_TAIL` grammar rules add
  `fstring` / `fstring_chunks`. Literal `{{` / `}}` escapes remain in quasi
  segments; conversion/format suffixes are carried by the enclosing
  middle/tail segment; triple-quoted/no-interpolation f-strings remain opaque
  `STRING` tokens.
- Generated schema adds `GEN_FSTRING_CHUNK`; qualification corpus, token
  mapper, and procedural comparator were updated.

## 3. Grammar/table footprints

| Metric | JS prior | JS current | Python prior | Python current |
|---|---:|---:|---:|---:|
| States | 362 | 370 | 349 | 357 |
| Terminals | 78 | 81 | 87 | 90 |
| Nonterminals | 65 | 67 | 82 | 84 |
| Productions | 187 | 191 | 213 | 217 |
| Dense bytes | 208,186 | 220,186 | 237,202 | 249,774 |
| Compact bytes | 46,266 | 50,062 | 43,428 | 46,726 |
| Codegen bytes | 71,383 | 76,925 | 71,487 | 76,538 |
| Conflicts | 1 | 1 | 0 | 0 |
| Table digest | 935472739425224265 | 11449779575725415316 | 6480866296375965257 | 2641152455180021124 |

## 4. Verification

### Full verification (final source state)

- `tools/check.sh`: **PASS (exit 0)** — rustfmt, architecture rules (5/5),
  Clippy default/analysis/grammar-dev with `-D warnings`, default + analysis
  test suites (389 passed, 4 ignored, 0 failed across 78 test result groups),
  grammar-dev qualification (7/7, including nested template/f-string corpus
  coverage and checked-in table freshness), package-list hygiene.
- Complete grammar-dev test suite (`cargo test --features grammar-dev --
  --test-threads=1`): **PASS (exit 0)** — 287 passed, 21 ignored, 0 failed.
- New/affected contract suites in that run: `real_world_frontend_coverage` 10
  passed (includes template and f-string Complete/lossless/schema/projection
  and incremental edit parity/tail reuse); `generated_frontend_coverage` 6
  passed + 1 ignored manual benchmark; `python_generated_frontend` 7 passed + 2
  ignored manual benchmarks; `core_grammar_qualification` 7 passed.
- `cargo check --no-default-features`: PASS (exit 0).
- `deslop-please code-outline --allow .deslop-allow` default and
  `--features grammar-dev`: both `ok` (exit 0); default still notes two
  pre-existing fixed allow entries (`.deslop-allow` untouched).
- Tree-sitter differential probe on all 8 real-world fixtures: all accepted by
  Tree-sitter; generated JS/Python report Complete, 0 diagnostics, lossless for
  supported/modern/templates/f-strings, and explicit Recovered/lossless for the
  updated JS gap and Python gap fixtures.
- Evidence logs: `check_sh.log`/`.exit`, `full_grammar_dev_tests.log`/`.exit`,
  `verify_no_default_check.log`/`.exit`, `verify_deslop_{default,grammar}.log`/`.exit`,
  `tree_sitter_probe.log`, `tree_sitter_probe.stderr`, and `tree_sitter/`.


## 5. Structural benchmark

### Paired prior/current probe (shared, unpinned host)

Protocol: identical `measurement_probe.rs` copied into the current tree and
the prior checkpoint extracted to `/tmp/struct-prior`; both built in release
with `grammar-dev`. Five alternating windows (odd prior->current, even
current->prior). The host was shared/noisy during the campaign: an unrelated
`grep` consumed ~99.5% CPU continuously, load average ~3.9–6.2, memory
~9.1–9.5 GiB used, ~11.9 GiB swap in use. Host/resource snapshots are in
`bench/host_before.txt`, `bench/host_progress.txt`, and `bench/host_after.txt`.
Ratios are current/prior (lower is faster); this is one host and one campaign.

Workloads (plain sources, using the fast-path base lexer in both builds):
`js_stress` 5,972 B / 2,808 raw tokens and `py_stress` 5,144 B / 2,448 raw
tokens, each 12 repeated function/class/control blocks. Parse steps and token
counts matched prior/current; edit runs reused 35 nodes (JS) and 0 nodes
(Python, single function body affected) with identical steps/tokens.

| Metric | Prior median ns | Current median ns | Ratio |
|---|---:|---:|---:|
| parse js_stress full | 456,113 | 513,536 | 1.126 |
| parse js_stress surface | 186,029 | 207,682 | 1.116 |
| parse js_stress outline | 186,591 | 207,894 | 1.114 |
| parse py_stress full | 534,654 | 575,318 | 1.076 |
| parse py_stress surface | 298,696 | 317,123 | 1.062 |
| parse py_stress outline | 300,555 | 317,881 | 1.058 |
| edit js_stress outline | 73,628 | 78,400 | 1.065 |
| edit py_stress outline | 259,305 | 273,295 | 1.054 |

Raw per-window vectors are in `bench/paired_summary.txt` and
`bench/*_window_*.log`. Conclusion: this probe does **not** demonstrate a
performance win for the structural consolidation; edit deltas are small
(~5–7%) and parse deltas (~6–13%) are consistent with noisy shared-host
conditions and the capability table growth (states +8, compact +8.2% JS /
+7.6% Python), not a claimed per-scan regression/speedup. The consolidation's
demonstrated value in this iteration is single ownership/single scan per
changed item and correctness when nested contexts expose inner braces.

Two intermediate wrapper regressions were caught and retained as evidence:
`bench_pre_state_alloc_fix/` shows per-token state-vector churn (1.17–1.86x
slower across parse plans) and `bench_pre_fastpath/` shows the residual
wrapper cost before plain-source fast-path delegation (1.10–1.27x slower).
After eliminating the state churn and delegating plain sources to the prior
raw lexer, the final campaign above is the replacement.


## 6. Boundaries and remaining gaps

- JS generated frontend parses nested interpolation expressions; tagged
  templates, optional chaining/nullish, destructuring/default parameters remain
  gaps represented by the updated `javascript_gap.js` fixture.
- Python generated frontend parses single/double-quoted f-strings with simple
  nested expressions and format/conversion suffixes; triple-quoted f-strings
  remain opaque STRING tokens; nested format replacement fields are not
  recursively parsed; match/case and walrus remain gaps.
- Inner nested-segment checkpoints are intentionally non-restartable; edits
  inside one template/f-string restart from its outer token boundary. Tested
  edited templates still converge and reuse surrounding tail tokens.
- Legacy procedural JS/Python frontends keep their original token contracts;
  nested segmentation lives in the generated frontend adapters.

## 7. Rolling Top 3–5 next opportunities

1. **Python modern syntax gaps (high ROI):** `match`/`case`, walrus, and
   triple-quoted/format-nested f-strings; extend qualification corpus and
   projection/session coverage.
2. **JS real-world gaps (medium-high):** optional chaining/nullish,
   destructuring/default parameters, tagged templates.
3. **Structural descriptor reuse (medium):** share computed item structure/cuts
   with session reuse collection and projection so whole-document and changed
   item scans are not recomputed on unchanged spans.
4. **Nested-context generic adapter (medium):** factor the JS/Python nested
   lexer wrapper pattern into one frontend-neutral incremental helper if a third
   nested-context language workload appears.
5. **Contextual resolution cost (conditional):** revisit only if matched
   end-to-end workloads show the previously measured ~10% recognition overhead
   is material versus capability work.

## 8. Receipt

- Receipt root:
  `.cache/code-parser-20261215/phase12-20261217/receipts/structural-consolidation-and-nested-interpolation-20261219/`.
- Verification logs: `check_sh.log`/`.exit`,
  `full_grammar_dev_tests.log`/`.exit`, `verify_no_default_check.log`/`.exit`,
  `verify_deslop_default.log`/`.exit`, `verify_deslop_grammar.log`/`.exit`.
- Tree-sitter comparison: `tree_sitter_probe.log`,
  `tree_sitter_probe.stderr`, `tree_sitter/`.
- Structural benchmark: `measurement_probe.rs`, `run_struct_bench.sh`,
  `summarize_struct_bench.py`, `bench/` final paired campaign (with
  `paired_summary.txt` and host snapshots), plus preserved intermediate
  campaigns `bench_pre_state_alloc_fix/` and `bench_pre_fastpath/`.
- Frozen source evidence: `source-manifest.sha256`,
  `current-source-checkpoint.tar.gz` (sha256 recorded in the receipt README and
  manifest), and `toolchain-and-git.txt`.

No commit, push, or merge was performed.

