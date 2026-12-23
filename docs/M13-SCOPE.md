# M13 — Core Evolution & Competitive Requalification: frozen scope

Status: frozen scope + closeout record (2026-12-23 UTC). **M13 is COMPLETE
within the bounded Core Improvement scope**: Gate A PASS in frozen scope was
accepted by the project owner on 2026-12-23 after finite closeout audit; the
closeout commit is tagged `m13-core-evolution-qualified`. M5 remains
IMPLEMENTATION READY, Gate C OPEN / NOT PASS, F2/F3 OPEN; M14 is not opened.
Baseline repository `main` `f406298ebb135bfd999d12b8debda06a9fbbb60f`,
implementation commit `9e0f451`, annotated tag
`m8-m12-eleven-language-scale` (confirmed before work). Target window 3h, hard
cap 4h from 2026-12-23T00:27:36Z. Campaign state:
`.cache/m13-20261223/CAMPAIGN-STATE.md` (ignored workspace evidence).

## Provenance and integrity notes

- M8–M12 acceptance criteria were consolidated after that candidate existed
  (recorded in `docs/M8-M12-SCOPE.md`); they are not a pre-implementation
  evidence artifact. M13 does not rewrite that history.
- Baseline profiling and root-cause research preceded implementation. One
  exploratory H1 diagnostic (incremental tail splice) was run before this
  consolidated scope document was written; this is recorded as a provenance
  limitation. The Gate A threshold and acceptance rule below were fixed before
  the formal paired A/B measurement and before accepting/rejecting H1.
- No historical gate, threshold, comparator, workload, or accepted/rejected
  experiment is changed. M5 Gate C remains OPEN / NOT PASS with its frozen
  1.10x worst-case threshold and two >=20% advantages; F2/F3 remain OPEN.

## Authorized budget

- 5 active candidates max; 2 experiments per hypothesis; 6 substantive
  implementation experiments total; 1 formal Gate C requalification batch max.
- Experiment budget used at freeze: 1/6 (H1 exploratory implementation);
  Gate C batch used: 0/1.
- Stop at M13 Gate A PASS + final verification, experiment budget, hard time
  cap, no reasonable-ROI hypothesis, or a real global blocker. Local blockers
  do not stop independent workstreams. No automatic M14. After Gate A PASS and
  final verification, project-owner disposition on 2026-12-23 authorized the
  finite closeout and commit/push/tag of H1, the reproducible probe and
  documentation; it did not authorize further optimization or experiments.

## Baseline profiling methodology (M13.0)

Release build `--features grammar-dev`, pinned CPU 19 (`taskset`), host
load/PSI/memory snapshot before measurements, counting global allocator for
allocation calls/bytes/live/peak, deterministic parser `WorkCounters`, and
wall-clock median/p95. Workloads:

- Generated JS/Python/Go frozen Gate C `full_*` and `inc_*` workloads (65 KB /
  65 KB / 46 KB fresh; 16 KB / 13 KB / 12 KB incremental marker edits).
- Real/frozen corpus representatives for C, C++, Java, Rust, C#, TypeScript,
  Vue, Svelte; conformance fixtures for small-frontend checks.
- Incremental sessions (open, small edits, release), typed structural queries,
  mixed Vue/Svelte parse + embedded query, cold-vs-warm artifact initialization.
- Deterministic counters are reported separately from wall-clock; allocation
  accounting is not presented as physical RSS reduction.

## Ranked hypotheses

1. **H1 (accepted; implemented): incremental lex tail splice waste.** Root-cause
   evidence (M5 remediation report + baseline): Go-generated incremental edit
   copies/shifts every tail token/checkpoint/state and revalidates all tokens
   per edit even though parser work is ~21 actions; JS/Python show the same
   O(tokens) copy. Expected mechanism: bulk-copy unchanged tail tokens when
   edit delta is zero and bulk-copy tail checkpoint state arena instead of
   per-checkpoint state copies. Gate A threshold: paired incremental edit
   median **>=15% lower** on all three generated JS/Python/Go frozen `inc_*`
   workloads and no p95 regression; no fresh full/outline parse regression
   >5%; no increase in per-edit allocation bytes/peak; fresh structural parity,
   checkpoint provenance, recovery and all portfolio tests remain green.
