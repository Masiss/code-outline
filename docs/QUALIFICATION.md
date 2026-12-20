# Qualification — Current Matrix and M3/M4 Record

Status: living qualification summary for the stabilized M3 source
(`cd13f40d7be22c52e44bc34a3bd9be775abeaef5`, tag `m3-stabilized-framework`),
committed/tagged M4 (`6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0`, tag
`m4-generalized-framework`; language packages and Go third language, stateful
continuation/retention, allocation attribution, and closeout audit), and the
post-M4 core-hardening audit increment on `main` (no new milestone tag). Dated detailed logs
remain frozen in [archive/](archive/README.md) and evidence identities are
mapped in [EVIDENCE.md](EVIDENCE.md).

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

The suite contains 25 `#[ignore]` manual measurement/diagnostic/oracle tests in
the M4/post-M4 tree (21 at M3 plus the Go reference oracle and three M4
allocation/continuation probes). They are
intentionally not part of the default pass count:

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
- Go reference declaration oracle (`go_oracle_qualification.rs`): requires the
  `go` toolchain and compares top-level declarations/byte offsets against the
  standard `go/parser`; it is manual differential evidence, not part of the
  default Rust test gate.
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
| `cargo check --no-default-features` | PASS, exit 0 | `no_default.log` |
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
- Generated JS/Python/Go frontends remain bounded, opt-in `grammar-dev`
  features. Explicit gap fixtures (`javascript_gap.js`, `python_gap.py`,
  `go_gap.go`) are lossless and reported non-Complete or diagnostic; supported
  fixtures are Complete/lossless across FullSyntax/Surface/Outline and matched
  incremental sessions.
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

## M4 working-tree verification record (2026-12-20)

Source checkpoint SHA-256 and receipt files are recorded in
[EVIDENCE.md](EVIDENCE.md), `.cache/code-parser-20261215/m4-20261220/`
(language-package/Go increment), and
`.cache/code-parser-20261215/m4-deep-20261220/` (continuation increment), and
`.cache/code-parser-20261215/m4-final-20261220/` (retained-accounting and
allocation-attribution increment), and
`.cache/code-parser-20261215/m4-closeout-20261220/` (final M4 closeout audit).
No M3 tag, commit, production default, or performance gate changed.

| Check | Result | Evidence file |
|---|---|---|
| `tools/check.sh` | PASS, exit 0 — **389 passed, 0 failed, 4 ignored**; rustfmt, architecture rules, clippy default/analysis/grammar-dev, default/analysis tests, grammar qualification **7/7**, package hygiene OK | `m4-closeout-20261220/check_final.log` |
| `cargo test --features grammar-dev -- --test-threads=1` | PASS, exit 0 — **297 passed, 0 failed, 25 ignored** across 45 suite groups | `m4-closeout-20261220/full_grammar_dev_final.log` |
| `cargo check --no-default-features` | PASS, exit 0 | `m4-closeout-20261220/no_default.log` |
| Go reference oracle (`go_oracle_qualification.rs --ignored`) | PASS, exit 0 — 1 passed against `go/parser` | `m4-closeout-20261220/go_oracle.log` |
| Python AST/stdlib oracle (`python_oracle_qualification.rs --ignored`, `PY_ORACLE_LIMIT=64`) | PASS, exit 0 — 2 passed (reference AST + 64 stdlib files) | `m4-closeout-20261220/python_oracle.log` |
| Tree-sitter observable probe (manual JS/Python cached grammars) | PASS, exit 0 — both fixtures `ts_ok=true`, Complete/0 diagnostics/lossless | `m4-closeout-20261220/tree_sitter_oracle.log` |
| Matched M3→M4 consolidated probe (`consolidated_milestones_probe --ignored`, release) | PASS — both `benchmark_done assertions=ok`; identical table digests/parse/recovery/incremental/memory invariants; local allocation changes | `m4-closeout-20261220/m3_consolidated_milestones_probe.log`, `m4_consolidated_milestones_probe.log` |
| `deslop-please` default and `grammar-dev` | PASS (`ok: true`, 0 diagnostics); `.deslop-allow` unchanged | `m4-closeout-20261220/deslop_default.log`, `deslop_grammar.log` |

Go-specific coverage: `tests/go_generated_frontend.rs` (6 tests: projection
contracts, document fast path vs canonical item path, incremental session
fresh-parse parity, incremental lexer convergence, recovery reachability,
explicit gap), Go fixtures in `tests/real_world_frontend_coverage.rs`, and
JS/Python/Go package freshness in `tests/core_grammar_qualification.rs`.
The language-package/Go report is
[archive/M4-LANGUAGE-PACKAGE-AND-GO-20261220.md](archive/M4-LANGUAGE-PACKAGE-AND-GO-20261220.md).
The continuation report is
[archive/M4-STATEFUL-AND-ARTIFACT-20261220.md](archive/M4-STATEFUL-AND-ARTIFACT-20261220.md);
it records deterministic work/allocation reductions and the checkpoint
memory/latency trade-offs. The latest allocation-attribution report is
[archive/M4-RETAINED-ALLOCATION-20261220.md](archive/M4-RETAINED-ALLOCATION-20261220.md);
it records unique-node retained accounting, projection exact capacity,
incremental-lex headroom, the rejected chunked-sequence experiment, and
single-run allocator evidence on a shared host. The final closeout audit is
[archive/M4-CLOSEOUT-20261220.md](archive/M4-CLOSEOUT-20261220.md): M4 was
**READY FOR CLOSEOUT** on architecture/correctness/cross-language/final
verification evidence and was subsequently committed, tagged
`m4-generalized-framework`, and pushed; F2/F3 formal stable-host gates remain
OPEN and no runtime speedup or production-default change is claimed.

## Post-M4 core-hardening audit

The post-M4 audit is
[archive/CORE-HARDENING-20261220.md](archive/CORE-HARDENING-20261220.md). It
classifies evolvable extension surfaces, audits metadata/provenance/budget/
recovery/verification trust boundaries, and closes concrete gaps without adding
core locks, plugin sandboxing, or production defaults. Code changes: package
resolver rejects reserved extra-node/extra-token ids and incoherent recovery
policies; generated artifact assembly validates the assembled schema once;
`tests/package_validation.rs` adds 3 adversarial package tests; and
`tests/core_grammar_stage6_checkpoint.rs` adds a cross-frontend provenance
rejection test.

Final post-hardening matrix (raw logs in
`.cache/code-parser-20261215/core-hardening-20261220/`):

- `tools/check.sh`: PASS (389 passed / 0 failed / 4 ignored; grammar
  qualification 7/7; fmt, architecture, Clippy default/analysis/grammar-dev,
  package hygiene OK).
- `cargo test --features grammar-dev -- --test-threads=1`: PASS — 301 passed /
  0 failed / 25 ignored across 45 integration targets plus library tests
  (46 suite groups).
- `cargo check --no-default-features`: PASS.
- `deslop-please --allow .deslop-allow --lang rust [--features grammar-dev] --json`:
  PASS both configurations (`ok: true`, 0 diagnostics).

No new performance measurement is claimed for this hardening pass; F2/F3 remain
OPEN and no new milestone tag or production-default change is included.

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
