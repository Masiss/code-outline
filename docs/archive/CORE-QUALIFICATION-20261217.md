# CORE-QUALIFICATION — Phase 12 Qualification, Performance & Architecture Checkpoint (2026-12-17)

> **Current closeout status (2026-12-18): F2 PASS; Phase 12 COMPLETE for its canonical bounded scope.** This dossier is chronological. Earlier F2/F3 “open” or candidate “FAIL” rows describe prior candidates/checkpoints and are retained as provenance; use the final closeout section for current status. Future migration gates and full Tree-sitter-class maturity are outside this closeout.


This is the consolidated qualification report for the Phase 12 architecture-consolidation and performance-engineering checkpoint. It records what was measured, what passed or failed against the predeclared protocol, and whether the core is ready to freeze contracts.

Normative protocol: `docs/CORE-PERF-METHODOLOGY-20261217.md` (predeclared before measurements; not edited post hoc).
Raw receipts (never hand-edited; each directory has `SHA256SUMS.txt`, per-case `command.txt`, `run.stdout.txt`, `run.stderr.txt`, `run.time.txt`, `host_before.txt`, `host_after.txt`, build logs):

- `baseline-20261217/` — pre-optimization baseline after the quadratic width-scan fix.
- `post-consolidation-20261217/` — architecture consolidation checkpoint before incremental-lex buffer reservation.
- `final-20261217/` — final tree reported below.

All receipts are under `.cache/code-parser-20261215/phase12-20261217/receipts/`.

## 1. Environment, protocol, and caveats