2. **H2 (deferred unless H1 leaves budget): shared clean generated parse
   duplicate token validation/mapping / temporary capacity.** Root-cause
   evidence: one-shot generated parse validates lossless tokens then revalidates
   spans/mapping; small temporary vectors grow from zero. Threshold if
   attempted: >=5% full-parse median or >=10% allocation-call reduction across
   JS/Python/Go with no peak-memory regression >5%.
3. **H3: multi-language resource lifecycle audit.** Confirm artifact
   initialization sharing/laziness, per-session retained checkpoint/tree bytes,
   concurrent multi-frontend sessions, release behavior, budget propagation;
   implement only the smallest improvement if a concrete application blocker
   appears.
4. **H4: application readiness audit.** Classify open/update/close, diagnostics,
   outline, structural/embedded queries, source mapping, unsupported syntax,
   budgets, serialization and stale detection; update
   `docs/APPLICATION-INTEGRATION.md` with concrete gaps; no Pi logic in core.
5. **H5 (not reopened blindly): JS/Go Gate C peak-memory delta.** M5 rejected
   two bounded memory experiments; Go is 1.1105x (slightly above 1.10) and JS
   1.562x. Only pursue with materially new evidence; do not rerun rejected
   snapshot/chunking experiments without a new mechanism.

## Gates

### Gate A — M13 Core Improvement

- No correctness regression across 11 frontends; no baseline-Complete
  regression on frozen M6/M7/M9/M11 corpora; structural invariants and source
  maps preserved.
- At least one substantive evidence-backed improvement in shared execution,
  physical resource efficiency, or core maintainability meeting its
  predeclared measurable threshold (H1: paired >=15% incremental median
  reduction on all three generated JS/Python/Go workloads, p95 no regression,
  no per-edit allocation byte/peak increase, no fresh parse regression >5%).
- No significant regression on mandatory comparable workloads; rejected
  experiments removed from final candidate; no speculative complexity kept
  without evidence.

### Gate B — Existing M5 Competitive Qualification

Unchanged frozen Gate C: 1.10x worst-case across full/incremental median/p95
and peak-memory delta for matched frontends, plus outline projection geomean
<=0.80 and incremental median geomean <=0.80, stable host, frozen workloads
and Tree-sitter identities, matched semantics, all raw samples. Current debt:
Go incremental median/p95, JS peak memory, Go peak memory (1.1105x). M13 Gate
A can PASS independently; no claim that M13 resolved competitive debt unless a
single authorized formal Gate C batch actually passes. No threshold/waiver.

## M13 closeout results (2026-12-23; M13 COMPLETE in bounded Core Improvement scope)

Project-owner final disposition (2026-12-23) accepted M13 Gate A PASS in the
frozen scope and authorized this finite closeout plus commit/push and annotated
tag `m13-core-evolution-qualified`. The mandatory stop policy remains in effect:
no remaining experiment budget, benchmark, optimization campaign, production
default change or 12th frontend is authorized.

### Gate A — PASS in frozen scope (accepted by project owner 2026-12-23)

- **H1 accepted (Experiment 1/6).** `src/engine/lex_incremental.rs` now
  bulk-copies unchanged tail tokens for zero-delta edits and bulk-copies the
  tail checkpoint state arena with one constant `state_start` rebase instead
  of per-checkpoint state copies; the per-checkpoint copy helper was removed.
  No parser/tree/query semantics changed.
