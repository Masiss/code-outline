# Final Verification on `a5cb006` (2026-12-26, active-budget close)

**Source:** `a5cb006` (`feat: consolidate M31 scale and M32 grammar coverage`), clean
working tree when measurements began. Raw receipts are ignored under
`.cache/m32/receipts/`; prior source resource receipts were preserved in
`.cache/m32/receipts/gate-g-resource-prior/`.

## 1. Resource gate remeasurement

Rebuilt both release probes from `a5cb006` before running the resource script.
Host was noisy for the whole batch: `zg` worker used ~107% CPU and ~1.4 GiB RSS;
load average was 8.61/5.81/4.50 at 50k-helper start and 6.96/5.64/4.48 at
helper-5m start. Single run; per-sample host snapshots are stored next to each
receipt.

| Gate | Target | Measured | Verdict |
|---|---:|---|---|
| 5 MiB helper general edit end-to-end p95 | ≤50 ms | **52.05 ms** p95 (40.67 ms p50, 673.10 ms cold first sample, 20 samples) | **FAIL** |
| 5 MiB core / application p95 (attribution) | — | 22.58 ms / 23.79 ms | recorded |
| 50k workspace HWM helper | ≤128 MiB | **122.42 MiB** (125,356 KiB HWM; 50k indexed, 0 rejected, 22.74 s) | **PASS** |
| 50k workspace HWM application index | ≤128 MiB | **114.03 MiB** (116,764 KiB HWM; 24.07 s) | **PASS** |
| 10k general edit p95 | ≤10 ms | **0.90 ms** (p50 0.60 ms; HWM 29,640 KiB) | **PASS** (stretch ≤3 PASS) |
| 10k cross-file impact p95 | ≤20 ms | **10.77 ms** (p50 3.92 ms; HWM 30,440 KiB) | **PASS** (stretch ≤5 unmet) |
| Idle HWM | ≤16 MiB | **3.34 MiB** (3,416 KiB) | **PASS** (stretch ≤8 PASS) |
| 1k workspace HWM | ≤32 MiB | **8.06 MiB** (8,256 KiB) | **PASS** (stretch ≤16 PASS) |
| 10k workspace HWM | ≤64 MiB | **28.41 MiB** (29,092 KiB) | **PASS** (stretch ≤32 PASS) |
| 100k edit memory growth | ≤5% | **0 B** (HWM 8,548 KiB at every 10k checkpoint) | **PASS** (stretch ≤1 PASS) |
| 5 MiB components (attribution) | — | check 25.72 ms, parse 62.33 ms, upsert 166.54 ms; 104,694 declarations, 0 findings | recorded |

The 5 MiB mandatory gate fails on the final source despite the prior source
checkpoint measuring 47.69 ms. This is a single noisy-host run, not evidence that
the prior PASS is false for a quiet host; it is also not a current PASS. Gate A
is therefore **OPEN/FAIL on final source** (canonical previous checkpoint PASS
remains historical). Cancellation/recovery were rerun on final source with `--features application`:
`tests/m31_cancellation.rs` **5/5 PASS** (7.30 s, `.cache/m32/receipts/final-m31-cancellation.log`).

## 2. Global GLR branch limit 16 → 64 audit

- `ParseLimits::default().max_glr_branches` changed 16 → 64 in
  `src/engine/budget.rs`; grammar runtime default remains 32
  (`src/engine/grammar/runtime/mod.rs`), application runtime explicitly sets 8
  (`src/application/types.rs`), and e1 tooling explicitly sets 1
  (`src/engine/e1_tooling.rs`). Explicit tests using 1, 2, 4, 16 are unchanged.
- The limit bounds `branches + accepted + fork actions` before forking and
  `accepted + branches` after acceptance in `coretree_parser.rs`; every fork
  clones parser states, values, and leading trivia (profiled counters). Worst-
  case time and transient branch memory therefore scale up to 4× versus 16 when
  conflicts are actually explored; all other token/byte/document/memory budgets
  remain in force. Deterministic grammars are unaffected.
- Clean recovered-branch handling: when multiple branches are accepted and at
  least one is clean (no missing positions/recovery diagnostics), recovered
  branches are dropped (`accepted.retain`). This preserves the clean structured
  Go result, avoids clean-vs-recovered ambiguity/recovery precedence, and keeps
  genuine clean ambiguity explicit. With no clean branch, recovery behavior is
  unchanged.
