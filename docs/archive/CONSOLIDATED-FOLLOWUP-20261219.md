# Consolidated Follow-up — Contract Closure, Projection Fast Path, and Hybrid Fused Layout (2026-12-19)

**Scope.** This report continues from the M2 checkpoint in
`docs/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md`. It records one
high-ROI engineering iteration: closing the expanded projection/session
contract gaps, removing projection-path overhead, specializing transparent
semantic reductions, and selecting a fused runtime-table layout. Historical
M0/M1/M2 receipts are unchanged. Matched M2 measurements below are read from
the M2 receipt; follow-up values are from the final frozen source in the new
receipt directory.

## 1. Executive summary

- **Expanded projection/session contracts are closed.** Valid expanded JS and
  Python corpora now return `Complete` with zero diagnostics for Surface and
  Outline, exact source token inventories (`tree.root.token_count == lexed
  tokens`), lossless/schema-valid trees, fresh/session initial parity, and
  fresh/session post-edit parity on both languages. Previously they returned
  `Recovered` with 4/13 diagnostics and mismatched session trees.
- **Projection/session computation gaps were removed.** A borrowed
  whole-document projected fast path (`document_projected.rs`) runs clean
  projection plans once over the original token slice with cut ranges, avoiding
  the per-item driver. Projection tree rewriting prunes non-overlapping
  subtrees, preserves Arc identity, uses a forward token cursor, and owns
  zero-width layout tokens exactly at cut boundaries. On the Python Outline
  session probe, incremental time fell from 19,935 ns to 6,336 ns vs 17,655 ns
  fresh (**0.359×**, reused nodes 0→2, reparsed tokens 64→6).
- **Transparent-tier execution was specialized without changing grammar.**
  Transparent unit reductions now execute in place through a dedicated helper
  and parser arm, skipping generic node/materialization work, and lookahead is
  recomputed only after a shift. The generated grammar still emits 27,651
  logical actions on common JS, but common JS generated FullSyntax is 26.2%
  faster than the M2 window (2.78 ms vs 3.77 ms), and Python common FullSyntax
  is 27.8% faster (1.30 ms vs 1.80 ms). Matched generated/procedural ratios
  improved from 1.674× to 1.263× (JS Full), 2.370× to 1.363× (JS Outline),
  1.919× to 1.391× (Python Full), and 2.935× to 1.403× (Python Outline).
- **Fused runtime representation was evaluated and changed deliberately.**
  Three alternative layouts were measured on the same probes: u8 hot/cold
  (rejected: storage win but slower recognition), trimmed direct rows (rejected:
  storage neutral but no recognition gain), and direct-base u32 grid + fused
  recipe pool (**adopted**). Recognition fused/reference improved from 0.872×
  to 0.775× (fused 1.29× faster than reference; 1.15×→1.29× speedup). Fused
  semantic remains ~6.7% slower than the reference decoder, so this is not
  claimed as semantic parity. Storage is below dense on every measured grammar
  (75–81% of dense) but ~50% above M2's interned-directory layout
  (52–54% of dense); that explicit density/speed trade-off is recorded in §4.
- **Verification passes on the frozen source:** `tools/check.sh` PASS; full
  grammar-dev suite **275 passed, 0 failed, 21 ignored**; clippy default/
  analysis/grammar-dev `-D warnings` PASS; `cargo check --no-default-features`
  PASS; `deslop-please` default and grammar-dev both `ok`. No commit or push was
  made.

## 2. Source identity and measurement protocol

- Receipt directory:
  `.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-followup-20261219/`
- Base git HEAD remains `b4ce57932f62f00f770159a184792d6149294253` (dirty
  working tree; engine/grammar/tests/docs are largely untracked files).
- Toolchain recorded in `checkpoint/toolchain.txt`; source archive and
  per-file manifests in `checkpoint/` (`current-source-pre-benchmark.tar.gz`,
  `current-source-checkpoint.tar.gz`, `benchmark-source.sha256`,
  `source-manifest-*.sha256`, `git-state.txt`).
- Measurement protocol: release + `grammar-dev`, normal shared/unpinned host
  scheduling, single-threaded Rust test harness, interleaved paired samples
  where the probe supports it. Host/pressure snapshots were captured around
  each probe (`host_before.txt`, `pressure_before.txt`,
  `host_after_main.txt`, `host_*_concurrency.txt`, `host_*_f3_scaling.txt`,
  `host_*_contract_gap.txt`, `host_final.txt`). The host had an unrelated
  long-running 99%-CPU `grep` process and desktop load; absolute cross-window
  latencies are diagnostic, and matched ratios/within-window comparisons are
  preferred. No CPU pinning or hardware gate was applied.
