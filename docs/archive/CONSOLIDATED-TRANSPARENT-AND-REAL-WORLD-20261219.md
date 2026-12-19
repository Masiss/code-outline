# Transparent-Tail Execution Cache and Real-World Coverage (2026-12-19)

**Scope.** This iteration continues from the frozen follow-up source checkpoint
in `docs/CONSOLIDATED-FOLLOWUP-20261219.md` and the M2 comparison baseline in
`docs/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md`. It focuses on two
high-ROI priorities: eliminating redundant transparent-tier parser dispatch
without a compiler/IR layer or runtime table sidecar, and expanding/verifying
real-world language coverage against Tree-sitter observable contracts. M2 and
the previous follow-up receipts remain unchanged.

## 1. Executive summary

- **Transparent unit-reduction runs are now executed as one bounded
  per-parse cached tail.** After the first transparent reduction, a lazily
  allocated fixed-size stack cache memoizes `(parent state, reduced LHS,
  lookahead)` -> `(final state, production recipe)` for the following run of
  transparent unit reductions. Misses simulate and cache the short run; hits
  replay it without re-entering action dispatch. No grammar/IR transformation
  or runtime heap table was added. The cache adds **0 heap/static table bytes**
  and uses a lazily initialized ~6 KiB parser stack cache.
- **Matched cache-on/off attribution:** direct semantic entry on the repeated
  common fixtures (24,320 B JS, 30,976 B Python) in one paired window measured
  JS `1,399,283 ns` vs `1,605,813 ns` (**0.785×**, 1.274× faster) and Python
  `1,956,483 ns` vs `2,202,863 ns` (**0.887×**, 1.127× faster) with requested
  logical actions/reductions/tree/profile equality preserved. Shared-host
  variance is high (see §2); direction was consistent across repeated windows.
- **Real-world Python syntax coverage expanded conflict-free:** `lambda`
  expressions, tuple returns (`return a, b`), and decorators (single/multiple
  on `def`, `class`, and decorated class methods) are now first-class generated
  grammar/binding/projection/layout constructs. The Python grammar grows from
  79 to 80 terminals, 64 to 68 nonterminals, 165 to 174 productions, 274 to 290
  LALR states, still **0 conflicts**. Qualification corpus and its independent
  procedural reference parser were updated so all reachable productions and
  terminals remain covered.
- **Real-world JavaScript literal coverage expanded:** regex literals are now
  Complete grammar primaries; template literals build an explicit
  `TEMPLATE_LITERAL` node with lossless opaque-token preservation (still
  explicit `Partial("opaque_unsupported_syntax")` because the shared scanner
  marks template bodies opaque; interpolated template semantics are not
  claimed). JS remains 1 precedence-resolved conflict, 0 unresolved.
- **Tree-sitter differential verification:** added real-world supported/gap
  fixtures plus a reproducible CLI/parser differential probe. All four
  fixtures are accepted by Tree-sitter 0.26.9 with the cached JS/Python 0.25.0
  grammars; our supported fixtures are `Complete`/0 diagnostics/lossless for
  Full and Surface/Outline projection, while gap fixtures remain lossless and
  explicit. The comparison records exact remaining syntax gaps rather than
  hiding them.
- **Current-tree consolidated benchmark (unpinned shared host, cross-window):**
  generated/procedural ratios improved from 1.263→1.157 (JS Full),
  1.363→1.286 (JS Outline), 1.391→1.261 (Python Full), and 1.403→1.275
  (Python Outline). Common JS semantic fused is now 2.9% faster than the
  semantic reference in the same window (`0.971×`), with logical actions
  unchanged at 27,651 and reductions at 20,738.

## 2. Measurement protocol and caveats

- Receipt root:
  `.cache/code-parser-20261215/phase12-20261217/receipts/transparent-cache-and-real-world-20261219/`.
- Toolchain/host snapshots and source checkpoint are in the receipt directory
  (`toolchain-and-git.txt`, `host_before_main.txt`, `host_after_main.txt`,
  `source-manifest.sha256`, `current-source-checkpoint.tar.gz`).
- Shared/unpinned host; no CPU pinning or hardware gate. The matched cache A/B
  ran in one release test process with alternating order over 21 samples and
  shared-host interference is visible in tail spread. Its captured log is
  `cache_ab_bench.log`; the temporary measurement harness was removed before
  final verification. That log was captured before the final
  semantics-preserving helper extraction/budget encapsulation/module-file
  merge; the pre-merge source snapshot for that harness was not retained, so
  the paired timing was not re-run on the final hash (behavioral/profile
  tests were re-run and pass). Earlier repeated runs on the same cache
  algorithm showed ~0.86–0.89×; treat absolute latency as diagnostic and the
  within-window direction plus profile/counter equality as the evidence.