- **Paired A/B evidence (release, pinned CPU 19, 5 alternating baseline/candidate
  pairs per workload, 100 samples after 16 warmups):**

  | Workload | Baseline edit med | Candidate edit med | Ratio | p95 ratio | Alloc bytes | Peak extra |
  |---|---:|---:|---:|---:|---:|---:|
  | javascript-generated | 244,168 ns | 185,783 ns | **0.761** | 0.742 | unchanged | unchanged |
  | python-generated | 240,574 ns | 191,317 ns | **0.795** | 0.817 | unchanged | unchanged |
  | go-generated | 120,440 ns | 81,269 ns | **0.675** | 0.678 | unchanged | unchanged |
  | javascript (procedural) | 236,665 ns | 185,443 ns | 0.784 | 0.786 | unchanged | unchanged |
  | python (procedural) | 207,910 ns | 158,628 ns | 0.763 | 0.767 | unchanged | unchanged |

  All three generated frontends clear the predeclared >=15% median reduction
  threshold with no p95 regression and no per-edit allocation byte/peak
  increase. Fresh full/outline paired non-regression ratios were 0.987–1.016
  (noise) with identical deterministic allocation calls/bytes and peak ratios
  1.000. Evidence: `.cache/m13-20261223/exp1/{paired_results.json,fresh_results.json,
  exp1-final.patch,paired_final.patch}` and `pairs/` raw samples (ignored);
  candidate patch SHA-256 `71ab4996df5dbf72fc17532c1b639b397cf55b9a4b61bbd9c0722593eea69ecd`;
  baseline/candidate probe binary SHA-256 `fc43e692...` / `9c2c2047...`.
- **Correctness:** targeted incremental/checkpoint/front-end qualification
  tests passed after the change; final verification passed: `tools/check.sh`
  PASS (default 184/2 ignored, analysis 203/2 ignored, architecture 5/5,
  grammar qualification 7/7; receipt
  `.cache/m13-20261223/final_receipts/check.log` SHA-256
  `1c5727f9bc86403762cdeeae1140a2b0073c24d540c891e1c089c15530b41823`), full
  `cargo test --features grammar-dev -- --test-threads=1` 335 passed / 0
  failed / 25 ignored (SHA-256
  `86be74ba86636e69799442b19c963b9409861983f6f95589aa2279701af6e114`),
  `cargo check --no-default-features` PASS (`db96a7b0...`), deslop 0
  diagnostics, independent Java/C/C++/Vue/Svelte oracles PASS, corpus hashes
  PASS, docs links 0 broken, git diff --check clean.
- **Closeout implementation audit (2026-12-23): no concrete blocker found.**
  Audited `incremental_lex_document` and its call sites:
  - Zero delta: the unchanged tail token slice is bulk-copied; no per-token
    span shift or bounds recheck is needed because offsets are unchanged and
    the old lossless document already satisfied the bounds/ordering invariants.
  - Non-zero delta: the existing shifted-token loop, overflow/out-of-bounds
    checks, shifted checkpoint `byte_offset`/`horizon`, diagnostic marker
    rebase and diagnostic span shifting are retained unchanged.
  - State arena: the copy starts at `old.checkpoints[first_tail_cp].state_start`
    (after the freshly appended boundary checkpoint state) through the end of
    the old arena; each tail checkpoint's `state_start` is rebased with
    checked relative subtraction and checked `u32` addition. Old arena bounds
    are checked via `get(tail_state_start..)`; malformed/underflowing states
    return fallback errors. When `first_tail_cp > old.lexed.tokens.len()`
    (edit at EOF), no tail checkpoints are copied; the fresh boundary
    checkpoint is the sole new checkpoint.
  - §Targeted closeout audit tests: `core_incremental_lex` (5),
    `core_grammar_session_checkpoint` (3), `core_grammar_stage6_checkpoint` (4),
    `m4_stateful_convergence` (2) = 14 passed / 0 failed (serial; receipt
    `.cache/m13-20261223/final_receipts/closeout_audit_tests.log` SHA-256
    `b7b4c8062ee4365c1f41a970b4d7e18f250639e07d5b4cb92b89332645eb52e2`).
  - Correctness evidence covers zero/non-zero edits, insertions, deletions,
    same-length and multi-byte replacements, deterministic fuzz parity,
    chained edits, checkpoint provenance and generated-session convergence.