- Working-tree delta relative to the M2 source archive: 22 source files
  changed, +1,457/-587 lines (including the new `document_projected.rs` and
  `javascript/generated/boundary.rs`), plus tests/probes and this report.

## 3. What changed

### 3.1 Projection and session contract closure

- **JavaScript item boundaries:** added grammar-aware
  `src/engine/frontends/javascript/generated/boundary.rs` replacing the flat
  brace/semicolon split. It follows statement forms (`do ... while (...) ;`,
  `try/catch/finally`, `if/else`, loops, `switch`, `class`/`function`, and
  nested arrow blocks) and stops after the statement's final syntax token
  without consuming following trivia; a malformed do-while without `;` no
  longer swallows the next statement.
- **Python layout item boundaries:** `python/generated/layout.rs` now treats
  `with`/`try` as compound items and recognizes `try` continuation clauses
  (`except`/`else`/`finally`) alongside `if` (`elif`/`else`), preserving
  multi-clause suites for the item driver.
- **Projection tree rewrite:** `projection.rs` gained `project_cut_fields_pruned`
  with sorted cut-span pruning, Arc reuse for untouched subtrees, deferred
  output-vector allocation, a forward token cursor for cut slices, and exact
  zero-width token ownership. Interior synthetic zero-width tokens are always
  preserved; only boundary tokens (e.g. consecutive Python DEDENTs) are matched
  against the collapsed cut node's leaf counts. This fixes both missing
  Python INDENT/DEDENT tokens and duplicate boundary tokens, making the root
  token inventory exact.
- **Borrowed projected fast path:** `coretree_input.rs` prepares a borrowed
  mapped view directly from original tokens plus cut ranges, with collapsed
  trivia/indices and no intermediate mapped-token vector.
  `semantics::parse_bound_entry_projected_clean` runs the fused CoreTree entry
  once over that view. `src/engine/document_projected.rs` selects the
  whole-document projected clean path for Surface/Outline, applies pruned
  projection only when cuts exist, and returns `None` on any dirty/recovered/
  ambiguous/structural failure so the canonical item driver retains recovery
  and fallback identity. JS/Python generated document hooks use it; item
  drivers skip projection rewrite when no cuts are present.
- **Regression coverage:** `tests/generated_frontend_coverage.rs` now enforces
  Complete/zero-diagnostic/lossless/schema/token-count contracts across all
  Surface/Outline expanded corpora, nested Python suites, and fresh/session
  parity + unchanged-item reuse for body/tail edits in JS and Python.

### 3.2 Execution and runtime representation

- **Transparent reduction specialization:** `coretree_binding.rs` exposes an
  inline `is_transparent_production`; `coretree_reduce.rs` adds
  `transparent_reduction` (in-place top-state GOTO update with unchanged RHS
  value/trivia); `coretree_parser.rs` routes transparent productions directly
  and keeps lookahead/local token index updated only on shifts. Profile updates
  are skipped on the transparent inner loop; reduced materialization/branch
  overhead lowers full-tree latency without changing grammar/action counts.
- **Hybrid fused table layout:** `FusedTables` now stores a direct row-major
  `u32` base-cell grid plus a deduplicated 64-bit fused-recipe pool indexed by
  a 28-bit recipe ID tag in fused grid cells. Base cells (error/accept/conflict/
  shift/direct reductions) fit in 32 bits and need one direct load; only fused
  chain cells fetch a recipe. `semantic_dispatch` and recognition kernels keep
  the same logical contract; exactness tests cover standard, canonical LR(1),
  deep/large chains, and capacity boundaries. `base_grid_bytes()`/
  `recipe_pool_bytes()` expose storage breakdowns for probes.
- The M2 `compact_fused` directory interning and the exploratory prototypes
  are not retained in the final code; exploratory raw logs and notes are in
  `exploratory/`.

## 4. Measured results (M2 vs follow-up)

### 4.1 Runtime artifact footprint (bytes)

| Grammar | M2 fused | Follow-up fused | Dense | M2 % dense | Follow-up % dense |
|---|---:|---:|---:|---:|---:|
| JS subset LALR | 64,760 | **97,864** | 122,208 | 53.0% | 80.1% |
| Python subset LALR | 84,776 | **127,112** | 157,718 | 53.8% | 80.6% |
| JS subset canonical LR(1) | 457,920 | **698,024** | 873,336 | 52.4% | 79.9% |
| Python subset canonical LR(1) | 368,656 | **562,104** | 713,130 | 51.7% | 78.8% |
| Rust stress LALR | 99,780 | **143,500** | 190,402 | 52.4% | 75.4% |
| C stress LALR | 89,690 | **130,988** | 168,012 | 53.4% | 78.0% |
| C++ stress LALR | 133,394 | **195,444** | 249,978 | 53.4% | 78.2% |
| C# stress LALR | 158,482 | **234,544** | 301,856 | 52.5% | 77.7% |