- **Necessity/evidence:** earlier structured-Go iterations at the 16-branch
  default hit `resource_exceeded:max_glr_branches` on frozen corpus files (e.g.
  12 files in `go-v3-gate-b.json`, 7 in `go-v5-gate-b.json`); final canonical Go
  at 64 reports 108/108 Complete with zero `max_glr_branches` resource failures
  (`.cache/m32/receipts/go-canonical-final-gate-b.json`).
- **Decision:** global 64 is required as a provisional engine default under the
  current caller-global `ParseLimits` API because generated Go cannot override
  an explicit caller limit. **Per-grammar policy is preferable** (Go 64, other
  generated grammars 16, application runtime retain 8) or eliminate residual Go
  conflict ambiguity so 16 suffices. No per-grammar policy was implemented in
  this budget; keep it as an explicit Gate F/G follow-up, not a hidden global
  contract.

## 3. Check and suite status

- `tools/check.sh`: **PASS** on `a5cb006`
  (`.cache/m32/receipts/check-go-canonical-2.log`, 2026-12-26T11:54:03Z):
  rustfmt, architecture, clippy matrix, default/analysis/application/mixed/
  serde suites, grammar qualification 7/7 (924.84 s), package hygiene.
- Targeted Go: `go_generated_frontend` 6/6; `real_world_frontend_coverage` 14/14;
  canonical Go Gate B frozen corpus 108/108 Complete, lossless/schema 108/108,
  incremental 324/324 edits.
- Full serial `cargo test --features grammar-dev -- --test-threads=1`: launched on
  `a5cb006` with a 720 s cutoff and **stopped incomplete** (`EXIT=124` in
  `.cache/m32/receipts/final-grammar-dev-serial.log`): 210 test lines completed,
  no failures in completed suites, stopped inside
  `core_grammar_coretree_stress` (`generated_coretree_real_js_recovery_matches_production_status_and_continues`);
  `core_grammar_qualification` and later suites were not reached. Verdict:
  **NOT COMPLETE / NOT PASS** (partial evidence only).

## 4. Gate verdicts at execution-budget close

| Gate | Status on final evidence | Reason |
|---|---|---|
| A (M31) | **OPEN / FAIL** | Final-source 5 MiB general edit p95 52.05 ms > 50 ms; other mandatory resources PASS; cancellation/recovery not rerun on final source. |
| B (M32) | **OPEN** | Valid corpus coverage/lossless/schema/incremental PASS across 13 frontend entries; mandatory error recovery ≥ Tree-sitter remains NOT MEASURED. |
| C | **OPEN / NOT MEASURED formally** | Pilot 96 cases × TS/Java/Python; formal 11-language structural/scope tiers absent; Java cross-file affected 0/32 gap. |
| D | **OPEN / pilot only** | Pilot precision/recall/evidence/freshness 100% on 7 languages; missing 4 languages, ON/OFF control, repair validity, resource overhead. |
| E | **OPEN / NOT MEASURED** | No current paired 3-batch Tree-sitter comparison on final source. |
| F | **OPEN / IN PROGRESS** | Audit recorded; Go token-soup debt resolved; dual JS/TS & Python stacks, style embedding qualification, provisional global GLR policy remain. |
| G | **OPEN / NOT PASS** | `tools/check.sh` PASS, but final 5 MiB resource gate FAIL and full serial grammar-dev not completed on final source; resource/GLR caveats apply. |

## 5. T1–T10 technical invariants

No definition of `T1`–`T10` exists in the repository canonical docs or campaign
records (only unrelated M20 task labels and PERFORMANCE-METHODOLOGY traces use
T-numbers). Per-label status is therefore **NOT VERIFIABLE**; do not infer PASS
from Gate evidence. Verified invariant classes on final source: build/clippy/
architecture (`tools/check.sh` PASS), syntax lossless/schema/incremental equality
on valid frozen corpora, deterministic generated tables and freshness/roundtrip,
Go clean structured classification with bounded GLR, bounded resource caps
(with 5 MiB p95 FAIL), and no unsafe/deferred-response or stale-pass reuse.
Owner should publish the canonical T1–T10 definitions before any per-label claim.

## 6. Execution verdict

Active-budget campaign execution closes **PARTIAL** (not BUDGET EXHAUSTED in
substance only when the ledger reaches the 10 h ceiling; no gate lowered,
M32 remains **OPEN**, M31 final-source Gate A remains **OPEN/FAIL**). Final
source commit remains `a5cb006` plus this evidence/docs commit.
