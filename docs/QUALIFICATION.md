# Qualification — Historical Verification Ledger (through M29)

> **Record only (non-normative).** Living commands/process are in [../AGENTS.md](../AGENTS.md); PRODUCT gates are in [../PRODUCT.md](../PRODUCT.md). Dated entries below are historical qualification evidence and must not be rewritten.

Status: living qualification summary for the stabilized M3 source
(`cd13f40d7be22c52e44bc34a3bd9be775abeaef5`, tag `m3-stabilized-framework`),
committed/tagged M4 (`6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0`, tag
`m4-generalized-framework`; language packages and Go third language, stateful
continuation/retention, allocation attribution, and closeout audit), the
post-M4 core-hardening audit increment, and later checkpoint/scale/core-evolution
closeouts on `main` (M6/M7/M8–M12/M13; M13 annotated tag
`m13-core-evolution-qualified`) and M14 COMPLETE within its frozen bounded
application/workspace scope (`M14-SCOPE.md`). Dated detailed logs
remain frozen in [archive/](archive/README.md) and evidence identities are
mapped in [EVIDENCE.md](EVIDENCE.md).

Current bounded status (2026-12-23): the frozen M6 global coverage/reuse gate
is **PASS** for the frozen 60-file corpus (11/60 FullSyntax Complete; eight
newly Complete files including one per language; no baseline-Complete
regression; all lossless/schema/range invariants). M6 is **COMPLETE** within
this frozen bounded coverage/reuse acceptance scope (project-owner accepted
2026-12-22; annotated tag `m6-coverage-reuse-qualified`). No full-language or
comprehensive Tree-sitter parity claim is made, and M5 remains IMPLEMENTATION
READY with Gate C **OPEN / NOT PASS** and F2/F3 **OPEN**. The M7 first checkpoint
is **COMPLETE** within its frozen six-language scope (project-owner accepted
2026-12-22 after closeout audit; annotated tag `m7-six-language-checkpoint`),
distinguishing five generated frontends (JavaScript, Python, Go, Rust, C#) from
the shared procedural TypeScript frontend. M8–M12 are **COMPLETE** within their
frozen bounded scale scope (project-owner accepted 2026-12-22; annotated tag
`m8-m12-eleven-language-scale`): 11-language portfolio and mixed-region routing.
M13-A is **COMPLETE** within the frozen bounded Core Improvement scope
(project-owner accepted Gate A PASS in frozen scope 2026-12-23 after finite
closeout audit; annotated tag `m13-core-evolution-qualified`); H1 meets Gate A
with paired incremental edit-latency evidence. M5 remains IMPLEMENTATION READY
with Gate C **OPEN / NOT PASS**, F2/F3 **OPEN**. M14 is **COMPLETE within its
frozen bounded application/workspace scope**; its application resource evidence
does not replace M5 Gate C/F2/F3 qualification.

## Verification commands (historical snapshot)

The canonical commands, feature matrices and qualification process are in
[../AGENTS.md](../AGENTS.md). Receipts below were produced under the historical
matrix (for example `tools/check.sh`, full serial grammar-dev tests,
`cargo check --no-default-features`, analysis tests, manual deslop/oracle/
measurement probes). Do not hand-edit `src/engine/grammar/generated_tables.rs`;
regenerate via `grammar_codegen` for intentional grammar changes.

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

## M5 verification record (2026-12-20, working-tree increment)

Scope and results are summarized in
`docs/archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md` and
`docs/archive/M5-QUALIFICATION-REPORT-20261220.md`.

- `tools/check.sh`: **PASS** (exit 0) — rustfmt, architecture rules, Clippy
  default/analysis/grammar-dev `-D warnings`, default tests 183 passed/2 ignored,
  analysis tests 202 passed/2 ignored, grammar qualification 7/7, package-list
  hygiene OK; combined recorded result lines 392 passed / 0 failed / 4 ignored.
- `cargo test --features grammar-dev -- --test-threads=1`: **PASS** — 310 passed / 0 failed / 25 ignored (49 test-result groups across library, integration targets, and doc tests).
- `cargo check --no-default-features`: **PASS** (exit 0).
- Independent reference oracles (ignored tests, run manually):
  - `cargo test --features grammar-dev --test python_oracle_qualification -- --ignored --nocapture`:
    **PASS** (2 tests; Python reference oracle checked 5796 files / 147564
    declarations; stdlib declaration oracle PASS).
  - `cargo test --features grammar-dev --test go_oracle_qualification -- --ignored --nocapture`:
    **PASS** (1 test; Go reference parser declaration oracle PASS).
- Deslop: `deslop-please --allow .deslop-allow --lang rust --json` **PASS**
  (`ok: true`, 0 diagnostics, 2 existing allowed fixed entries) and
  `--features grammar-dev` **PASS** (`ok: true`, 0 diagnostics).
- M5 capability suites: `tests/query_language.rs` 4/4 PASS;
  `tests/m5_qualification.rs` 5/5 PASS (36-snippet conformance 100%, 8-file
  real-world corpus 100%, complex/projection/incremental/recovery/query checks);
  updated `tests/core_grammar_qualification.rs` 7/7 PASS with M5 coverage corpus;
  existing frontend/generated suites PASS after boundary fix.
- Documentation link check (local Markdown links in living docs + M5 reports):
  **PASS**, 0 missing links.
- Raw receipts: `.cache/m5-20261220/receipts/` (check.log/exit,
  full_grammar_dev.log/exit, oracle logs, deslop JSON, source/report hashes).
- Gate status: Gate A/B/D PASS for frozen bounded scope; M5 implementation
  committed/pushed at `cd2365158b7c5217f67e6684b850eee78368a1a8`; M5 status
  **IMPLEMENTATION READY**, not COMPLETE (no completion tag). Gate C remains
  **OPEN / NOT PASS**: the formal stable-host WP8 batch on 2026-12-22 ran on a
  valid host window and failed the predeclared non-regression rule for
  `go-generated` incremental median/p95 (~1.99x/2.18x Tree-sitter) and
  `javascript-generated` peak-memory delta (~1.43x). See
  `archive/M5-GATE-C-QUALIFICATION-20261222.md`; no thresholds were changed and
  no optimization/feature work followed.


## Gate C / Work Package 8 — reproducible stable-host qualification procedure (executed 2026-12-22; NOT PASS)

Work package 8 is reserved exclusively for formal stable-host competitive
qualification. It must not be used for feature expansion, broader corpus
selection, or speculative optimization. Gate C is **OPEN / NOT PASS** until all
steps below complete on an eligible host with frozen evidence.

1. **Host eligibility and environment snapshot (before any timing):** follow
   `docs/PERFORMANCE-METHODOLOGY.md` §0–§1. Record UTC time, kernel/CPU model,
   `rustc --version`, `/proc/loadavg`, `/proc/meminfo`, swap, `/proc/pressure/*`,
   CPU affinity/governor, and top CPU/memory processes immediately before and
   after the run. Use a quiet, dedicated/stable host/window (no competing
   browsers/builds/benchmarks). If the host is shared/noisy or F2/F3 cannot be
   formally qualified, stop and record an environmental blocker; do not treat
   exploratory shared-host timings as Gate C evidence.
2. **Freeze identities and correctness preflight:** pin the `code-outline`
   commit under test; Tree-sitter core commit
   `e1cd46a8f2b029821a8bbd049b56d436bf37ce37`; Tree-sitter grammar crate
   baselines tree-sitter-javascript `0.25.0`
   (`44c892e0be055ac465d5eeddae6d3e194424e7de`), tree-sitter-python `0.25.0`
   (`293fdc02038ee2bf0e2e206711b69c90ac0d413f`), tree-sitter-go `0.25.0`
   (`1547678a9da59885853f5f5cc8a99cc203fa2e2c`); Rust toolchain; workload and
   corpus SHA-256s. Before timing run `tools/check.sh`,
   `cargo test --features grammar-dev -- --test-threads=1`,
   `cargo check --no-default-features`, plus the ignored Python/Go oracle
   commands from the M5 verification record. Reject any workload where
   correctness, supported syntax, recovery behavior, or measurement conditions
   are not comparable.
3. **Predeclare measurement plan before running:** classify workloads separately
   (full parse, incremental edit, tail latency, throughput, allocation
   calls/bytes, peak/retained memory, initialization, query execution,
   projection). Pin representative inputs and measurement method; do not compare
   selective projection against full Tree-sitter parsing as a general parse
   speedup. Predeclare the two independent ≥20% advantage metrics (not correlated
   metrics counted twice) and the ≤10% latency/incremental/tail/peak-memory
   non-regression thresholds. Use release builds only and pin CPU affinity
   (`taskset -c <isolated-cpu>`); record host snapshots before/after each run.
4. **Existing reproducible probes (observable/correctness and host receipts):**
   ```sh
   # Structural/observable Tree-sitter comparison for JS/Python fixtures
   tools/tree_sitter_observable_probe.py --out .cache/m5-gate-c/observable \
     tests/fixtures/m5/real_world/javascript/*.js \
     tests/fixtures/m5/real_world/python/*.py
   # Existing qualification runner with host snapshots (not a Gate C claim)
   python3 tools/run_phase12_qualification.py --out .cache/m5-gate-c/phase12
   # Direct observable probe including Go line output
   cargo run --release --features grammar-dev --example real_world_observable_probe -- \
     tests/fixtures/m5/real_world/go/s390x.go
   ```
   `tools/tree_sitter_observable_probe.py` builds cached JS/Python Tree-sitter
   libs and compares parse success/duration/observable fixture contracts; it does
   not by itself provide full Gate C latency/memory/tail metrics or a Go
   Tree-sitter library. Build a Go Tree-sitter library from the pinned
   `tree-sitter-go-0.25.0` `src/parser.c`/`scanner.c` in the same declared
   environment before extending that comparison.
5. **Matched competitive measurement:** execute the predeclared matched harness
   for all required categories in the same host window, with one warmup and the
   predeclared repeats (record every raw sample, not best-only), capturing
   per-process CPU/time/RSS/PSS/swap and host state before/after. Preserve raw
   logs under `.cache/m5-gate-c/` and write `SHA256SUMS.txt` plus manifest.
6. **Decision:** Gate C requires full-parse latency, incremental latency, tail
   latency, and peak memory no worse than Tree-sitter by more than 10%, plus at
   least two predeclared independent advantages ≥20%; all correctness/qualification
   conditions must hold. Record accounting corrections, logical work reduction,
   and physical resource reduction separately. If the stable host is unavailable
   or results fail, report the exact technical/environmental blocker and stop;
   do not expand scope or automatically start M6. Only after Gate C passes may
   M5 COMPLETE and a milestone tag be considered under separate authorization.

**Execution result (2026-12-22):** the predeclared batch ran once on a valid
stable-host window (pinned CPU 19, powersave, load1 max 1.50, CPU/memory/IO PSI
within guard) with all correctness checks passing. Full-parse median/p95 and
outline/query metrics passed across all five frontends, and two advantage
metrics were ≥20% (outline projection geomean 0.235x, incremental median geomean
0.452x), but the per-frontend non-regression rule failed for `go-generated`
incremental median 1.994x / p95 2.184x and `javascript-generated` peak-memory
delta 1.431x. Gate C is therefore **OPEN / NOT PASS**. Report and hashes:
`archive/M5-GATE-C-QUALIFICATION-20261222.md`; raw receipts under
`.cache/m5-gate-c/` (ignored). No implementation, threshold, workload, tag, or
production-default change followed; F2/F3 remain OPEN.

## M5 bounded Gate C remediation — final result (2026-12-22)

The one authorized final stable-host batch is recorded in
`archive/M5-GATE-C-REMEDIATION-20261222.md`; full samples, process/host
receipts and hashes are under `.cache/m5-remediation-20261222/`. Gate C remains
**OPEN / NOT PASS**. Go-generated incremental median/p95 are 1.956x/1.602x;
JavaScript-generated peak-memory delta is 1.562x; Go-generated peak-memory
delta is 1.1105x. All other per-frontend mandatory ratios and both predeclared
advantages pass. Thresholds and workloads are unchanged. The bounded Gate C
remediation budget is exhausted; M5 remains **IMPLEMENTATION READY**, not
COMPLETE. M6 may proceed on independent capabilities under the separately
authorized non-blocking steering; this does not close or waive Gate C.

Final candidate verification: `tools/check.sh` PASS (397 passed, 0 failed,
4 ignored; grammar qualification 7/7); full serial grammar-dev suite PASS (310
passed, 0 failed, 25 ignored); no-default check PASS; Go oracle 1/1; Python
oracle 2/2 (5796 files / 147564 declarations); default and grammar-dev deslop
both report zero diagnostics. Exact receipts are identified in the archived
remediation report.


## M6 bounded work packages 1–2 (2026-12-22)

**M6-WP1 Go function types: PASS.** The generated Go grammar now parses named
function-type declarations, including named/unnamed parameter and result forms,
variadic and nested signatures. FullSyntax/Surface/Outline contracts, type
inventory/range assertions, incremental-vs-fresh edits, and the independent
`go/parser` declaration oracle passed on the new fixture. The installed Go
1.27.5 GOROOT scan found 189 `type Name func(` lines in 156/8099 Go files; this
simple scan motivates the bounded scope but is not an ecosystem prevalence
estimate.

**M6-WP2 Python class patterns: PASS.** Generated Python accepts simple/dotted
class names, positional/keyword subpatterns, nested class/sequence/mapping and
OR subpatterns. FullSyntax, Surface and Outline are Complete, zero-diagnostic,
schema-valid and exact-lossless; eight class-pattern ranges/counts are asserted
and Python 3.14.10 `ast.parse` confirms eight `MatchClass` nodes. Added Go and
Python fixture edits match fresh parses. The default Python parser was not
expanded to provide structural class-pattern nodes; full Python grammar and
pattern semantic validation remain out of scope.

Final verification after these work packages: `tools/check.sh` PASS (397
passed, 0 failed, 4 ignored; grammar qualification 7/7); serial full
grammar-dev PASS (312 passed, 0 failed, 25 ignored); no-default check PASS;
Go oracle PASS; Python AST oracle PASS; both deslop configurations report zero
diagnostics. Receipts and hashes are listed in `EVIDENCE.md`.

M6 remains **IN PROGRESS / OPEN**; these two scoped work packages do not claim
M6 COMPLETE. M5 remains **IMPLEMENTATION READY / Gate C OPEN-NOT PASS**.

## M5 remediation final-diff disposition (owner closeout, 2026-12-22)

**Retained:** the conservative `Frontend::may_produce_opaque_regions` contract
and generated-Go FullSyntax override. Root-cause profiling found an unnecessary
whole-tree opaque-region walk (~52 us in the representative Go diagnostic); the
trait defaults to `true`, and Go projection plans still collect regions. A
regression test checks valid, new M6 and malformed Go FullSyntax fixtures for
empty opaque-region output, schema validity and exact losslessness. This is a
narrow, evidence-backed work avoidance change, not a Gate C pass; full checks
were rerun after the disposition.

**Rejected and reverted:**

- Go incremental lexer tail/state-copy shortcut and related offset/validation
  adjustments: the matched Gate C Go median/p95 remain 1.956x/1.602x, with no
  sufficiently clear end-to-end benefit to justify keeping the extra path.
- Generated dense/fused table compaction and borrowed/packed runtime paths:
  final JS peak-memory delta was 2068 KB (1.562x Tree-sitter), worse than the
  earlier candidate's 1940 KB; Go memory was also 1.1105x. The higher-complexity
  representation experiment is not retained.
- `shrink_to_fit` token/diagnostic vectors and associated lexer validator
  micro-adjustments: no isolated qualification benefit was established; reverted.
- Oversize-file allowlist entries introduced solely for those experiments were
  removed with the code.

The frozen batch, diagnostics and original M5 candidate patch remain under
`.cache/m5-remediation-20261222/`; the rejected implementation is preserved as
evidence only, not as current code. No new benchmark was run during this audit.
M5 remains IMPLEMENTATION READY, Gate C OPEN / NOT PASS, and F2/F3 OPEN.


Post-disposition verification (after removing the rejected M5 experiments and
regenerating M6 tables with the baseline generator) passed: `tools/check.sh`
397 passed / 0 failed / 4 ignored; serial full grammar-dev 313 passed / 0 failed
/ 25 ignored; no-default, Go parser oracle, generated-table freshness, targeted
real-world/incremental suites, and default/grammar-dev deslop checks all passed.
No performance benchmark was run.


## M6 global coverage gate — WP3 result (2026-12-22)

The M6-WP3 60-file corpus is frozen and hash-verified. The one baseline versus
one candidate correctness sweep found 1/60 FullSyntax Complete/zero-diagnostic
files on each revision, with **zero** non-Complete-to-Complete transitions;
therefore the global gate remains OPEN / NOT PASS (required: six new files,
including one per language). Candidate FullSyntax diagnostic counts are JS
49, Python 420, Go 666 (baseline 49/420/688). All observations remained exact
lossless, schema-valid, and range-valid. Independent language tools accepted
all corpus files but do not prove code-outline structural parity. Root-cause
clusters and bounded WP4 are recorded in `ROADMAP.md`, `EXPERIMENTS.md`, and
`EVIDENCE.md`. M5 Gate C and F2/F3 remain OPEN / NOT PASS / OPEN respectively.

## M6-WP4 — generated Python same-line suite (2026-12-22)

- `cargo run --features grammar-dev --example grammar_codegen`: PASS; the
  generated Python table has 442 states, 271 productions, and zero conflicts.
- Focused synthetic and corpus-backed tests pass. The E1 production-coverage
  test also passes after adding inline `if`, `class`, and `def` examples to its
  separate test corpus. This does not alter the frozen 60-file WP3 corpus.
- `cargo test --features grammar-dev -- --test-threads=1`: **PASS**, 315
  passed / 0 failed / 25 ignored. Ignored tests include manual one-shot
  performance/diagnostic probes; they were not run and no benchmark was
  performed.
- The one WP4 corpus sweep stays within its predeclared acceptance: only
  `dataclasses.py` FullSyntax diagnostics changed (2 to 35) as the former
  whole-file error barrier was removed; class/function reachability, exact
  yield, schema, and ranges hold. No status or diagnostic changes occurred in
  JS/Go or any other corpus file. The Complete count remains 1/60, so this is
  not an M6 global coverage-gate pass.
- M5 Gate C and F2/F3 were not requalified or changed; M6 remains OPEN, not
  COMPLETE.
- `tools/check.sh`: **PASS** (397 passed / 0 failed / 4 ignored across
  architecture, default, analysis, and grammar qualification; all three Clippy
  configurations and package hygiene passed).
- `cargo check --no-default-features`: **PASS**. No feature defaults changed.


## M6-WP5 — generated JavaScript automatic semicolon insertion (2026-12-22)

The bounded package-level policy adds zero-width synthetic terminators only
when the LR state accepts them. The default trigger requires a line break,
`}`, or EOF plus no raw-token action; explicit terminators suppress redundant
insertion, and package-declared non-terminating-after terminals protect
incomplete expressions. Restricted boundaries and forbidden line terminators
are handled before fused/reference dispatch. Top-level semicolonless item
boundaries align generated-session Outline and fresh parse trees. Policy
metadata is validated and checkpointed.

- Focused generated-JS tests cover continuations, line-broken prefix updates,
  `return`/`break`/`continue`, invalid line-broken/bare `throw`, arrow and
  incomplete-assignment boundaries, same-line missing separators, imports,
  declaration/expression boundaries, exact lossless/schema/range invariants,
  and Outline incremental-vs-fresh parity. A structural assertion confirms a
  line-broken prefix update after a completed expression becomes its own
  expression statement; malformed complete-document cases match the canonical
  item driver.
- Independent Node v26.8.2 `--check` accepts valid multiline assignment and
  prefix-update continuations and rejects line-broken/bare throw, arrow,
  incomplete assignment-RHS, and same-line missing-separator samples. WP3's
  independent Node checks still accepted all 20 unchanged corpus JavaScript
  files. These oracles validate syntax acceptance, not generated-tree parity.
- On the unchanged 60-file corpus, FullSyntax Complete moves **1/60 → 3/60**
  (both gains in JavaScript; final per-language counts: JS 2/20, Python 0/20,
  Go 1/20). JS FullSyntax diagnostics move **49 → 23**; JS Outline diagnostics
  move **45 → 22**. There are 141 additional non-error top-level nodes across
  19 JS files; 17/20 improve in status or diagnostic count, with zero JS
  regressions. Python and Go are unchanged. All 120 final plan/file observations
  have exact yield, valid schema, and zero invalid ranges.
- Final verification: serial `cargo test --features grammar-dev --
  --test-threads=1` passed **318 / 0 failed / 25 ignored**; `tools/check.sh`
  passed (**397 / 0 failed / 4 ignored**), and
  `cargo check --no-default-features` passed. The final focused ASI/package/parity
  receipt also passed; no ignored test or measurement probe was manually run.
- A known deferred ECMAScript special case remains: same-line ASI after
  `do ... while (...)` inside a function body (Node accepts it; generated JS
  FullSyntax returns Recovered). This is outside WP5's frozen assertions; no
  full ECMAScript-support claim is made.
- M6 global Complete gate remains OPEN / NOT PASS (six new files required,
  including one per language). M5 remains IMPLEMENTATION READY; Gate C remains
  OPEN / NOT PASS and F2/F3 remain OPEN. No performance benchmark or
  default-feature change was made.


## M6-WP6 — bounded capability batch and global gate result (2026-12-22)

- `cargo run --features grammar-dev --example grammar_codegen`: PASS
  (generated tables fresh/round-trip checked by qualification).
- On the unchanged frozen 60-file corpus, FullSyntax Complete is **11/60**
  (JavaScript 8/20, Python 1/20, Go 2/20), up from 3/60; there are **8 newly
  Complete** files (6 JS, 1 Python, 1 Go) and no baseline-Complete regression.
  FullSyntax diagnostics fall JS 23->16, Python 453->283, Go 666->443;
  Outline diagnostics fall JS 22->8, Python 207->87, Go 386->193. All 120
  observations retain exact lossless yield, valid schema, and valid ranges;
  one pre-existing Python Outline `Partial` observation is unchanged.
- Reuse gate: Go uses the shared package-declared automatic-semicolon runtime
  (from WP5); Python uses a default-off generic item-boundary layout hook.
- Focused capability/incremental tests pass. Serial full grammar-dev:
  **319 passed / 0 failed / 25 ignored** (ignored manual probes not run).
  `tools/check.sh`: **PASS**, **397 passed / 0 failed / 4 ignored** across
  rustfmt, architecture rules, all three Clippy configurations, default and
  analysis tests, grammar qualification, and package hygiene.
  `cargo check --no-default-features`: **PASS**.
- M6 global coverage/reuse gate: **PASS** for the bounded frozen corpus scope.
  No full-language or Tree-sitter parity claim, no benchmark, and no M5 Gate
  C/F2/F3 requalification. M6 is **COMPLETE** within this bounded frozen
  coverage/reuse scope (project-owner accepted 2026-12-22; annotated tag
  `m6-coverage-reuse-qualified`); M7 was not opened during M6 closeout.


## M7 first checkpoint qualification (2026-12-22)

Frozen scope and criteria: [M7-SCOPE.md](M7-SCOPE.md) (frozen before
implementation; hash in [EVIDENCE.md](EVIDENCE.md), unchanged through closeout).
Results are within the frozen six-language checkpoint scope. Finite closeout
audit **PASS**; project owner accepted **M7 COMPLETE** in that scope (2026-12-22;
annotated tag `m7-six-language-checkpoint`). Five generated frontends
(`javascript-generated`, `python-generated`, `go-generated`, `rust-generated`,
`csharp-generated`) are distinct from the shared procedural `typescript`
frontend (`javascript::typescript_frontend()`); M8 is not opened and M5/M6
statuses above are unchanged.

### New framework qualification (Rust, C#, TypeScript)

- Registered frontends: `rust-generated` and `csharp-generated` are opt-in
  generated frontends under `grammar-dev`; TypeScript is the existing
  JS/TS-core-qualified frontend.
- All six languages in the final 182-observation probe satisfy exact lossless
  yield, schema validity, and UTF-8 byte-range validity. New-language
  conformance fixtures are FullSyntax Complete with zero diagnostics and do
  not use opaque-region fallback.
- New-language real-world corpus (`tests/fixtures/m7/`; 31 files, oracles
  frozen in `.cache/m7/oracle/`): Rust 12/12 Complete + 1/1 conformance
  Complete; C# 4/4 Complete + 1/1 conformance Complete; TypeScript 9/12
  corpus Complete (3 Recovered with explicit diagnostics, no baseline-Complete
  regression) + 1/1 conformance Complete (baseline was `Partial` with 8
  diagnostics).
- `tests/m7_frontend_qualification.rs` passes: conformance/no-opaque, lossless
  malformed-input recovery reaching later declarations, incremental edits
  matching fresh parse structurally across plans, and structural queries
  capturing language nodes/ranges.
- Reuse: TypeScript uses the shared JS/TS scanner/parser/spec core; Rust and
  C# use `frontends/simple_generated.rs` plus the shared generated document,
  recovery, projection, checkpoint and registry paths. No performance
  benchmark or optimization campaign was run.

### Existing practical corpus (frozen M6 60 files)

| Metric | Baseline (M6 closeout) | M7 final | Delta |
|---|---:|---:|---:|
| FullSyntax Complete | 11/60 (JS 8, Py 1, Go 2) | **15/60** (JS 9, Py 2, Go 4) | +4 (1 per language) |
| FullSyntax diagnostics | JS 16, Py 283, Go 443 | JS 14, Py 192, Go 278 | -2 / -91 / -165 |
| Baseline-Complete regressions | — | **0** | — |
| Practical observations invariants | 120/120 | **120/120** | retained |

Remaining practical files stay incomplete with explicit diagnostics and
lossless yield. `tests/core_grammar_qualification.rs` now covers all five
generated modules (JS/Python/Go/Rust/C#) and added grammar/coverage fixtures
for M7 productions; generated tables pass freshness and round-trip checks.

### Command receipts

- `cargo fmt --check`, architecture rules, Clippy default/analysis/grammar-dev,
  default/analysis test suites, grammar qualification, and package-list
  hygiene: **`tools/check.sh` PASS** — 397 passed / 0 failed / 4 ignored
  (receipt `.cache/m7/receipts/check.log`, SHA-256 `ea882e75ba8873900b3438647fc24eab0d38a5d96d8c4f6936665ee1475b317f`).
- Serial full `cargo test --features grammar-dev -- --test-threads=1`:
  **323 passed / 0 failed / 25 ignored** (receipt `.cache/m7/receipts/full_grammar_dev.log`,
  SHA-256 `fc2224c198c4f42e9a8746ced696883f540d361f1985a1fe977420840aa30e5f`). Ignored tests are manual probes not run.
- `cargo check --no-default-features`: **PASS** (receipt
  `.cache/m7/receipts/no_default.log`, SHA-256 `42d77d285d81531bcec72e514a2ce703c7237b03b240bc458e3c6ef3bed04316`).
- Closeout audit targeted reruns: generated-table freshness/round-trip 1/1
  PASS (`.cache/m7/receipts/closeout_audit_tests.log`, SHA-256
  `9c691e52fde825c01b68b697bf96aa7f50e92f989a1fb6658c6fa458f95c3462`);
  `tests/m7_frontend_qualification.rs` 4/4 PASS
  (`.cache/m7/receipts/closeout_m7_tests.log`, SHA-256
  `5f888ce5717a826816f708a4e2988c2a6462eec99a8a9234aeba6b079f03ed98`).
- Raw candidate probes, oracle logs, and source checkpoints live under the
  ignored `.cache/m7/` directory; canonical fixture hashes are in
  `tests/fixtures/m7/SHA256SUMS`.
- Remaining qualification debt and M8 bottleneck handoff: M5 Gate C/F2/F3,
  practical JS/Python/Go incompleteness, TypeScript 3 recovered files, Rust/C#
  bounded subsets, generated-table/authoring footprint, shared-machinery
  boundaries, incremental latency and memory evidence are summarized in
  [ROADMAP.md](ROADMAP.md) (`M8 bottleneck evidence handed off`). No M8 work was
  started and no qualification/performance claim is widened.

## M8–M12 bounded scale closeout (2026-12-22)

Frozen scope, gates, corpus provenance, closeout results and non-claims:
[M8-M12-SCOPE.md](M8-M12-SCOPE.md). Verification receipt:
`.cache/overnight-20261222/receipts/check-m8-m12.log` (ignored workspace
cache). Results within frozen scope only; no full-language/Tree-sitter-parity
or performance claim.

- **M9 C/C++/Java qualification (`tests/m9_frontend_qualification.rs`, 6 tests):**
  conformance fixtures (`tests/fixtures/m9/conformance/{c,cpp,java}`) are
  Complete with zero diagnostics under FullSyntax, Surface and Outline;
  frozen 12-file corpora (`tests/fixtures/m9/corpus/{c,cpp,java}/`, provenance
  in `SOURCES.md`, hashes in `SHA256SUMS`) have 12/12 FullSyntax Complete per
  language and satisfy lossless/schema/range invariants; malformed recovery
  remains lossless with explicit diagnostics and reachable later
  declarations; incremental edits converge with fresh structural parity across
  plans; structural queries capture expected nodes/spans.
- **M11 Vue/Svelte qualification (`tests/m11_frontend_qualification.rs`, 5 tests):**
  conformance components are Complete with zero diagnostics under all plans;
  document structure nodes (`<template>`, `<script>`, `<style>`) are
  queryable, embedded scripts are Complete and query-routed with original
  source spans; template/style are explicit opaque/unsupported regions.
  Frozen 12-file Vue and 12-file Svelte corpora all satisfy document and
  embedded lossless/schema/range invariants and document FullSyntax Complete
  12/12 each; embedded scripts are Complete 10/12 (Vue) and 12/12 (Svelte),
  with explicit diagnostics on incomplete embedded results. Malformed embedded
  script leaves independent regions reachable; unclosed regions recover with
  explicit diagnostics; region-boundary, language-attribute and content edits
  converge incrementally and reroute embedded language; unknown script
  language and source limits are explicit.
- **Verification matrix:**
  - `tools/check.sh` **PASS** (receipt SHA-256
    `46cdb58efbee0743fc166538971a59d9a5c4b02a4ae96572d33fd445fa230c34`):
    rustfmt, architecture rules (5/5), Clippy default/analysis/grammar-dev
    `-D warnings`, default tests 184 passed/2 ignored, analysis tests 203
    passed/2 ignored, grammar qualification 7/7, package-list hygiene.
  - Deslop (`deslop-please --allow .deslop-allow --lang rust --features
    grammar-dev --json`): PASS with 0 diagnostics (receipt SHA-256
    `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`).
  - Full `cargo test --features grammar-dev -- --test-threads=1`: 335 passed / 0 failed / 25 ignored.
  - `cargo check --no-default-features`: PASS.
- **Unchanged debt:** M5 remains IMPLEMENTATION READY, Gate C OPEN/NOT PASS,
  F2/F3 OPEN; no performance benchmark or optimization was evaluated; M6
  practical corpus coverage and M7 subset limitations remain as recorded.

## M13 core evolution — verification and closeout record (2026-12-23; COMPLETE in bounded Core Improvement scope)

Scope, baseline, measurements, hypothesis disposition and non-claims:
[M13-SCOPE.md](M13-SCOPE.md). Baseline is `f406298`; the only runtime change is
H1 in `src/engine/lex_incremental.rs` plus the reproducible `examples/m13_probe.rs`
and docs. Project owner accepted Gate A PASS in frozen scope on 2026-12-23
after finite closeout audit; closeout commit is tagged
`m13-core-evolution-qualified`. M5 remains IMPLEMENTATION READY, Gate C OPEN /
NOT PASS, F2/F3 OPEN; M14 had not opened at this dated M13-A closeout; production defaults unchanged.

- **Gate A (M13 Core Improvement): PASS in frozen scope** (project-owner
  accepted 2026-12-23 after finite closeout audit). H1 paired A/B (release, CPU 19, 5 alternating pairs per
  workload, 100 samples after 16 warmups): incremental edit median ratios
  javascript-generated 0.761, python-generated 0.795, go-generated 0.675;
  p95 ratios 0.742/0.817/0.678; per-edit allocation calls/bytes/peak unchanged.
  Fresh full/outline paired ratios 0.987–1.016 (noise), deterministic
  allocation counters identical, peak ratio 1.000. Threshold (>=15% median
  reduction on all three generated workloads) met with no p95/alloc/peak
  regression. Targeted incremental lexer/session/checkpoint and
  M7/M9/M11 qualification tests pass.
- **Gate B (M5 Gate C): OPEN / NOT PASS; F2/F3 OPEN.** No formal Gate C batch
  was run in the single-batch budget (0/1 used): H1 improves the shared
  Go-generated incremental path, but the JS peak-memory (1.562x formal) and Go
  peak-memory (1.1105x formal) blockers are unchanged and a formal batch could
  not satisfy the frozen worst-case rule without selective reporting. No
  threshold/comparator/workload was changed and no M5 debt is claimed resolved.
- **M13.3 multi-language resource audit:** lazy process-shared artifacts
  (13 initialized frontends total live growth 2,613,478 B; generated table
  shared=true and second instance 0 artifact bytes in the existing lifecycle
  probe), 13 concurrent sessions held 13,031,907 B with 0 B leaked vs artifacts
  after drop; no cross-language isolation/budget blocker found. Per-session
  retained checkpoints are large for Python/JS; documented as M14 application
  trimming candidate; no eviction framework added.
- **Application readiness:** capability matrix and concrete M14 gaps added to
  `docs/APPLICATION-INTEGRATION.md` (mixed incremental session missing,
  serialization DTO missing, embedded diagnostic mapping manual, lex checkpoint
  trim missing, semantic analysis out of scope).
- **Verification matrix:**
  - `tools/check.sh`: **PASS** (receipt `.cache/m13-20261223/final_receipts/check.log`
    SHA-256 `1c5727f9bc86403762cdeeae1140a2b0073c24d540c891e1c089c15530b41823`):
    rustfmt, architecture 5/5, Clippy default/analysis/grammar-dev `-D warnings`,
    default tests 184 passed/2 ignored, analysis tests 203 passed/2 ignored,
    grammar qualification 7/7, package list hygiene.
  - Full `cargo test --features grammar-dev -- --test-threads=1`: 335 passed / 0 failed / 25 ignored
    (receipt `86be74ba86636e69799442b19c963b9409861983f6f95589aa2279701af6e114`).
  - `cargo check --no-default-features`: PASS (receipt `db96a7b00a1a6e1bd4587653dcc2451d74608c6e678b3c2769c39a4e01c9c0ec`).
  - `deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json`:
    PASS, 0 diagnostics (SHA-256 `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`).
  - Independent oracles: Java `java_parse_oracle` PASS (all 12 corpus +
    conformance); C/C++ compiler syntax oracle PASS (12 C + 12 C++ + conformance,
    include paths for zimg/OpenEXR examples); Vue `@vue/compiler-sfc` oracle PASS
    (12 corpus + conformance); Svelte TypeScript/region oracle PASS (12 corpus +
    conformance); M9/M11 frozen corpus `SHA256SUMS` verification PASS.
  - M6/M7/M9/M11 qualification suites, recovery/reachability, mixed source
    mapping/embedded queries, resource contracts, generated freshness and
    architecture/deslop checks are included in the full grammar-dev suite/check
    above.
  - Closeout audit tests (serial): `core_incremental_lex` 5,
    `core_grammar_session_checkpoint` 3, `core_grammar_stage6_checkpoint` 4,
    `m4_stateful_convergence` 2 = **14 passed / 0 failed**; receipt
    `.cache/m13-20261223/final_receipts/closeout_audit_tests.log` SHA-256
    `b7b4c8062ee4365c1f41a970b4d7e18f250639e07d5b4cb92b89332645eb52e2`.
- **Closeout audit / caveats:** no concrete blocker found in H1 tail-token
  bulk-copy, checked state-arena rebasing, EOF/no-tail handling or zero/
  non-zero delta behavior; non-zero-delta/diagnostic/checkpoint paths retained.
  Paired A/B methodology: 5 alternating baseline/candidate pairs/workload,
  pinned CPU 19, release, 100 samples after 16 warmups; Gate A threshold and
  acceptance rule were fixed before formal paired measurement and accept
  decision; provenance limitation (one exploratory H1 diagnostic preceded the
  consolidated scope record) is retained in M13-SCOPE.md. Allocation bytes/peak
  are counting-allocator accounting, **not physical RSS**; no physical-RSS
  reduction is claimed and H1 does not resolve Gate C peak-memory debt or
  constitute a Gate C pass.
- **Experiment budget:** used 1/6 substantive (H1 accepted); remaining 5/6
  unused under Mandatory Stop Policy; H2 deferred; H3/H4 evidence-only; H5 not
  reopened; Gate C batch 0/1 used. No further benchmark/optimization campaign,
  default change, 12th frontend or M14 work was authorized/performed.


## M13-B final technical qualification — owner-approved scope exception (2026-12-23)

- **Status:** **M13-B TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION.** The owner accepts H4 v2 while preserving the frozen one-implementation cap and recording that v2 exceeded it. Two earlier compile-only sketches failed codegen; their experiment classification was not predeclared, so campaign-level budget compliance is not declared PASS. H4 v1 remains rejected and is absent from final source; Gate F retains the recorded scope exception. No unqualified process-compliance claim is made.
- `tools/check.sh` (`check4`) exit 0: rustfmt, architecture rules, Clippy default/analysis/grammar-dev, default and analysis tests, grammar-dev qualification 7/7 (209.27s), package-list hygiene. Full serial `cargo test --features grammar-dev -- --test-threads=1`: 339 passed, 0 failed, 25 ignored. `cargo check --no-default-features` exit 0. The ignored tests include manual measurements; `go_oracle_qualification` was ignored by the harness, while the separate exact-source Go standard-library parser oracle passed.
- Focused H4 tests: `m13b_pressure` 3/3; `go_generated_frontend` 6/6, including `go_incremental_session_matches_fresh_parse_across_plans` (checkpoint resume and fresh equivalence). Go function literal Complete/0, lossless/schema-valid; generic instantiation remains Recovered/1; other pressure cases retain their recorded results.
- H4-v2 Go LALR: 477 states, 131,652 action bytes + 129,744 goto bytes = 261,396 (+3.76% vs H3's 251,920; frozen cap 5%); one pre-existing GLR cell, zero unresolved, branch cap unchanged. Five paired runs on CPU 19/frozen M5 Go edit workload: median 0.966, p95 1.033; allocator calls/bytes/peak and logical checkpoint bytes unchanged; zero fallbacks. These are table-size and allocator-accounting results, not physical RSS or literal-specific latency.
- `deslop` exit 0/0 diagnostics; 11 Markdown files/0 broken links; `git diff --check` passes. Frozen M5/M6/M7/M9/M11 corpus hashes verified; no corpus/oracle fixture changed during the correction. No formal M5 Gate C batch was run. M5 remains IMPLEMENTATION READY, Gate C OPEN / NOT PASS, F2/F3 OPEN. No default change, 12th frontend, M13-C, or unsupported application-readiness claim was made at this M13-B closeout; the separately authorized M14 campaign is recorded below.
- Raw logs and traces remain under ignored `.cache/m13b-20261223/`; see `docs/M13-B-SCOPE.md` and `docs/EVIDENCE.md` for evidence identities. The annotated milestone tag is `m13b-architectural-evolution`.

## M14 application runtime/workspace qualification (2026-12-23 — COMPLETE)

**Status:** COMPLETE in the owner-accepted frozen bounded application/workspace
scope; annotated tag `m14-workspace-intelligence`. Gate G retains the disclosed
measurement-sequencing deviation; this is not unqualified process compliance.
**Frozen body SHA-256:**
`a1e87e92ed2f9a125626aa76f57a80958ea4aa57a9d3bca2392ae40e73f22a76`.

- **Gate A:** PASS. Runtime tests 6/6 and analysis-adapter combination 7/7.
  JavaScript, TypeScript and Python use Incremental Core; other eight
  languages expose legacy fallback as `OutlineOnly`. Revision lifecycle,
  stale-request rejection, failure atomicity, detached snapshots and close
  accounting are covered.
- **Gate B:** PASS. Workspace target 9/9 and application-serde workspace target
  10/10. All 148/148 frozen files and all 11 language cases index; path/name,
  file/declaration/logical-byte/result/context/scope limits, UTF-8 ranges,
  rejected-update invalidation, duplicate ambiguity, unrelated-file stability,
  nested scope and candidate tampering are tested. Context rejects a caller-
  mutated candidate rather than allowing altered name/range/evidence metadata.
- **Gate C:** PASS for finite adapter parity only. The revision-tagged JS/TS
  adapter matches direct `analysis::analyze` field-for-field on the three frozen
  fixtures. No semantic resolution, LSP parity or cross-language analysis is
  claimed.
- **Gate D:** PASS. Diagnostic and structural edit deltas preserve shifted,
  introduced, resolved and uncertainty states; Vue/Svelte one-shot mapped
  diagnostics/queries pass 1/1. Opaque template/style coverage is not inferred.
- **Gate E:** PASS on the corrected final source. One release-probe run indexed
  148 files / 2,374,855 bytes / 5,629 declarations / 757,972 estimated logical
  retained bytes; cold index 91.640 ms; lookup p95 1.711 µs; 1 KiB edit p95
  8.669 µs; serialized 32-candidate response 9,278 bytes. Five `/proc` samples
  show max RSS/`VmHWM` 6,996 KiB, max sampled PSS 5,112 KiB and swap 0. No
  allocator-byte instrumentation was collected; these measures are distinct
  and are not an LSP or M13 comparison.
- **Gate F:** PASS. Final-source
  `cargo test --features application,grammar-dev -- --test-threads=1`:
  **355 passed, 0 failed, 25 ignored**, including the workspace and
  caller-tampering regressions. App runtime/workspace/mixed targets total 16/16;
  analysis adapter 7/7; Serde workspace 10/10. Four corpus manifests and Go,
  Java, Vue and Svelte independent oracles pass. Ignored/manual tests remain
  explicitly unrun.
- **Gate G:** PASS with the measurement-sequencing deviation. Final-source
  `tools/check.sh` exit 0, `cargo check --no-default-features` exit 0,
  deslop 0 diagnostics, documentation link/path check and `git diff --check`
  pass. Production default remains `outline`; application features are opt-in.

**Receipt identities** (all raw receipts are ignored under `.cache/m14-20261223/`):

- Release probe binary SHA-256:
  `57b3f12d7a073a603f78408e06c1b93b314f17bd74c78c8d2ca9b26a03682064`.
- Final full serial grammar-dev log SHA-256:
  `bfb3109aaa3647c3844fb790e26b5af5b175eb96155c88385820c5e370c2da2e`.
- Final `tools/check.sh` log SHA-256:
  `214d5ef731f6fad9685b0a3f9443c045173c38bcb4b7c00e1e92b812ae9a2c5f`.
- Final no-default log SHA-256:
  `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`.
  The post-fix source-input manifest SHA-256 is
  `4b0516b4d56bfcd2ebb87e77bf68d50dd2f18aad1deeab697d069899f16d3d42`;
  all 15 listed inputs verify. More receipt hashes and prior probe identities
  are catalogued in `docs/EVIDENCE.md`.

Two earlier probes were on superseded binaries and remain preserved/excluded:
the first binary identity and outputs/host/process receipts are in
`measurements/preliminary/`; the second binary and receipts are in
`measurements/pre-closeout-fix/`. Exactly one post-correction run qualifies the
final source. No A/B, repeated corrected-final condition, threshold change or
unqualified process-compliance claim. M5 remains IMPLEMENTATION READY, Gate C
**OPEN / NOT PASS**, F2/F3 **OPEN**. No M5 Gate C batch, 12th language or M15
implementation was started.

## 2026-12-23 — M15/M16 finite closeout

- **M15: COMPLETE within the frozen bounded Pi-integration scope.** The
  real-Pi lifecycle/tool path, Rust helper protocol/process tests, frozen
  148-file workspace, stale-edit guard, one-host cold/warm resource gate,
  regressions, independent Go/Java/Vue/Svelte oracles, and user-facing docs all
  passed. Final `tools/check.sh` exited 0; the complete serial
  `application,grammar-dev` suite passed 356, failed 0, ignored 25. No feature
  default or historical qualification gate changed. Node extension tests: 6/6;
  Rust helper tests: 18/18; helper Clippy and formatting passed.
- **M15 resource evidence (one host):** on the exact 148-file / 2,374,855-byte
  frozen workspace, 30 cold starts+handshakes had 2.616 ms p95; 30 warm
  changed-file feedback calls had 7.285 ms p95. All exited without orphans.
  The helper retained 757,972 logical bytes; maximum sampled PSS was 5,246 KiB.
  The final real-Pi session blocked a stale edit without changing the checkpoint,
  then allowed a refreshed edit and attached one syntax/outline-only feedback
  message. Pi/helper peak sampled PSS was 175,257/3,029 KiB; no process group
  remained after shutdown. These are not LSP or cross-host comparisons.
- **M16: PARTIAL, not qualified.** Task 1's single matched pair used 15,966
  standard vs 31,467 code-outline assistant tokens (+97.1%); candidate elapsed
  time was 25.2% lower but its task answer made two incorrect claims about
  Rust's feature gate and Tree-sitter. The no-lower-task-success and >=20%
  token-reduction gates therefore failed; no second pair or pair-level process
  sample exists. Task 2's UTF-8-safe excerpt regression passed; Task 3's stale
  edit/refresh dogfood passed. Task 2's real-Pi change needed one repair after
  an ambiguous 13-match edit was rejected; the specific regression was then
  independently tested. Task 4 showed syntax-complete/no-diagnostic Rust output
  for a type-invalid example and a measured on-demand `rustc`
  `E0308`. The M16-B memory-targeted Pi Lens workflow was unavailable, so no
  LSP-parity evidence exists.
- The M14 measurement-sequencing deviation remains disclosed; no unqualified
  process-compliance claim is made. The preliminary M15 resource probe and
  superseded pre-final result remain preserved but are excluded. M15 is
  committed and pushed under annotated tag `m15-pi-integration`; M16 remains
  partial and has no completion tag. M5 Gate C/F2/F3 remain OPEN / NOT PASS.
  See [M15-M16-SCOPE.md](M15-M16-SCOPE.md) for per-gate results and
  [EVIDENCE.md](EVIDENCE.md) for receipt identities.


## M18 verification record (2026-12-23)

M18 cross-file live integration verification: `tools/check.sh`,
`integrations/pi-helper` tests (23 passed) including cross-file edit/refresh/
deletion protocol tests, extension tests (12 passed) including compact
cross-file feedback and inactive-tool cross-file automatic feedback, and new library relationship tests (7 passed). No parser,
grammar, feature-default, or historical gate change. See
[M18-CROSS-FILE-LIVE-INTELLIGENCE.md](M18-CROSS-FILE-LIVE-INTELLIGENCE.md).


## M19 verification record (2026-12-23)

M19 accepted efficiency changes (indexed extraction ranges; shared parsed
outline reuse in helper/runtime/workspace) verified with `tools/check.sh`
exit 0, helper tests 23 passed, extension tests 12 passed, and relationship
tests 7 passed. Paired release probe evidence is under
`.cache/m18-m20-20261223/receipts/m19/`. E1 was rejected and reverted; E2/E3
accepted with no material regression. See
[M19-INCREMENTAL-INTELLIGENCE-EFFICIENCY.md](M19-INCREMENTAL-INTELLIGENCE-EFFICIENCY.md).


## M20 live coding qualification record (2026-12-23)

Frozen 6-task finite matrix completed across native Pi, accepted M17 baseline
and final candidate: 18/18 task verifications passed; candidate produced 6
automatic cross-file notes (T1–T4/T6) with T5 silent and T4 shadow file
unreported; all trials ran with retrieval tool inactive and deterministic
stale-guard coverage asserts automatic Code Guard without tool calls.
Metrics and limits are recorded in
[M20-LIVE-CODING-QUALIFICATION.md](M20-LIVE-CODING-QUALIFICATION.md) and
`.cache/m18-m20-20261223/m20/summary.json`. Bounded dogfooding readiness
only; no LSP comparator, broad claim, or historical M5/M16 gate pass.


## M21 verification and qualification record (2026-12-24)

Baseline M18–M20 confirmation on `61a8f3b`: `tools/check.sh` exit 0. Final M21
accepted source: `tools/check.sh` exit 0 (default/analysis/grammar-dev/
application Clippy and tests, grammar qualification 7 passed, package hygiene),
relationship tests 8 passed, runtime tests 8 passed, helper Clippy exit 0 and
helper tests 23 passed, extension tests 13 passed. R1 forensic, paired
E7/E8/E8b/E5/E6 measurements and R4 harder-suite receipts are recorded in
`docs/EVIDENCE.md` and `.cache/m21-20261223/`. Historical M5/M16 gates are
unchanged; M21 readiness is bounded-scope only.


## M22 partial scale checkpoint verification (2026-12-24)

Baseline M21 `3005791`: retained. Final M22 partial checkpoint source:
`tools/check.sh` exit 0 (fmt, architecture rules, all feature Clippy
combinations `-D warnings`, default/analysis/application/application-serde/
mixed tests, grammar-dev qualification 7 tests, package hygiene); helper
tests 29 passed, extension tests 14 passed, application relationship tests
10 passed, workspace tests 12 passed (`final-helper-tests.log`,
`final-extension-tests.log`, `m22-tools-check.log`). Metric receipts and
shared-host caveats are in `.cache/m22-scale/receipts/final-*` and
[M22-SCALE.md](M22-SCALE.md). Primary scale gates pass; stretch 50k RSS target
and 5 MiB edit latency/memory are unmet and explicitly recorded. M22 is
PARTIAL: no completion tag is created; verified improvements are committed and
pushed. Historical M5/M16/M17–M21 qualification debt is unchanged.


## M23 scale continuation verification (2026-12-24)

Baseline `758641d`: preserved. Final M23 partial checkpoint source:
`tools/check.sh` exit 0 (fmt, architecture rules, all feature Clippy
combinations `-D warnings`, default/analysis/application/application-serde/
mixed tests, grammar-dev qualification 7 passed in 287.6 s, package hygiene);
helper tests 29 passed + helper Clippy exit 0; extension tests 14 passed;
application relationship tests 10 passed; workspace tests 12 passed
(`m23-helper-tests.log`, `m23-helper-clippy.log`,
`m23-extension-tests.log`, `m23-relationship-tests.log`,
`m23-tools-check.log`). H1–H3 accepted results and remaining 5 MiB/50k
stretch limits are recorded in
[M23-SCALE-CONTINUATION.md](M23-SCALE-CONTINUATION.md) and
`.cache/m22-scale/receipts/m23-*`. M23 remains PARTIAL; no completion tag.


## M24 prefix-preserving lex verification (2026-12-24)

Baseline `4a8b84c` preserved. `tools/check.sh` exit 0 on final M24 source:
fmt, architecture rules (size budget satisfied via
`src/engine/lex_incremental/prefix.rs`), all feature Clippy combinations
`-D warnings`, default/analysis/application/application-serde/mixed tests,
grammar-dev qualification 7 passed in 327.7 s, package hygiene. Helper tests
29 passed, extension tests 14 passed, incremental-lex tests 11 passed and
core-engine tests 17 passed (including randomized edit sequences and JSON
reuse/plan cases). M24 remains PARTIAL; H5 accepted results and remaining
tree/50k/import frontiers are in
[M24-SCALE-EVOLUTION.md](M24-SCALE-EVOLUTION.md).


## M25 trivia tree reuse verification (2026-12-24)

Baseline `f20a94f` preserved. `tools/check.sh` exit 0 on final M25 source:
fmt, architecture rules, all feature Clippy combinations `-D warnings`,
default/analysis/application/application-serde/mixed tests, grammar-dev
qualification 7 passed in 293.5 s, package hygiene. Helper tests 29 passed,
extension tests 14 passed, core-engine 17 passed, incremental lex/session 12
passed (including middle-of-file trivia direct reuse, middle code edit normal
parse and randomized fresh-tree equivalence). M25 remains PARTIAL; see
[M25-SCALE-EVOLUTION.md](M25-SCALE-EVOLUTION.md).


## M26 literal reuse and suffix convergence verification (2026-12-24)

Baseline `243e01d` preserved. `tools/check.sh` exit 0 on final M26 source:
fmt, architecture rules, all feature Clippy combinations `-D warnings`,
default/analysis/application/application-serde/mixed tests, grammar-dev
qualification 7 passed in 315.2 s, package hygiene. Helper tests 29 passed,
extension tests 14 passed; core-engine 17 and incremental lex/session 12
passed (including middle comment/number direct reuse, identifier normal
reparse, randomized fresh-tree equivalence). M26 PARTIAL; see
[M26-SCALE-EVOLUTION.md](M26-SCALE-EVOLUTION.md).


## M28 intelligence depth closure verification (2026-12-24)

Implementation checkpoint `0983ff1` (baseline M27 `bd076f0` preserved).
`tools/check.sh` exit 0 (`m28-tools-check-v4.log`): rustfmt, architecture rules
5, all feature Clippy combinations `-D warnings`, default/analysis tests,
application runtime/workspace, application+analysis adapter, application+mixed
source maps, application-serde response bounds, grammar-dev qualification 7
passed in 286.1 s, package hygiene. Targeted application suites
(`m28-application-tests-v4.log`): intelligence foundation 6, live checks 7,
relationship scenarios 6, relationships 11, semantic contracts 8 passed.
Helper tests 38 protocol + 3 process passed (`m28-helper-tests-v4.log`);
extension tests 17 passed (`m28-extension-tests-v4.log`). M28 completion
criteria are assessed as met in [M28-SCOPE.md](M28-SCOPE.md); unresolved
limitations remain explicit in [M28-REPORT.md](M28-REPORT.md) and the scope
closure record (no CFG/data-flow/type inference, 13 limits-probe gaps, 3,058
unresolved-call candidates, syntactic typed receivers, bounded scale discovery,
constructed/one-model live trials). Historical unresolved gates unchanged.


## M29 system-wide intelligence evolution verification (2026-12-25)

Implementation checkpoint `9f22257` (baseline `e5d8d14` preserved).
`tools/check.sh` exit 0
(`.cache/m29/qualification/check.log`): rustfmt, architecture rules 5, all
feature Clippy combinations `-D warnings`, default/analysis tests,
application runtime/workspace, application+analysis adapter, application+mixed
source maps, application-serde bounds, grammar-dev qualification 7 passed in
280.70 s, package hygiene. Targeted suites: `application_semantic_depth` 10
passed, `application_flow_analysis` 5 passed, `application_m29_qualification`
3 passed (repeated 11-language repair workflows, 14 independent semantic tasks
including both cross-file update orders, 148-file corpus zero certain false
positives). Helper tests 41 protocol + 3 process passed; extension tests 17
passed. Limits probe closes 11/13 M28 gaps (remaining: unbound identifier and
implicit Go interface satisfaction, both requiring broader semantic models).
Generated frontend real-world coverage 14 passed after adding modern Python/JS
fixtures and JS object-pattern alias-default/rest-parameter grammar support
(regenerated tables; JS 503 states, conflict count unchanged at 1); full
grammar-dev suite (`cargo test --features grammar-dev -- --test-threads=1`) exit 0:
347 passed, 0 failed, 25 ignored (`.cache/m29/qualification/grammar-dev-full.log`);
`cargo check --no-default-features` exit 0.
Measurements under noisy host load: check corpus +3.8–8.6% / synthetic
+2.5–4.3% in paired runs, full-snapshot HWM ~+6%; helper scale HWM 10k
31,716 KiB (+0.9%), 50k 141,624 KiB (+0.16%, 138.3 MiB <= 160 MiB), retained
logical bytes unchanged. M29 completion criteria met with explicit limits in
[M29-SCOPE.md](M29-SCOPE.md) and [M29-REPORT.md](M29-REPORT.md); historical
unresolved gates unchanged.

### M29 continuation closure (checkpoint `849cfe4`)

Final implementation checkpoint `849cfe4` (pushed; includes continuation
`dc62918` and Python PEP 695 `93c3de1`) revalidated after all changes:
`tools/check.sh` exit 0 (`.cache/m29/qualification/check-continuation-final2.log`;
grammar-dev qualification 7 passed in 298.63 s, architecture rules 5,
all feature Clippy matrices, default/analysis/workspace/mixed/serde tests and
package hygiene); full serial grammar-dev suite 347 passed / 25 ignored / 0
failed (`.cache/m29/qualification/grammar-dev-full-final.log`); helper 42
protocol + 3 process tests; extension 17 passed; no-default check exit 0;
workspace intelligence/initializer-flow/semantic/flow/M29 qualification suites
passed; Python PEP 695 grammar coverage passed (36.49 s) and frontend
coverage 14 passed. Final envelope (`closure-envelope.txt`, host load
2.07→3.81 and `zg` ~107% CPU): 148-file corpus checks 42.174 ms, 76
uncertain-only findings; synthetic big check 0.098 ms; corpus check HWM
23,136 KiB; workspace 801 files index 11.983 ms / check 0.012 ms; scale
helper 10k HWM 32,272 KiB / 50k HWM 144,152 KiB (140.8 MiB <=160 MiB), retained
logical bytes unchanged (10k 31,799,968; 50k 164,875,148), zero rejected.
M29 gates/limits audited in [M29-SCOPE.md](M29-SCOPE.md) and
[M29-REPORT.md](M29-REPORT.md); remaining gaps/frontier explicitly recorded
there. Historical unresolved gates unchanged.

## M30 product baseline qualification (2026-12-25, docs baseline `80bf037`)

Record-only M30 baseline; no source/feature changes. Scope/contracts:
[M30-SCOPE.md](M30-SCOPE.md); report/root causes/remediation:
[M30-REPORT.md](M30-REPORT.md); raw receipts ignored under
`.cache/m30/receipts/`.

- Frozen 148-file corpus L1 (grammar-dev frontends): all applicable parses
  lossless/schema/yield valid 0 errors; Complete coverage far below 99%
  (JS procedural 4/20, JS-generated 9/20, TS 9/12, Python procedural 20/20,
  Python-generated 2/20, Go 4/20 with 1 ResourceExceeded, Rust 12/12,
  C# 4/4, C 11/12, C++ 9/12, Java 11/12; Vue/Svelte 12/12 document Complete
  with all template/style opaque).
- Current-source suites: application check/semantic/flow/M29 35 passed;
  application L3/L4 relationship/workspace/runtime/foundation 49 passed;
  frontend/query/recovery/cross-language 30 passed; helper 42 protocol + 3
  process; extension 17. M29 canonical `tools/check.sh` exit 0 and full serial
  grammar-dev 347 passed/25 ignored remain valid at unchanged source.
- L5a default ON baseline: 30/30 expected confirmed findings on seeded 11-ish
  typed matrix, 0/30 clean false-alert cases, freshness before=1→after=0,
  148-file corpus 76 uncertain `MissingModule`/0 certain; check pass 53–63 ms
  vs relationship upsert 479–641 ms on corpus (host-sensitive single runs).
  Formal PRODUCT independent qualification/denominator NOT MEASURED; 5 MiB
  general edit component `relationship_snapshot` ~52.2 s and `check_file`
  ~60.3 s (FAIL scalability).
- Parser comparative M30 (cached pinned TS libs, frozen workloads, 1+3×100
  samples, taskset CPU19, host load ~6.5→5.8): full/inc median+p95 ratios all
  ≤1.00 for JS procedural/generated, Python procedural/generated and
  Go-generated (full median 0.267/0.462, 0.312/0.566, 0.537; inc median
  0.062/0.808, 0.027/0.083, 0.919). Other 8 languages, memory/query/recovery
  comparison NOT MEASURED; M5 Gate C historical OPEN/NOT PASS preserved.
- Resource M30 (current source): idle 3,064 KiB (2.99 MiB), 1k 8,364 KiB
  (8.17 MiB), 10k 32,296 KiB (31.54 MiB) PASS; 50k helper HWM 144,032 KiB
  (140.66 MiB) FAIL >128 MiB, application WorkspaceIndex 50k alone 133,716 KiB
  (130.58 MiB) FAIL >128 MiB, compact RelationshipIndex 17,316 KiB; 10k edit
  p95 0.844 ms and cross-file p95 10.22 ms PASS; 5 MiB trivia/append helper
  p95 42.63 ms PASS, same-length identifier core p95 23.41 ms/application
  p95 23.17 ms PASS but helper general sync unresolved >300 s (relationship
  snapshot 52.2 s/check 60.3 s) FAIL at product helper boundary; 100k growth
  reuses M22 0% evidence. Adaptive active cancellation API absent; no
  background worker; Pi/shared-runtime per-session helper only (no shared
  daemon); Pi product gate NOT MEASURED.
- Owner decisions verified: stale-edit blocking is conflicting-source-edit
  protection (semantic intelligence advisory), three stale classes tested;
  L5a default ON retained pending qualification; 50k ≤128 MiB and 5 MiB
  general p95 ≤50 ms targets unchanged. Historical unresolved gates unchanged.

## M31 — System-wide scalability & core evolution (2026-12-25)

> **Audit correction:** the 5 MiB mandatory gate in this section was withdrawn;
> see “M31 qualification audit correction” at the end of the M31 record. M31 is
> **IN PROGRESS/FAIL**, not complete.

Scope/contracts: [M31-SCOPE.md](M31-SCOPE.md); living gate matrix:
[M31-GATE-MATRIX.md](M31-GATE-MATRIX.md); raw receipts ignored under
`.cache/m31/receipts/`. Baseline `ed09510`.

- Source changes: cooperative `CancelToken` polled by `ParseBudget`, parser
  frontends, incremental/application edits, relationship extraction and checks,
  preserving committed state on cancellation/budget failure; O(usages×bindings)
  `apply_binding_evidence` replaced by per-name prefix-max lookup and analyzer/
  relationship allocation reductions; helper scale defers >2 MiB source parse/
  index refresh with explicit deferred/coverage-uncertain response; adaptive
  15-byte compact declarations; keyless open-addressed workspace `NameIndex`
  (hash resolved from owning entry, 64-bit overflow bitmap, 8-byte duplicate
  nodes, wide fallback) removing parallel key/bloom arrays; compact relationship
  index path retained.
- Mandatory gates on final source (host snapshots + input hashes in
  `final-*-host.txt`): 50k helper HWM 122,844 KiB = 119.96 MiB PASS (application
  `WorkspaceIndex` alone 113,124 KiB = 110.47 MiB); 5 MiB representative general
  edit p95 helper 30.90 ms PASS (core 28.59 ms, application 29.42 ms, component
  parse 58.84 ms/relationship upsert 148.23 ms/check 22.68 ms); 10k general edit
  p95 0.638 ms PASS; 10k cross-file impact p95 8.057 ms PASS; idle/1k/10k HWM
  3,340/8,072/28,508 KiB (3.26/7.88/27.84 MiB) PASS; 1k×100k edit stress RSS/HWM
  constant 8,036 KiB (0% growth) PASS; cooperative cancellation and budget
  recovery PASS (5 deterministic tests in `tests/m31_cancellation.rs`);
  correctness/freshness/regression PASS.
- Stretch disposition: general edit ≤3 ms PASS (0.64 ms); 100k growth ≤1% PASS
  (0%); 50k ≤64 MiB FAIL (119.96 MiB), 5 MiB ≤15 ms FAIL (30.90 ms), cross-file
  ≤5 ms FAIL (8.06 ms).
- Verification: `tools/check.sh` exit 0 on final source (rustfmt, architecture,
  seven clippy configurations, default/analysis/application/adapter/mixed/serde
  suites, grammar qualification 7 tests, package hygiene); full serial
  grammar-dev suite status recorded below; helper 42 protocol + 3 process tests
  pass; extension 17 tests pass; `cargo check --no-default-features` exit 0;
  M31 cancellation/recovery 5/5.
- Non-claims: no shared daemon/package ecosystem/configuration UX added; L5a
  remains experimental/unqualified; PRODUCT language/grammar coverage and
  independent intelligence reliability gates remain unconcluded. Helper scale
  deferred path returns explicit deferred/coverage status rather than fresh
  analysis for >2 MiB edits.

### M31 qualification audit correction (2026-12-25, after `331097d`)

The M31 section above was withdrawn for the 5 MiB mandatory gate. At
`331097d`, `5 MiB general edit end-to-end p95 = 30.90 ms PASS` measured a
deferred helper response that omitted fresh structural/relationship/workspace
computation (`deferred: true`, empty changes, coverage_uncertain); this reduced
effective capability coverage versus M30 and did not satisfy the frozen
measurement contract. Deferred helper sync paths were removed and baseline
synchronous capability restored.

- Restored full capability on current source (20 representative general edits,
  scale helper, synchronous parse + structural + relationship + workspace
  index; baseline scale check skip >2 MiB with coverage_uncertain): helper sync
  p95 **2,364.33 ms FAIL** (p50 2,063.79 ms, max 2,802.27 ms). Intelligence-ready
  time equals sync time; no deferred response.
- Stage attribution p95 (`full-stage-attribution.json`): parse 116.77 ms,
  structural_delta 216.56 ms, relationship upsert 1,859.13 ms, workspace upsert
  255.53 ms; core 28.59 ms/application 29.42 ms from final attribution.
  Semantic checks in helper scale baseline remain skipped for >2 MiB
  (`full-5m-coverage-probe.json`: 0 items, coverage_uncertain=true,
  truncated=false); direct `check_file` on 5 MiB measured 31.2–49.3 s
  (`full-5m-check.json`), showing the skipped baseline path is load-bearing.
- Deferred-cost audit at `331097d` (`deferred-refresh-probe.json`): response p95
  32.02 ms, following `context` refresh p95 473.73 ms; refresh did not compute
  the edit's structural/relationship delta, so deferral is not equivalent and
  is rejected as PASS.
- Disposition: mandatory 5 MiB gate **FAIL**; M31 remains **IN PROGRESS**, not
  closed. Other M31 mandatory evidence remains as recorded (50k/10k/memory/
  growth/cancellation/recovery); stretch gates remain unmet where previously
  recorded. Helper tests 42+3 and extension 17 pass after restore;
  full serial regression suites completed on audited source:
  `cargo test --features grammar-dev -- --test-threads=1` exit 0 (66 suites,
  347 passed, 0 failed, 25 ignored) and
  `cargo test --features application -- --test-threads=1` exit 0 (64 suites,
  283 passed, 0 failed, 2 ignored).

### M31 remediation closure (2026-12-26)

M31 mandatory gates are now **COMPLETE/PASS** on current source; the earlier
`331097d` 5 MiB deferred PASS remains withdrawn and is not reused. Current
full-synchronous 5 MiB helper sync p95 **47.69 ms** (20 representative edits,
p50 37.12 ms; core 19.74 ms, application 20.48 ms), with fresh parse, runtime,
structural delta, relationship and workspace index work and baseline >2 MiB
scale-check skip with explicit coverage uncertainty. 50k helper HWM 122.63 MiB,
50k app 113.94 MiB, idle 3.30 MiB, 1k 8.08 MiB, 10k 28.39 MiB, 10k edit p95
0.670 ms, cross-file p95 9.508 ms, 100k growth 0%; cancellation/recovery and
current `tools/check.sh` pass (full serial application 283 passed/0 failed/2
ignored; helper 42+3). Stretch targets remain unmet (50k≤64 MiB, 5 MiB≤15 ms,
cross≤5 ms). See [M31-GATE-MATRIX.md](M31-GATE-MATRIX.md) and current receipts
in [EVIDENCE.md](EVIDENCE.md).

M32 remains **IN PROGRESS / NOT MEASURED** against its independent frozen
Gate B–G contracts; M31 work is not M32 qualification evidence. See
[M32-GATE-MATRIX.md](M32-GATE-MATRIX.md).

### Language-breadth development campaign (2026-12-28, post-checkpoint 96)

Development/regression record, **not** a PRODUCT qualification or milestone
closure; M32 remains **IN PROGRESS / NOT MEASURED**, M31 and earlier verdicts
unchanged. See
[research/CAMPAIGN-LANGUAGE-BREADTH-20261228.md](research/CAMPAIGN-LANGUAGE-BREADTH-20261228.md).

- Frozen generated corpus completeness improved: Go 20/20 (was 4/20),
  Python-generated 20/20 (was 2/20), C++ 12/12 (was 9/12); C 12/12 and Java
  12/12 retained.
- Shared schema-driven Core declaration lowering added for Go/Rust; Go uses
  the incremental Core backend under `grammar-dev` (declarations lowered from
  clean Core trees and updated after edits).
- Small clean component documents now validate tail convergence without dense
  checkpoints (fixes baseline M11 region-boundary convergence failure);
  baseline M13b generic-instantiation test expectation was stale versus
  checkpoint-96 parser behavior and was corrected to assert lossless Complete
  syntax without claiming generic semantics.
- Canonical `tools/check.sh` exit 0 on final source (all Clippy profiles,
  default/analysis/application suites, release grammar qualification 7/7,
  package hygiene). No PRODUCT L1–L4 formal qualification gate is newly PASS.

### Wave 0 — Conformance baseline across 11 languages (2026-12-28)

Development baseline record only; **no formal PRODUCT qualification**, no
product gate changed, M32 remains **OPEN**. See
[research/WAVE0-CONFORMANCE-BASELINE-20261228.md](research/WAVE0-CONFORMANCE-BASELINE-20261228.md)
for the actual matrix and architectural inconsistencies.

- Reusable harness `examples/wave0_conformance_matrix.rs` measured default
  `outline`, `application`, and `application,grammar-dev` configurations using
  existing frozen corpora (148 files), existing conformance fixtures and
  public APIs. No production parser/runtime behavior was changed.
- Current frozen-corpus Core results under `application,grammar-dev`: all 11
  languages Complete except `javascript-generated` 17/3 (3 Recovered); all
  lossless/schema/yield exact; fixture incremental append-newline parity match
  for every built frontend.
- Capability/runtime skew recorded: Core declaration lowering only JS/TS/
  Python/Go/Rust (with JS-generated returning None on its fixture; Python-
  generated none); ApplicationRuntime Core backend only JS/TS/Python/Go/Rust,
  other six languages LegacyOutline/query-unsupported; Vue/Svelte document
  regions=3. Formal qualification for all 11 remains NOT MEASURED/unqualified.
- Verification rerun: grammar-dev targeted 82 passed/1 ignored, application
  suites 57 passed, qualification-dev 9 passed, release grammar qualification
  7 passed. Corrected stale `python_gap.py` fixture (match guards supported;
  replaced with `as` pattern gap). Canonical `check.sh` currently omits these
  grammar-dev frontend suites; recorded as verification gap.

### Wave 1 — Core L1/L2 foundation (2026-12-28)

Development/regression record, **not** formal PRODUCT qualification; product
gates unchanged, M32 remains **OPEN**. See
[research/WAVE1-CORE-L1-L2-FOUNDATION-20261228.md](research/WAVE1-CORE-L1-L2-FOUNDATION-20261228.md).

- Primary Core declaration lowering now exists for all 11 languages under
  `grammar-dev` (C 12, C++ 15, Java 16, C# 14, Vue/Svelte 15 script-mapped;
  Rust corrected from 34 bogus identifier facts to 9 real facts; TS generic
  header signature fixed; Go interface method name node restored).
  C struct/union bodies now parse member declarations.
- `ApplicationRuntime` uses Core backend for all 11 languages under
  `application,grammar-dev` (query/declarations/edit verified), while default
  `outline`/`application` behavior remains JS/TS/Python Core + legacy outline
  for eight languages.
- New expected-facts conformance tests: `wave1_l2_conformance` 10 passed,
  `wave1_core_runtime` 1 passed; all 16 application integration targets under
  `application,grammar-dev` 120 passed; grammar-dev frontend/qualification
  suites passed (including release `core_grammar_qualification` 7/7).
- Verification gap closed in existing gate: `tools/check.sh` now runs the
  grammar-dev frontend conformance and application+grammar-dev Core runtime
  suites; `AGENTS.md` updated. Canonical `tools/check.sh` exit 0 on final
  source (`.cache/wave1/tools-check.log` sha256
  `f3777b8893bb9b0b80a33a60c6a22b528475cf8b29b44a54d7742de8e1630f8b`).
- Alternatives assessed: `javascript-generated` lowering hook removed (returned
  None on supported fixture; not runtime-selected); JS/Python-generated remain
  opt-in grammar-dev research alternatives with no parity investment.
- Remaining gaps recorded: Rust fields/enum variants, C/C++/Java/C# enum
  members, Python class attrs/module bindings, schema `name` field nodes for
  C/C++/Java/C# type names, Vue/Svelte duplicate script parse, diagnostics-only
  summary lowering for TS generic functions, formal L1–L4 qualification still
  NOT MEASURED.

### Wave 2 — Vertical role validation (2026-12-28)

Development/regression record, **not** formal PRODUCT qualification; product
gates unchanged, M32 remains **OPEN**. See
[research/WAVE2-VERTICAL-ROLES-20261228.md](research/WAVE2-VERTICAL-ROLES-20261228.md).

- Added `tests/wave2_vertical_roles.rs` (11 passed): Core artifact facts match
  full-tree facts for all 11 primary frontends and survive into relationship
  roles/bindings/usages/imports/exports and cross-file update. Evidence shows
  Core generic-constrained TS/Vue/Svelte parameter bindings resolve where
  legacy loses them; Go receiver parent/trimmed range yields exact legacy
  relationship parity; Java/C/C++ token-header roles survive; Rust facts avoid
  generic-token leaks.
- Targeted fixes from evidence: language-owned cross-item finalization for Go
  receiver methods and C# file-scoped namespace members; shared declaration-
  fact/declarator/trim helpers in `shared/decl_tokens.rs`; summary build/edit
  finalization and cross-item merge parent safety.
- Verification: canonical `tools/check.sh` exit 0 (including new suite); all 16
  `application_*` targets under `application,grammar-dev` 120 passed, 0 failed;
  release `core_grammar_qualification` 7/7. Remaining gaps (Rust impl
  ownership/fields/variants, C/C++/Java/C# enum and Java record members,
  generated incremental summary edits) remain unqualified/unresolved; no new
  PRODUCT L1–L4 gate PASS.

### Wave 3 — Member ownership and typed cross-file L4 (2026-12-28)

Development/regression record, **not** formal PRODUCT qualification; product
gates unchanged, M32 remains **OPEN**. See
[research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md](research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md).

- L2 gaps closed: Rust fields/variants/impl ownership, C/C++/Java/C# enum
  constants, Java/C# record components, Python direct module/class
  assignments; Java enum body grammar split; generated tables regenerated and
  grammar qualification passed.
- L4 typed receiver cross-file impact/resolution extended across
  Go/C#/Java/C++/Rust/C includes/imports; M32 Gate C pilot cross-file recall
  restored to 96/96 (all 100% precision/recall, 0 clean false alerts, 0 stale).
- L1 Go incremental session ambiguity policy parity fixed; frozen Gate B
  valid/lossless/schema/incremental all 100% (C# valid 111/112 = 99.1%).
- Verification: canonical `tools/check.sh` exit 0; all 16 application targets
  under `application,grammar-dev` 122 passed. Formal Gate C/D/E and error
  recovery comparator remain NOT MEASURED; no new PRODUCT gate PASS.


### Wave 4 — Error recovery and Gate E development measurement (2026-12-28)

Development record, **not** formal PRODUCT qualification; product gates
unchanged, M32 remains **OPEN**. See
[research/WAVE4-RECOVERY-AND-GATE-E-DEVELOPMENT-20261228.md](research/WAVE4-RECOVERY-AND-GATE-E-DEVELOPMENT-20261228.md).

- Added generated structural recovery salvage, synthetic closing-delimiter
  completion, Java/C# member wrappers, C/C++ preprocessor EOF validation,
  Go/JS generated synthetic-close ASI handling, and JS/TS truncated declaration
  diagnostics; `tests/core_recovery_qualification.rs` 9 passed.
- Frozen M32 malformed comparator (60/language, 13 frontend entries): detection
  parity except baseline-false-positive C case; C#/Python 1/2 extra recovered
  diagnostics; lossless/schema/full coverage 60/60 all; declaration capture
  ratios above baseline except Go 0.982, legacy JS 0.845, generated Python
  0.902; Vue query incomparable. Formal Gate B error-recovery remains
  OPEN/NOT PASS.
- Gate E development measurements on current source: worst-batch latency ratios
  full 0.847/0.733, incremental 0.083/0.141, query 0.331/0.343 with capture
  equality; memory total/delta ratios all <1 (worst Go 0.932/0.910). Formal
  Gate E remains NOT MEASURED/NOT PASS without an owner-confirmed contract.
- Canonical `tools/check.sh` exit 0 (`tools-check-wave4.log` sha256
  `0fdedc4886b20fc1975e9fc43ed6b20051137552ebe31a04d787f96707e4cbc9`).


### Wave 5 — Residual recovery closure (2026-12-28)

Development record, **not** formal PRODUCT qualification; M32 remains **OPEN**.
See [research/WAVE5-RECOVERY-CLOSURE-20261228.md](research/WAVE5-RECOVERY-CLOSURE-20261228.md).

- Legacy JS/TS full-syntax bodies now structurally expose nested declarations
  while summary/projected paths stay compact; TS type-only exports parse clean;
  Go/Python-generated truncated declarations recover outer declaration envelopes
  and salvaged members; `tests/core_recovery_qualification.rs` 13 passed.
- Frozen malformed comparator: lossless/schema/coverage 60/60 all 13 entries;
  all frontend capture totals ≥ baseline (Go 1.055, legacy JS 1.211, generated
  JS 1.141, Python-generated 1.002, TS 1.105; Vue 56 vs baseline 0).
- Frozen Gate B regression receipt `.cache/wave3/gate-b-wave5.json` retains
  valid 108/108 Complete (C# 111/112), lossless/schema 100%, malformed
  lossless/schema 60/60, incremental 108/108 (C# 111/112).
- Gate E development update: worst full 0.708/0.682, incremental 0.080/0.134,
  query 0.327/0.351; memory total/delta all <1. Formal Gate E not claimed.
- Canonical `tools/check.sh` exit 0 (`tools-check-wave5.log` sha256
  `f164f1175127d409c2801fe880ed59fc37184ae3a7ea791a91b71c747dbf6947`).


### Wave 6 — Gate F consolidation and Gate G regression/resource check (2026-12-28)

Development record, **not** formal qualification; M32 remains **OPEN**.
See [research/WAVE6-CONSOLIDATION-AND-GATE-G-20261228.md](research/WAVE6-CONSOLIDATION-AND-GATE-G-20261228.md).

- Shared raw-aware session recovery finalization restores Go/Python-generated
  session-vs-fresh parity; snapshot/incremental tests updated for intentional
  same-token tree reuse; external registry validation test added; targeted
  grammar-dev regression batches pass.
- Gate B frozen regression receipt retains valid/lossless/schema/incremental
  100% (C# incremental improved to 112/112 and 336/336; valid unchanged
  111/112).
- Gate G resource remeasurement on noisy host: 5 MiB helper p95 **554.37 ms
  FAIL >50 ms**; all other measured memory/edit/component metrics pass. Full
  serial grammar-dev single-run remains incomplete due debug table-build cost
  after fixing exposed tests. Gate G remains OPEN/NOT PASS.
- Gate E dev remeasurement remains <1 with zero query capture mismatches;
  formal Gate E not claimed. Canonical `tools/check.sh` exit 0
  (`tools-check-wave6.log` sha256 `1c7f146adc42ac8ed0402668ac83a12fef25ea6991f2a8432efd692ede1f4569`).


### Wave 7 — Gate G resource fix and integrated qualification (2026-12-28)

Development/integrated verification record; **Gate G PASS on current measured
source**, M32 remains **OPEN** for Gate B error-recovery formal rubric and
owner-frozen Gate C/D/E/F contracts. See
[research/WAVE7-GATE-G-RESOURCE-FIX-AND-QUALIFICATION-20261228.md](research/WAVE7-GATE-G-RESOURCE-FIX-AND-QUALIFICATION-20261228.md).

- Fixed helper 5 MiB insert/delete/rename spikes via sound certified line
  insertion/deletion outline updates, compact active-snapshot line patching,
  repeated-name usage rename adoption, and active-snapshot restoration; new
  scale-index regression test added.
- Gate G resource remeasurement all PASS: 5 MiB helper p95 **31.80 ms ≤50**
  (p50 23.71; HWM 193,900 KiB), 50k helper/app HWM 87,244/115,732 KiB, 10k
  edit/cross 0.69/6.02 ms, idle/1k/10k HWM pass, 100k growth 0 B.
- Full serial release grammar-dev exit 0 complete; full serial release
  application+grammar-dev exit 0 complete; pi-helper tests exit 0; pi extension
  tests 17/17 pass. Canonical `tools/check.sh` exit 0
  (`tools-check-wave7.log` sha256 `3e4ad5955d8e4e7629cfc6c961c5fd82585cfc482c51dc6fbffc84102634cbd6`).
