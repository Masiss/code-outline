# Qualification — Current Matrix and M3 Record

Status: living qualification summary for the stabilized M3 source
(`cd13f40d7be22c52e44bc34a3bd9be775abeaef5`, tag `m3-stabilized-framework`).
The post-M3 documentation consolidation changed documentation only. Dated
detailed logs remain frozen in [archive/](archive/README.md) and evidence
identities are mapped in [EVIDENCE.md](EVIDENCE.md).

## Required commands

| Command | Requirement | What it covers |
|---|---|---|
| `tools/check.sh` | Mandatory for source changes | `cargo fmt --check`; architecture rules; Clippy `-D warnings` for default, `analysis`, and `grammar-dev`; default tests; `analysis` tests; `core_grammar_qualification` (7 tests); package-list hygiene |
| `cargo test --features grammar-dev -- --test-threads=1` | Required when changing core engine, generated frontends, grammar/table code, sessions, recovery, or shared contracts | Full grammar-dev suite: generated/real-world coverage, contextual terminals, projection/session parity, recovery/depth, fused/runtime contracts, stress/cross-language and architecture rules |
| `cargo check --no-default-features` | Required when changing features/module gates or engine leaves | Featureless library compilation |
| `cargo test --features analysis` | Covered inside `tools/check.sh`; run when touching analysis/unified surfaces | Analysis fact engine, deep JS/TS grammar, unified profiles |
| `deslop-please --allow .deslop-allow --lang rust [--features grammar-dev] --json` | Manual hygiene check (not in `tools/check.sh`) | Wide-directory/file-size lint; `.deslop-allow` unchanged at M3 |

Do not hand-edit `src/engine/grammar/generated_tables.rs`; regenerate it for
intentional grammar changes with `grammar_codegen` and rerun the matrix. See
[DEVELOPER-GUIDE.md](DEVELOPER-GUIDE.md).

## Ignored probes and manual tools

The suite contains 21 `#[ignore]` manual measurement/diagnostic/oracle tests at
M3. They are intentionally not part of the default pass count:

- Consolidated benchmark/concurrency/contract/baseline probes:
  `consolidated_baseline_probe.rs`, `consolidated_milestones_probe.rs`,
  `consolidated_concurrency_probe.rs`, `consolidated_contract_gap_probe.rs`.
- CoreTree/F3/depth/stress attribution:
  `core_grammar_coretree_measurement.rs`,
  `core_grammar_f3_integrated_measurement.rs`,
  `core_grammar_f3_boundary_diagnostic.rs`, `core_grammar_depth_contract.rs`,
  `core_grammar_stress_measurement.rs`, `core_grammar_fused.rs`.
- Multi-frontend lifecycle/memory probes:
  `core_grammar_multi_frontend_lifecycle.rs`.
- Semantic-representation attribution probes:
  `semantic_representation_research.rs`.
- Generated/procedural timing baselines:
  `generated_frontend_coverage.rs`, `python_generated_frontend.rs`.
- Python reference AST checks (`python_oracle_qualification.rs`): require a
  Python 3 reference oracle (optional `PY_ORACLE_LIMIT`); they are differential
  evidence tools, not part of the default Rust test gate.
- Manual tools: `tools/run_phase12_qualification.py` and
  `tools/tree_sitter_observable_probe.py` (requires Tree-sitter CLI/cached
  grammar crates). Neither runs inside `tools/check.sh`.

Probe environment variables (for example `PHASE12_DEPTH_*`, `PHASE12_F3_*`,
`PHASE12_DIAG_*`, `TRACE_FUZZ`, `PY_ORACLE_LIMIT`) are documented at the test
site. Treat probes as manual, host-dependent evidence; do not report an ignored
test as passed.

## M3 verification record (2026-12-19)

Source checkpoint SHA-256:
`f0aad4699073d4878a779108dfdf496f356ef49d22800a243b149f9b54dcca20`.
Final verification receipt:
`.cache/code-parser-20261215/phase12-20261217/receipts/stabilization-20261219/`.
`final_check_sh.log` was captured after all code/test changes; only report and
receipt metadata were finalized afterward.

