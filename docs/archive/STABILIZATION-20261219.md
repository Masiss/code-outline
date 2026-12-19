# Post-Research Architecture Stabilization — 2026-12-19

**Status:** S0–S4 implementation complete; full verification and matched
pre-stabilization-vs-final benchmark recorded in
`.cache/code-parser-20261215/phase12-20261217/receipts/stabilization-20261219/`.

This is the bounded stabilization authorized after
`docs/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md`. It preserves the
GreenNode/CoreTree lossless tree, schema, request/plan, budget/accounting,
source-map, projection and snapshot-sharing contracts. No structural core
rewrite, language-coverage expansion, new optimization campaign, commit, push,
or publish was performed.

## 1. Baseline and source identity

- Pre-stabilization baseline:
  `.cache/code-parser-20261215/phase12-20261217/receipts/structural-consolidation-and-nested-interpolation-20261219/current-source-checkpoint.tar.gz`
  SHA-256 `6d5fbb8be0d28f5f98dfbcb9e2380c52fd8336ca51b35becaec6ef7a9511df70`.
  Historical receipts were left untouched.
- Final reproducible source checkpoint, per-file manifest, toolchain/git state,
  raw logs, host/pressure snapshots and checksum list are in the stabilization
  receipt directory. Final archive SHA-256 is recorded in its `.sha256` file
  and in `receipt/README.md`.
- Benchmark protocol: release + `grammar-dev`, single-threaded probes,
  shared/unpinned host; full host/pressure snapshots before/after each phase.
  Runs are single-window per condition and are interpreted as matched evidence,
  not hardware-qualified claims.

## 2. S1 — Document orchestration consolidation

- `src/engine/document.rs` now owns the shared whole-document orchestration:
  speculative budget cloning, clean/recovered eligibility, resume/width
  validation, top-item flagging, item status flags, and the single
  `try_fast_document` fallback contract.
- `src/engine/document/generated.rs` owns generated frontend document
  dispatch for FullSyntax and Surface/Outline plans, sharing one
  `GeneratedDocumentContext` (validated table/binding/spec + fused tables) and
  one clean/projected/recovered path across JavaScript and Python.
- The previous duplicated `document_fast.rs` / `document_projected.rs` /
  per-language document adapters were replaced by this shared owner and thin
  `GeneratedDocumentLanguage` implementations in the two frontends.
- Item, incremental session and checkpoint paths still use their distinct
  strategies where their reuse semantics differ; they now share the same
  `ValidatedEntry` context and the canonical reference fallback instead of
  duplicating compatibility validation or clean-entry logic.

## 3. S2 — Artifact initialization and validation

- `grammar_codegen` now emits a static `DENSE` manifest
  (`GeneratedDenseTableData`) in `src/engine/grammar/generated_tables.rs`:
  production metadata, dense action codes, contextual fallback tables,
  conflict side tables and dense GOTOs. Generated artifacts construct
  `ParseTable` directly with `DENSE.to_parse_table()`; runtime compact-to-dense
  reconstruction is gone, and grammar source text is not parsed at runtime.
  The manifest is emitted in bounded submodule `grammar/codegen/dense.rs`, and
  dense arrays/loader use `#[rustfmt::skip]` so codegen freshness and
  `cargo fmt --check` agree.
- `GeneratedArtifacts` (in `semantics/build.rs`) is the immutable
  artifact owner; it validates table/binding/schema compatibility and recovery
  bindings once at construction and exposes `ValidatedEntry`.
- Internal entry points take `ValidatedEntry`: public APIs still call
  `ValidatedEntry::validate`, while generated item/session/document paths reuse
  `GeneratedArtifacts::validated_entry()`. External `GeneratedEntryAdapter`
  implementations remain untrusted by default and validate at session
  boundaries; generated adapters declare `artifacts_already_validated()`.
- Recovery validation moved into the immutable binding check; repeated
  `validate_recovery_binding` on every recovery attempt was removed from trusted
  execution.
- Tree post-validation (`frontend.rs`, `tree/validate.rs`): built-in frontends
  declare `guarantees_tree_invariants()`. Release builds collect opaque
  regions only (`collect_opaque_regions_only`); debug builds and external
  frontends always run full schema/lossless/span/UTF-8 validation. The opaque
  descriptor order and semantics match the full validator.
