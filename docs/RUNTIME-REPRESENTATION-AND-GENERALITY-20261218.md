# Research Iteration 2 — Runtime Representation and Cross-Language Generality

**Opened:** 2026-12-18, after closing the semantic-execution/representation
iteration (`docs/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md`).  
**Status:** OPEN — first implementation slice landed 2026-12-18 (see progress
update at end). **Previous iteration:** CLOSED; change-frozen except for
regression fixes with evidence.  
**Consolidated starting baseline:**
`docs/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md` and
`.cache/code-parser-20261215/phase12-20261217/receipts/iteration-close-baseline-20261218/`.

**North star:** a parser framework that can replace Tree-sitter for real
grammars, not a faster benchmark for generated JavaScript. Recognition fusion
is not the product goal; representation choices must make new language
frontends faster, smaller, and more incremental without hand-writing a new
optimization per language.

**Not in this iteration without new evidence:** further zero-copy input
micro-tuning, speculative fallback tuning, fusion-kernel micro-optimization, or
a wholesale CoreTree arena migration. Those are closed or parked decisions from
the previous iteration; revisit only if a new measured bottleneck contradicts
the baseline.

Two directions run in parallel. Neither is required to preserve current
implementation choices, and neither may change production defaults without
evidence and contract verification.

## Direction A — Runtime action/GOTO/fused instruction representation

### Starting evidence (from the consolidated baseline)

- On generated `js_subset`: dense 42,240 B, compact 15,856 B (37.5% of dense),
  fused recognition 162,304 B (3.84× dense, 10.24× compact), fused semantic
  162,624 B. Fusion covers only 664/6,525 cells (10.18%).
- On four cross-language stress grammars (rust/c/cpp/csharp): dense
  168–302 KB, compact 30–58 KB, fused recognition 677–923 KB, semantic
  678–924 KB; fused/dense 3.8–4.1×, fused/compact 16–26×; fused-cell coverage
  2.85–6.53%; semantic metadata is within ~0.1% of recognition fused size.
- Fused construction is ~0.7–1.1 ms, whereas semantic fused is ~0.67–1.02 ms;
  stress table build itself is 0.58–1.30 s and lifecycle allocation is
  437–604 MB over three table/fused/semantic build cycles. Table build cost
  and memory are part of this direction, not just steady-state footprint.
- `storage_bytes()` measures `Vec` capacity, not logical bytes. The JS subset
  fused cells vector has length 9,344 and capacity 18,560 (45% spare) because
  the synthetic fallback row is pushed after an exact
  `state_count × stride` reservation. GOTO columns are padded to a power-of-
  two state stride and use `u16` sentinel cells for every nonterminal/state
  column. These are hypotheses to decompose, not accepted fixes yet.

### Research questions

1. **Separate logical representation from allocation behavior.** Measure
   logical cells, actual capacity, table header/metadata, action/GOTO rows,
   production arrays, fused instruction cells, semantic program cells, and
   conflict/fallback cells. Determine how much of the 3.8–4.1× amplification
   is representation width (64-bit cells for sparse coverage), dense padding
   (stride power-of-two, synthetic rows/columns), GOTO column padding, or
   allocator/capacity behavior.
2. **What must be stored per runtime table?** Compare current dense/fused
   layouts against representations that encode only observed/needed cells:
   row-default plus exception/index lists, sparse row spans, compact opcode
   streams with offsets, shared/interned fused constant-reduction programs,
   adaptive widths (`u8`/`u16`/`u32`), separate action/GOTO/semantic planes,
   and optional construction of semantic metadata only when a semantic parser
   is requested. Preserve the full parser feature matrix or record the exact
   semantic cost separately.
3. **Keep the common execution path efficient.** Any compact representation
   must be evaluated on lookup cost, branch/GLR behavior, `parse_lr` vs fused
   execution parity, and step/work counters. A smaller table is not a win if
   it turns common action lookup into a slower multi-step decode; conversely,
   a larger table is not justified only by a recognition microbenchmark when
   semantic construction dominates full parsing.