| Check | Result | Evidence file |
|---|---|---|
| `tools/check.sh` | PASS, exit 0 — **389 passed, 0 failed, 4 ignored** across 76 suite invocations; grammar qualification **7/7**; package hygiene OK | `final_check_sh.log` |
| `cargo test --features grammar-dev -- --test-threads=1` | PASS, exit 0 — **288 passed, 0 failed, 21 ignored** across 40 suite groups | `final_full_grammar_dev_tests.log` |
| `cargo check --no-default-features` | PASS, exit 0 | `final_no_default_check.log` |
| `deslop-please` default and `grammar-dev` | PASS (`ok: true`); `.deslop-allow` unchanged | `verify_deslop_default.log`, `verify_deslop_grammar.log` |
| Cold generated-artifact initialization | Matched first-parse medians: JS 3.609 ms → 2.064 ms (0.572×); Python 2.715 ms → 1.869 ms (0.688×) | `baseline_init.log`, `current_init.log` |
| Matched parser/terminal lifecycle equality | All 43 consolidated structural/work/retained-memory lines equal baseline; allocator/memory lifecycle identical; no contract/default change | `baseline_main*.log`, `current_main*.log`, `baseline_footprint.log`, `current_footprint.log` |
| Focused alternating-process timing | Mostly neutral-to-slightly faster (0.931–0.980×), JS FullSyntax 1.023× with overlapping ranges; no speedup claimed | `paired_probe_runs.log`, `paired_host_before.txt`, `paired_host_after.txt` |

### Gate status and non-claims

- Default/analysis/grammar-dev compilation, architecture rules, contract suites,
  generated frontend fixture contracts, incremental/checkpoint parity, and
  bounded recovery checks pass for the scopes covered by the suites.
- **E1 F2/F3 formal stable-host performance, memory, and lifecycle gates
  remain OPEN** for M3 release claims; the 2026-12-19 architecture review
  explicitly states that stable-host gates and open qualification limitations
  are not waived by stabilization. Historical
  `archive/CORE-QUALIFICATION-20261217.md` records an earlier bounded-scope
  closeout (`F2 PASS` / Phase 12 complete for its declared canonical scope);
  that historical bounded qualification is not re-certified here as a
  stable-host/hardware release gate. Early Phase 12 P1–P5 results retain their
  original date/scope/caveats.
- Generated JS/Python frontends remain bounded, opt-in `grammar-dev` features.
  Explicit gap fixtures (`javascript_gap.js`, `python_gap.py`) are lossless and
  reported non-Complete or diagnostic; supported fixtures are Complete/lossless
  across FullSyntax/Surface/Outline and matched incremental sessions.
- Measurements ran on a shared/unpinned host with unrelated CPU load and
  recorded order/drift. Timing medians and ranges are diagnostic; deterministic
  structural/work/memory equality is the stronger stabilization evidence. See
  [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md) and
  [EVIDENCE.md](EVIDENCE.md).
- The complete `grammar-dev` run includes ignored manual probes as not run; it
  does not exercise Python reference AST oracle checks or Tree-sitter CLI
  comparison.
- No production default, public result contract, or feature default changed in
  M3 stabilization. No new release was published.

Historical qualification detail is preserved verbatim in
[archive/CORE-QUALIFICATION-20261217.md](archive/CORE-QUALIFICATION-20261217.md)
and the reports listed in [archive/README.md](archive/README.md). If a new
verification run is performed, record its commands, exit status, counts, host
conditions, source/checkpoint identity, and limitations in
[EVIDENCE.md](EVIDENCE.md).

## Post-M3 documentation consolidation check

The documentation-only consolidation performed after M3 did not rerun runtime
suites (no runtime source, grammar, tests, examples, tools, or feature defaults
changed). Consistency checks verified:

- M3 checkpoint archive
  `stabilization-20261219/current-source-checkpoint.tar.gz` still hashes to
  `f0aad4699073d4878a779108dfdf496f356ef49d22800a243b149f9b54dcca20`;
  all 280 archived runtime/test/grammar/example files match the current tree.
- All 30 frozen reports under `docs/archive/` match their original pre-archive
  bytes and hashes recorded in [EVIDENCE.md](EVIDENCE.md); archive index covers
  all 30 files. One historical Markdown link in a frozen report still points to
  its pre-archive `../MEMORY.md` location and is intentionally not rewritten.
- Canonical/root Markdown links resolve (0 missing); all backtick-referenced
  repo paths in living docs exist; no stale pre-archive report paths remain in
  living docs outside explicit historical explanations.
- Source/Git identity and environment facts were rechecked against
  `Cargo.toml`, `src/engine/registry.rs`, `src/engine/grammar/mod.rs`,
  `tests/architecture_rules.rs`, and Git `origin/main`/tag metadata.
- Raw receipts remain ignored under `.cache/`; no build output, tarball, or
  receipt was added to Git.