- Canonical runtime table APIs still compare/validate structure at construction;
  fused accelerations are guarded by source table digest (see S3).

## 4. S3 — Execution architecture cleanup

- Canonical semantic truth remains the CoreTree scalar reference/GLR semantic
  loop plus the scalar stateful LR/GLR recognition reference. The compact/
  kernel/fused implementations remain derived accelerators and fall back to the
  reference atomically.
- `FusedTables`/`FusedSemanticTables` now store the source `ParseTable` digest.
  Recognition `parse_lr_fused` and semantic `semantic_dispatch` reject a table
  from another grammar and fall back to the canonical reference; regression
  `fused_table_from_another_grammar_falls_back_to_reference` covers recognition,
  and semantic dispatch shares the same guard.
- Archived experimentation (E1 models/procedural parser, closure runtime,
  compact/kernel/contract recognition variants and fused recognition tables) is
  demoted behind the explicit `#[doc(hidden)]` `engine::grammar::research`
  façade for differential verification and reproducible receipts. Canonical
  `engine::grammar::runtime` now exposes only the scalar reference, limits,
  tokens, diagnostics and shared logical-state APIs.
- The qualification-only `SemanticTree` model remains available for historical
  qualification tests/evidence; it is not on the production frontend path and
  is recorded as residual experimental surface rather than expanded.

## 5. S4 — Public surface, module boundaries and docs

- Moved E1/closure/compact/kernel/contract research modules out of the direct
  public grammar surface; external tests/examples import the explicit research
  facade. All internal production code uses `pub(crate)` modules and the
  canonical paths.
- Synced `README.md`, `docs/ARCHITECTURE.md`, `docs/DEVELOPER-GUIDE.md` and
  `docs/CORE-ROADMAP-20261217.md` with the final artifact/validation/execution
  boundaries. `ARCHITECTURE.md` records S1–S4 closure; historical review and
  receipts remain unchanged.
- Architecture line budgets remain enforced; new offloading (`grammar/codegen/dense.rs`,
  `semantics/mod.rs`/`build.rs`, `document/generated.rs`) kept modified files
  inside the policy limits without weakening `tests/architecture_rules.rs`; the
  final tree also passes `deslop-please --allow .deslop-allow` in default and
  `grammar-dev` configurations.

## 6. Findings disposition

| Finding | Disposition |
|---|---|
| DEBT-1 parallel runtime engines/prototypes | **Partially resolved / deferred:** provenance guard + explicit research façade; full removal of legacy recognition variants deferred to backlog (needed for differential receipts). |
| DEBT-2 fragmented document orchestration | **Resolved:** shared document owner and generated context/eligibility/accounting path; strategy-specific incremental/checkpoint/recovery hooks retained explicitly. |
| DEBT-3 repeated artifact validation / dense rebuild | **Resolved for generated runtime path:** dense manifest + one-time artifact validation + trusted internal contexts; external boundaries validate. Runtime grammar metadata construction still occurs once per process for schema binding. |
| DEBT-4 duplicated language structural knowledge | **Deferred:** boundary/projection/cut scanners remain validated language adapters; grammar-owned cut/boundary metadata is a future selective replacement. |
| DEBT-5 eager full-tree validation | **Resolved with explicit trust boundary:** release built-ins skip full post-validation, debug/external retain it; opaque collection preserved. |
| DEBT-6 fragmented incremental/cache lifecycle | **Partially addressed:** validated context shared; checkpoints/lexer caches retain explicit invalidation policy. Unified lifecycle remains future work. |
| DEBT-7 broad public surface/stale docs | **Addressed for research mechanics and docs:** façade + docs sync; qualification semantic model remains intentionally archived. |
| AL-1/AL-2/AL-3/AL-4 architectural limits | **Deferred to architectural evolution backlog** (scanner/grammar context ownership, unified stateful document engine, integrated recovery, product-stack convergence); no structural core rewrite attempted. |

## 7. Verification

The final verification matrix on the final source tree (after merges required
to keep deslop directory widths; documentation edits are non-code) is recorded
in the receipt:

- `final_check_sh.log`: `tools/check.sh` PASS (exit 0) — rustfmt, architecture
  rules 5/5, Clippy `-D warnings` default/analysis/grammar-dev, default and
  analysis test suites (**389 passed, 0 failed, 4 ignored** across 76 suite
  invocations), grammar-dev qualification **7/7**, package-list hygiene.
- `final_full_grammar_dev_tests.log`: complete
  `cargo test --features grammar-dev -- --test-threads=1` PASS (exit 0):
  **288 passed, 0 failed, 21 ignored** across 40 suite groups (includes the new
  fused provenance regression and all real-world/generated/session suites).
- `final_no_default_check.log`: `cargo check --no-default-features` PASS
  (exit 0).
- `verify_deslop_default.log` and `verify_deslop_grammar.log`:
  `deslop-please --allow .deslop-allow --lang rust [--features grammar-dev]
  --json` PASS (`ok: true`, exit 0; default reports 2 pre-existing fixed allow
  entries; `.deslop-allow` unchanged).
- Contract regression tests covered in the final suite: dense manifest
  freshness and table round-trip, fused mismatched-table reference fallback,
  generated frontend coverage, real-world JS/Python coverage, session and
  checkpoint parity. Historical qualification outputs and ignored manual
  probes remain explicit in the logs.
- No code/test file changed after the final verification run; only the report,
  receipt documentation/archives were finalized.

## 8. Matched benchmark: pre-stabilization baseline vs final

See raw logs in `receipt/` (`baseline_*`, `current_*`, `host_*`) and the tables
below. Interpretation caveats: single-window shared-host run; compare matched
ratios/medians and host snapshots rather than absolute latencies across
unrelated days.

### 8.1 Host conditions and interpretation

Both sources were built with release + `grammar-dev` and measured on the same
shared/unpinned host. Host snapshots show a persistent unrelated `grep` process
at ~99.5% of one CPU and intermittent `cc1plus` jobs (load average ~5.5–10.2
during the main windows; ~3.0–2.8 during the focused alternating window).
Sequential full-probe windows showed a uniform time/order bias: running
baseline then current made every metric (including unchanged tokenization and
procedural parsing) ~13–25% slower in the later run; reversing the order made
the later baseline ~6% slower. Therefore:

- Primary timing evidence is the **focused alternating-process probe**
  (`paired_probe.rs`, 18 processes in an interleaved `B C C B` sequence, 9
  samples per source, medians below) plus the directly measured initialization
  probe.
- The full consolidated probe provides exact structural/work/memory equality
  and absolute diagnostics; its cross-process timing ratios are reported with
  the host-drift caveat rather than as speedup claims.
- Raw logs: `baseline_main*.log`, `current_main*.log`, `paired_probe_runs.log`,
  `paired_host_*.txt`, `host_*.txt`, `baseline_*_concurrency.log`,
  `current_*_concurrency.log`, `baseline_footprint.log`,
  `current_footprint.log`, `baseline_init.log`, `current_init.log`.

### 8.2 Cold generated-artifact initialization

First parse in a fresh release process (includes grammar/table/binding/fused
artifact construction; one cold sample per language per source; probe source
`init_probe.rs`, run baseline then current):

| Workload | Baseline | Current | Current / baseline |
|---|---:|---:|---:|
| JS generated first parse (95 B) | 3,609,070 ns | 2,064,314 ns | **0.572× (−42.8%)** |
| Python generated first parse (43 B) | 2,714,955 ns | 1,869,083 ns | **0.688× (−31.2%)** |

The gain is larger than the observed sequential host drift; it comes from
loading the static dense table manifest and validating immutable artifacts once
instead of rebuilding dense actions from compact tables.

### 8.3 Artifact footprint, allocations and tree/contract equality

Artifact footprint is identical between baseline and current (same grammars and
tables; only construction path changed):

| Artifact (LALR) | JS baseline/current | Python baseline/current |
|---|---:|---:|
| States / terminals / nonterminals / productions | 370 / 81 / 67 / 191 | 357 / 90 / 84 / 217 |
| Dense bytes / compact bytes | 220,186 / 50,062 | 249,774 / 46,726 |
| Fused storage bytes / cells | 173,564 / 1,848 | 195,576 / 2,180 |
| Semantic storage bytes | 174,328 | 196,444 |
| Unique fused cells | 600 | 928 |