- The consolidated benchmark ran in the final main window and is a cross-window
  comparison to the previous follow-up receipt: procedural comparators shifted
  ~3–10% with host load, so only ratios and same-window generated/reference
  comparisons are emphasized.
- Profile accounting intentionally preserves all reference logical work:
  `logical_actions`, `reductions`, `used_productions`, budget steps, and emitters
  are unchanged by the cache. `physical_dispatches` decreases because cached
  tail actions no longer dispatch table cells (`23,298` -> `15,874` on common
  JS in the current profile window).

## 3. What changed

### 3.1 Runtime transparent-tail cache (execution algorithm)

- `src/engine/grammar/semantics/coretree_dispatch.rs` now also owns
  `TransparentTailCache`: a fixed 128-slot direct-mapped array keyed by the
  post-reduction GOTO cell and lookahead terminal, storing final state, tail
  length, and up to 16 production IDs. It is created lazily on first use in
  `parse_prepared_entry` and lives on the parser stack (~6 KiB), never as a
  shared artifact or heap allocation.
- On a miss, the bounded simulator checks action cells using the existing
  syntax table and binding transparency predicate, then caches the final state
  and recipe. It stops at non-transparent/error/conflict cells, caps a cached
  chunk at 16 reductions, and falls back to scalar execution for malformed
  cells, missing GOTO/rhs-1 violations, or insufficient remaining step budget.
  Cycle/long-unit-chain runs therefore retain exact scalar truncation and
  budget semantics.
- Applied tails charge `budget.steps_batch(tail_len)` (gated to grammar-dev,
  same increment/halt boundary as repeated `step()`), preserve
  `logical_actions`/reductions/transparent/used-production profile counters,
  and leave stack height, values, trivia, checkpoints, and diagnostics
  unchanged.
- Diagnostic ablation `FusedSemanticTables::without_transparent_tail_cache`
  exists behind `grammar-dev` for paired attribution; default build behavior
  is unchanged (cache always enabled on supported fused entries).
- **Rejected variant:** moving cache application after every non-empty node
  reduction (to absorb the first transparent action) lowered paired speedup to
  ~0.88× in repeated windows because extra lookups/simulations outweighed the
  saved first dispatch; the transparent-only application point was retained.

### 3.2 Python real-world syntax expansion

Grammar `grammars/python_subset.gr`, regenerated `generated_tables.rs`, token
mapping, production binding, layout boundary and projection scanning now
support:

- `LAMBDA` expressions at expression precedence:
  `expr ::= LAMBDA params COLON expr`; mapped to `LAMBDA` with parameters and
  body fields; no shift/reduce conflict.
- Multi-value returns: `return_values ::= expr | return_values COMMA expr`;
  `return_stmt ::= RETURN return_values | RETURN`; mapped to `TUPLE` for
  multi-value returns and `RETURN_STATEMENT` value field.
- Decorators: `decorated_stmt` for decorated `def`/`class`;
  `decorators`/`decorator ::= AT expr NEWLINE`; mapped to
  `DECORATED_DEFINITION`/`DECORATOR` with flattened decorator sequence.
- Generated Python layout item boundaries now include decorator lines with
  their following `def`/`class`, and projection `scan_block` treats decorated
  items as kept defs/classes in top and class-descend modes so decorated
  function/method suites still cut correctly.
- Qualification corpus (`e1_models.rs`) and independent procedural reference
  (`e1_tooling.rs`, `e1_procedural/{mod,py}.rs`) were extended in lockstep for
  lambda, multi-return, decorators/decorated classes, keeping grammar
  production/terminal coverage complete.
- Python grammar/table stats: 290 LALR states, 80 terminals, 68 nonterminals,
  174 productions, 0 conflicts; semantic table heap `138,668 B` (was `127,772 B`;
  growth is grammar productions/state tables, not the runtime cache).

### 3.3 JavaScript literal coverage

- Added `TEMPLATE` and `REGEX` terminals to `grammars/js_subset.gr` and
  primary alternatives; regenerated checked-in tables (257 LALR states, 69
  terminals, 52 nonterminals, 140 productions, 1 precedence-resolved conflict,
  0 unresolved; semantic table heap `101,320 B` vs `98,416 B`).