4. **Construction and lifecycle.** Evaluate build latency and peak allocation
   for large grammars, not only final retained bytes. Decide whether fused
   programs should be built lazily, per entry, or on demand for semantic use,
   and whether metadata can be shared across frontends/grammar instances
   without violating ownership or checkpoint contracts.
5. **Incremental/checkpoint interaction.** Confirm that runtime tables remain
   immutable shared artifacts and that no representation changes alter
   checkpoint state/session ownership, artifact digests, validation, or
   unsupported-grammar fallback behavior.

### Candidate directions (to test, not commit to)

- **Measurement first:** add footprint accounting that reports logical bytes
  and capacity separately for every table component, then profile table
  lookup/construction on js_subset and the four stress grammars.
- **Sparse-thin fused cells:** keep compact action/GOTO data compact and store
  fused operations only for cells that actually fuse, indexed by row spans or
  a compact table; bound fallback scan cost and preserve fused/reference
  parity.
- **Packed adaptive cell format:** reduce cell width or split opcode/operand
  planes where grammar limits allow, with explicit overflow/fallback paths and
  no unsafe code (library rule).
- **Lazy/on-demand semantic metadata:** construct semantic tables only for
  semantic sessions; compare semantic path latency versus memory savings and
  ensure recognition-only sessions never pay semantic build/allocation.
- **Construction/reservation repair as a controlled experiment:** quantify
  the capacity-doubling contribution separately from structural redesign;
  do not mistake a capacity fix for solving sparse representation.

### Required evidence before accepting a change

- Exact footprint decomposition (logical, capacity, retained, peak, build
  allocation) for JS subset and stress grammars.
- Throughput and work-counter parity on reference vs fused and semantic paths,
  including GLR/conflict grammar behavior and a large-input size sweep.
- Full correctness suite: generated table freshness, grammar qualification,
  recovery/lossless/schema tests, incremental/session checkpoint tests, clippy
  all feature sets, architecture/no-unsafe rules, and `tools/check.sh`.
- If supported, cross-language frontend evidence (Direction B) showing the
  representation is core-owned, not a JS-only special case.

## Direction B — Cross-language framework generality

### Starting evidence and ownership map

Recent gains are proven on generated JavaScript. The current split is:

**Core-owned / reusable mechanisms (already generic or mostly generic):**

- `Frontend` capability surface (`parse_document`, optional fast whole-document
  hook, optional incremental/session hooks, reuse hooks) and the shared module
  driver in `engine::frontend::parse_lexed_module`.
- Speculative whole-document execution wrapper in `engine::document_fast`
  (`try_fast_document`): bounded budget, optional fallback, validated document
  handoff, flag stamping, and final normalization/schema validation.
- Shared parser/semantic core: `SalvagedPrefix` production in
  `coretree_parser`/`coretree_reduce`, item child ownership/flag stamping,
  lossless token budget accounting, `GrammarSchemaBinding` validated entry
  binding, generated table/fused table construction, and recovery diagnostics
  types.
- Zero-copy prepared input (`BorrowedMappedInput` in `coretree_input`,
  parameterized by binding/table/token mapping) and shared `DocumentParse`
  complete/`resume_token` contract.
- Shared runtime table/fused representation code (`grammar/runtime/...`),
  independent of JavaScript node/token vocabulary.

**Still frontend-specific or feature-coupled:**

- `engine/frontends/javascript/generated/document.rs`: validates recovered
  program outcomes, maps JS diagnostics to top-level items, stamps JS recovered
  flags, accounts JS item/suffix token slots, and computes raw resume index for
  the JS generated frontend.
- `engine/frontends/javascript/generated/binding.rs` and
  `frontends/javascript/generated/mod.rs`: JS schema/node kinds, terminal
  mapping, recovery policy, entry artifact/table registration, generated
  frontend identity.
- JS tokenizer/scanner, green tree vocabulary, production behavior,
  statement-list reuse hooks, and JS-specific fast-document/fallback test
  fixtures.
- Feature-gated assumptions: e.g. `release_token_slots` is currently
  `cfg(feature = "grammar-dev")`; test registry expectations and generated
  table availability differ between default and `grammar-dev`. These are
  framework boundary issues to make explicit, not constants to bake into a
  second frontend.