- All 43 printed structural/work/retained-byte lines in the consolidated probe
  (common JS/Python Full/Surface/Outline, expanded corpora, incremental session
  and products) matched baseline **exactly**, including:
  common JS `lexed_tokens=12032 tree_nodes=4609 generated_retained=417832
  procedural_retained=462888`; common Python generated `work_tokens=4096
  work_steps=15363 work_nodes=2049 retained_tree_bytes=167976`; Python
  incremental `avg_reused_nodes=2 avg_reparsed_tokens=6 avg_bytes_lexed=3`.
- Allocator/memory lifecycle results are byte-for-byte identical: JS generated
  common peak extra `771,160 B`, live-after-drop `96 B`; Python generated
  expanded peak extra `30,664 B`, live-after-drop `96 B`.
- No lossless, recovery, projection or schema contract changed; Debug builds and
  external frontends continue full tree validation, and all contract suites
  pass.

### 8.4 Matched timing summary

Focused alternating-process medians (ns per parse; 9 process samples per source;
current / baseline < 1 is faster):

| Workload | Baseline | Current | Ratio |
|---|---:|---:|---:|
| JS generated FullSyntax | 2,039,859 | 2,086,792 | 1.023× |
| JS procedural FullSyntax | 1,651,231 | 1,618,837 | 0.980× |
| JS generated Outline | 2,097,653 | 2,039,518 | 0.972× |
| Python generated FullSyntax | 1,818,396 | 1,768,662 | 0.973× |
| Python procedural FullSyntax | 1,149,954 | 1,070,689 | 0.931× |
| Python generated Outline | 1,584,269 | 1,535,768 | 0.969× |

Interpretation: stabilization is neutral-to-slightly faster on most matched
workloads (0.93–0.98×), while JS FullSyntax medians are 2.3% higher with sample
ranges overlapping (baseline min 1,874,538 vs current min 1,847,373; ratio of
minimum 0.9855×). The result is consistent with removing duplicate validation
and work without changing the canonical parser; no performance campaign or
structural core optimization was attempted. Incremental, recovery, projection
and expansion metrics from the full probe are structurally identical and show
the same host-drift pattern; raw logs are retained for audit.

Concurrency probe (1/2/4 threads; generated JS/Python, procedural controls,
mixed generated): current/baseline median ratios were 0.962×–1.063× wall/ns
per op (generated common JS 1.010×, expanded JS 1.003×, Python generated
1.007×, mixed generated 0.962×, procedural controls 1.004–1.063×) with
matching worker throughput within host noise; no concurrency regression is
indicated.

### 8.5 Trade-offs and residual measurement limits

- The static dense manifest increases generated source/binary size
  (`generated_tables.rs` 2,333 → 11,197 lines; the test binary grew from 2.8 MB
  to 3.5 MB) in exchange for removing runtime dense reconstruction and avoiding
  compact/dense duplicate data in generated modules. A more compact dense
  encoding is future backlog, not a stabilization blocker.
- Runtime grammar metadata still constructs terminal/production name bindings
  once per process for language schema binding; no per-item/document validation
  or dense rebuild remains.
- The host was shared and unpinned; timing claims are bounds/medians under the
  recorded conditions, not hardware gates. Structural, allocator and memory
  equality are deterministic and unaffected by host noise.

## 9. Residual debt and backlog

- **Language coverage (separate scope):** JavaScript modern gaps (optional
  chaining/destructuring/tagged templates), Python `match`/`case`, walrus and
  deeper f-string formats; third-language generality fixture expansion.
- **Architectural evolution (separate approved scope):** grammar-owned lexical/
  node semantics and scanner protocol; unified stateful document/incremental
  engine including recovery reuse; product-stack convergence of legacy outline/
  deep facts/CoreTree; projection-time view without post-parse path copy;
  unified incremental cache lifecycle.
- **Validation/representation experiments:** keep trusted-tree policy observed
  by tests; future cached schema invariants or arena layouts require separate
  evidence and qualification. Qualification `SemanticTree` remains archived
  until differential tests are migrated to CoreTree snapshots.
- No production default or feature gate changed; historical receipts and
  baseline checkpoints are preserved.