Semantic metadata follows the fused layout (`semantic_bytes` 98,416 B JS
LALR; 127,772 B Python LALR). The adopted hybrid keeps fused storage below
dense on every grammar but gives up roughly half of M2's compression win;
this is an explicit runtime-vs-density trade-off, not hidden. Exploratory
comparison (`exploratory/README.md`): u8 hot/cold used 48,736 B JS but made
fused recognition slower than reference; trimmed rows used 63,892 B JS but
gave essentially no recognition gain.

### 4.2 Common workloads (p50 ns, interleaved samples)

| Case | M2 generated | Follow-up generated | Δ generated | M2 gen/proc | Follow-up gen/proc |
|---|---:|---:|---:|---:|---:|
| JS FullSyntax 24,320 B | 3,767,268 | **2,778,821** | −26.2% | 1.674 | **1.263** |
| JS Outline 24,320 B | 4,934,246 | **2,784,172** | −43.6% | 2.370 | **1.363** |
| Python FullSyntax 4,096 B | 1,798,853 | **1,298,722** | −27.8% | 1.919 | **1.391** |
| Python Outline 4,096 B | 2,773,479 | **1,300,074** | −53.1% | 2.935 | **1.403** |
| Expanded JS FullSyntax 20,896 B | 5,464,853 | **3,724,632** | −31.8% | 1.987 | **1.394** |
| Expanded Python FullSyntax 11,696 B | 2,927,001 | **2,127,803** | −27.3% | 2.112 | **1.573** |

Outcomes are `Complete`, 0 diagnostics, with unchanged logical steps on the
common 24 KB JS corpus (`27,651` logical actions; `20,738` reductions;
`23,298` physical dispatches; `4,353` fused batches). The common JS Outline
now uses 9,728 collapsed tokens / 21,251 projected steps and 256 opaque
regions, retains 368,680 B, and is no longer slower than FullSyntax. Allocations:
JS Full 1,319,345 B (M2 1,262,537 B), JS Outline 1,526,145 B (M2 3,194,405 B,
−52%), Python Full 440,028 B (M2 406,260 B), Python Outline 440,028 B (M2
1,120,960 B, −61%). Remaining projection allocation overhead is in the
tree-rewrite/replacement step, not the parser driver.

### 4.3 Stage attribution and fused layout

| Stage (common JS 24,320 B) | M2 p50 | Follow-up p50 | M2 fused/ref | Follow-up fused/ref |
|---|---:|---:|---:|---:|
| Recognition reference | 248,635 ns | 218,714 ns | — | — |
| Recognition fused | 216,922 ns | **169,551 ns** | 0.872 (1.15× faster) | **0.775 (1.29× faster)** |
| Semantic reference | 3,120,053 ns | 2,073,257 ns | — | — |
| Semantic fused | 3,315,324 ns | **2,212,285 ns** | 1.063 | **1.067** |

Semantic fused remains ~6.7% slower than the reference semantic decoder on the
matched stage probe, despite faster recognition; closing that residual decoder
gap is a next priority. The F3 scaling harness reproduces the same picture
(`current_f3_scaling.log`: semantic reference 2,146,545 ns vs fused 2,204,170 ns
at 64 runs; full-tree generated 2,767,013 ns vs procedural 2,181,018 ns).

### 4.4 Expanded projection and session parity

| Probe | M2 | Follow-up |
|---|---|---|
| Expanded JS 653 B Outline/Surface | Recovered, 4 diagnostics; 219,279 / 221,050 ns p50 | **Complete, 0 diagnostics; 123,278 / 123,779 ns p50**; 1 opaque, 426 tokens, 1,164 steps |
| Expanded Python 731 B Outline/Surface | Recovered, 13 diagnostics; 210,817 / 210,604 ns p50 | **Complete, 0 diagnostics; 141,231 / 140,725 ns p50**; 2 opaque, 382 tokens, 1,098 steps |
| Expanded JS/Python Full sessions | Initial tree mismatch; after edit Recovered with 4/13 diagnostics | **Initial tree equal; post-edit Complete, 0 diagnostics, tree equal, fallback=None** (`observed_contract_gaps_after_fix.log`) |
| Python Outline session 121 B | 19,935 ns vs 21,331 ns fresh (0.935×); reused 0, reparsed 64 tokens | **6,336 ns vs 17,655 ns fresh (0.359×); reused 2 nodes, reparsed 6 tokens** |
| Python Full session 121 B | 6,807 ns vs 23,738 ns (0.287×); reused 2, reparsed 6 | **6,449 ns vs 19,448 ns (0.332×); reused 2, reparsed 6** |
| JS Full session 24,320 B | 414,833 ns vs 3,263,102 ns (0.127×); reused 767, reparsed 14 | **442,112 ns vs 2,444,688 ns (0.181×); reused 767, reparsed 14** |