- Any future grammar's recovery-to-top-item mapping and node vocabulary needs
  a documented contract before it can reuse recovered whole-document acceptance
  and prefix resume.

### Research questions

1. **What is the minimal core contract a new grammar/front-end must implement
   to get the same benefits automatically?** Separate (a) generic parser core
   behavior, (b) grammar/schema binding provided data, (c) frontend driver
   hooks. Do not add a new trait layer until a second real consumer needs the
   seam; prove it on an existing second grammar/front-end first.
2. **Can recovered-tree validation and prefix diagnostics mapping be driven by
   binding/schema metadata instead of JS-local code?** Identify which checks
   are grammar-independent (width/coverage/child containment/diagnostic slot/
   token accounting) and which require node-kind/recovery-policy data.
3. **Can a non-JS generated frontend use the same whole-document fast path,
   validated recovered reuse, prefix salvage, zero-copy input, compact/fused
   tables, and incremental/session contracts without copying JS code?** Build
   or extend a second frontend/grammar experiment through existing
   registration and binding mechanisms; if the core driver needs a small
   callback, keep it generic and verify both languages.
4. **Which runtime table choices above depend on frontend specifics?** Keep
   table representation grammar/runtime-owned; node construction and recovery
   diagnostics frontend-owned. Ensure table APIs do not leak JS assumptions
   (terminal count limits, production limits, conflict assumptions).
5. **Feature and test topology:** define how default features, `grammar-dev`,
   alternate grammars and generated artifacts interoperate, with no
   feature-specific dead code, no duplicated parser loops, and no hidden
   registry expectations. Ensure a new language can opt into each capability
   independently (fast path, recovery reuse, tables) and reports clear
   fallback reasons when unsupported.

### Generality acceptance criteria

- Second grammar/frontend demonstrates the same correctness/recovery/lossless/
  incremental/resource contracts as generated JS, with differential mutation
  parity against canonical item parsing.
- Core-vs-frontend ownership is documented and code paths are shared; no
  copied JS `document.rs` logic or parallel parser/reducer loop.
- New grammars inherit the capability by implementing documented metadata/
  hooks, not by editing JS-specific branches in the parser core.
- Performance table evidence for the second grammar is compared to this same
  consolidated baseline, with its own table footprint and throughput reported
  rather than extrapolated from JS.

## Parallel execution order

1. Baseline decomposition and runtime footprint accounting (A) alongside
   ownership/contracts inventory and second-frontend smoke experiment (B).
2. Prototype the smallest sparse/lazy table representation (A) and the
   smallest generic recovery/reuse seam proven by a second grammar (B);
   compare against the current baseline before changing defaults.
3. Keep independent measurements and receipts; do not mix speedups from
   separate harnesses. Only promote choices supported by exact parity,
   resource accounting, and cross-language evidence.

## Recording conventions for this iteration

- New measurement receipts go under a fresh timestamped directory; link raw
  logs, commands, host state before/after, and exact feature flags.
- Mark investigations as exploratory until parity and resource evidence exist;
  record failed/negative representations too (the previous iteration's
  retained report is the model).
- No commit/push/publish or production-default change from this iteration
  without explicit authorization.


## Progress update — 2026-12-18 (first implementation slice)

See `docs/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md` and receipts
`.cache/code-parser-20261215/phase12-20261217/receipts/runtime-representation-generality-20261218/`.

- **Direction A implemented:** exact unpadded rows/GOTO + tagged `u32` cell
  directory with sparse `u64` fused instruction pool + exact-capacity shrink.
  Fused table footprint vs the closed baseline drops 73–81% and is now below
  dense action/GOTO bytes on `js_subset` and all four stress grammars (2.5–4.9×
  the compact serialization artifact, down from 10–26×). Recognition remains
  faster than reference and full-tree generated/procedural ratio is unchanged
  within shared-host noise, but the directory indirection reduces micro-loop
  fused advantage; semantic/full trade-off and residual compact gap are
  recorded explicitly. Next A experiment is row-default/sparse base directory
  or branch-avoiding directory lookup, not another fused-pool tweak.