- Generated JS token mapping/binding preserves schema token kinds:
  regex -> `REGEX` node/Complete parse; template -> `TEMPLATE_LITERAL` node with
  lossless opaque token (the shared frontend still explicitly returns
  `Partial("opaque_unsupported_syntax")` for opaque template tokens).
- Qualification token mapper and procedural reference recognize `REGEX` and
  `TEMPLATE`; corpus includes both tokens.

### 3.4 Real-world fixtures and Tree-sitter observable comparison

- Fixtures (`tests/fixtures/real_world/`):
  - `javascript_supported.js` — regex, functions/classes/methods, control
    flow, try/catch/finally, switch, arrows, ternary, do/while.
  - `python_supported.py` — imports, default args, lambda, tuple return,
    decorators/decorated def/class/method, loops, try/except/else/finally,
    with, comprehensions.
  - `javascript_gap.js` — module import/export, object literal/spread,
    async/await, multi-parameter arrow, for-of, template interpolation.
  - `python_gap.py` — annotations, async/await, async with, yield from, tuple
    unpacking, dict unpacking, f-string.
- Permanent test `tests/real_world_frontend_coverage.rs` verifies supported
  fixtures are Complete/0 diagnostics/lossless/schema-valid/exact-yield for
  Full and Surface/Outline, and full-session incremental edits match fresh
  parses with reuse and no fallback; gap fixtures remain lossless/explicit.
- Manual tool `tools/tree_sitter_observable_probe.py` builds local
  Tree-sitter JS/Python shared parsers from cached crates, runs CLI
  `--json-summary` and `examples/real_world_observable_probe`, and emits the
  comparison table + JSON in the receipt.
- Differential table (all Tree-sitter fixtures accepted; generated side):

  | Fixture | Tree-sitter | Generated Full | Generated Outline |
  |---|---|---|---|
  | `javascript_supported.js` | successful | Complete, 0 diag, lossless | Complete, 3 cuts |
  | `javascript_gap.js` | successful | Partial("opaque_unsupported_syntax"), 5 diag, lossless | Recovered |
  | `python_supported.py` | successful | Complete, 0 diag, lossless | Complete, 3 cuts |
  | `python_gap.py` | successful | Recovered, 9 diag, lossless | Partial("generated_projection_token_mapping") |

  The gap fixtures are intentionally accepted by Tree-sitter and not Complete
  in our generated subset; they define the next real-world coverage work items
  (JS object/import/export/async/for-of/template interpolation; Python
  annotations/async/yield/tuple/dict unpacking/f-strings).

## 4. Performance results

### 4.1 Paired cache attribution (same process, release, 21 alternating samples)

Source: `cache_ab_bench.log`.

| Fixture | Baseline p50 | Cache p50 | Ratio | Speedup |
|---|---:|---:|---:|---:|
| JS direct semantic entry (24,320 B) | 1,605,813 ns | 1,399,283 ns | 0.785× | 1.274× |
| Python direct semantic entry (30,976 B) | 2,202,863 ns | 1,956,483 ns | 0.887× | 1.127× |

Shared-host interference: JS p10/p90 baseline `1,559,315/1,724,549` vs cache
`1,341,934/1,475,859`; Python baseline `2,118,946/2,288,865` vs cache
`1,889,137/1,983,550`. Counter/profile assertions in
`core_grammar_coretree_frontend` (steps, nodes, diagnostics, tree, logical
actions, used productions) pass with the cache active.

### 4.2 Consolidated current-tree benchmark vs previous follow-up

All values are p50 ns from `current_consolidated_benchmark.log`; previous
values are read from the unchanged follow-up receipt. Cross-window absolute
latency shifted with shared host load; ratios are matched within each window.

