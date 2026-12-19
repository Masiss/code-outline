# Runtime Representation & Cross-Language Generality — First Results (2026-12-18)

Status: first implementation slice of the open iteration
`docs/RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md`, measured against the
closed iteration baseline (`docs/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md`).
Production defaults and public parse results are unchanged. All changes are
uncommitted.

Receipts:
`.cache/code-parser-20261215/phase12-20261217/receipts/runtime-representation-generality-20261218/`
(`runtime_artifacts_after.log`, `f3_after.log`, `stress_after.log`,
`host_final_before.txt`, `host_final_after.txt`).

## A. Runtime table representation

### What changed

Before: `FusedTables` stored one `u64` per cell in a dense matrix padded to
`next_power_of_two(terminal_count + 1)`, plus a synthetic error row; GOTO stored
`u16` columns padded to `next_power_of_two(state_count)`. The initial
`Vec::with_capacity(state_count * stride)` did not include the synthetic row, so
pushing it doubled cell capacity. Fused metadata therefore reported 3.8–4.1×
dense and 10–26× compact bytes while only 2.9–10.2% of cells were fused.

Now (`src/engine/grammar/runtime/compact_fused.rs`,
`compact_fused/tables.rs`, `compact_fused/kernel.rs`,
`compact_fused/semantic_program.rs`):

- **Unpadded sentinel rows/columns.** Cell rows use exact stride
  `terminal_count + 1` (final column is the error sentinel); the final row is
  the synthetic GOTO-fallback state. GOTO columns are transposed with exact
  `lhs × state_count` addressing (no power-of-two state padding). Kernel and
  semantic lookup use direct index arithmetic; synthetic GOTO targets still
  read an error cell without a hot-path branch.
- **Tagged cell directory + sparse fused pool.** The dense cell array is `u32`:
  normal cells hold their 32-bit base cell directly; fused cells hold a tagged
  index (`kind == 0xF`, payload `index << 4`) into a separate `Vec<u64>` that
  stores only fused instruction chains. The pool is shrunk to exact length
  after construction. Semantic tables reuse the same directory and only add
  the existing constant-target metadata.
- **Exact accounting.** `cell_bytes` and `storage_bytes` now report directory,
  fused pool, and GOTO bytes separately; on supported tables they are equal
  after the exact-capacity build (asserted in `core_grammar_fused`).
- All safety/portfolio rules hold: no `unsafe`, no new dependencies, no change
  to reference/fused outcome semantics, `parse_lr_fused` fallback behavior,
  semantic operation counts, or schema/session contracts.

### Footprint result (fresh post-change run)

| Grammar | Dense | Compact artifact | Old fused | New fused | Reduction vs old | New / dense | New / compact | New semantic |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `js_subset` | 42,240 | 15,856 | 162,304 | **40,006** | **-75.3%** | 0.947× | 2.52× | 40,326 |
| `rust_stress` | 190,402 | 29,772 | 766,976 | **146,724** | **-80.9%** | 0.771× | 4.93× | 147,472 |
| `c_stress` | 168,012 | 37,628 | 676,864 | **138,268** | **-79.6%** | 0.823× | 3.67× | 138,980 |
| `cpp_stress` | 249,978 | 49,388 | 841,728 | **206,420** | **-75.5%** | 0.826× | 4.18× | 207,312 |
| `csharp_stress` | 301,856 | 58,086 | 922,624 | **246,888** | **-73.2%** | 0.818× | 4.25× | 247,832 |

- Fused tables are now below the dense action/GOTO baseline and 73–81% smaller
  than the previous fused representation; semantic metadata adds only
  `production_count × 4` bytes (320–944 B).
- JS subset: 26,864 B directory + 5,312 B fused pool + 7,830 B GOTO = 40,006 B.
  Fusion still covers 664/6,525 cells (10.18%).