- Host: shared Linux desktop; `rustc 1.98.1` (see each run's `environment.txt`); CPU governor `powersave`; measurements pinned to CPU 19 with `taskset -c 19`; each child wrapped by GNU `/usr/bin/time -v`. Memory pressure/load was captured before and after every case.
- **Final run host caveat:** `host_before` loadavg 1.95, MemAvailable 5,924,004 kB, memory pressure `some avg10=0.00`; during the run the host became more contended (`host_after` loadavg 3.46, `MemAvailable` 4,795,980 kB, pressure `some avg10=2.87`, `full avg10=2.82`). No memory pressure was observed at baseline start; the host has concurrent desktop/zg processes. Therefore absolute timings have host-dependent uncertainty; comparisons to the pre-optimization baseline are directional, not a controlled paired microbenchmark. Structural/correctness checks and allocation accounting are deterministic and unaffected.
- Repeats: parse-workload cases use 3 repeats and report median/p50; incremental traces are single-run sequences (500/1000/2000 edits; 10,000-edit stress) with per-edit samples; E1 table builds are single builds; E1 parse uses 5 repeats after warmup. Single-run uncertainty is flagged explicitly.
- Corpora are deterministic synthetic JS/Python generators with recorded source FNV-1a64 digests in each receipt (`examples/core_perf_probe/corpus.rs`); E1 model grammars/corpora are checked in (`src/engine/grammar/e1_models.rs`, `grammars/*.gr`); Tree-sitter study pin is `e1cd46a8f2b029821a8bbd049b56d436bf37ce37` (static study only, not benchmarked).

## 2. E1 Gate 2 — recognition backend comparison

### 2.1 Functional F1 — PASS

- All six checked-in grammars build as designed in both canonical LR(1) and LALR(1): `js_subset`, `python_subset`, `lr1_not_lalr1` (LALR rejected with 2 diagnostics as designed; canonical succeeds), `glr_dangling_else` (1 declared GLR conflict), `glr_ambiguous_expr` (4 declared GLR conflicts), `nullable_delayed` (1 precedence-resolved conflict). Zero unresolved conflicts on every successfully built table.
- Valid corpora at 256 units are `Complete` with zero diagnostics/skips under canonical LR(1), LALR(1), and procedural recognizer for both model languages (JS 151,324 bytes / 55,808 tokens; Python 138,238 bytes / 55,552 tokens).
- Canonical and LALR acceptance agree on all valid/malformed corpora; malformed cases never report `Complete` (`malformed.complete_count=0` for every case); coverage reaches all reachable productions/scanner terminals; generated tables are deterministic and pass the freshness/roundtrip test (`core_grammar_qualification`: 7 passed).
- GLR checks: `glr_dangling_else` → `ambiguous:2` (2 branches created, 3 max live, 2 accepted, 1 diagnostic); `glr_ambiguous_expr` with branch cap 4 → `resource_exceeded:max_glr_branches` (4 branches created, 5 max live, 0 accepted) rather than unbounded expansion.

### 2.2 Historical efficiency F2 FAIL — direct-codegen candidate (superseded by fused compact F2 PASS)

| Grammar | Algo | States | Dense bytes | Compact bytes | Compact/dense | Table build ms | Codegen bytes | Conflicts (prec/GLR/unres) |
|---|---|---:|---:|---:|---:|---:|---:|---|
| js_subset | LALR(1) | 145 | 42,240 | 15,856 | 0.375 | 695.4 | 25,590 | 225 / 0 / 0 |
| js_subset | Canonical LR(1) | 605 | 174,720 | 66,232 | 0.379 | 537.6 | 104,234 | 1,346 / 0 / 0 |
| python_subset | LALR(1) | 135 | 39,318 | 13,856 | 0.352 | 482.4 | 23,161 | 195 / 0 / 0 |
| python_subset | Canonical LR(1) | 451 | 130,326 | 45,736 | 0.351 | 355.2 | 74,995 | 1,170 / 0 / 0 |
| lr1_not_lalr1 | LALR(1) | — | — | — | — | 0.05 | — | rejected (2 errors, expected) |
| lr1_not_lalr1 | Canonical LR(1) | 14 | 540 | 528 | 0.978 | 0.04 | 2,676 | 0 / 0 / 0 |
| glr_dangling_else | LALR(1) | 11 | 370 | 404 | 1.092 | 0.07 | 2,458 | 0 / 1 / 0 |
| glr_dangling_else | Canonical LR(1) | 20 | 658 | 676 | 1.027 | 0.06 | 2,865 | 0 / 1 / 0 |
| glr_ambiguous_expr | LALR(1) | 7 | 158 | 328 | 2.076 | 0.08 | 2,374 | 0 / 4 / 0 |
| glr_ambiguous_expr | Canonical LR(1) | 7 | 158 | 328 | 2.076 | 0.05 | 2,391 | 0 / 4 / 0 |
| nullable_delayed | LALR(1) | 10 | 402 | 458 | 1.139 | 0.06 | 2,551 | 1 / 0 / 0 |
| nullable_delayed | Canonical LR(1) | 10 | 402 | 458 | 1.139 | 0.11 | 2,566 | 1 / 0 / 0 |

F2 sub-rules:

- LALR compact table ≤ 64 KiB per model language: JS 15,856 B, Python 13,856 B — **PASS**.
- Compact ≤ 0.5 dense bytes for model languages: JS 0.375, Python 0.352 — **PASS**.
- Single LALR table build ≤ 2.0 s: JS 0.695 s, Python 0.482 s — **PASS**.
- Codegen deterministic: freshness/roundtrip test passes — **PASS**.
- LALR parse median throughput ≥ 0.5× procedural on matched token stream at 256 units:
  - JS: LALR 2.231 ms / 64.68 MiB/s vs procedural 0.352 ms / 409.88 MiB/s → **0.158×** (canonical 0.170×).
  - Python: LALR 2.081 ms / 63.35 MiB/s vs procedural 0.259 ms / 508.63 MiB/s → **0.125×** (canonical 0.121×).
  - **FAIL** (raw table runtime is ~6–8× slower than the hand-written procedural recognizer on the same token stream). The rule is reported gate-open, not waived.

**F2 follow-up optimization + step-reduction investigation (2026-12-17):**
receipts `e1-f2-opt-20261217/`. The LR runtime hot path was tightened without
changing the gate: per-reduction `BTreeSet` insertion was deferred to a bitset
materialized once at return, single-action cells dispatch from a dense 4-byte
`action_codes` mirror of `ActionCell` (conflict cells keep the sentinel path),
counters/peak tracking stay local, and GLR conflict entry is a cold helper.
Results on the same 256-unit probe (5 repeats):

| Case | Previous LALR p50 | New LALR p50 | Procedural p50 | Ratio (new) | Status |
|---|---:|---:|---:|---:|---|
| JS LALR(1) | 2.231 ms | 1.62 ms | 0.52 ms | **0.318×** | **FAIL** (<0.5) |
| Python LALR(1) | 2.081 ms | 1.19 ms | 0.30 ms | **0.252×** | **FAIL** (<0.5) |
| JS canonical LR(1) | — | 1.64 ms | 0.46 ms | 0.279× | FAIL |
| Python canonical LR(1) | — | 1.23 ms | 0.29 ms | 0.236× | FAIL |

Correctness remains intact (valid `complete`, malformed `complete_count=0`,
`core_grammar_qualification` including GLR passes). Diagnostic experiments:
- disabling `BTreeSet` insertion alone moved JS/Python from ~2.28/2.02 ms to
  ~1.66/1.36 ms (~25–30% of runtime);
- a pure dense-dispatch skeleton with no limits, counters, recovery, or
  used-set bookkeeping still measured ~1.0 ms JS / ~0.95 ms Python at the same
  host state, above the ≤2× procedural target (~0.72/0.51 ms);
- compact binary-search row lookup was ~3.1 ms (slower); narrower i16/u16
  action/goto arrays were ~1.26/1.21 ms (no win).

**Step-reduction analysis:** production-frequency tracing showed reductions are
dominated by layered grammar units: JS 90,114 reductions include 42,497
single-nonterminal unit reductions (47.2%) and 60,162 single-symbol reductions
(66.8%); Python 85,250 include 36,609 unit reductions (42.9%) and 54,018
single-symbol (63.4%). Top reducers are `expr -> postfix`, `postfix -> primary`,
`primary -> IDENT/NUMBER`, and statement wrappers. Eliminating unit productions
via grammar/table inlining (with macro-production metadata if tree events must
be preserved) would cut total steps by ~29% JS / ~26% Python: projected current
runtime JS ~1.15 ms / Python ~0.88 ms, still above the ~1.04/0.60 ms threshold.
Flattening additional single-symbol layers could bring JS steps near ~86k and
Python near ~87k, approaching the gate, but changes parse-tree shape and needs
explicit node/event mapping. This direct-codegen candidate therefore remained **FAIL**; the high-leverage
next experiment at that historical checkpoint was unit/macro reduction collapsing combined with a branchless
or specialized dispatch, not further bookkeeping tweaks.

### 2.3 Integration F3 — FAIL

The generated runtime/tables do not expose the lossless event/tree construction,
projection cuts, validated incremental reuse/session integration, bounded recovery
diagnostics, or resource-accounting integration required for a production frontend.
They are `grammar-dev` research/qualification tools.

F3 gap inventory from source inspection:
- **Grammar-to-core metadata:** the E1 `Grammar`/`ParseTable` model has terminals,
  productions, precedence, and LALR/LR states, but no mapping to
  `LanguageSpec::node_kinds`/`fields`/`token_kinds`, hidden/trivia/error kinds, or
  node flags; there is no generated `Frontend` implementation or spec emitter.
- **Lossless tree/events:** `parse_lr` returns status/counters and a production
  set, not `EventBuffer`/`GreenNode` output; its state stack has no parallel value
  stack with spans/subtrees, so reductions cannot emit `StartNode`/`FinishNode`/
  `Token`/`ReuseNode`, hoist trivia, or guarantee byte-exact lossless coverage and
  error/synthetic leaves.
- **Plans/projection:** no `ParsePlan::{FullSyntax,Outline,Selective}` behavior,
  included-range/source-map handling, opaque-region descriptors, or projection
  cuts; all terminals are handled uniformly.
- **Incremental/session:** runtime always starts from state 0 over a complete token
  stream; there is no top-item/interior `ReuseCandidates` handoff, LR entry/exit
  stack continuation evidence, lexical-entry validation, snapshot storage, or
  `incremental_fallbacks`/`WorkCounters` reporting.
- **Recovery/resource integration:** runtime recovery is panic-pop/skip with
  `LrDiagnosticKind::SyntaxError` and separate `LrLimits`; it is not wired into
  `CoreBudget`/`ParseLimits`, `ParseStatus` mapping, `CoreDiagnostic` normalization,
  diagnostic suppression, inspected/reparsed bytes, speculative/recovery counters,
  or GLR branch limits in the core work contract.
- **Delivery shape:** `codegen.rs` emits compact table data and reconstructs dense
  tables, not a production parser integration; the compact runtime path was slower
  in the experiment above.

### 2.4 Decision

**Retain procedural recognizers as the default built-in frontends. Keep the generated LR/GLR backend opt-in under `grammar-dev`.** Gate 2 remains open on F2 (parse throughput ratio, improved to ~0.32×/0.25× but still <0.5×) and F3 (production integration gaps above). Contract freeze may document both backends behind `Frontend`, but no unverified default switch is made.

## 3. Performance, memory, incremental, and ceiling gates (P1–P5)

Checkpoint receipts: `final-20261217/`. Baseline comparison: `baseline-20261217/`.
Follow-up P1/P2 optimization receipts (current source): `p1-core-opt-20261217/` and
`p1-core-opt2-20261217/`.

### 3.1 P1 throughput — PASS (closed in follow-up; gate threshold unchanged)

Threshold: median `FullSyntax` throughput ≥ 10 MiB/s for JS and Python at 512 units with lossless/schema/complete checks passing.

The checkpoint receipt `final-20261217/` initially failed this gate (JS 6.06 MiB/s, Python 5.11 MiB/s; 16.9–37.8 ms p50) because of per-token allocation/state-copy traffic and repeated tree validation. Follow-up core work (see §5 items 7–12) reduced parse allocations and walks without changing the threshold or correctness checks. Current receipts in `p1-core-opt2-20261217/`:

| Case (512 units) | Source bytes | Tokenize p50 ms | Full parse p50 ms | Throughput | Peak live above baseline | Peak/source | Allocated per parse | Process VmHWM | Status/checks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| JS FullSyntax | 191,120 | 2.37 | 14.36 | **12.69 MiB/s** | 6,058,702 B | 31.7× | 12.61 MiB (69×) | 10,192 kB | Complete, 0 diag, pass |
| Python FullSyntax | 202,384 | 3.15 | 16.79 | **11.49 MiB/s** | 6,506,720 B | 32.2× | 13.57 MiB (70×) | 11,100 kB | Complete, 0 diag, pass |
| JS Outline | 191,120 | 2.32 | 8.17 | 22.31 MiB/s | 4,104,288 B | 21.5× | 6.85 MiB (38×) | 7,196 kB | Complete, 0 diag, pass |
| Python Outline | 202,384 | 3.17 | 8.56 | 22.54 MiB/s | 4,112,480 B | 20.3× | 6.74 MiB (35×) | 7,268 kB | Complete, 0 diag, pass |

- Both FullSyntax targets exceed 10 MiB/s: JS **+27%**, Python **+15%** margin in this run; 64/256-unit receipts are also above 10 MiB/s (JS 13.31/12.71; Python 12.05/11.56).
- Allocation work fell from 27.1/31.7 MB/parse (262k/449k alloc calls) to **12.61/13.57 MB/parse** (92,699/104,475 alloc calls; 48,180/51,764 reallocs) while retained tree/live peak stayed unchanged. `parse.live_after_bytes` returns to baseline, confirming no retained buffer pool.
- Host caveat: the machine runs a background CPU benchmark and `powersave` governor; frequency varies across runs. The first optimization receipt `p1-core-opt-20261217/` measured lower throughput (JS 10.79, Python 10.62 MiB/s) under a slower host state, still above the gate; per-case `host_before/after` and GNU-time receipts record each measurement. The gate is passed on the recorded evidence, but the Python margin is modest and should be rechecked on a quiet host before contract freeze.

**Verdict: PASS** for the predeclared P1 threshold on current source (previous checkpoint FAIL retained above as historical evidence). Correctness/status checks pass; threshold unchanged.

### 3.2 P2 memory scaling — PASS

- Peak live allocated bytes during parse ≤ 128× source: JS 31.7×, Python 32.2× at 512 units — **PASS** (baseline ~55–57×).
- Peak RSS ≤ 1 GiB for 512-unit baseline (follow-up receipts): VmHWM JS 10,192 kB, Python 11,100 kB — **PASS**.
- Wall time, peak live, and total allocation scaling exponents from 64→256→512 units, required 0.8–1.25 around linear:

| Language | 64→256 time | 256→512 time | 64→512 time | 64→256 peak | 256→512 peak | 64→512 peak | 64→256 alloc | 256→512 alloc | 64→512 alloc |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| JS | 1.045 | 1.009 | 1.033 | 0.997 | 0.999 | 0.997 | 0.997 | 0.999 | 0.998 |
| Python | 1.040 | 1.015 | 1.032 | 0.998 | 0.999 | 0.999 | 0.999 | 1.000 | 0.999 |

All within the 0.8–1.25 band (recomputed from `p1-core-opt2-20261217/` 64/256/512 receipts) — **PASS**.

- Repeated parse/drop cycles (`memory-churn`, 256 units, 12 cycles, `p1-core-opt2-20261217/`): live bytes identical across all 12 cycles (JS 186,442 B; Python 197,714 B; 192 B one-time delta vs pre-cycle baseline; peak 3,218,152 B JS / 3,452,162 B Python) — no unbounded growth, **PASS**.

### 3.3 P3 incremental selectivity — PASS (T1/T2 threshold traces)

Threshold: supported in-place/alternating traces on the 512-unit source, median edit latency ≤ 25% median fresh full-parse latency; median `bytes_lexed` and `bytes_reparsed` ≤ 25% source length; zero fallbacks on T1; fallback rate ≤ 5% on T2; reused nodes/bytes non-zero for local edits.

| Case (512 units) | Source bytes | Edits | Edit p50/p95/max ms | Fresh p50 ms | Ratio p50/fresh | Avg bytes lexed | Avg bytes reparsed (% source) | Avg reused nodes / bytes | Fallbacks | Structural equal |
|---|---:|---:|---|---:|---:|---:|---:|---|---:|---|
| JS T1 in-place | 191,120 | 500 | 6.47 / 10.14 / 18.23 | 28.90 | **0.224** | 3.0 | 7,667 (4.01%) | 1,540 / 183,453 B | 0 | true |
| JS T2 alternating | 191,120 | 500 | 6.25 / 8.21 / 13.19 | 43.88 | **0.142** | 3.0 | 7,668 (4.01%) | 1,540 / 183,452 B | 0 | true |
| Python T1 in-place | 202,384 | 500 | 7.18 / 12.30 / 24.35 | 37.47 | **0.192** | 3.0 | 6,129 (3.03%) | 1,540 / 196,255 B | 0 | true |
| Python T2 alternating | 202,384 | 500 | 9.67 / 11.64 / 32.42 | 49.52 | **0.195** | 3.0 | 6,130 (3.03%) | 1,540 / 196,254 B | 0 | true |

All P3 threshold items pass for T1/T2. **Verdict: PASS** for T1/T2; fallback counts zero, reused evidence non-zero, structural dumps match fresh parse. Other traces (T3–T7) are reported in §4; T3 boundary at 64 units is 0.283× fresh (not a P3 threshold trace) because fixed per-edit validation/checkpoint overhead dominates on a small source.

### 3.4 P4 long-history memory reclamation — PASS on specified T4/T6/T7 metrics (caveat)

| Case | After release live bytes | Initial open live bytes | Ratio | Held snapshots verified | Structural equal |
|---|---:|---:|---:|---|---|
| JS T4 delete-most (1 snapshot) | 631,857 | 1,336,525 | 0.473× | 1 lossless before release | true |
| JS T6 snapshots | 1,214,509 | 1,336,593 | 0.909× | 20 lossless before release | true |
| JS T7 retain one old | 1,214,509 | 1,336,593 | 0.909× | 1 lossless before release | true |
| JS T6 10k-edit stress (32 units, 20 snapshots) | 735,503 | 669,555 | 1.098× | 20 lossless before release | true |
| Python T4 delete-most | 821,163 | 1,804,629 | 0.455× | 1 lossless | true |
| Python T6 | 1,458,623 | 1,804,697 | 0.808× | 20 lossless | true |
| Python T7 | 1,458,623 | 1,804,697 | 0.808× | 1 lossless | true |

- After releasing retained snapshots, live bytes return to ≤1.25× initial open allocation on all specified T4/T6/T7 cases and the extra 10,000-edit stress — **PASS**.
- Held snapshots remain valid/lossless before release; current tree retained bytes are reported (`current_tree_retained_bytes`) and match the live session tree; process RSS/PSS reported in raw receipts — **PASS**.
- Repeated retain/release cycles in one process were not separately instrumented beyond the long-history and memory-churn tests; repeated parse/drop cycles are flat (P2) and `long_history_ten_thousand_edits_reclaims_retained_snapshots` passes. This residual measurement caveat is noted rather than hidden.

### 3.5 P5 hardware ceiling — PASS at largest tested workload

Under a 2 GiB `RLIMIT_AS` cap (no crash/OOM; status Complete; lossless/schema pass; exit 0):

| Case | Source bytes | Parse single sample ms | Throughput | Peak live above baseline | Peak/source | VmHWM | PSS | Exit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| JS 16,384 units | 6,317,264 (6.02 MiB) | 1,458.8 | 4.13 MiB/s | 193,728,048 B | 30.7× | 259,764 kB | 257,812 kB | 0 |
| JS 8,192 units | 3,128,656 | 639.3 | 4.67 MiB/s | 96,865,840 B | 31.0× | 126,256 kB | 124,304 kB | 0 |
| JS 2,048 units | 775,504 | 227.2 | 3.26 MiB/s | 24,219,184 B | 31.2× | 38,644 kB | 36,713 kB | 0 |
| Python 16,384 units | 6,677,712 (6.37 MiB) | 2,044.6 | 3.11 MiB/s | 208,147,024 B | 31.2× | 282,836 kB | 280,651 kB | 0 |
| Python 8,192 units | 3,308,880 | 914.6 | 3.45 MiB/s | 104,075,856 B | 31.5× | 138,848 kB | 136,896 kB | 0 |
| Python 2,048 units | 820,560 | 298.9 | 2.62 MiB/s | 26,022,480 B | 31.7× | 36,892 kB | 34,939 kB | 0 |

Largest tested: **6,317,264 source bytes JS / 6,677,712 bytes Python** under 2 GiB address-space cap; memory ratio is linear (~31× peak live, RSS ~41–42× source). Extrapolated from observed RSS/peak allocation, a 2 GiB cap would correspond to roughly 50 MB source (untested; not a guarantee; peak allocation, backing/fragmentation, and host state must be re-measured before claiming a ceiling). **Verdict: PASS for observed largest tested workloads; extrapolation is explicitly unverified.**

## 4. Incremental qualification trace matrix (T1–T7 + long history)

All cases verified structural dump equality against fresh parse, lossless/schema validation, zero incremental fallbacks, and zero skipped-edit errors. `source_bytes` are base sources.

| Trace / language / units | Edits | Edit p50 ms | Fresh ms | Ratio | Reparsed avg (% src) | Reused avg nodes | Held snapshots | After release / init |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| JS T1 512 | 500 | 6.47 | 28.90 | 0.224 | 7,667 (4.01%) | 1,540 | 0 | 0.903× |
| JS T2 512 | 500 | 6.25 | 43.88 | 0.142 | 7,668 (4.01%) | 1,540 | 0 | 1.019× |
| JS T3 boundary 64 | 500 | 0.99 | 3.51 | 0.283 | 892 (3.81%) | 192 | 0 | 0.906× |
| JS T4 delete-most 64 | 1 | 0.14 | 3.83 | 0.038 | 13 (0.06%) | 3 | 1 | 0.473× |
| JS T5 undo/redo 64 | 2,000 | 0.84 | 3.56 | 0.236 | 984 (4.20%) | 196 | 0 | 0.915× |
| JS T6 snapshots 64 | 1,000 | 0.76 | 3.97 | 0.191 | 983 (4.20%) | 196 | 20 | 0.909× |
| JS T7 retain one 64 | 1,000 | 0.77 | 3.75 | 0.206 | 983 (4.20%) | 196 | 1 | 0.909× |
| JS T6 long 32 | 10,000 | 0.53 | 2.91 | 0.181 | 535 (4.59%) | 100 | 20 | 1.098× |
| Python T1 512 | 500 | 7.18 | 37.47 | 0.192 | 6,129 (3.03%) | 1,540 | 0 | 0.804× |
| Python T2 512 | 500 | 9.67 | 49.52 | 0.195 | 6,130 (3.03%) | 1,540 | 0 | 0.896× |
| Python T3 boundary 64 | 500 | 1.45 | 8.70 | 0.167 | 700 (2.82%) | 192 | 0 | 0.806× |
| Python T4 delete-most 64 | 1 | 0.26 | 7.36 | 0.036 | 10 (0.04%) | 3 | 1 | 0.455× |
| Python T5 undo/redo 64 | 2,000 | 1.30 | 7.33 | 0.177 | 790 (3.18%) | 196 | 0 | 0.813× |
| Python T6 snapshots 64 | 1,000 | 1.18 | 6.68 | 0.177 | 789 (3.18%) | 196 | 20 | 0.808× |
| Python T7 retain one 64 | 1,000 | 1.27 | 7.37 | 0.172 | 789 (3.18%) | 196 | 1 | 0.808× |

All `work.incremental_fallbacks_total=0`, `verify.structural_equal=true`. `edits.total_allocated_delta_bytes` is preserved in receipts; lex buffer reservation reduced T1 allocation traffic from ~7.1 GB/500 edits (pre-reserve checkpoint) to 2.91 GB JS / 3.69 GB Python.

## 5. Profiling and performance/correctness fixes applied in this checkpoint

These changes were validated by differential/suite tests and the receipts above:

1. **Removed quadratic per-item width scan in `parse_lexed_module`:** `consumed_width` recomputed the token prefix for every top-level item. It now derives cumulative width in O(1) from the previous token's end offset (streams are validated contiguous), eliminating O(n²) behavior on 512-unit sources.
2. **Removed duplicate tree normalization and duplicate session validation:** reused normalized subtrees are no longer rebuilt; fresh top-level items hoist leading trivia per item; `hoist_node` allocates only on actual changes; session no longer re-validates a tree already validated by the module driver. Baseline parse peak live above baseline on JS 512 fell from 10.60 MB (55.5×) to 6.06 MB (31.7×).
3. **Schema validation lookup tables:** `CoreTree::validate_schema` precomputes kind/field/token lookup vectors instead of linear scans per node/token.
4. **Reuse candidates FIFO:** `ReuseCandidates` changed from `BTreeMap<usize, Vec<Candidate>>` (two allocations per reusable item plus tree nodes) to ordered `VecDeque` queues matching monotonic parser consumption; incremental T1 latency dropped dramatically.
5. **Incremental lex buffer reservation:** upstream token/checkpoint/state vectors now reserve old tail lengths before splicing, reducing realloc/copy traffic and bringing T1 latency under the 25% threshold.
6. **Independent-frontend core defects fixed:** diagnostic slot single-charging (CR-1), pre-lex plan/source-size checks (CR-2), public `ReuseCandidates::take` (CR-3), fixed `query::find_field_nodes` loop (CR-4), and driver-side `ItemParse.status` node-flag stamping (CR-5). Expected failure paths remain typed/bounded; no correctness checks were removed.
7. **Scoped EventBuffer recycling (`src/engine/events.rs`):** event vectors are recycled across top-level items only while a `parse_lexed_module` scope guard is active; the pool is cleared on scope exit (including error paths, with nesting depth). This removes repeated event-Vec growth within a parse (about 5 MB/parse) without retaining memory in long-lived sessions.
8. **Inline-first trivia vs pooled child containers (`parser_support.rs`):** append-only leading trivia uses `GreenTrivia::{Empty, One, Many}` (no heap/TLS round-trip for the common 0/1 token), while direct builders whose trivia prefix is extended into a node still use pooled `PooledChildren`; JS/Python hot paths route 86 append-only sites to `next_green_trivia`. Removed the dead per-node `node_width` computations left in JS/Python expression builders.
9. **Python lexer fast path (`frontends/python/lexer.rs`):** indentation stack is an inline copyable stack (heap spill over 16 levels) instead of `Arc<Vec<u32>>`; full tokenization skips per-token `PyLexState` snapshots and returns a compact `PyLexedStep` (state stored on the lexer only when incremental capture is active), and diagnostics are drained once after the loop. Incremental checkpoint/restore tests still pass.
10. **Combined tree validation + opaque collection (`tree/mod.rs`, `frontend.rs`):** lossless, schema, and opaque-region checks share one direct iterative child traversal (no `Walk` double-scan; lossless-before-schema precedence preserved); opaque regions are produced during that traversal, removing two extra tree walks per parse.
11. **Python expression/string hot-path cleanup:** removed unnecessary owned-string conversions in Python parser precedence/postfix paths and fixed remaining Clippy needless borrows; no grammar/tree shape change.
12. **Verification:** fresh P1/P2 receipts pass; `tools/check.sh` passes after the follow-up changes (rustfmt, architecture rules, Clippy `-D warnings` in default/analysis/grammar-dev, default + analysis + grammar-dev test suites, package hygiene). Tree validation and leading-trivia extraction split `engine/tree/{validate,leading}.rs` to keep all source files within the 600/800-line architecture budget without adding allowlist exceptions.

## 6. Independent frontend readiness experiment

Reference: `experiments/independent_frontend/REPORT.md` and `CORE_CHANGE_REQUESTS.md`.

- Standalone crate (Sprig toy language) built against the root library with minimal features (`default-features=false, features=["grammar-dev"]`), no edits outside its directory.
- Validation after core refactor/fixes: `cargo test --offline` → **13 passed** (9 conformance, 1 grammar agreement, 3 incremental); `cargo fmt --check` and `cargo clippy --offline --all-targets -- -D warnings` pass; `contract_probes` now reports zero lexer calls for pre-lex rejects, single diagnostic slot charging, and `find_field_nodes=1`.
- All five core change requests (CR-1..CR-5) were fixed in core and revalidated by the experiment.
- Residual gaps (documented, not code blockers for the toy): grammar terminal/spec metadata remains manually synchronized; `LanguageSpec` does not express per-node allowed/required field cardinality (normalized CST schema gap); no global plugin ABI (intentional; use `FrontendRegistry`). A real-language frontend and oracle corpus remain future work; this experiment alone does not prove multi-agent readiness for real grammars.

## 7. Architecture consolidation & documentation verification

Completed in the working tree (details/change map in `docs/ARCHITECTURE.md`):

- Extracted legacy outline value types to leaf `src/outline.rs`; `parse_outline` remains a one-way root dispatcher; moved inline outline tests to `tests/outline_compat.rs`.
- Moved deep JS/TS fact grammar under `src/analysis/js_deep/`; made lexical diagnostic facts neutral in `frontends::js_ts::lex::diagnostic`; eliminated `analysis ↔ frontends` cycle.
- Moved canonical JS/TS scanner to `src/engine/js_lex/`; engine JS frontend no longer imports `frontends`; legacy `frontends::js_ts::lex::engine` is a compatibility re-export.
- Split oversized files by domain: Python/JS engine parsers into `parser/{mod,decl,stmt,expr,collection,primary}` modules; `engine/tree/{mod,walk,tests}`; grammar `{parse,validate,tests}` and `lr/{mod,build}`; `e1_procedural/{mod,rules}`; deep JS parser `expr/{mod,scan,primary}` + `decl_fn`; legacy JS outline declaration grammar + Go types. Hard limit: all `src/**/*.rs` ≤800 lines except `@generated` `src/engine/grammar/generated_tables.rs` (849); 601–800 files have explicit review entries in `tests/architecture_rules.rs`.
- Extracted shared frontend `common.rs` helpers (`try_reuse_statement`, `finish_item`); removed duplicate parser wiring between JS/Python.
- Package/feature hygiene: anchored Cargo include patterns (no `.cache`/`frontends/**` leakage; `cargo package --list` clean), `serde_json` dev-only, `analysis` feature no longer pulls `serde_json`; fixed example Clippy failure and dead test helper.
- Added automated enforcement: `tests/architecture_rules.rs` and `tools/check.sh`; final run of `tools/check.sh` passed (format, architecture, Clippy default/analysis/grammar-dev `-D warnings`, default 178 passed/2 ignored, analysis 197 passed/2 ignored, grammar-dev qualification 7 passed, package hygiene).
- Developer Knowledge Base created/reconciled: `docs/ARCHITECTURE.md`, `docs/DEVELOPER-GUIDE.md`, `AGENTS.md`, this report, and updated `README.md` state/verification/layout; detailed debt and Tree-sitter comparison are in `docs/ARCHITECTURE-DEBT-AUDIT-20261217.md` and `docs/TREE-SITTER-STUDY-20261217.md`.

## 8. Checkpoint verdict: contract freeze readiness

**Verdict: NOT READY to freeze core contracts or declare autonomous multi-agent language development ready.** Evidence-backed reasons:

- **Open qualification gates:** E1 F2 remains below the parse-throughput gate: the historical `e1-f2-opt-20261217/` receipt measured ~0.32× JS / 0.25× Python, and the later single-run unary-closure receipt measured ~0.319× / 0.248×; compact/build sub-rules pass. The 29%/26% unit-reduction figure is a grammar-level projection, not an observed optimization; E1 F3 lacks lossless tree/projection/incremental/recovery/budget integration (gap inventory in §2.3). P1 FullSyntax throughput is now **PASS** on current receipts (JS 12.69 / Python 11.49 MiB/s at 512 units, `p1-core-opt2-20261217/`; threshold unchanged), with the earlier FAIL preserved in §3.1 as history; Python's 15% margin still deserves recheck under pending host conditions. No gate is waived or hidden.
- **Architectural gaps vs Tree-sitter-class maturity** (static study): recognition backend disconnected from production, coarse incremental reuse granularity (items/statements vs arbitrary subtrees), site-specific recovery vs cost-ranked recovery, typed structural query vs compiled query language, and smaller verification/fuzzing/ABI breadth. Strengths: explicit status observability/budgets/projection contracts, validated reuse descriptors, single safe-Rust crate with clean feature gates, and reproducible qualification harness.
- **Independent frontend evidence:** toy Sprig frontend works with only public contracts after CR-1..CR-5 fixes, but real-language grammar/spec metadata and normalized field-schema validation remain gaps; one toy experiment is not proof of real-language multi-agent readiness.
- **P3/P2/P4/P5 are in good shape** for the specified workloads (P4 residual repeated-snapshot-cycle caveat noted), and the architecture consolidation removed the major module cycles, oversized-file debt, package/feature drift, and automation gaps. This makes the next optimization/qualification cycle well-scoped rather than suggesting readiness.

Recommended next actions before attempting contract freeze:

1. Close E1 F2/F3 decision: either make the generated LR/GLR runtime fast enough and integrate lossless events/tree/recovery/incremental reuse, or formally retain procedural default and scope E1 as an experimental grammar tool with documented non-goal.
2. Keep P1 threshold unchanged and re-verify P1 on a quiet/controlled host (and in `tools/check.sh`/full qualification); the latest pass has JS +27% / Python +15% margin, and remaining parse cost is dominated by per-node `Arc` + boxed-children allocations (~92k/104k alloc calls at 512 units). Further structural allocation reduction (e.g. inline/small children or arena-backed nodes) is optional performance work, not a gate change.
3. Improve incremental generality (more reuse levels/contexts, snapshot-cycle instrumentation, T3 boundary strategy) and real-language frontend qualification (normalized field schema, grammar-to-spec metadata, an independent nontrivial language or oracle corpus).
4. Fold must-fix items from the Tree-sitter study and architecture debt audit into the contract-freeze checklist; resolve or explicitly accept reviewed debt (CfgBuilder encapsulation, legacy Python divergence, root module width, EventBuffer/GreenNode API encapsulation) with compatibility decisions.
5. Re-run `tools/check.sh`, the qualification harness, and an independent architecture review once the above changes settle; do not commit/push/publish without explicit authorization.

### 2.2.2 Canonical action table, optimization levels and F3 spike (2026-12-17 continuation 2)

Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/e1-canonical-f3-opt-20261217/`
(commands, host states, hardware-counter protocol and raw outputs included).
At that historical E1 checkpoint, this continuation did **not** close E1 Gate 2; the then-current F2/F3 statuses are superseded by the final Phase 12 closeout. Broader E1 contract-freeze readiness remains a separate scope.

#### Canonical table representation (experimental, not frozen)
- `ParseTable` now stores one canonical packed action array (`action_codes`) plus a
  sparse flat conflict side table (`conflict_cells`, `conflict_offsets`,
  `conflict_actions`); the duplicate dense `Vec<ActionCell>` mirror was removed.
- `ActionCell` remains a build/qualification helper; `ActionCellView` provides
  borrowed runtime/codegen views. Conflict cells carry `CONFLICT_ACTION_CODE` and
  never allocate during deterministic dispatch.
- Table digest input and generated-table freshness/roundtrip tests remain
  byte-for-byte compatible with checked-in tables.
- `core_grammar_optimization::canonical_table_conflict_side_table_is_sparse_and_roundtrips_views`
  verifies sorted sparse cells, offsets, sentinel codes and borrowed views.

#### Runtime optimization levels (feature `grammar-dev`, procedural remains default)
- **Level 1 — dispatch:** deterministic loop is specialized for tables with no
  conflict cells vs tables that contain conflict cells but may not hit one on the
  current input. A GLR switch happens only when an actual conflict cell is
  encountered. `core_grammar_optimization::deterministic_fast_path_does_not_enter_glr_when_conflict_cell_is_unused`
  checks a dangling-else table with conflict cells parsing a non-conflicting input
  with `branches_created = 0`, while the ambiguous input still enters GLR.
- **Level 2 — physical work:** reduction-chain macro-actions fuse dispatch between
  consecutive reductions while still performing every logical pop/goto, counter
  and limit check. Single-symbol reductions replace the top state in place
  (stack length unchanged). Outcome finalization is deferred to one helper, keeping
  diagnostics/outcome bookkeeping out of the hot loop. All outcome fields,
  malformed/recovery/G LR behavior and limit failures remain identical.
- **Stack benchmark:** VecReserved32, VecReserved256 and inline64+overflow were
  compared on matched 256-unit corpora with hardware counters and 300-iteration
  repeats. Inline64 is within ±2% wall time (JS median ~222.3 ms vs 222.6 ms for
  300 parses; Python ~216.7 ms vs 219.0 ms) but executes ~8.4% more instructions
  and adds overflow branches. **Decision:** keep `VecReserved32` as the default;
  retain strategies only as experimental qualification entry points. Stack layout
  stays open until F3 semantic frames are integrated.
- **Branchless dispatch:** hardware profiling showed branch misses are a small
  fraction of the work (~116 per JS parse vs ~9.5M instructions; ~34 per Python
  parse vs ~9.3M instructions) and cache misses are ~38/~36 per parse. There is no
  evidence that misprediction dominates; branchless dispatch was not integrated
  and is rejected for the current evidence, to be revisited only with a profile
  showing a real misprediction bottleneck.
- **Token prevalidation:** no whole-stream O(n) prevalidation pass was added; the
  existing public failure behavior and diagnostic timing are preserved.

#### Hardware profiling summary (256 units, LALR(1), 100 timed parses)
Counters via `tools/perf_exec.c` two-stage pause after setup/warmup; CPU0,
governor `powersave`, load ~0.7-0.9, memory pressure low.

| Metric per parse | JS | Python |
|---|---:|---:|
| Source bytes / tokens | 151,324 / 55,808 | 138,238 / 55,552 |
| Logical steps (shifts / reductions) | 145,923 (55,808 / 90,114) | 140,803 (55,552 / 85,250) |
| Instructions | 9.52M | 9.27M |
| Cycles | 3.39M | 3.34M |
| Instructions / token | 170.5 | 166.9 |
| Cycles / reduction | 37.6 | 39.1 |
| Branch misses | ~116 | ~34 |
| Cache misses | ~38 | ~36 |
| Peak state-stack depth | 17 | — |

Same-host A/B evidence:
- Macro reduction chain vs pre-macro binary: JS ~94-102 ms -> ~85 ms per 100
  parses; Python ~90-92 ms -> ~81-82 ms; ~9% fewer instructions.
- In-place single-symbol reduction vs pre-replace binary: JS ~83-84 ms -> ~73.4
  ms per 100 parses; Python ~79.7-80.1 ms -> ~72.3-73.5 ms; ~11-12% faster.
- Level 3 recognition prototype (padded fixed arrays + token-level inner loop,
  fallback to reference runtime for any error/conflict/limit/invalid token):
  only ~1.5-2% wall improvement despite ~18% fewer instructions, because the
  dependent state-transition chain dominates; not integrated into production.
- Single-symbol reduction grouping analysis: JS 56,833 single-symbol reductions
  in 28,160 groups; Python 49,409 in 22,272 groups. Collapsing groups is an upper
  bound of ~19% fewer physical dispatches on these corpora and is insufficient
  alone for the 2.1x/2.7x throughput gap; it would also require precomputed
  closure metadata to preserve exact logical accounting.

#### Historical F2 result with pre-fused runtime (gate open at that checkpoint)
`e1_gate2_probe --mode parse --units 256 --repeats 7`, current host (the
procedural baseline is also faster than in the earlier host receipt, so only
within-run ratios are comparable):

| Case | LALR/LR p50 | Procedural p50 | Ratio (procedural/LR) | Status |
|---|---:|---:|---:|---|
| JS LALR(1) | 0.7337 ms | 0.1751 ms | **0.239x** | FAIL (needs >=0.5x, ~2.09x faster) |
| JS canonical LR(1) | 0.7446 ms | 0.1763 ms | **0.237x** | FAIL |
| Python LALR(1) | 0.7301 ms | 0.1362 ms | **0.187x** | FAIL (needs ~2.68x faster) |
| Python canonical LR(1) | 0.7305 ms | 0.1340 ms | **0.184x** | FAIL |

Correctness remains intact: `core_grammar_qualification` (7 tests),
`core_grammar_f3_spike` (4 tests) and `core_grammar_optimization` (4 tests) pass.

#### Historical unary-closure candidate checkpoint (exploratory; superseded by final F2 PASS)

The later matched receipt `f2-unary-closure-matched-20261217/` compares reference LR, Kernel H,
closure-enabled H, and procedural parsing in one process on the same JS/Python corpus and table
digests. Closure H measured 526,436 ns JS / 537,076 ns Python versus Kernel H 599,079 / 554,683 ns
(one five-sample run, powersave, unpinned). Procedural/closure ratios were 0.319× / 0.248×, still
below 0.5×. The candidate preserves logical steps, action counters and per-parse allocated bytes;
this is a timing result, not evidence of fewer logical steps or fewer machine instructions. Do not
combine its raw timings with the older `e1-f2-opt` host receipt.
F2 is not waived; the remaining gap is dominated by physical action count and
dependent table-lookup latency, not branch prediction or cache capacity.

#### Historical F3 semantic-construction spike (before bounded integration)
New experimental module `src/engine/grammar/semantics/` (inside `grammar-dev`)
implements bottom-up semantic construction on the canonical table:
- field assignments per RHS position (`SemanticSpec`, overridable by frontend);
- exact pool-free ownership validation for tokens, leading/trailing trivia and
  skipped-error nodes (every source byte owned once, spans checked against
  children, fields checked against child indices);
- branch-local semantic arenas for bounded GLR (each accepted branch is a
  distinct arena with branch ids; ambiguous expression input produces distinct
  structural signatures and respects `max_glr_branches`);
- panic-mode recovery with skipped/discarded byte ownership and deterministic
  step/shift/reduction/used/peak/recovery accounting matching `parse_lr` on
  valid and recovered deterministic inputs;
- reuse descriptors (`SemanticReuseDescriptor`) carrying kind, span, token range,
  entry/exit state, trivia spans, child/field counts, branch id and an exact
  source-byte `content_digest` as lexical evidence; tests show geometry-equal
  edits that change a leaf are rejected by the digest.

The spike is not a production tree/query/incremental implementation: production
projection, included ranges and actual subtree splice reuse remain F3 work. Its
results require semantic value frames alongside state stack entries, so the
state-only inline stack remains rejected as the default.

Tests added: `tests/core_grammar_f3_spike.rs` (semantic ownership/GLR/recovery/
reuse + stack-strategy equivalence) and `tests/core_grammar_optimization.rs`
(canonical sparse conflict table, deterministic fast path with conflict-bearing
grammar, 160-rule deep-stack stress across stack strategies, and a third-language
model grammar using only public grammar/semantic contracts).

**Freeze decision:** representation remains **not frozen**. F3 spike is now
available to constrain event/stack/semantic layouts; F2 needs further work on
recognition work/latency (for example a generated/specialized backend or a
verified closure/macro representation) before a freeze decision.

#### Hardware-counter validation addendum (2026-12-17, supersedes raw cache/branch figures above)

After the first profiling pass, the event setup was validated because reported
cache/branch counts looked low:

- **Event definitions:** `tools/perf_exec.c` uses generic
  `PERF_TYPE_HARDWARE` events (`CPU_CYCLES`, `INSTRUCTIONS`,
  `BRANCH_INSTRUCTIONS`, `BRANCH_MISSES`, `CACHE_REFERENCES`, `CACHE_MISSES`),
  `exclude_kernel=1`, `exclude_hv=1`, per-task child counters and (after the
  validation) `inherit=0`. `read_format` includes total enabled/running time;
  `raw` vs `scaled` values and `enabled`/`running` are recorded in every receipt.
- **Multiplexing/scaling:** parser profile runs had `running == enabled` (no
  multiplexing); calibration runs that exceeded available counters showed
  `running < enabled` and the wrapper's scaled ratio (e.g. cache small run).
- **Scope:** the two-stage pause occurs after setup + warmup; `enabled` tracked
  within ~0.1% of the timed loop (`74.203 ms` vs `74.114 ms` JS; `72.899 ms` vs
  `72.816 ms` Python). Task-only scope avoids counting the parent wrapper or
  helper processes.
- **Counter calibration:** a 20M-iteration branch workload reported ~263 branch
  misses with a predictable branch vs ~10.0M misses with an unpredictable
  branch (~25% miss rate), confirming the branch-miss event responds as
  expected. A dependent pointer-chase over 16 KiB vs 32 MiB reported
  cache-references ~2.3k vs ~4.99M and cache-misses ~0.77k vs ~4.68M
  (calibration files under `receipt/calibration/`). The generic cache events
  therefore respond to working-set misses, but they are **not an L1D hit/access
  counter**; L1 hit latency can still contribute to the dependent lookup chain
  and cannot be excluded by these counters.
- **Parser counter stability:** instruction counts are effectively identical
  across repeated runs (~9.516M per JS parse; ~9.272M per Python parse), while
  generic cache-reference and branch-miss counts show run-to-run variance
  (e.g. JS cache-references 56k-243k per 100 parses across repeats; cache-misses
  more stable ~16k-19k per 100 parses). With the corrected scope/event set, JS
  measured ~1.997M branch instructions and ~84 branch misses per parse;
  Python ~1.940M branch instructions and ~41 branch misses per parse (before
  variance; still a very small miss fraction). These counters should not be
  interpreted as precise per-event rates or generalized to larger grammars.
- **Corrected conclusion:** the robust observation is **high instruction/work
  count and dependent lookup chain / work amplification**, not a proven absence
  of all cache or microarchitectural cost. Branch misprediction and generic
  cache-miss events are not the primary bottleneck on the current 256-unit
  model-grammar corpus; larger tables/languages must be profiled separately
  before extending this conclusion. No gate status changes.

### 2.2.3 Direct-coded LR, compiled closure and cross-language stress experiments (2026-12-17 continuation)

Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/e1-direct-closure-stress-20261217/`.
Canonical timing files are under `model_core6/`, `stress_run_core6.txt` and
`heterogeneous_core14/`; `model/`, `model_pin19/` and `stress_run_pin19.txt`
are earlier exploratory pins kept for reproducibility/debugging. All runs used
`taskset`, matched 256-unit corpora and the existing `perf_exec` two-stage
wrapper. PMU counters were running == enabled on CPU 6; on CPU 14/19 (the
heterogeneous lower-frequency class) the PMU did not count and only timing is
reported. Host state before/after is recorded; an unrelated `cc1plus` rebuild
and browser workload were active (load ~2-4, powersave governor), so absolute
nanoseconds are noisy and cycles/instructions/work ratios are the primary
evidence. These are qualification prototypes, not frozen representations or
production backends.

#### Direct-coded LR Rust execution prototype — hypothesis confirmed on P-core, but not portable/scalable yet

The direct-codegen artifacts below were later archived under `experiments/e1_direct_codegen/` (no longer Cargo examples) after the compact fused runtime superseded them.

Artifacts: `examples/e1_direct_codegen.rs` emits specialized Rust fast paths
from a `ParseTable` (state/terminal matches, constant shift/reduce targets and
production metadata, padded per-LHS `u16` goto arrays with a mask/sentinel, a
cached terminal and a fixed stack). Any error, conflict, invalid table/input,
resource limit or unsupported stack shape falls back to the reference
`parse_lr`, preserving observable behavior. `examples/e1_direct_probe.rs` and
`examples/e1_direct_gate_probe.rs` verify exact outcome equality on valid
corpora, malformed corpora and custom limits, then time the fast path.

Core-6 direct gate probe (256 units, 31 repeats, F2 methodology):

| Case | Direct p50 | Procedural p50 | ratio proc/direct | F2 ≥0.5 |
|---|---:|---:|---:|---|
| JS LALR | 245,123 ns | 194,018 ns | **0.792x** | pass on this core |
| Python LALR | 245,940 ns | 141,199 ns | **0.574x** | pass on this core |

Core-6 `e1_direct_probe` (100 iterations; totals per parse = scaled counters / 100):

| Case | Per-iter ns | Cycles/parse | Instr/parse | Branch misses/parse |
|---|---:|---:|---:|---:|
| JS direct | 268,979 | 1,185,447 | 4,995,685 | 28 |
| JS runtime | 736,134 | 3,411,191 | 9,516,468 | 70 |
| JS procedural | 187,227 | 809,527 | 5,161,174 | 26 |
| Python direct | 263,377 | 1,179,619 | 4,886,450 | 28 |
| Python runtime | 718,878 | 3,350,344 | 9,271,573 | 37 |
| Python procedural | 154,417 | 657,417 | 3,966,813 | 101 |

Thus direct-coded specialization cuts generic-runtime cycles by ~2.8-2.9x on
the model LALR tables and reaches the F2 0.5x procedural threshold on P-core
CPU 6. **But it does not close F2:**

- **Heterogeneous-core sensitivity:** on CPU 14 (3.5 GHz-max core class) the
  same direct gate probe measured JS 783,576 ns vs procedural 351,839 ns
  (**0.449x**, fail) and Python 712,804 ns vs 258,847 ns (**0.363x**, fail).
  The large generated match/array code is disproportionately sensitive to the
  lower-resource core class; generic/procedural code was much less affected.
- **Codegen/compile scaling:** generated model modules are 59.9 KB (JS) and
  52.5 KB (Python). Stress-language modules are 459-616 KB each (296-406
  states). A release build compiling the four language stress modules together
  ran for >5 min wall (~19 CPU-min, ~3.7 cores, ~1.07 GB RSS) with rustc still
  optimizing and was stopped (`direct_stress/compile_attempt.txt`). The
  synthetic K=120 table (724 states, 121 terminals) generated **3.99 MB** of
  Rust source (not compiled). Naive per-action/per-state direct codegen is not
  viable for cross-language/large tables without compressed dispatch, branch
  islands, selective hot-state codegen or another execution representation.
- Only LALR model tables were benchmarked directly; canonical LR(1), GLR,
  recovery paths, semantic/tree construction and real frontend integration are
  not generated. F3 remains failed/open.

#### Compiled transition closure — correct and informative, but not sufficient for F2

`src/engine/grammar/closure.rs` precomputes unit (`rhs_len == 1`) reduction
chains keyed by reachable adjacent state pair and terminal. Each entry stores
the final state/pair, launcher state/recipe slice, reduction count and a
128-production used mask (larger tables replay the recipe for accounting).
The stack length is unchanged; semantic recipes retain ordered production ids
for future event/tree replay. Runtime falls back to reference `parse_lr` on
error/conflict/non-unit reduction/limits/unsupported shapes.

Tracked 256-unit verification (exact outcome equality with runtime on valid,
all malformed cases and custom limits):

| Case | Units | Reductions | Closed reductions | Closure applied | Max chain | Closure bytes |
|---|---:|---:|---:|---:|---:|---:|
| JS LALR | 256 | 90,114 | 56,833 (63.1%) | 28,161 | 5 | 480,380 |
| Python LALR | 256 | 85,250 | 49,409 (58.0%) | 22,273 | 5 | 370,988 |

Closure tables include lookup indirection, shift/goto pair ids, compact entries
and recipes; they are ~9.5-11.5x the model action+goto table bytes. Earlier
dense (1.3 MB JS) and bitmask-sparse variants were slower/higher-instruction;
the recorded implementation uses an indirection table.

Core-6 timing vs generic runtime (100 iterations):

| Case | Closure per-iter ns | Runtime per-iter ns | Closure cycles/parse | Runtime cycles/parse | Speedup vs runtime |
|---|---:|---:|---:|---:|---:|
| JS | 719,695 | 762,421 | 3,335,539 | 3,428,289 | 1.06x wall / 1.03x cycles |
| Python | 676,301 | 727,375 | 3,088,798 | 3,366,390 | 1.08x wall / 1.09x cycles |

Closure instructions are ~27% higher than runtime (logical used-mask/recipe and
lookup overhead); relative to procedural it is still only ~0.24x (JS) / ~0.20x
(Python) throughput, far below the 0.5x F2 threshold. Closure alone therefore
does not solve F2; its value is the validated recipe/accounting representation
and evidence that reducing logical reductions without removing per-action table
dispatch/cache cost yields only single-digit-percent gains.

#### Cross-language and synthetic large-table stress

Four grammar-dev stress grammars were added under `grammars/stress/` (Rust-,
C-, C++- and C#-shaped syntax covering generics/lifetimes, declarators/types,
classes/templates/inheritance, attributes/properties/nullable arrays, control
flow and precedence). Their token scripts use explicit token classes (e.g.
`TYPE_IDENT`) to remain context-free model grammars, not production lexers.
A synthetic grammar (`synthetic_large_k120`, generated in the probe/test)
exercises 724 states, 603 productions and 121 terminals with unit chains.

Core-6 stress verification (`--units 8 --iters 50 --synthetic-k 120`; all valid
`Complete`, all malformed `Recovered` not `Complete`, closure outcome exactly
equal to runtime on valid/malformed/low-limit):

| Grammar | Terminals | Prods | States | Conflicts (prec/glr/unres) | Closure max chain | Closure bytes | Closure build ns | Runtime ns/iter | Closure ns/iter |
|---|---:|---:|---:|---|---:|---:|---:|---:|---:|
| rust_stress | 66 | 187 | 338 | 252/0/0 | 5 | 776,492 | 994,491 | 35,224 | 44,028 |
| c_stress | 71 | 178 | 296 | 1/0/0 | 19 | 1,849,996 | 2,571,596 | 37,983 | 33,348 |
| cpp_stress | 85 | 223 | 370 | 1/0/0 | 19 | 2,773,316 | 3,886,381 | 38,448 | 40,170 |
| csharp_stress | 95 | 236 | 406 | 1/0/0 | 19 | 2,898,512 | 3,163,621 | 39,570 | 37,697 |
| synthetic_large_k120 | 121 | 603 | 724 | 0/0/0 | 3 | 1,069,540 | 586,516 | 25,994 | 34,995 |

Closure speedups vs runtime on stress were mixed (0.80x Rust, 1.14x C, 0.96x
C++, 1.05x C#, 0.74x synthetic): closure lookups/accounting offset saved
actions, closure tables are 0.8-2.9 MB, and at 19-deep unit chains the
precomputed recipe/lookup work is significant. The synthetic table has >128
productions so closure uses recipe accounting rather than a mask; its closure
valid-entry coverage is low (361 entries) and overhead dominates. Cross-language
stress also shows why direct codegen cannot be judged only on JS/Python model
tables: naive direct code size/compile cost explodes, and E-core performance
fails the F2 ratio.

**Gate decision unchanged:** E1 Gate 2 remains OPEN. Direct-coded execution
demonstrates that eliminating table lookup/decode can meet the F2 throughput
ratio on P-cores for the model LALR grammars, but it fails on the tested
heterogeneous slower core class, does not scale with naive codegen to medium/
large tables, and lacks F3 production integration. The generic runtime and
closure prototype do not meet F2. Keep procedural recognizers as default,
keep generated execution experimental under `grammar-dev`, do not freeze the
representation, and do not close F2/F3 from these experiments.

### 2.2.4 Shared kernel v0 preliminary matrix (2026-12-17)

New artifacts behind `grammar-dev`:
- logical state/handoff contract + exactness harness in
  `runtime/machine.rs`, `runtime/contract.rs`;
- shared kernel v0 in `runtime/kernel.rs` with `predecode`,
  `constant_goto`, `cached_top` toggles;
- `examples/e1_ab_matrix.rs` A-H matrix probe.

Preliminary model-only run (256-unit synthetic repeated corpus, CPU 6 pinned,
`powersave`, load ~3.15 before/after, 31 interleaved iterations, single run
with host noise) - **not qualification evidence for grammar classes**:

| Variant | JS median ms | Python median ms |
|---|---:|---:|
| A reference | 0.7759 | 0.8799 |
| B predecode | 0.7281 | 0.7173 |
| C constant-goto | 0.6982 | 0.6865 |
| D cached-top | 0.7825 | 0.8071 |
| E predecode+constant-goto | 0.6504 | 0.6824 |
| F predecode+cached-top | 0.6295 | 0.6600 |
| G constant-goto+cached-top | 0.6964 | 0.6814 |
| H all three | 0.5984 | 0.5635 |

Kernel table footprint: JS action 26,100 B -> predecoded 52,200 B (2.0x,
145x45 cells); Python 24,300 B -> 48,600 B (2.0x, 135x45 cells);
constant-goto proven for 41/80 JS and 52/73 Python productions. Exactness
matched reference for every toggle on standard valid/malformed/limits/GLR
cases and stress/large-table cross-language tests. Do not assume H is optimal
across grammar sizes/cores; layout remains unfrozen and this preliminary run
does not close F2/F3. No fusion/pattern tables were added.

### 2.2.5 Preliminary kernel v0 stress/E-core matrix, F3 modes and token stream (2026-12-17)

All results are preliminary, grammar-dev only, host not quiet (`powersave`,
load ~1.3-1.5), pinned single CPU, small repeated synthetic corpus where noted.
Receipts: `.cache/code-parser-20261215/phase12-20261217/receipts/kernel-v0-f3-stress-20261217/`.

**P-core CPU 6 stress matrix** (stress units=4, iters=11; synthetic K=120 units=2 iters=5; median ms):

| Case | A ref | B predec | C const | D cache | E pre+c | F pre+cache | G const+cache | H all |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| rust_stress (338 st) | 0.0171 | 0.0162 | 0.0161 | 0.0172 | 0.0150 | 0.0134 | 0.0150 | 0.0134 |
| c_stress (296) | 0.0203 | 0.0186 | 0.0193 | 0.0206 | 0.0176 | 0.0183 | 0.0185 | 0.0170 |
| cpp_stress (370) | 0.0195 | 0.0181 | 0.0194 | 0.0199 | 0.0177 | 0.0174 | 0.0175 | 0.0166 |
| csharp_stress (406) | 0.0199 | 0.0192 | 0.0194 | 0.0209 | 0.0182 | 0.0183 | 0.0191 | 0.0173 |
| synthetic K120 (724) | 0.0250 | 0.0237 | 0.0209 | 0.0259 | 0.0212 | 0.0223 | 0.0207 | 0.0179 |

Predecoded footprint is 2.0x canonical action bytes (Rust 90,584->181,168;
C 85,248->170,496; C++ 127,280->254,560; C# 155,904->311,808; synthetic
353,312->706,624 B). Constant-goto proven entries: 105/187 Rust, 96/178 C,
103/223 C++, 119/236 C#, 603/603 synthetic.

**E-core CPU 14 model** (256 units, iters=21; median ms):

| Variant | JS | Python |
|---|---:|---:|
| A reference | 1.0632 | 0.8984 |
| B predecode | 0.9385 | 0.9074 |
| C constant-goto | 0.8533 | 0.8927 |
| D cached-top | 1.0278 | 1.0494 |
| E pre+const | 0.8306 | 0.7615 |
| F pre+cache | 0.9658 | 0.9222 |
| G const+cache | 1.0014 | 0.9059 |
| H all | 0.7839 | 0.7361 |

E-core C# 4 units: A 0.0355, C 0.0319, H 0.0312 ms; synthetic K120:
A 0.0371, C 0.0304, G 0.0332, H 0.0300 ms. Interactions are non-additive
(e.g. B predecode alone is slower than A on Python E-core; D cached-top alone
is slower on JS/stress/Python E-core) confirming layout/toggle decisions need
Pareto evaluation, not assumption of H or single-toggle wins. This does not
close F2/F3 or freeze representation.

**F3 three-workload probe** (`e1_f3_modes`, model units=8, iters=11, CPU 6;
median ns):

| Mode | JS | Python |
|---|---:|---:|
| Recognition reference | 26,889 | 26,183 |
| Recognition kernel H | 23,253 | 19,663 |
| Recognition + semantic construction | 1,024,686 | 897,832 |
| Semantic ownership validation | 133,899 | 121,636 |
| Token conversion (`map_tokens` test scanner) | 72,821 | 125,199 |

JS semantic: 1 tree, 4,562 created nodes, 4,562 children, 4,562 fields,
1,160 trivia, semantic stack peak 17 frames/204 B. Python: 1 tree, 4,402
nodes/children/fields, 896 trivia, peak 27 frames/324 B. Recognition kernel H
matches reference. Production lossless tree mode is explicitly unavailable
(grammar backend not yet integrated with `CoreTree`/`SyntaxEvent`/`Frontend`).
Semantic construction is ~34-38x recognition on these model corpora in the
spike; token conversion in the test scanner alone exceeds recognition time.
This confirms F3 semantic value/node materialization and token-stream cost must
be profiled and designed in parallel rather than deferred; the test scanner is
not a production lexer, so token-stream conclusions are provisional until the
real frontend lexer path is measured.

### 2.2.6 Attribution of token conversion and semantic construction (2026-12-17)

Measurement-only probe `examples/e1_attribution.rs` (model units=8, CPU 6,
`powersave`, host load ~2.7, counting allocator enabled; noisy single run).
Receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/attribution-20261217/`.

**Token attribution (median ns, counting allocator enabled):**

| Component | JS | Python |
|---|---:|---:|
| Scanner `frontend.tokenize` | 41,064 | 39,054 |
| `map_tokens` total | 77,509 | 111,670 |
| Conversion estimate (total - scan) | 36,445 | 72,616 |
| Span/text check loop (lower bound) | 2,009 | 1,879 |
| Linear `terminal_id` lookup (one per output token) | 25,034 | 27,566 |
| Output push/copy loop | 1,752 | 1,745 |

- Output stream: 1,744 tokens/20,928 B JS; 1,736/20,832 B Python; lexed
  entries 2,904/2,560; `RuntimeToken` remains 12 B.
- Scanning accounts for about half the JS conversion path and ~35% Python;
  terminal mapping via linear `grammar.terminal_id` search accounts for
  ~25µs (~69% of JS conversion, ~38% Python conversion on this test scanner).
- Allocation: scanner 1 alloc +10 reallocs/98,256 B; conversion 1 alloc
  +9 reallocs/49,104 B (output 20.9 KB; growth/copying ~2.3x stream size).
  Span/check and token copying loops are ~2µs each, so AoS->SoA token layout
  is not supported as the first fix; scanner and terminal mapping/convert
  attribution dominate this model test-scanner path (not yet production lexer).

**Semantic attribution (model units=8; total parse ns and components):**

| Metric | JS | Python |
|---|---:|---:|
| Recognition reference median ns | 27,657 | 27,141 |
| Recognition kernel H median ns | 23,722 | 21,467 |
| Semantic parse median ns | 1,134,007 | 1,007,233 |
| Semantic/reference ratio | 41.0x | 37.1x |
| Semantic/kernel H ratio | 47.8x | 46.9x |
| Ownership validation ns (separate phase) | 208,834 (~18.4%) | 198,913 (~19.7%) |
| Re-hash all node spans proxy ns | 264,092 (~23.3%) | 195,070 (~19.4%) |
| Clone tree proxy ns | 247,919 (~21.9%) | 236,425 (~23.5%) |

- Semantic parse allocations per parse: JS 17,763 allocs +120 reallocs /
  7,931,800 B allocated / 1,615,968 B retained; Python 16,307 +88 /
  7,739,240 B / 1,557,480 B; recognition reference only 11 +5 / ~1,760 B.
- Ownership validation allocations: JS 4,460 +1,169 reallocs / 480,440 B;
  Python 4,260 +906 / 454,848 B. Tree clone proxy: JS 6,589 allocs /
  848,856 B; Python 5,941 / 817,304 B.
- Structure: JS 4,563 nodes (2,818 production, 1,744 terminal), 4,561 child
  entries, 4,562 field entries, 1,160 trivia entries; Python 4,403 nodes
  (2,666 production, 1,736 terminal), 896 trivia. `SemanticNode` = 168 B;
  3,873/3,418 nodes have heap Vec capacity (children/fields/trivia).
- `content_digest` proxy hashes every final node span: JS 320,228 B =
  **73.6x source bytes** (315,877 B from production/root nodes); Python
  231,464 B = **54.7x source** (227,232 B production/root). Child-scan
  estimates: build does ~22.8k/22.0k child visits (5 passes/child entry),
  validation another ~9.1k/8.8k.
- Semantic stack peak is only 204 B JS / 324 B Python (17/27 frames, ~12 B
  per frame): footprint/layout of the semantic stack itself is not the
  primary problem. Allocation/copying (per-node Vecs, final tree clone),
  repeated per-node full-span digest hashing, child/field/span recomputation,
  and validation ownership allocation/traversal are the measured priorities.
- Semantic spike is experimental and production tree mode is still not
  integrated; conclusions are attribution guidance, not a chosen semantic
  representation or F3 gate closure.

### 2.2.7 Semantic scalability, representation redundancy, GLR/recovery/incremental attribution (2026-12-17)

Probes (measurement only, uncommitted):
- `examples/e1_semantic_scaling.rs` — receipt
  `receipts/scaling-redundancy-20261217/` (CPU6, powersave, load ~1.9;
  median of 3, no counting allocator).
- `examples/e1_glr_recovery_incremental.rs` — receipt
  `receipts/glr-recovery-incremental-20261217/` (CPU6, counting allocator).

#### Scalability: superlinear / quadratic work is real, not just large constants

Log-log slopes over the measured ranges (`slopes` lines in `scaling.txt`):

| Family | hashed_vs_source slope | Interpretation |
|---|---:|---|
| JS model sequential units (1..64) | **1.81** | hashed bytes superlinear; time slope 1.23 overall, local 16→32 2.98x and 32→64 3.19x per 2x source |
| Python model units (1..32) | **1.63** | superlinear; local 16→32 2.78x per 2x source |
| Nested expressions depth 2..256 | **2.07** | quadratic hashing in tree depth; hashed/source 9.0x→386.8x |
| Nested blocks depth 1..128 | **1.83** | superlinear; hashed/source grows ~linearly with depth |
| Long param list 4..256 | **1.78** | superlinear via left-recursive list spans; hashed/source 126.7x at 256 |
| Trivia whitespace 0..256 | **1.00** | linear; hashed/source constant 8.2x after tokens settle |
| Synthetic flat arity 8..512 | **1.00** | linear; one production with 512 children, hashed/source constant 4.0x |
| Synthetic left-recursive list 8..512 | **1.86** | quadratic; hashed/source 259.3x at 512; depth 515; local 256→512 time 3.03x |

Mechanism: every terminal and production node eagerly hashes its entire
`span` in `span_digest` (`content_digest = provenance_digest(source[span])`).
Deep/left-recursive trees have O(n) or O(depth) nodes whose spans sum to
O(n^2) bytes, so eager full-span digest hashing is quadratic in tree depth /
left-recursion. `finalize_tree` clone and per-node Vec construction are linear
in node count; ownership validation adds another O(children) passes but does not
hash source. Sequential repeated statements (the default model corpus) already
get depth-growth via the `statements : statements statement` left-recursive
chain, so even "source size" scaling shows the quadratic digest term at larger
sizes. Trivia density alone does not introduce superlinear work; flat arity
does not either. Deep expressions/blocks and long left-recursive lists do.

#### Information redundancy: 168 B `SemanticNode`

Observed on JS units=8 (4,563 nodes; 4,562 children/fields; 1,160 trivia):

- Layout: **96 B of 168 B (57%)** are four Vec headers (`leading_trivia`,
  `trailing_trivia`, `children`, `fields` at offsets 0/24/48/72); non-Vec
  payload is 72 B. Remaining offsets: entry/exit_state 96/104 (8 B each),
  kind 112 (8), span 120 (8), digest 128 (8), token_range 136 (8),
  content_span 144 (12; `Option<Span>`), id 156 (4), branch_id 160 (4),
  4 B padding. `SemanticField` = 12 B. 3,873 nodes had heap Vec capacity.
- Retained tree estimate **1,615,152 B**: node Vec allocation 1,532,832 B +
  heap children 18,260 + fields 54,780 + trivia 9,280. Node Vec capacity is
  **9,124 for 4,563 nodes → 766,248 B (47.4% of retained)** unused slack: the
  finalize clone has capacity=len 4,562 and then pushing the root doubles it.
  Node Vec *useful* bytes = 766,584 B; Vec headers alone = 438,048 B (27.1%
  of retained). Fields heap = 54,780 B (~3.6× children heap); each
  `SemanticField` stores field_id + child_index + node id (12 B) for 4,562
  field entries, while `children` already stores the same 4,562 node ids.
- Duplication candidates measured (bytes):
  - `id` duplicates Vec index: 18,252 B.
  - `branch_id` repeated on every node, constant within a tree: 18,252 B.
  - fields duplicate child node id: 18,248 B; field child_index: 18,248 B;
    field_id: 18,248 B (field mapping is usually derivable from production
    schema/position, but storing it may be faster; tradeoff not decided).
  - `token_range`/`span` recomputable from children for productions; span and
    token_range stored per node (36.5 KB each); `content_span` (Option<Span>,
    12 B) is generally meaningful only for terminals/errors but stored on all
    nodes; `content_digest` (8 B/node) is eager and currently quadratic to
    compute; entry/exit states (8+8 B/node) needed for reuse descriptors.
  - Token text copies: **0 B** — no `String`/`&str`/text buffer in
    `SemanticNode`; only source spans + digest. Source remains external once.
- Construction-only / not retained in tree: semantic stack frames (peak 17 /
  204 B, ~12 B/frame), `used_productions` BTreeSet (80 entries in work, not
  tree), branch diagnostics; `Branch` orphans/stack; per-production temporary
  `children`/`fields` builders (children moved into node; fields moved but grew
  without reserve); `finalize_tree` deep clone duplicates the whole node graph
  transiently.
- Representation duplication: lossless production `CoreTree` is not integrated
  with this semantic spike yet, so simultaneous SemanticTree+CoreTree retained
  duplication is **not measured / does not exist yet**. It is a hard design
  constraint for F3 production integration: bridging via a second full tree
  would double structure and metadata; need one owner/shared nodes or a
  deliberate projection.

#### Allocation lifetime and locality

- Lifetime classes observed/identified:
  - per-reduction temporary / construction: `children` Vec (moved into node,
    retained), `fields` Vec growth (retained), `leading` Vec for terminal
    trivia, stack frames (transient), `used_productions` BTreeSet inserts
    (transient per branch), BTreeSet arena; errors/orphans; finalize clone
    double-holds branch nodes + tree nodes (~22–24% parse time proxy).
  - retained with tree: node Vec payload (with 47.4% slack), children/fields/
    trivia Vec buffers, root; source external; diagnostics not retained.
  - truly tree-necessary: kind/production, children ids, source span/token
    range (or derivable), field mapping (or compact form), trivia ownership,
    reuse evidence (entry/exit/content digest) — each needs a storage decision.
- Transient churn is large even though semantic stack is tiny:
  JS parse allocates 17,763 allocs +120 reallocs / 7.93 MB and retains 1.62 MB;
  destruction of one tree costs ~64 µs median (~5% of parse). Node Vec capacity
  slack and finalize clone are concrete capacity-lifetime waste.
- Locality: node Vec is contiguous, but every node chases up to four separate
  heap Vecs (children/fields/leading/trailing); 168 B nodes span ~3 cache lines
  (headers 0..95 are four pointers). This is a pointer-chasing/header-heavy
  layout, not a dense payload; arena/pool/inline-small-Vec or flattened child
  storage are candidates to evaluate, contingent on consumer traversal and
  incremental reuse needs. No single layout decision is made here.

#### GLR branch amplification

Probe `e1_glr_recovery_incremental` (CPU6, exact counting allocator):

| Case exprs | Trees accepted | work.nodes_created reported | final nonroot nodes | allocs / bytes | time µs | retained B |
|---|---:|---:|---:|---:|---:|---:|
| unambiguous 3 | 1 | 8 | 8 | 30 / 11,976 | 1.8 | 2,968 |
| ambiguous 3 | 2 | 15 | 20 | 73 / 25,148 | 7.5 | 7,288 |
| unambiguous 5 | 1 | 14 | 14 | 44 / 21,360 | 2.7 | 5,080 |
| ambiguous 5 | 14 | 109 | 252 | 773 / 328,804 | 65.3 | 90,104 |
| ambiguous cap=2 | 0 (ResourceExceeded) | 17 | 0 | 82 / 31,960 | 6.9 | 0 |
| ambiguous cap=4 | 0 (ResourceExceeded) | 19 | 0 | 106 / 42,740 | 7.1 | 0 |

- Ambiguity genuinely multiplies accepted parse trees (Catalan 2/5/14 for
  3/4/5 operands), so some growth is inherent to dense ambiguity. Beyond that,
  `CONFLICT_ACTION_CODE` does `branch.clone()` for each action, deep-copying
  the entire `Branch` including all prefix `SemanticNode`s and their Vecs, then
  loops over all child nodes to rewrite `branch_id`. This is branch
  representation amplification: full prefix cloning per fork, O(prefix nodes)
  branch-id rewrite, per-branch BTreeSet/Vec allocations.
- `work.nodes_created` only increments on `push_node`; nodes copied by
  `branch.clone()` are not counted. That is why reported nodes (109) is less
  than final nonroot nodes (252) for ambiguous 5; the accounting gap hides
  cloned-prefix work (`reported_minus_final = -143`). Capped aborts show wasted
  work: 17–19 constructed nodes and 32–43 KB allocated with zero final trees;
  allocations return/reclaim on drop (retained ~0) but work and churn are spent.
- Distinguishing real ambiguity from representation cost requires direct
  branch-clone instrumentation next (count cloned prefix nodes/Vec bytes and
  branch_id rewrite work); this probe already shows the current `work` counters
  under-report it.

#### Recovery amplification

- Synthetic grammar (valid vs one bad token in s=4/16/64 statements):
  one error gives skipped_tokens=1, skipped_bytes=1, recovery_attempts=2,
  diagnostics=2, error_nodes=1, and slightly *fewer* nodes (17 vs 19; 65 vs
  67; 257 vs 259) and allocations/time comparable to valid (s=64: 905 allocs/
  375 KB vs 910/463 KB; ~45 µs vs ~49 µs). Error position (first/mid/last) did
  not change these counts. All-16-errors case: skipped 16 tokens/bytes,
  attempts 32, diagnostics 32, error nodes 16, nodes 35, still linear/no blowup.
- Model malformed corpora (JS/Python units=4, 1 error each): recovery attempts
  1–4, skipped tokens 0–3, diagnostics 1–3, error nodes 0–3, nodes 25–69,
  parse 6–17 µs versus valid model parse ~600–755 µs for 2,203–2,283 nodes.
  No disproportionate work found for these single/small errors; recovery is
  not currently a demonstrated bottleneck. Direct counters for stack rescans
  / discarded subtree rebuilds are not yet instrumented (next hidden-work item).

#### Incremental amplification (baseline gap)

- Semantic spike has **no incremental execution engine**; only reuse
  descriptors exist. One equal-length token edit in JS units=8:
  bytes_lexed=4,352, bytes_reparsed=4,352, tokens=1,744 both, hashed bytes
  before/after = **320,228 both** (full rehash), nodes_before/after=4,563,
  `reused_subtrees=0`, edit parse ~1.27 ms with 17,763 allocs / 7.93 MB;
  old tree retained 1,615,152 B + new tree 1,532,832 B while both live.
- Five edit cycles while keeping previous snapshot: every cycle repeats
  17,763 allocs / 7.93 MB; dual-snapshot live bytes ~3.37 MB (two trees +
  tokens/source) vs final single tree ~1.53 MB capacity. No ownership rebuild
  or metadata reuse path exists yet; an incremental representation must avoid
  full-tree metadata/ownership rebuilds and retain/reclaim snapshots via
  structural sharing rather than full copies.

#### Hidden computation / instrumentation gaps (next direct-counter work)

Current probes measure externally visible allocations/bytes/times and
node/container structure. Not yet directly counted inside semantic execution:
- bounds checks / repeated child ID validation (`branch.nodes[child as usize]`
  per child in fields loop, span start/end min/max, token_range start/end;
  ~5 child passes/production; validation adds ~2 more passes/child);
- repeated production/schema/field lookup (`spec.field_for` per child entry);
- temporary collection construction (`fields` no reserve, BTreeSet inserts);
- destructor/deallocation cost per container/tree (only total drop ~64 µs
  median captured);
- representation transitions/exact clone-copy counts (proxy clone measured,
  branch clone not yet counted);
- repeated validation boundaries (lossless ownership validation ~0.45–0.48 MB
  allocations and ~4.3–4.5k allocs per call, plus child scan passes).
Direct profile counters gated inside semantic execution (bounds/ID checks,
field/schema lookups, branch clone prefix copies) are still pending; the
recognition kernel PMU counters were collected separately below.

#### Recognition kernel H hardware counters (2026-12-17)

Extended `examples/e1_profile_probe.rs` with `--engine kernel` (kernel H:
predecode + constant_goto + cached_top), same two-stage PMU wrapper/scope as
previous runtime receipts (tools/perf_exec.c compiled to `/tmp/perf_exec_perf`,
inherit=0, running==enabled), CPU6, powersave, load 2.72–2.79, 256 units,
100 timed parses. Receipt: `receipts/kernel-hw-counters-20261217/`
(`counters.txt`, `runtime_compare.txt`).

| Per parse | JS runtime | JS kernel H | Python runtime | Python kernel H |
|---|---:|---:|---:|---:|
| Wall time | 0.722 ms | **0.583 ms (-19.2%)** | 0.698 ms | **0.530 ms (-24.1%)** |
| Cycles | 3,317,412 | **2,553,564 (-23.0%)** | 3,219,651 | **2,363,756 (-26.6%)** |
| Instructions | 9,196,334 | 9,143,628 (-0.6%) | 8,963,582 | 8,700,807 (-2.9%) |
| Branch instructions | 1,997,030 | 1,852,143 (-7.3%) | 1,940,057 | 1,739,641 (-10.3%) |
| Branch misses | ~31.3 | ~34.5 | ~30.8 | ~27.6 |
| Cache references | 996.1 | 762.7 (-23.4%) | 628.8 | 1,118.5 (+77.9%) |
| Cache misses | 129.5 | **202.4 (+56.3%)** | 100.7 | **150.3 (+49.3%)** |

- Kernel H cuts cycles/wall by ~23–27% while executing almost the same number
  of instructions on JS (~0.6% fewer), indicating reduced dependent/load
  latency via predecode/constant-goto/cached-top rather than fewer operations.
- Branch misses are extremely small (~30 per ~1.8–2.0M branch instructions);
  branch misprediction is not the bottleneck for this table interpreter/kernel.
- Cache misses increased ~50% on both languages (predecoded table is 2× action
  bytes and cached-top/goto changes access patterns), but absolute misses per
  parse remain low (~150–202) relative to ~2.5M cycles / ~1.8M branches; this
  is a footprint tradeoff to watch as tables scale, not evidence of cache-bound
  execution on these small model tables.
- Exactness: kernel H outcome was checked equal to runtime on the warmup parse
  (status/steps/shifts/reductions/used_productions/peak stack) before timing.

### 2.2.8 Direct semantic instrumentation and CoreTree feasibility prototype (2026-12-17)

Per the adjusted order, this checkpoint only added direct stage-1
instrumentation and an early stage-3 feasibility fixture. It did **not**
optimize SemanticNode layout, digest algorithm, finalize clone or capacity slack.

#### Direct instrumentation counters (JS/Python units=8)

Receipt `receipts/attribution-20261217/profile_counters.txt` (CPU6, load
~10.99, counting allocator):

| Counter | JS | Python |
|---|---:|---:|
| content_digest calls | 4,563 | 4,403 |
| content_digest bytes hashed | 320,228 | 231,464 |
| child_scan_visits | 22,805 | 22,005 |
| field_lookup_calls | 4,561 | 4,401 |
| node_index_accesses | 18,244 | 17,604 |
| used_production_inserts | 2,818 | 2,666 |
| validation owner entries | 4,563 | 4,403 |
| validation child visits | 9,122 | 8,802 |
| validation field checks | 4,562 | 4,402 |
| validation trivia clones | 1,744 | 1,736 |
| validation leaf-fold entries | 2,903 | 2,632 |

These confirm the prior proxy attribution exactly: digest hashes every node
span (320,228 B = 73.6x source JS; 231,464 B = 54.7x Python), construction does
5 child scans per child entry, and validation does 2 more child scans plus
per-leaf trivia clones and per-node BTreeSet field checks. Normal
`parse_semantic` compiles these counters out via `const PROFILE`.

GLR direct counters (`profile_branch_clone.txt`): ambiguous 5 operands did
26 branch clones copying 286 nodes, 184 child/field entries and rewriting
branch_id on 286 nodes, while `work.nodes_created` reported only 109 vs 252
final nonroot nodes; capped branches (cap=2/4) cloned 44/62 prefix nodes and
finished with zero trees. This confirms clone prefix work was hidden from the
work counter and is a branch-representation amplification, separate from real
Catalan tree multiplicity. Recovery counters were already linear in the
previous receipt (no new amplification signal).

#### Minimal GrammarSchemaBinding

`src/engine/grammar/semantics/coretree_binding.rs` defines the minimal bridge
(not a grammar IR/compiler):
- Terminal: `TerminalId -> TokenKindId + TokenFlags`; validates declared token
  kinds and trivia-flag agreement.
- Production: `Transparent` (RHS len 1, forwards semantic value, creates no
  GreenNode) or `Node { kind, fields }` with RHS-length field position mapping;
  start production must create schema root kind.
- Recovery: error node/token kinds + flags (ERROR/MISSING) mapping.
- Compatibility: grammar/table provenance (name/version/digest), grammar
  schema version, node/frontend versions, terminal/production counts, declared
  kinds/fields, root binding.
This directly enforces "not every reduction creates a GreenNode" and separates
semantic mapping from grammar.

#### Direct CoreTree feasibility fixture

Receipt `receipts/coretree-feasibility-20261217/`. Host load was very high
(17.7–20.7, powersave, CPU6), so timings are noisy/illustrative only;
structural checks are exact.

- Tiny fixture grammar: `root : expr; expr : expr PLUS atom | atom; atom :
  NUMBER | LPAREN expr RPAREN;` with transparent `expr : atom`, Node bindings
  for root/binary/number/group, custom token kinds >=16, minimal LanguageSpec.
- Recognition parity: direct constructor steps=9, shifts=3, reductions=5
  equal `parse_lr`; transparent reductions=1; tree nodes=4, tokens=3 (no
  wrapper node for transparent reduction).
- Production contract parity: direct tree signature equals the EventBuffer
  oracle signature (hardcoded StartNode/Token/FinishNode stream) for same
  fields/flags/spans; `validate_schema` and `validate_lossless` both pass.
- Direct construction costs (tiny tree, counting allocator; expanded fixture
  now carries pending trivia bookkeeping): 22 alloc calls + 3 reallocs /
  1,414 B allocated, retained_live 288 B, `retained_bytes=224`, `GreenNode` =
  32 B, `GreenNode::new` scans children to compute token_count. (Initial
  pre-trivia fixture was 19 calls / 1,078 B.)
- Walk absolute offsets: noisy ~128–318 ns median for 4 nodes/3 tokens across
  runs (width-based representation; walk allocates stack Vec). Arc clone
  ~22–39 ns vs deep `GreenNode` copy ~38–78 ns; shared left subtree ptr-equal
  true. The root-wrapped shared splice tree has retained_bytes=224 same as
  full tree for the single tree; sharing benefit is visible in branch-fork
  allocation below and in union retention when old snapshot is kept.
- Scaling compare on same tiny grammar (counting allocator; noisy):

| Terms | Source B | Direct nodes | Direct retained B | Semantic nodes | Semantic retained B | Digest bytes | Child scans |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 15 | 16 | 992 | 33 | 11,312 | 117 | 155 |
| 64 | 127 | 128 | 8,160 | 257 | 90,160 | 4,541 | 1,275 |
| 256 | 511 | 512 | 32,736 | 1,025 | 360,496 | 67,325 | 5,115 |

Direct CoreTree retained ~11x less than the SemanticTree spike at 256 terms
on this fixture (allocation/copying avoided by Arc/edge fields/transparent
mapping), while semantic eager digest still grows superlinearly (67,325 B =
132x source). Timing (direct 118 µs vs semantic 436 µs at 256 terms) is only
directional under host load ~20.

#### What is still missing / parity categories for next stage

- Parity split: recognition oracle = generated executor (matches in fixture);
  production contract oracle = EventBuffer path (matches hardcoded fixture
  event stream); semantic spike oracle is not forced to equal production tree
  shape where grammar alias/transparent mapping differs.
- Direct fixture has **not** implemented trivia hoisting routing parity with
  EventBuffer; pending trivia queue entries=0 and pending child Vec per node is
  one per reducing node (moved into Box<[GreenChild]>). This is the next
  feasibility check.
- GLR branch-local stack/reduction-value sharing, recovery error/missing node
  construction, external reuse descriptor collection/validation, and actual
  incremental splice protocol are not yet integrated in the direct fixture;
  only Arc clone/ptr sharing cost was measured.
- CoreTree own costs still need larger/real schema measurements: Arc/Box
  allocation per node, refcount changes on GLR fork/merge/discard, absolute
  offset walks for consumers/reuse, pending trivia/children buffers. No general
  new detection loop is opened; these are explicit feasibility metrics.

#### Expanded CoreTree feasibility checks (2026-12-17 later)

Receipt updated: `receipts/coretree-feasibility-20261217/feasibility.txt`
(host load ~3.5–3.8, CPU6, powersave; structural assertions exact,
timings still noisy/illustrative; shared fixture split to
`examples/coretree_support/fixture.rs`, probe `examples/e1_coretree_feasibility.rs`).

- **Trivia hoisting parity:** source `"  1 + 2  "` (7 tokens incl. 3 WS
  trivia groups, 4 nodes): direct bottom-up tree signature equals the
  EventBuffer oracle signature; leading trivia routed to root, inter-token WS
  routed inside binary, trailing WS at root end; schema/lossless valid.
- **Recovery artifact:** binding error/missing mapping builds a schema/lossless
  valid error tree (`error_node_kind=2`, `error_token_kind=17`, ERROR flags,
  missing flags MISSING) on source `"@"`.
- **Incremental splice minimal:** edit `"1+2"` → `"1+3"` reuses old left
  `Arc<GreenNode>` (ptr-equal) with external leaf evidence (`kind=4`,
  `width=1`, `token_count=1`, token kind/width/flags) checked outside the tree;
  reconstructed root+binary+new number = 2 rebuilt nodes; old tree remains valid
  for validation. CoreTree itself stores no digest/entry-exit state, matching
  the external reuse-descriptor design.
- **GLR-style branch fork cost:** 32-entry branch stack of `Arc<GreenNode>`
  cloned in 1 alloc / 256 B with ptr equality vs deep `GreenNode` clone 33
  allocs / 2,560 B (node headers + child Box slices; descendants still Arc
  shared). This measures that Arc sharing solves completed-subtree copying but
  branch stack/pending children still need a branch-local scaffold; full GLR
  branch engine is not yet implemented in the direct fixture.
- **Pending trivia/children:** direct builder uses one pending `Vec<GreenChild>`
  per reducing node (moved into `Box<[GreenChild]>`); trivia fixture carried
  pending trivia events through leading/trailing routing. Full incremental
  reuse descriptor collection protocol and real generated JS/Python schemas
  remain pending the next stage.


### 2026-12-17 follow-up — logical handoff and direct CoreTree attribution

- **F2 handoff contract:** added a qualification-only optimized kernel pause at
  requested logical action boundaries and resumed the reference executor from
  the complete `LogicalParseState`, without replay. Complete outcomes match for
  0/1/2/7/17-action handoffs across all A–H variants and standard cases. The
  normal kernel keeps this path const-disabled. Malformed-table fallback is
  still preflight from the initial state; no automatic runtime deopt trigger
  exists. This correctness probe is not a speedup.
- **Matched procedural baseline:** the latest recorded comparison remains
  `e1-f2-opt-20261217/` (JS 0.318×, Python 0.252×), below the unchanged 0.5×
  threshold. No new matched run was made because this checkpoint changes no
  normal kernel work. Unit/step reductions remain unverified until a candidate
  changes the physical execution path and is profiled/recompared.
- **F3 direct profile:** `CoreTreeConstructionProfile` now exposes direct
  generated-parser counters for reductions/materialized nodes, EventBuffer
  count/reuse/capacity, event count, node/token/field/trivia routing, stack
  peaks and GLR branch clone amplification. Tests cover real JS lexer input and
  actual ambiguity. Deterministic receipt `coretree-direct-profile-20261217/`
  records 45 reductions/nodes/buffers, 44 buffer reuses, 181 events, 10,048 B
  summed/256 B peak event capacity, 44 node/field edges, 27 token edges, 48
  leading/1 trailing trivia items, and 13/12 state/value stack peaks for the
  94-byte source. The ambiguous input records 2 clones (8 state, 6 value, 4
  trivia slots). These are work counters only. The ignored allocator/timing
  harness is prepared, but no CoreTree-specific timing/allocation/scaling
  receipt was collected under current host pressure. SemanticTree results are
  not evidence for CoreTree cost.
- **Still open:** production recovery parity; generated LR state reuse within
  changed items; projection/included-ranges; direct construction/validation
  timing and allocation; scaling qualification; and matched Tree-sitter /
  procedural comparison. No gate or backend default changed.

### 2.2.9 F2 unary-reduction closure candidate and F3 direct CoreTree costs (2026-12-17)

An opt-in candidate, `KernelTables::build_with_unary_reduction_closures`, was
implemented after the existing residual-work evidence identified dependent
action lookups across repeated unary reductions. It interns sequences of
`(production, constant-goto)` pairs and overlays only sequence-start cells in
the current predecoded table. It does not add a dense table or change logical
LR accounting. Exact differential outcomes passed across standard valid,
recovery, ambiguity, malformed and resource-limit fixtures for all A–H runtime
toggles. Handoff at 0/1/2/7/17 logical actions also remains exact when the
requested boundary falls inside a closure.

The one matched run in
`receipts/f2-unary-closure-matched-20261217/` uses identical corpus hashes and
table digests for reference LR, Kernel H, closure H, and procedural backends:

| Language | Reference LR p50 | Kernel H p50 | Closure H p50 | Procedural p50 | Proc/LR | Proc/closure |
|---|---:|---:|---:|---:|---:|---:|
| JS | 711,346 ns | 599,079 ns | 526,436 ns | 167,986 ns | 0.236x | 0.319x |
| Python | 708,186 ns | 554,683 ns | 537,076 ns | 132,973 ns | 0.188x | 0.248x |

Within this single run, closure H was 12.1% faster than Kernel H for JS and
3.2% for Python. Closure metadata reserved 384 B/table (9/16 unique chains,
18/32 stored steps); logical `steps`, shifts, reductions and parse allocation
counters are unchanged; dependent action fetches are bypassed within stored
chains, but total physical instruction savings were not counted. The gate
remains 0.5x and is not met. Governor was
`powersave`; do not freeze or promote this candidate from one run. The earlier
.318x/.252x baseline is retained as historical; the host snapshot for that
receipt shows a linker at 100% CPU, so it is not a controlled trend against
this run.

The prepared F3 direct CoreTree harness ran once from release across 3/8/32/128
JS operands. At 128 operands it reported 257 nodes, 510 tree tokens, 20,480 B
retained estimate, 151,182 allocated bytes, 60,606 B allocator peak-extra,
1,415 allocs/281 reallocs, and 80,425 ns. Production JS schema, lossless and
exact walk-signature parity passed. These are direct-builder measurements, not
full frontend-driver qualification; one timing sample/size under `powersave` is
exploratory. See `receipts/coretree-direct-construction-20261217/`.

A selected malformed JS semicolon-sync case now matches generated and
procedural `Recovered` status and diagnostic exactly (`UnexpectedToken`, span
13..14); parser continues to the following declaration. Broader recovery/error
node parity, generated-state reuse inside changed items, projection and
included-ranges, scaling/retained-history qualification, and matched
Tree-sitter comparison remain open. No representation or frontend default
changed.


### Representation continuation addendum (2026-12-18)

Exploratory/implementation evidence is recorded in
`receipts/representations-20261218/`; host was shared with concurrent agents
(load varied ~1-6), so timings are directional and not a qualification window.

- Generated CoreTree measurement harness (`core_grammar_coretree_measurement`,
  release, one run at load ~1.1): 16,179 ns/parse, 6,784 allocations and
  1,342,816 allocated bytes over 64 runs of the 277-byte stress source; prior
  receipt `coretree-stage6-measurement-20261217` recorded 145,543 ns/parse,
  33,024 allocations and 2,621,792 bytes. Host/governor and in-flight direct
  construction changes differ; not a controlled A/B gate.
- Real-JS 4-line direct construction profile: 9,632 ns/parse, 79 alloc calls,
  15 realloc calls, 9,485 allocated bytes per parse, 3,320 B retained tree;
  lossless/schema/recovery tests pass.
- Historical checkpoint: the cached-terminal + carried-action + const-goto-inline
  candidate passed kernel/optimization and semantic correctness suites, while
  F2 timing had not yet been reconciled. The final pinned and normal-scheduling
  distributions are recorded in the 2026-12-18 closeout and pass the declared
  threshold. Logical steps/counters are unchanged.
- Checkpoint v2 (standalone API): exact evidence 3,347 B for 332 prefix tokens
  (vs 12,040 B), shared 3,492 B for 3 checkpoints, resumed tree/diagnostics/
  budget equal fresh parse; details in Stage 6 doc.

### Fused 64-bit compact execution representation (2026-12-18)

Artifacts: `src/engine/grammar/runtime/compact_fused.rs` plus
`compact_fused/{tables,kernel}.rs` (grammar-dev candidate),
`tests/core_grammar_fused.rs`, and
`receipts/fused-compact-20261218/` (host snapshots, raw probe/profile outputs,
commands, SHA256SUMS).

Representation and information flow:

- Every action cell is 64 bits. Direct cells keep the 32-bit compact layout
  (kind/rhs/lhs-or-target/production) and additionally resolve per-state `rho=0`
  reductions to their inline constant target at build time (the GOTO parent is
  the current state itself). Fused cells inline complete constant-GOTO chains
  and their final action: unary chains k<=4 plus final shift/dynamic reduction,
  one general const reduction (including rho=0 / rho>=2) plus final action, and
  one general prefix const reduction + unary chain k<=2 + final action. Final
  stack effects, used productions, exact logical action cost
  (step/reduction/shift), pre-shift state and final target are all encoded in
  the cell, so no second recipe-table load is needed and intermediate cell-load
  latency disappears from the loop-carried chain.
- A synthetic error row replaces the per-GOTO sentinel branch; missing GOTO
  cells return `None` on the next dispatch. The terminal and next cell are
  fetched as early as possible before bookkeeping to overlap load latency with
  stack/used/counter work. Step budget uses a remaining-actions counter and
  derives `steps = shifts + reductions + accept`; fused cells check their full
  logical cost before execution. Peak stack tracking is deferred to a single
  accept-time `peak <= stack_limit` check; all stack indexing remains masked and
  memory-safe.
- Exactness boundary: error, conflict, underflow, missing GOTO, unsupported
  shape, or any budget/peak limit boundary returns `None` and replays the
  authoritative `parse_stateful_reference` from the start. Wide tables
  (>255 productions) disable fusion and use direct 12-bit cells up to the
  4096-id bound, rather than falling back per action. A rejected recipe-table
  candidate (second-level macro table) was removed after measuring worse cycles
  and instructions than compact/fused.

Exactness tests: `cargo test --features grammar-dev --test core_grammar_fused
-- --test-threads=1` passes 4 tests after the 2026-12-18 integrated-validation
follow-up. Coverage includes standard valid/malformed/limits/ambiguity/GLR
fixtures, canonical LR(1) and LALR(1) model tables, 160/300-rule deep-chain
stress (300 rules exercises >255-production direct mode), and synthetic
highest-production reductions at counts 255/256 and 4095/4096/4097. The boundary
case exercises the highest production ID in each table, confirms 4095/4096
production counts are supported and 4097 is rejected by the optimized table,
and verifies all outcomes and used-production sets against reference. It
qualifies encoding/fallback boundaries, not construction or performance of
large real grammars.
Compact/handoff exactness suites continue to pass.

Profiling (128 units, iters=10, CPU 6 pinned, `perf_exec --two-stage`,
`receipts/fused-compact-20261218/profile_*.txt`; host loadavg 2.19,
powersave governor, one window):

| Engine | JS ns/parse | JS cycles | JS branches | Python ns/parse | Python cycles | Python branches |
|---|---:|---:|---:|---:|---:|---:|
| Compact u32 | 205,799 | 935,207 | 457,632 | 184,328 | 858,624 | 428,592 |
| Fused u64 | 174,106 | 788,791 | 305,792 | 138,469 | 627,364 | 271,554 |

Fused is 1.18x faster JS / 1.33x faster Python than compact u32 in elapsed
time, with -15.7%/-26.9% cycles and -33%/-37% branch instructions; JS
instructions rise slightly because 64-bit decode remains, so the gain is
latency/dispatch overlap, not fewer instructions.

F2 gate probe (`e1_gate2_probe --mode parse --algo lalr1 --units 256
--repeats 11`, CPU 6 and 14, same receipt; p50 ns):

| Core | Case | Compact | Fused | Procedural | proc/fused | F2 >=0.5x |
|---|---|---:|---:|---:|---:|---|
| 6 | JS | 401,523 | 332,254 | 207,840 | 0.626x | PASS in run |
| 6 | Python | 355,212 | 254,846 | 144,429 | 0.567x | PASS in run |
| 14 | JS | 633,222 | 529,351 | 345,095 | 0.652x | PASS in run |
| 14 | Python | 600,465 | 411,750 | 259,793 | 0.631x | PASS in run |

`valid.fused_status=complete` and used-production counts equal reference in all
runs; table build 142-182 us (<2.0 s) and existing compact/codegen sizes remain
within rules (JS `table.compact_bytes` 15,856 B / 0.375 dense; Python 13,856 B
/ 0.352 dense). The derived fused runtime table is 74,752 B JS / 69,632 B
Python (2x compact u32); a 48-column stride fits <64 KiB at ~8-10% cycle cost
and was deferred. This is one shared-host window (single-run uncertainty), not
a stable multi-host gate release: it establishes that the runtime representation
reaches the F2 0.5x throughput sub-rule on both available core classes without
direct codegen, unlike direct codegen's CPU-14 failure. Canonical LR(1) timing,
F3 integration, session/frontend wiring, and memory/lifecycle qualification
remain open; representation is not frozen and default backend selection is
unchanged.

### Historical F3 integrated-runtime boundary assessment (2026-12-18, before implementation)

At this checkpoint, the fused candidate was not considered integrable by swapping
its runtime call into `parse_prepared_entry`: `parse_lr_fused` accepts runtime tokens and returns an
`LrOutcome`, but does not return the reduction sequence, semantic values, or a
resumable logical parser state required by CoreTree. On unsupported action/limit
conditions its current wrapper replays the reference executor from the beginning.
Using that outcome and then reconstructing CoreTree would duplicate parsing and
would not preserve checkpoint state or exact semantic accounting. At that time,
no code path was added; the required semantic-aware execution interface is now
implemented in the later F3 section below.

Read-only implementation assessment and validation outputs are preserved in
`receipts/integrated-completion-validation-20261218/`; CoreTree frontend and
fused differential suites passed, but this is not F3 integration qualification.

### Stage 6 production-slice qualification (2026-12-18)

Scope: bounded production-schema `js_subset` generated frontend
(`javascript-generated`), opt-in; default `javascript` remains procedural. Full
report and contract coverage: `docs/CORETREE-JS-STAGE6-20261217.md`.

Commands/receipt: `.cache/code-parser-20261215/phase12-20261217/receipts/stage6-qualification-20261218/`
(`command.txt`, `run.txt`, `tests.txt`, `check.txt`, `accounting.txt`, `build.log`, `README.md`).

- Targeted serial test suites: **33 passed / 0 failed** — Stage 6 qualification
  (7), Stage 6 checkpoint (3), session checkpoint (3), CoreTree frontend (6),
  CoreTree stress (8), fused kernel (3), compact kernel (3).
- Matched corpus (5,047 B / 24 units), release, `taskset -c 6`, 30 iterations,
  median of 5 repeats; single shared-host window with loadavg ~1.6–1.8,
  powersave governor, host snapshots in `run.txt`. Host state is not controlled
  and this is not a stable gate release.
  - procedural JS full: 305,447 ns/parse (retained tree 133,896 B);
  - generated production-schema full: 807,234 ns/parse (122,488 B; 5,540 steps /
    2,130 nodes);
  - generated outline projection: 680,198 ns/parse (105,016 B; 4,220 steps /
    1,674 nodes);
  - Tree-sitter CLI 0.26.9 + `tree-sitter-javascript` 0.25.0 shared library,
    `-t` internal parse time: 0.76 ms/parse (process startup excluded).
- Runtime path note: for the measurements in this section, generated production
  paths executed the semantic CoreTree reference runtime (`parse_bound_entry*`),
  not the compact/fused kernel; the 2.64x gap to procedural is therefore not a
  fused-kernel result.
- Incremental 853 B module / 40-statement function item (24 alternating edits near
  tail): procedural 16,346 ns/edit; generated 58,983 ns/edit (cross-backend wall
  comparison, not checkpoint speedup). Fresh baselines: full module 813 actions,
  changed function item 797 actions. Per edit: 1 checkpoint resume, 101
  post-resume suffix actions, 261 mapped prefix tokens / 483 raw tokens / 739
  source bytes reused. `resumed_actions` is legacy naming for executed suffix
  work (2,424 total = 24×101), not avoided prefix work; `fresh_actions=813` is only
  the initial fresh open. Action avoidance is 696/797 = 87.3% of changed-item
  baseline (712/813 = 87.6% vs full-module fresh). Fresh parse equality and
  bounded retention asserted (see `accounting.txt`).
- Structural scaling generated full, 8 / 32 / 128 units: source 1,649 / 6,759 /
  27,667 B; retained tree 41,464 / 163,000 / 649,144 B; steps 1,876 / 7,372 /
  29,356; nodes 722 / 2,834 / 11,282.
- Projection selectivity: only LR work is constant across 1-statement vs
  80-statement cut bodies (33 steps / 15 nodes / 20 parser-budget tokens), while
  full steps grow 42→1,562. Lexer still scans the whole source (raw tokens
  25→1,065, syntax 15→575, `bytes_lexed` 39→1,459), cut discovery scans all syntax
  tokens, and opaque reconstruction materializes 8→1,048 token leaves. End-to-end
  timing scales (shared-host exploratory ~9.96µs→32.2µs) even though LR actions
  are constant; cut regions remain explicit `OPAQUE_REGION` spans with original
  token leaves and lossless/schema parity (see `accounting.txt`).
- Included ranges: `PhysicalSource` yields `ExcludedGap` opaque tokens and
  full-source losslessness; `SelectedRanges` yields caller-visible `source_map`
  segments with no opaque gaps.

Residual boundaries: production-schema `js_subset` slice rather than full
ECMAScript/ASI; structural delimiter malformations have bounded lossless
recovery and explicit diagnostics but not byte-for-byte procedural diagnostic
parity outside the qualified corpus; generated full throughput is ~2.6x slower
than procedural on this corpus and no default switch/representation freeze is
implied. F2/fused runtime optimization remains a separate track.

### Integrated completion validation replay (2026-12-18)

- Added the fused production-count capacity differential test described above.
  Fused suite: 4 passed. Other targeted serial suites: CoreTree frontend (6),
  Stage 6 checkpoint (3), cross-language stress (2), session checkpoint (3),
  incremental lexer (5), and Stage 6 qualification (7); 30 total targeted test
  cases across the listed suites (the fused suite was rerun after the test add).
- `CARGO_BUILD_JOBS=2 tools/check.sh` completed successfully: formatting,
  architecture rules, default/analysis/grammar-dev Clippy and test suites,
  grammar qualification, and package hygiene all passed. The optional Python AST
  declaration oracle also passed 1/1 when explicitly enabled; the Python stdlib
  oracle remains ignored/not run (large corpus). Raw logs and exact commands are
  in `receipts/integrated-completion-validation-20261218/`.
- At this validation checkpoint, no performance/PMU measurement was run: the
  shared host had swap in use and the root filesystem was 96% full. This historical
  record preceded the F3 semantic integration below; it did not close stable
  multi-host F2 qualification or provide integrated timing.


### F3 semantic CoreTree integration (2026-12-18)

- Added a semantic decoder for compact/fused cells: direct cells return one
  scalar operation; fused cells return a fixed-capacity program. `coretree_parser`
  consumes each operation using the existing `reduce_branch` semantic construction,
  including proven constant-GOTO targets. Recognition-only execution keeps its
  separate `FusedTables` without retained semantic metadata. No event list,
  second semantic parser, or prefix replay was introduced.
- The cached `javascript-generated` artifacts now carry `FusedSemanticTables`. Stateless
  full parses, selective projection, profiled parsing, fresh checkpoint capture,
  and trusted checkpoint suffix resume all use the same semantic executor.
  Conflicts/errors/unsupported cells reach the reference action path before any
  fused operation is executed. GLR-forked branches stay on dynamic reference
  GOTO because conflict reductions are outside constant-target proofs. Pending
  operations remain branch-local and checkpoints are only accepted at completed
  shift boundaries.
- `CoreTreeConstructionProfile` reports logical actions, physical dispatches,
  fused batches/actions, and used production IDs. Differential tests require
  exact tree, diagnostic/status, production-set and budget-counter parity while
  showing fewer physical dispatches on the generated JS corpus; resource limits
  inside fused sequences and malformed recovery are also exercised. The generated
  session checkpoint, Stage 6 qualification, and CoreTree frontend suites pass.
- Final `tools/check.sh` passed formatting, architecture rules, default/analysis/
  grammar-dev Clippy and tests, grammar-dev qualification, and package hygiene;
  targeted CoreTree frontend (9), session checkpoint (3), Stage 6, and fused
  recognition (4) suites also passed. Logs and checksums are in
  `receipts/integrated-completion-validation-20261218/f3-semantic-integration-20261218/`.
  The initial integration check itself made no timing/PMU claim. This interim
  note predates the final integrated receipts and is superseded by the closeout
  below; production default remains unchanged.


### F3 integrated workload attribution (2026-12-18)

The ignored manual test `tests/core_grammar_f3_integrated_measurement.rs`
separates three contracts on one 95-byte JavaScript source and 64 parses/arm:

- **Recognition only** (already mapped non-trivia token stream): fused was
  0.905–1.059 us/parse versus reference 1.074–1.360 us/parse across three
  short release processes. Both produced identical LR outcomes; allocation was 584 B
  fused versus 712 B reference per parse.
- **Semantic CoreTree construction** (same table, binding, source, mapped
  tokens and limits): fused was 8.520–13.829 us/parse versus reference
  7.490–10.720 us/parse (5–29% slower). The fused profile recorded 73 logical
  actions, 52 physical dispatches, 15 fused batches and 36 fused actions; used
  productions,
  tree, status, diagnostics and budget counters matched. Allocations were
  8,365 B fused and 8,380 B reference per parse; retained tree estimate was
  2,168 B. This does not show a semantic throughput win.
- **Full lossless frontend result** (generated versus procedural, including
  lexing/mapping/tree stitching): generated was 14.984–20.556 us/parse versus
  procedural 5.694–8.320 us/parse (2.47–2.63x slower). Status, diagnostics,
  lossless source reconstruction, schema validation and top-item kind/widths
  matched. Generated
  retained tree estimate was 1,672 B versus 1,848 B procedural; allocated bytes
  were 18,177 versus 7,609 per parse.

This is a bounded attribution experiment, not a gate: it covers one small input,
three short processes on one shared host and no PMU counters or size scaling. It
supports keeping `javascript-generated` opt-in; it does not justify another
optimization campaign by itself. Raw commands, host snapshots, both run logs
and `/usr/bin/time -v` outputs are in
`receipts/f3-integrated-workloads-20261218/`. The matching release run passed
(1/1); `tools/check.sh` also passed, with its deliberate ignored measurement
tests not executed there.

### F2 canonical/stress table build and footprint (2026-12-18)

Three fresh processes per condition, pinned to CPU 6, each warmed once and then
timed one canonical LR(1) JS/Python table build, fused table build and semantic
metadata build; LALR 160/300-production chains cover stress-table construction.
Canonical medians: JS 359.4 ms / 620.2 us / 645.8 us (LR table / fused /
semantic), 605 states, 80 productions, 674,816 B retained fused capacities
(675,136 B with semantic metadata). Python 245.1 ms / 441.5 us / 415.2 us,
451 states, 73 productions, 489,472 B (489,764 B semantic). Stress fused
capacities are 328,192 B at 160 productions and 922,112 B at 300; the latter
uses direct cells and has zero fused cells. The 300-rule table build p50 is
1.08 ms. Capacity excludes allocator and object headers; the probe's
`compact_bytes` describes a different packed codegen artifact, not a comparable
runtime table. These measurements pass the declared 2-second table-build limit
but do not establish parser throughput or a memory budget. Raw per-process
outputs and checksums:
`receipts/fused-table-build-qualification-20261218/`.

Historical interim disposition, superseded by the final closeout below: the
measured CPU 6/14 medians already clear the declared F2 >=0.50x threshold. The
later normal-scheduling distribution and stress-grammar results complete the
canonical evidence. Margin, host dedication, CPU affinity as a measurement
technique, and more windows are not additional acceptance criteria.

### Integrated qualification attempt — shared-host evidence (2026-12-18)

The user-authorized four-part batch ran after implementation freeze. The
complete receipt, raw outputs, host/process snapshots and checksums are in
`receipts/integrated-qualification-20261218/README.md`.

- **F2:** JS/Python LALR, 256 units, 11 samples, pinned to CPU 6 (P-core) and
  CPU 14 (E-core). `proc/fused` p50 ratios were 0.508/0.501x on CPU 6 and
  0.672/0.670x on CPU 14. All four exceeded the 0.5x sub-rule and had matching
  used-production sets. This initial batch was noisy; it is retained as
  provenance, not used to invent a stability gate. The later unpinned 12-batch
  distribution also clears the unchanged 0.50x criterion.
- **F3 size sweep:** 64 parses/arm at 95, 380 and 1,520 bytes. Fused semantic
  execution was 1.24x, 1.15x and 1.12x slower than the CoreTree reference.
  Full generated parsing was 2.57x, 2.73x and 2.79x slower than procedural.
  Recognition-only fused remained faster in these short runs. Tree/status,
  budget/action and lossless parity checks passed. This points to a future
  evidence-driven representation investigation only if confirmed under a
  stable window; it is not itself sufficient to open one now.
- **Large grammar:** 160- and 300-production LALR chain fixtures had zero fused
  cells. Reference/fused recognition was 4.153/2.856 us and 7.183/4.747 us per
  parse respectively, with exact outcome parity. These synthetic chains do
  not stand in for representative large language grammars. Current retained
  fused runtime storage (cells plus GOTO columns) measured 162,304 B for JS and
  152,064 B for Python; semantic proof storage added 320 B and 292 B. Earlier
  74,752/69,632 B figures were cell-only accounting.
- **Incremental:** matched valid `js_subset`, 512 units / 48,640 bytes / 500 T1
  edits. Procedural and generated edit p50 were 0.481/0.474 ms; fresh parse
  medians were 2.125/7.023 ms. Both completed with zero fallbacks and exact
  self-fresh structural parity. After releasing history, live growth was zero;
  peak live bytes were 4.18/4.27 MB. A generic generated-JS corpus produced a
  recovered parse and is excluded from this matched result.

Because of the observed shared-host pressure and single-window scope, none of
these timing results closes formal Phase 12 qualification or authorizes a
default switch. Keep implementation frozen, retain the receipt, and repeat the
same predeclared batch under stable host conditions before deciding on further
representation research. No production defaults changed.

## 2026-12-18 final follow-up — depth accounting and 24.32 KB F3

### Depth contract

`ParseLimits.max_depth` now bounds recursive parser-call depth and logical LR state-stack depth, not
the height of a materialized green tree. Logical LR stacks remain capped at 512; recursive-descent
paths additionally use a conservative 128-frame native-stack ceiling. A debug-profile Python test
thread overflowed before reaching the old 512 recursion limit; the optimized diagnostic completed the
same input, demonstrating build-profile-sensitive stack use. `max_nodes`, `max_steps`, and source limits
bound tree construction separately. The previous CoreTree reducer propagated `BoundValue.depth` and charged it
through `ParseBudget::node(depth)`, mixing grammar-induced output shape with execution depth. This was
observable on 1,200-term JS expressions: the reference/fused CoreTree LR state/value stacks peaked at
8/7 while the output tree was 1,205 nodes deep. The old implementation rejected at 513; after the
correction it completes with parser depth below 512. Python already accepted the corresponding
1,200-term expression at tree height 1,203 / parser depth 3.

Generated sequence-wrapper flattening and common trivia hoisting were converted to explicit work
stacks. Tests cover 1,200-unit generated JS function bodies, expressions, argument lists, and arrays;
reference/fused structural equality; full frontend losslessness; and true nested generated-JS syntax at 520
parentheses still exhausting the LR stack-depth ceiling. Procedural-JS and Python nested syntax stop
at recursion depth 128 with lossless partial trees; Python flat/function/expression inputs at 1,200
units complete. Existing CoreTree frontend 9/9, checkpoint 3/3,
Stage 6 qualification 7/7, Stage 6 checkpoint 3/3, fused runtime 5/5, cross-language recognition,
and `tools/check.sh` were run after the change; see `depth-concurrency-final-20261218/`.

### F2 normal OS scheduling (supplementary, not CPU-class formal gate)

12 independent processes × 11 within-process samples/arm, 256 units, normal inherited affinity
(0–19), no `taskset`; 12 paired batch ratios per language. Bootstrap CI is over batch medians, 20,000
resamples.

| Language | Median proc/fused | 95% CI | Range | CV | Batches ≥0.50 | Batches ≥0.55 |
|---|---:|---:|---:|---:|---:|---:|
| JS | 0.5211 | 0.5189–0.5355 | 0.5033–0.5446 | 0.024 | 12/12 | 0/12 |
| Python | 0.5119 | 0.5077–0.5216 | 0.5009–0.5336 | 0.018 | 12/12 | 0/12 |

All sampled unpinned batches remain above the unchanged 0.50 floor. None met the 0.55 engineering
target. This supplements, but does not replace, the predeclared CPU-6/CPU-14 gate.

### Matched F3 through 24.32 KB

The 64-parse release-process matrix now includes an empty-module baseline and 95, 380, 1,520, 6,080, and 24,320-byte sources.
All reference/fused semantic results complete with exact tree/diagnostic/production parity. Recognition
reference/fused and semantic reference/fused time in microseconds per parse:

| Bytes | Recognition ref → fused | Semantic ref → fused | Generated full → procedural full |
|---:|---:|---:|---:|
| 0 (empty module) | 0.341 → 0.484 | 0.820 → 0.935 | 0.562 → 0.553 |
| 95 | 1.256 → 0.967 | 11.826 → 13.298 | 30.317 → 10.155 |
| 380 | 3.037 → 1.808 | 44.172 → 49.948 | 106.204 → 36.372 |
| 1,520 | 10.098 → 5.268 | 173.879 → 195.603 | 424.127 → 142.593 |
| 6,080 | 39.223 → 19.553 | 713.762 → 774.240 | 1,716.411 → 573.856 |
| 24,320 | 149.277 → 73.166 | 2,788.655 → 3,124.040 | 7,012.687 → 2,315.549 |

The final matrix also measures an empty-module fixed-cost baseline (zero source/mapped tokens, three
parser steps/two reductions): semantic reference/fused 0.820/0.935 us; full generated/procedural
0.562/0.553 us. At 24,320 bytes, a depth-metric run recorded parser depth 12 (13 LR state entries /
12 semantic values) and tree height 774. The matching semantic run completed with 17,923 LR steps,
11,010 reductions, 6,914 materialized nodes, and 530,528 B retained tree estimate. Tokenize/map
stages at 24,320 B cost 293.757/201.953 us (24/16 ns per token); semantic work averaged 253/283 ns
per reduction and 403/451 ns per materialized node (reference/fused). Subtracting recognition-only
time gives a diagnostic semantic/tree-construction increment of about 2.639/3.051 ms; this is an
approximation, not an isolated node-builder microbenchmark. Fused semantic was 8.5–13.1% slower
across sizes; full generated was about 3.0x slower than procedural. The unpinned shared-host timing
remains diagnostic, not a multi-window performance decision. This is evidence to revisit only after a stable
qualification window, not authorization to begin representation research now.

### Concurrent deep frontend lifecycle

Three unpinned 4-frontend batches ran two independent generated-JS handles, procedural JS, and Python
on 1,200-statement/expression workloads. Generated table identity was shared: first-init allocated
536,706 B and the second instance allocated 0 B. Per batch: 8.10 MB cumulative allocations,
3.09–3.17 MB peak extra, 1.289 MB live while results were held, and 56 B live delta after dropping
all results. Generated function trees had 3,604 nodes / height 6 after list normalization; expression
trees had 2,403 nodes / height 1,203. These are lifecycle observations, not a concurrency throughput
gate.

### Status

The former 24.32 KB `max_depth` failure is invalidated as a current result: it was an accounting
defect conflating LR-independent tree height with parser execution depth. The separate multi-minute
measurement failure was the recursive debug formatter in the test harness and remains a harness
failure, not parser time. The corrected harness and runtime now complete the monolithic semantic
matrix through 24.32 KB. **Historical pre-closeout status, superseded by the final closeout section below.** At this interim
checkpoint, CPU-class and stable-window evidence had not yet been reconciled to the declared criteria.


## Phase 12 closeout and research baseline (2026-12-18)

**F2: PASS. Phase 12: COMPLETE for the canonical bounded scope.** The declared
F2 threshold is median procedural/fused >=0.50x. Pinned medians are 0.508/0.501
(CPU 6 JS/Python) and 0.672/0.670 (CPU 14 JS/Python); normal-scheduling 12-batch
medians are 0.5211 (95% CI 0.5189–0.5355) and 0.5119 (95% CI 0.5077–0.5216),
with all 12 ratios per language above 0.50. No margin, affinity, dedicated-host,
or additional-window requirement is added. Compact size/density, table-construction-time and codegen sub-rules pass;
used-production parity passes. Cross-language stress parity passes, and its
throughput/footprint results are recorded as diagnostic evidence, not as a new
independent threshold.

F3 semantic integration and multi-size parity are complete for the opt-in
`javascript-generated` production-schema path. The 64-parse matrix spans empty
through 24.32 KB and preserves trees, diagnostics, statuses, actions, budgets
and used productions. Semantic fused is 8.5–13.1% slower; recognition fused is
1.30–2.04x faster; full generated parsing is 2.5–3.0x slower than procedural.
These are disclosed performance limitations, not an F3 correctness failure or
an unstated speed gate. Tokenize/map, per-reduction/node and estimated semantic
construction costs are quantified above; the latter is not a pure builder
microbenchmark.

Incremental T1–T7 qualification: 24/24 conditions, fresh-parse parity, zero
fallbacks, zero post-release growth; edit latency remains near procedural through
2,048 units. Depth accounting and recursive stack safety pass the bounded
contract: tree height is independent of parser depth, LR stack ceiling 512,
recursive-descent ceiling 128; deep, flat, recovery, GLR and checkpoint cases
pass. Four-frontend table sharing/reclamation and stress grammar lifecycle are
qualified for tested workloads. Generality claims remain bounded to tested
frontends/grammars; no claim of universal language conformance is made.

The only open items are future optimization/research opportunities: semantic
fused per-reduction overhead, generated full-pipeline overhead, fused table
footprint at larger real grammars, broader adversarial language coverage and
whether peak allocation matters under production concurrency. None is a
canonical Phase 12 blocker. See the “Research baseline” handoff in
`CORE-ROADMAP-20261217.md`; raw evidence, exact source hashes and working-tree
state are retained in
`.cache/code-parser-20261215/phase12-20261217/receipts/integrated-qualification-20261218/`.


## Research continuation qualification note (2026-12-18)

The Phase 12 closeout table above remains the canonical bounded qualification.
A post-closeout semantic-representation continuation re-ran the 24 KB F3
workload (`f3_24k_research.log`) with parity assertions passing: recognition
reference/fused 145.6/70.5 us, semantic reference/fused 2.354/2.340 ms
(profile-aware parity), full generated/procedural 3.086/2.162 ms (1.43x, down
from 2.5–3.0x), generated allocations 1.521 MB (down from 5.274 MB), retained
tree 417,832 B unchanged. The deterministic counters and full attribution are
in `docs/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md` and the receipt directory
`.cache/code-parser-20261215/phase12-20261217/receipts/semantic-representation-research-20261218/`.
These are continuation diagnostics, not a redefinition of the Phase 12 gates.


Zero-copy input follow-up (same date): clean whole-document entry now uses a
borrowed `PreparedView` over the lexed slice; generated allocated bytes fall to
1,310,914 B (below procedural 1,448,710 B), isolated single-parse live peak
falls from 965,624 B to 763,384 B (procedural 758,488 B; item driver 697,720 B)
with identical tree/status/counter parity. F3 24 KB deterministic counts and
lossless parity are unchanged; semantic fusion remains at parity/slightly
slower depending host window, not a consistent speedup. See
`f3_zero_copy_24k.log`, `l_zero_copy_probe.log`, and `deslop_*.log` in the
receipt directory; `deslop-please` passes in default and grammar-dev.


Priority #2 recovery-reuse continuation (2026-12-18): malformed/recovered
whole-document parses now either accept a validated recovered program tree or
resume from a parser-salvaged prefix instead of reparsing the whole document.
24.32 KB near-EOF malformed cases move from 1.56–1.58× slower than the canonical
item driver to 0.78–0.81× faster with allocation 3.48–3.68 MB → 1.25–1.33 MB
(canonical 2.70 MB), exact tree/status/diagnostic/lossless parity, and exact
token/reparsed accounting; 36 KB middle-error cases measure 0.795–0.967×.
Details and receipts (`fallback_before_probe.log`, `fallback_after_probe.log`,
`zero_copy_ab_probe.log`, `recovered_doc_parity_sweep.log`,
`all_grammar_tests_prefix_reuse.log`) are in the research report and receipt
directory. Registry assertions were corrected for `grammar-dev`; full suites
and `tools/check.sh` pass.


Iteration closeout (2026-12-18): consolidated current-tree performance and
resource baseline recorded in
`docs/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md`; receipts under
`.../receipts/iteration-close-baseline-20261218/`. The semantic-representation
optimization iteration is closed; the runtime-representation and
cross-language-generality iteration is open at
`docs/RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md`. Qualification status
and production defaults are unchanged; future work must compare against the
consolidated baseline rather than adding historical ratios.


First runtime-representation & generality slice (2026-12-18): sparse fused
tables reduce footprint 73–81% and now store below dense bytes; full
`tools/check.sh`, complete grammar-dev tests and deslop pass. Generic generated
document recovery moved to core with an independent second-language proof
(`tests/runtime_generality_second_language.rs`). Results, execution trade-offs
and receipts:
`docs/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md`,
`.../receipts/runtime-representation-generality-20261218/`. Production defaults
and qualification status unchanged; no commit/push/publish.


Second runtime-representation & generality slice (2026-12-18): interned-cell
fused tables reduce footprint 82.8–87.0% from closeout baseline with exact
accounting and unchanged full-tree parity; second real generated Python subset
frontend proves clean/recovery/explicit-projection/session-reuse contracts.
Results and receipts:
`docs/RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md`,
`.../receipts/runtime-density-python-20261218/`. Qualification status and
production defaults unchanged; no commit/push/publish.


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


## Consolidated milestone checkpoint & benchmark (2026-12-19)

Implementation was paused for a reproducible current-tree checkpoint and a
consolidated comparison against the historical Phase 12 baseline (M0) and the
frozen consolidated baseline (M1). Historical source snapshots were not present
in the workspace/git object store; their raw receipts were preserved read-only
and explicitly separated from current matched-harness measurements. No
production default or implementation optimization changed in this window.

- Report: `docs/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md`.
- Receipts/checkpoints:
  `.cache/code-parser-20261215/phase12-20261217/receipts/consolidated-milestones-20261219/`
  (`checkpoint/current-source-pre-benchmark.tar.gz`,
  `checkpoint/current-source-with-harness.tar.gz`, manifests/checksums, raw
  F3 scaling/concurrency/consolidated logs, historical reference hashes).
- Headline findings:
  - Runtime footprint: JS fused storage 162,304 → 64,760 B (−60.1%) despite
    145→255 states; stress fused −82.8% to −87.0%, semantic metadata similarly.
  - Runtime execution trade-off: fused recognition speedup 2.05× → ~1.15×
    (stable across runs/sizes); fused semantic ~6% slower than reference
    instead of near parity; directory dependent lookup is the leading
    hypothesis for next runtime representation work.
  - Grammar tiering/expanded coverage: JS common workload parser steps
    17,923 → 27,651 (+54%), reductions 11,010 → 20,738 (+88%) with identical
    retained tree (417,832 B); generated/procedural full ratio 1.427× → ~1.67×.
    Per-reduction F3 semantic cost improved 267/258 → 156/167 ns, so grammar
    action inflation, not only builder inefficiency, drives total time.
  - Frontend/fast paths: common full allocation 5.274 MB (M0) → 1.311 MB (M1)
    → ~1.263 MB single-call current; JS full incremental 0.127× fresh (7.9×
    faster), Python full incremental 0.287×; incremental lex 0.197–0.356×.
    Generated Outline is slower than FullSyntax on common sources (1.31× JS,
    1.54× Python) and expanded broad-corpus projection/session currently
    returns Recovered vs procedural Complete (recorded in
    `observed_contract_gaps.log`; not fixed during benchmark).
- Verification: `tools/check.sh` PASS, full `grammar-dev` 273 passed / 0
  failed / 21 ignored (new manual probes ignored), clippy default/analysis/
  grammar-dev `-D warnings` PASS, `cargo check --no-default-features` PASS,
  `deslop-please` default/grammar-dev ok (one pre-existing stale allowlist
  note). No commit/push/publish.