| Case | Previous generated/procedural (ratio) | Current generated/procedural (ratio) |
|---|---|---|
| Common JS FullSyntax 24,320 B | 2,778,821 / 2,200,045 (1.263) | 2,457,675 / 2,124,375 (**1.157**) |
| Common JS Outline 24,320 B | 2,784,172 / 2,041,973 (1.363) | 2,412,087 / 1,876,041 (**1.286**) |
| Common Python FullSyntax 4,096 B | 1,298,722 / 933,602 (1.391) | 1,119,632 / 888,044 (**1.261**) |
| Common Python Outline 4,096 B | 1,300,074 / 926,953 (1.403) | 1,159,645 / 909,572 (**1.275**) |
| Expanded JS FullSyntax 20,896 B | 3,724,632 / 2,672,136 (1.394) | 3,256,124 / 2,508,453 (**1.298**) |
| Expanded JS Outline | 123,278 / 81,801 (1.507) | 111,220 / 76,626 (**1.451**) |
| Expanded Python FullSyntax 11,696 B | 2,127,803 / 1,352,404 (1.573) | 1,910,528 / 1,296,110 (**1.474**) |
| Expanded Python Outline | 141,231 / 87,819 (1.608) | 126,671 / 80,471 (**1.574**) |

Common JS semantic attribution in the current window: reference p50
`2,007,604 ns` vs fused `1,948,907 ns` (**0.971× fused/reference**; fused now
2.9% faster than reference in-window, vs `1.067×` previously). Profile:
`logical_actions=27,651`, `reductions=20,738`, `transparent` reductions
retained, `physical_dispatches=15,874` (reference `27,651`), `fused_batches=3,329`, retained tree bytes `417,832`.

### 4.3 Table footprint notes

- Runtime cache adds **no heap/static runtime table bytes** (only ~6 KiB lazy
  parser stack slot).
- Grammar expansion raises semantic table heap from `98,416` to `101,320 B` JS
  and `127,772` to `138,668 B` Python. Relative to dense tables: JS
  `101,320/125,228 = 80.9%` (previously 80.5%); Python
  `138,668/172,724 = 80.3%` (previously 81.0%).

## 5. Verification

- `tools/check.sh`: PASS (`verify_check_sh.log`, `verify_check_sh.exit=0`) —
  rustfmt, architecture rules (600-line review band included), Clippy
  default/analysis/grammar-dev `-D warnings`, default and analysis tests,
  grammar qualification, and package-list hygiene.
- Full `cargo test --features grammar-dev -- --test-threads=1`: **278 passed,
  0 failed, 21 ignored** (`verify_all_grammar_tests.log`,
  `verify_all_grammar_tests.exit=0`; rerun on final source after the dispatch
  module merge).
- `cargo check --no-default-features`: PASS
  (`verify_no_default_check.log`, `verify_no_default_check.exit=0`).
- `deslop-please` default and grammar-dev: PASS (`verify_deslop_default.log`,
  `verify_deslop_grammar.log`).
- Architecture tests (including 600-line review band, no unsafe, module
  dependencies) pass; `tools/check.sh` runs formatting, architecture, clippy in
  default/analysis/grammar-dev, default/analysis tests, grammar qualification,
  and package-list hygiene.
- New permanent tests: `tests/real_world_frontend_coverage.rs` (3 tests) and
  updated `generated_frontend_coverage` / `core_grammar_qualification`.
- Differential artifacts: `differential_table.txt`, `tree_sitter_summary.json`,
  `generated_observables.json`, `comparison.json`.

## 6. Rolling ROI ranking after this iteration

| Priority | Opportunity | Evidence / why now | Next action |
|---|---|---|---|
| 1 | Conflict-safe JS real-world grammar coverage | Tree-sitter accepts JS gap fixture; generated is explicit Partial/Recovered; Python now covers lambda/decorators/tuple returns | Design LALR/GLR-safe grammar for object literals/function expressions/import-export/for-of and interpolated templates; preserve zero unresolved conflicts or declared bounded GLR policy |
| 2 | Python modern real-world coverage | Python gap fixture shows annotations/async/await/yield/tuple/dict unpack/f-string gaps; lexer/schema already have many relevant kinds | Extend grammar/bindings procedural reference and differential fixtures incrementally |
| 3 | Projection allocation/reuse and session sharing | Outline is now near Full latency; expanded Outline still ~1.43×/1.57× procedural; projection cuts work on decorated suites | Remove rebuild allocations in opaque replacement; measure retained/peak/alloc and session reuse separately |
| 4 | Remaining semantic amplification / cache generalization | Cache cuts dispatch overhead (~12–16% semantic in matched windows), fused beats reference in current window; grammar still executes 27,651 logical actions | Explore cache-friendly dispatch/fused decode parity and packed cell fallback only with matched evidence |
| 5 | Runtime/table footprint monitoring | Grammar growth increased semantic tables ~3%/9% JS/Python; cache stack ~6 KiB | Keep hybrid layout; only revisit density with matched recognition+semantic evidence |

No commit, push, or branch merge was performed.