- Remaining amplification vs compact artifact (2.5–4.9×) is now mostly the
  dense `u32` directory (~58–67% of storage) and GOTO matrix; the generated
  compact artifact uses row-default/exception encoding and deduplicated action
  cells. Further reduction would require a sparse/row-default directory with a
  measured lookup cost, not another fused-pool tweak. This is the next
  representation experiment if compact parity is required.

### Execution trade-off (measured, not hidden)

The sparse directory adds one load and a potentially unpredictable
fused/non-fused branch per cell fetch compared with the old inline 64-bit cell.
On the current shared host (very noisy absolute times; use ratios and the
matched procedural/reference control):

- **Full 24.32 KB tree (F3, generated vs procedural):** final window ratio
  **1.482×** (3.990 vs 2.691 ms), prior post-change window **1.399×**,
  closing baseline **1.427×**; generated full-tree allocation/retained/tree
  bytes and work counters are unchanged. End-to-end full-tree ratio is within
  host noise of baseline.
- **Recognition control (reference vs fused):** final 192,106 vs 112,762 ns
  (fused/ref **0.587**, ~1.70× faster); prior tagged windows 0.585–0.587 vs
  closing baseline 0.487 (~2.05×). Recognition remains faster than reference
  but the fused advantage is reduced by the directory indirection.
- **Semantic control:** final 3.369 vs 3.583 ms (fused/ref **1.064**); prior
  tagged window 1.075; closing baseline 0.965 / unpadded dense 1.021. Semantic
  fused stage currently incurs ~6–8% overhead vs reference in these windows,
  though full-tree ratio remains unchanged.
- **Stress LR x32 (fused/ref):** final rust 0.491 (2.04×), c 0.572 (1.75×),
  cpp 0.738 (1.35×), csharp 0.493 (2.03×); previous tagged window essentially
  the same; closing dense-fused ratios were 0.394 (2.54×), 0.444 (2.25×), 0.621
  (1.61×), 0.393 (2.54×). Fused execution is still faster than reference on all
  four, but its relative advantage drops ~15–27% on these tiny micro-loops.
  A future latency-priority option is the dense unpadded layout (less branchy,
  ~58–70% reduction) or a lookup design that avoids the branch/mispredict.
- Build/lifecycle: fused pool shrink adds one small copy on table build;
  stress lifecycle table-build cost remains dominated by grammar table build,
  and fused/semantic build allocations remain tiny relative to parsed trees.
- All fused correctness tests pass, including exact outcome parity across
  standard, canonical LR(1), large/deep production chains, production-ID
  boundaries, and semantic storage accounting.

## B. Cross-language framework generality

### What moved to core / became reusable

The whole generated-document transform was extracted from the JavaScript
generated frontend into the backend-neutral core:

- **Core (`src/engine/document_fast.rs`, 472 lines):** now owns raw resume
  index validation, prefix accounting/token-slot release, prefix diagnostics
  mapping and recovered-item stamping, full recovered-document validation,
  clean-prefix salvage validation, and the complete `parse_generated_document`
  orchestration (`parse_bound_entry_fused_clean` → clean/complete/recovered/
  prefix/branch fallback). Generic functions are gated with `grammar-dev` so
  default/no-default builds remain unaffected.
- **Public generated-frontend API:** `engine::grammar::semantics::parse_generated_document`
  is the shared entry point for a generated grammar frontend; it takes table,
  schema binding, language spec, source/tokens/plan/budget, fused semantic
  tables, and a terminal mapper. It validates complete-tree width before
  accepting a clean result (new guard caught by the second language).
- **Schema binding capability:** `GrammarSchemaBinding::with_flattened_sequence_kinds`
  is now public (`#[must_use]`), so a generated frontend outside the JS module
  can bind recursive sequence wrappers that must flatten into document
  children.
- **JS adapter (`src/engine/frontends/javascript/generated/document.rs`):**
  reduced to 28 lines, passing only JS artifacts and `map_terminal` to the core
  function. No recovery/document algorithm remains JS-specific there.