- **Direction B implemented:** whole-document recovery/prefix validation and
  accounting moved into core `engine::document_fast`, exposed as
  `grammar::semantics::parse_generated_document`; JS adapter reduced to 28
  lines; `with_flattened_sequence_kinds` made public; complete-document width
  guard added. Independent `tiny-calc` language proof
  (`tests/runtime_generality_second_language.rs` + support module) owns its
  spec/lexer/grammar/binding and exercises clean, recovered, prefix-resume and
  fallback paths with exact parity against canonical item parsing.
- Residual/open: core generated-document API still gated by `grammar-dev`;
  checkpoint/session adapters not yet unified; A's branchy lookup is a
  measured trade-off to optimize/compare; default production frontends and
  their committed contract are unchanged. No commit/push/publish.

## Progress update — 2026-12-18 (second implementation slice)

See `docs/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md` and receipts
`.cache/code-parser-20261215/phase12-20261217/receipts/runtime-density-python-20261218/`.

- **A — information density:** moved fused cell directory from tagged pointers
  to interned-cell dictionary (`u16` directory + deduplicated `u64` dictionary,
  exact capacities). Only 2.3–3.8% of grid cells have distinct execution values;
  fused storage is now 23,326 B (JS), 89,690–158,482 B (stress) — down 82.8–87.0%
  from closeout baseline, ~0.52–0.55× dense, 1.47–3.35× compact. Full-tree
  generated/procedural ratio remains noise-equivalent (1.42–1.46×), but
  two-load lookup costs ~10–15% recognition micro-stage speedup versus tagged
  sparse; storage/lookup/cache tradeoff and bit-packed lower-bound next step
  recorded. Production defaults unchanged.
- **B — second generated frontend:** registered `python-generated` (`grammar-dev`)
  with Python layout normalization (NEWLINE/INDENT/DEDENT/EOF and item-boundary
  splitting), checked-in Python subset table and schema binding; clean,
  recovery, fail-closed projection, and incremental session tests pass.
  Document fast path matches canonical item driver exactly for clean/recovered/
  malformed inputs; layout incremental token diff enables checkpoint/node reuse
  on append/replacement with fresh-parse parity. Performance baseline (ignored
  probe) is 1.7–1.9× slower than procedural Python on shared host. Details and
  all receipts in `docs/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md`.


## Final continuation (2026-12-18/19): density + Python generated frontend completed

- **A (runtime information density):** interned-cell fused tables retained;
  directories are exact-grid `u16` -> unique `u64` cells, fused chains sparse,
  GOTO transposed exact-size, with exact storage accounting. Both subset
  grammars were rewritten to unambiguous precedence tiers: JS 255 states /
  Python 274 states, **0 stored conflicts** (previously 1,539/1,258 canonical
  states and 561/598 conflicts with ambiguity-driven construction); canonical
  LR closure now uses precomputed suffix FIRST sets and hash state lookup, and
  qualification dropped from ~941 s to ~66 s debug. Final artifact footprint in
  `tiered_perf.log`: JS fused 64,760 B vs dense 122,208 B (0.530x) and compact
  33,040 B; Python fused 84,776 B vs dense 157,718 B (0.537x) and compact
  32,264 B. Density ratios are stable; absolute growth reflects expanded
  syntax coverage.

- **B (second generated frontend):** `python-generated` now supports lossless
  layout normalization, incremental lexing/resume, genuinely selective
  Surface/Outline projection (visible headers + explicit opaque cut regions),
  incremental projected session edits (`parse_item_plan`), expanded real
  syntax/corpus coverage including compound comparisons, and exact
  fast-document/canonical parity. Shared mechanisms are exercised by two real
  languages. Final shared-host release probes: generated vs procedural Python
  2.26-2.36x, JS 1.89-2.34x (generated allocates less total bytes); Python
  incremental session edit 0.309x fresh time with ~3.4% bytes lexed and
  checkpoint reuse. Production defaults, procedural JS and public
  contracts unchanged (procedural Python only gained compound-comparison
  parsing for corpus parity); no commit/push.

- Canonical report: `docs/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md`;
  receipts: `.cache/code-parser-20261215/phase12-20261217/receipts/runtime-density-python-20261218/`.