- **Methodology and accounting caveats:** paired A/B used 5 alternating
  baseline/candidate pairs per workload on pinned CPU 19, 100 measured samples
  after 16 warmups, release build, on the frozen generated JS/Python/Go
  incremental workloads. H1's Gate A threshold and acceptance rule were fixed
  before the formal paired measurement and accept decision; the recorded
  provenance limitation (one exploratory H1 diagnostic preceded the
  consolidated scope record) is retained above and not rewritten. The
  allocation bytes/peak numbers are counting-allocator accounting, **not
  physical RSS**; H1 does not claim a physical-RSS reduction (and leaves
  allocator bytes/peak unchanged). H1's measured latency improvements are
  incremental edit results and must not be extrapolated to a formal M5 Gate C
  PASS; M5's worst-case memory blockers are unchanged.

### Gate B — M5 Gate C / F2 / F3

**OPEN / NOT PASS** (unchanged). H1 provides materially new evidence for the
Go-generated incremental blocker (the H1 edit path is shared by generated
JS/Python/Go), but the JS-generated peak-memory blocker (1.562x formal) and
Go-generated peak-memory blocker (1.1105x formal) are unchanged, and no new
memory mechanism was introduced. A single formal Gate C batch could not pass
the frozen worst-case rule without selective reporting; the batch budget
(0/1 used) was therefore not spent and no threshold, comparator, workload or
gate was changed. F2/F3 remain OPEN. No M13 claim resolves M5 debt.

### M13.3 multi-language resource evidence

- `m13_probe --mode lifecycle` (13 representative frontend sessions in one
  process): lazy artifact live growth across all initialized frontends
  2,613,478 B; 13 concurrent open sessions add 13,031,907 B (trees + lexer
  checkpoints + parser checkpoints + session source); peak live growth
  15,701,692 B; after dropping all sessions live returns to artifact baseline
  (leaked-vs-artifacts 0 B). Per-session repair/retained bytes vary widely
  (e.g. JS-generated tree 396,520 B + lex checkpoints 364,588 B + parser
  checkpoints 268,520 B; Python-generated 988,200 + 1,446,278 + 522,014 B).
- Existing `core_grammar_multi_frontend_lifecycle --ignored` probe:
  generated table shared `true`; second frontend instance adds 0 artifact
  bytes; 4-frontend concurrent batches release to within 56 B residual after
  drop; first generated init ~944,785 B one-time.
- Cold-vs-warm baseline confirms artifacts initialize on first use and are
  process-shared; no concrete cross-language isolation/budget blocker was
  found in these probes. The concrete application consideration is per-session
  retention (especially Python/JS lex checkpoints), recorded as an M14 API
  trimming candidate in `docs/APPLICATION-INTEGRATION.md`; no eviction
  framework or workspace database was added.

### M13.4 requalification disposition

No formal Gate C batch was executed (see Gate B). M5 remains IMPLEMENTATION
READY, Gate C OPEN / NOT PASS, F2/F3 OPEN. H1 is not represented as a Gate C
pass or as resolving the peak-memory debt.

### Experiment budget / deferred work

- Used 1/6 substantive experiments (H1 accepted); remaining 5/6 experiment
  budget is unused under the Mandatory Stop Policy. H2 (shared clean parse
  validation/capacity) was not attempted because Gate A was reached; deferred.
- H3 (multi-language resource audit) and H4 (application readiness audit) are
  evidence/documentation only; no new framework layer. H5 memory work was not
  reopened: M5's rejected snapshot/dense-artifact experiments remain rejected
  without a new mechanism. Gate C formal batch used: 0/1.
- Closeout performed no further benchmark or optimization campaign. M13 is
  COMPLETE in the bounded Core Improvement scope; M14 is not opened. Application
  integration gaps and recommended (not authorized) M14 preparation priorities
  are recorded in `docs/APPLICATION-INTEGRATION.md`; final commit/tag identities
  are reported in the Git history/final handoff.