### Second-language proof (`tests/runtime_generality_second_language.rs`)

A new independent **`tiny-calc`** language in `tests/support/tiny_second_language.rs`
proves inheritance without JS imports or JS schema reuse:

- Own static `LanguageSpec` (own id/name, 7 node kinds, 3 fields, 7 custom token
  kinds), own lexer, own `Frontend` implementation, own grammar source/table
  build, own schema binding/recovery policy, and JS-free token mapping.
- Canonical item parser uses only `parse_bound_entry` per item; the fast
  frontend calls the shared core `parse_generated_document`.
- Test asserts the direct core path is actually exercised with expected usage:
  clean documents (`Complete`), recovered single/multiple errors (`Recovered`),
  clean prefix + canonical suffix resume (`Complete` with resume token), trivia
  only (`None` fallback), unrecoverable trailing incomplete item (`None`
  fallback).
- For every case, exact parity of tree (iterative structural comparison),
  status, diagnostics, `work.tokens`, `work.reparsed_tokens`, and
  `work.bytes_reparsed`; complete fast-path cases also assert `work.nodes <=
  canonical`; lossless and schema validation pass.
- `cargo test --features grammar-dev --test runtime_generality_second_language`
  passes; default/no-default builds pass.

### Remaining generality work

- The generic API is under `grammar-dev`; production registration of generated
  frontends still uses JS-specific artifacts. A second generated frontend is
  test-local today, not a production language.
- Checkpoint/session-native reuse and plan-specific projection hooks still
  have generated-frontend adapters (`GeneratedEntryAdapter`) separate from
  stateless whole-document recovery; unifying those contracts is next.
- Table representation decisions remain co-designed with JS/four stress
  grammars; future language frontends should inherit the table choices through
  `ParseTable`/binding APIs without JS assumptions (already true for the new
  independent language test).

## Verification and receipts

- `cargo check --no-default-features`: PASS.
- Focused tests: `core_grammar_fused` 5/5 + ignored manual probe,
  `semantic_representation_research` 4/4 + 3 ignored probes,
  `runtime_generality_second_language` 1/1.
- Full `tools/check.sh` passed (fmt, architecture rules, clippy
  default/analysis/grammar-dev, default/analysis tests, grammar qualification,
  package-list hygiene): `check_sh.log`.
- Complete release `grammar-dev` suite passed with no failures
  (`all_grammar_tests.log`), including fused tests (`fused_tests.log`),
  semantic-representation research correctness and the second-language test
  (`second_language_test.log`).
- `deslop-please` default and `--features grammar-dev` both passed
  (`deslop_default.log`, `deslop_grammar.log`); it still reports one stale
  allowed entry in `.deslop-allow`, intentionally not tightened here.
- Host caveat: final measurement window was slower/unpinned (load ~4.6/3.8/3.5
  before, ~4.4/3.8/3.5 after; 0.5–2.4 GiB available memory, desktop processes
  active; see `host_final_before.txt`/`host_final_after.txt`). Use ratios and
  repeat on a quieter dedicated host before migration/default decisions. No
  production default, commit, push, or publication.

## Next experiments (iteration remains open)

1. **A — hybrid row-default/sparse directory:** replace dense `u32` grid with
   row-default + exception cell directory or interned action-cell runs while
   retaining a direct hot path; compare footprint (target closer to compact
   artifact) against the current 6–8% semantic / 15–27% stress micro trade-off.
2. **A — lookup branch optimization:** evaluate whether decoupling fused
   pointer resolution or a dense-unpadded fallback for latency-critical sessions
   beats the tagged directory on matched interleaved runs.
3. **B — generic checkpoint/session adapter:** move validated prefix/checkpoint
   and reuse orchestration from generated JS adapters toward the same core
   contract, and add a second-language session test after a real consumer
   needs it.