Expanded valid JS/Python Outline/Surface now agree with procedural status and
diagnostics; persistent projection/session tests enforce exact token counts and
fresh/session tree equality after body and tail edits.

### 4.5 Concurrency (shared host, no counting allocator)

`current_concurrency_benchmark.log` reports paired wall-clock throughput for
1/2/4 threads. At 4 threads, generated JS common improved from 815.4 to
1,224.9 ops/s, Python generated expanded from 6,526.9 to 10,638.6 ops/s, and
mixed generated (2 JS + 2 Python) from 803.9 to 1,209.9 ops/s vs M2 (procedural
comparators also shifted with host load; compare within-window ratios and treat
cross-window absolute values as diagnostic).

## 5. Verification and artifact map

- `tools/check.sh`: PASS — output captured in `verify_check_sh.log`; final
  chain statuses `CHECK:0`.
- Full `cargo test --features grammar-dev -- --test-threads=1`: **275 passed,
  0 failed, 21 ignored** in `verify_all_grammar_tests.log` (`FULLTEST:0`).
- `cargo clippy --all-targets` default/analysis/grammar-dev `-D warnings`:
  PASS (`verify_clippy_default.log`, `verify_clippy_analysis.log`,
  `verify_clippy_grammar.log`; `CD:0`, `CA:0`, `CG:0`).
- `cargo check --no-default-features`: PASS (`verify_no_default_check.log`);
  `deslop-please` default + grammar-dev: both `ok`
  (`verify_deslop_default.log`, `verify_deslop_grammar.log`).
- Architecture rules, including file-size review band and no-cycle module
  graph: PASS (extracted projected fast path and moved accepted-branch outcome
  helper to keep modules cohesive and acyclic).
- Raw receipts in the new receipt directory: main benchmark, concurrency, F3
  scaling, contract-gap-after-fix, exploratory logs, host/pressure snapshots,
  verification logs, source manifests/archives. The M2 receipt and historical
  references were not modified.

## 6. Rolling ROI ranking and next steps

| Priority | Opportunity | Impact / confidence | Effort / complexity / risk | Next action |
|---|---|---|---|---|
| 1 | Transparent-tier computation amplification | High / high: same 27,651 logical actions and 20,738 reductions vs procedural 6,912 actions; semantic remains the dominant core cost | Medium / medium / medium | Prototype grammar lowering / nullable-unit elimination or a specialized transparent-plan executor; validate matched actions, reductions, latency, and exact tree parity |
| 2 | Semantic fused decode parity | Medium-high / high: fused is still ~6.7% slower than reference semantic despite faster recognition | Medium / medium / low-medium | Specialize base-cell direct decode/pending cursor and evaluate fused-cell recipe branch; keep reference fallback contract |
| 3 | Projection allocation and incremental reuse | Medium-high / high: Outline now near Full latency and sessions reuse items, but Outline allocates ~16% more than Full JS and expanded projected latency still trails procedural | Medium-high / medium-high / medium | Remove rebuild allocations in opaque replacement / share projected document execution for sessions; measure retained/peak/alloc separately |
| 4 | Real-world language generality and Tree-sitter observable contracts | High / medium: current work is on generated subsets; broader syntax/contract coverage is required for replacement positioning | High / high / medium | Expand real-world corpora/differential probes while preserving Complete/recovery/incremental/projection contracts |
| 5 | Fused table density/speed balance | Medium / high: adopted hybrid is 75–81% of dense vs M2 52–54%; u8/trimmed alternatives were rejected on measured trade-offs | Low-medium / medium / low | Keep hybrid unless strict table-density target returns; explore adaptive/bit-packed layout only with matched recognition+semantic evidence |

No production default, commit, push, or publication was made. Remaining
unverified risks: shared-host timing variance; hybrid table storage increase
is a deliberate trade-off; semantic fused is still slower than reference; full
expanded projection latency remains above the procedural comparator even though
validity/parity gaps are closed.
