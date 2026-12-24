# M21 — Deep Engine Optimization & Intelligence Quality

## Research findings (completed before implementation)

Baseline `61a8f3b`; baseline canonical `tools/check.sh` exit 0 (receipt
`.cache/m21-20261223/receipts/baseline-tools-check.log`).

### R1 resource forensic (`.cache/m21-20261223/receipts/r1-pi-forensic.json`)

Three paired real-Pi trials on the frozen comment-edit task, sampling every
process in the tree + per-PID PSS:

- Native Pi tree: max RSS 127.5–130.8 MiB, max PSS 107.7–110.9 MiB.
- Candidate extension tree: max RSS 135.0–137.6 MiB, max PSS 113.2–115.8 MiB.
- Break-down: helper child `code-outline-pi-helper` max RSS ~5.2–5.3 MiB;
  Pi main process +~1.5 MiB vs native; Node/V8 itself ~97–102 MiB; shared
  pages explain RSS/PSS difference. The M20 single-sample 189–204 MiB
  outliers were not reproducible (transient V8/model variance, not helper
  retention).
- Helper/workspace scaling: 148-file frozen corpus = 2,374,855 source bytes,
  5,629 declarations, 83,089 usages; relationship retained 7,100,195 bytes
  (~3.0× source, 8 MiB default cap), helper process RSS/PSS ~14.2/12.3 MiB
  (within M15 32 MiB helper budget). Small 8 KB JS helper RSS ~4.6 MiB.
- Conclusion: process-tree overhead is primarily Pi/V8, then the bounded
  ~5 MiB helper child; no M20-scale memory regression exists. Retained
  relationship representation is linear and bounded; compacting its public
  record layout without breaking contracts is not the highest-ROI step.

### R2 framework profile (`.cache/m21-20261223/receipts/baseline-probe.log`)

- 148-file corpus relationship extraction: 138.99 ms total, of which only
  15.02 ms is `parse_outline`; ~124 ms is lexical extraction/map construction
  for 83,089 usages (7.10 MB retained). Scanner allocates a `String` chain
  entry per identifier and builds qualified declaration keys even for
  top-level declarations that can never match a qualified usage.
- 8 KB JS helper: cold context 1.74 ms, warm context **0.149 ms**, sync
  0.874 ms. Core backend `ApplicationRuntime::declarations` reparses the
  outline on every call despite an unchanged revision.
- No parser/grammar bottleneck dominated this product workload.

### Ranked candidate inventory (before experiments)

1. **E7 Core declaration parse cache** — warm context repeated parse; high
   product impact, low risk, JS/TS/Python reuse.
2. **E8 Relationship scanner allocation/qualified-map reduction** — 124 ms
   extraction on corpus; cross-language reuse, medium complexity.
3. **E5 Cross-file qualified/member usage precision** — remove name-only
   false positives from `other.helper()`; low risk, accuracy.
4. **E6 Local binding (let/const/var) shadow precision** — mark explicit
   lexical local bindings and exclude them from impact candidates; medium.
5. **R4 Harder live-coding qualification** — multi-file hidden usages,
   parameter/local shadowing, member false positives, unrelated edits and
   mixed session; bounded comparison against M20 baseline.
6. **Deferred:** relationship record compaction (API/serde churn), workspace
   >256 scaling (frozen cap contract), parser/grammar core (no measured need).

## Frozen experiments and acceptance

- **E7:** cache parsed outline per open Core document revision. Accept if
  W2 warm JS context >=30% faster, cold/sync within 5% noise, stale/revision
  tests pass, no material memory regression; else reject/revert.
- **E8:** remove per-identifier `String` chain allocation in lexical scanner
  and skip impossible top-level qualified-map entries. Accept if frozen
  148-file extraction total >=20% faster (or same lexical extraction >=20%)
  with exact snapshot/delta equivalence and no retained-bytes increase;
  else reject/revert.
- **E5:** exclude qualified/member usages from cross-file impact candidates
  (explicit limitation preserved). Accept if frozen precision fixture has
  zero qualified/member false positives and all positive bare/import
  candidates preserved; else reject/revert.
- **E6:** detect explicit `let`/`const`/`var` local bindings and mark
  subsequent same-enclosing-declaration usages `local_binding`, excluded
  from affected/cross-file candidates. Accept if fixture removes those false
  positives while preserving positive bare usages and tests/extraction
  regression <=10%; else reject/revert.
- **R4:** frozen 6-task harder suite across native Pi, M20 baseline
  `61a8f3b`, and M21 candidate; require all task verifications correct,
  candidate useful cross-file findings, no observed false positives and
  silent unrelated edits. No general-superiority claim from small samples.

## M21 gates

1. R1 forensic recorded with per-process RSS/PSS and corpus scaling.
2. Accepted measured improvements in >=2 axes (performance and/or quality),
   with paired/controlled measurements and no material regressions.
3. Relationship freshness/equivalence, existing application/helper/extension
   contracts and full canonical verification pass.
4. R4 harder-suite correctness and feedback precision documented; bounded
   readiness only; historical M5/M16 gates remain unchanged.
5. No new frontend/dependency/unsafe/default change.

## Follow-up experiment E8b (frozen after E8 rejection, before implementation)

E8 (scanner chain allocation + qualified-map skip) measured only 1–3% benefit
on the frozen corpus (below 20%) and was rejected/reverted. New hypothesis:
per-byte `scan_next` invocation and one-character whitespace/punctuation
returns dominate lexical scanning. **E8b:** batch contiguous whitespace and
equivalent reset punctuation inside `scan_next`. Accept if frozen 148-file
corpus extraction total is >=20% faster than accepted E6 state with exact
snapshot counts/bytes and no material memory/regression; otherwise reject and
revert. (Second experiment under the scanner-overhead hypothesis; no further
scanner experiments afterward.)

## R4 frozen harder suite (before trials)

Six tasks, three conditions (native Pi, M20 baseline `61a8f3b`, M21 candidate),
fresh isolated git workspaces, same model/flags as M20, retrieval tool
inactive. Tasks:

1. `H1_hidden_multi_rename` — rename exported JS `helper` and repair two
   importing caller files (one relatively hidden); Node test verification.
2. `H2_local_shadow_rename` — rename exported JS helper while an unrelated
   local `const helper` closure in the same importing file must remain; test
   verifies both behaviors. Baseline is expected to emit local false
   positives; candidate should not.
3. `H3_member_false_positive` — rename exported JS helper while an unrelated
   class member `api.helper()` remains; test verifies member and caller.
   Baseline is expected to emit a qualified member false positive; candidate
   should filter it.
4. `H4_multi_signature_hidden` — change Rust helper `i32 -> i64` and repair
   two hidden callers; `rustc --edition 2021 src/b.rs` verification.
5. `H5_unrelated_noisy_workspace` — add a comment to one file inside a 10+
   file noisy workspace with many local helper names; tests pass and
   automatic feedback must stay silent.
6. `H6_long_mixed_session` — four sequential prompts: rename hidden helper
   with local shadow preserved, remove obsolete declaration/import, unrelated
   comment edit, add a new exported function; final Node test verification.

Metrics: correctness, useful/missed findings, false positives, turns, tool
calls, tokens, latency, process-tree RSS/PSS. No general-superiority claim.

## Follow-up E9 (frozen after R4 H1 finding, before implementation)

R4 H1 showed automatic feedback listed two usages from `src/b.js` and hid the
distinct affected file `src/c.js`; all conditions missed the hidden caller.
**E9:** de-duplicate cross-file display by path, showing up to two distinct
files while retaining total candidate count and a truncation marker. Accept if
extension tests assert distinct paths/hidden file visibility, compact length
<=400 chars, no unrelated warning; then evaluate a bounded H1 candidate
follow-up (reported separately from the original R4 matrix).


## Results and dispositions

### R1 forensic result

Confirmed via paired process-tree sampling (`.cache/m21-20261223/receipts/r1-pi-forensic.json`): candidate extension tree peaks at 135.0–137.6 MiB RSS / 113.2–115.8 MiB PSS vs native 127.5–130.8 / 107.7–110.9 MiB; +4.8–9.3 MiB RSS (+~4.4–6.1 MiB PSS). The helper child accounts for ~5.2–5.3 MiB RSS; Pi main +~1.5 MiB; Node/V8 ~97–102 MiB. M20's 189–204 MiB single-sample outliers were not reproducible. 148-file corpus: 2,374,855 source bytes -> 7,100,195 relationship retained bytes (~3x, 8 MiB cap), helper ~14.2 MiB RSS / 12.3 MiB PSS (within 32 MiB budget). No M20-scale leak; public record layout compaction deferred as API/serde churn with no dominant measured need.

### Experiments

- **E7 ACCEPTED (performance — Core declaration cache):** cache parsed outline per open Core document revision, invalidated on edit/replace. Paired release medians (`.cache/m21-20261223/receipts/e7-paired.json`): W2 JS warm context **0.125 -> 0.049 ms (-61%, 2.56x)**, cold context 1.36 -> 1.16 ms (-15%), sync 0.804 -> 0.807 ms (neutral), RSS 4,646 -> 4,628 KiB/PSS 2,703 -> 2,685 KiB neutral. Cache invalidation test added.
- **E8 REJECTED/reverted (scanner chain + qualified-map skip):** only ~1–3% extraction improvement vs E7 (`e8-scanner-paired.json`, `e8-clean-paired.json`), below 20% frozen threshold; reverted.
- **E8b REJECTED/reverted (tokenizer whitespace/punctuation batching):** ~1.6% (`e8b-paired.json`), below 20%; reverted; no further scanner experiments.
- **E5 ACCEPTED (quality — qualified/member precision):** cross-file candidates exclude qualified member usages (name-only evidence without verified qualifier). Frozen fixture (`quality-baseline.json` -> `quality-e5.json`): qualified/member false positive removed; positive bare `src/c.rs` candidate preserved. Explicit limitation: qualified cross-file targets (e.g., module-path calls) are not reported.
- **E6 ACCEPTED (quality — local binding shadow):** explicit `let`/`const`/`var` bindings inside a declaration mark subsequent same-name usages `local_binding`, excluded from affected/cross-file candidates; new explicit evidence variant preserves uncertainty. Fixture (`quality-e6.json`): local binding/call false positives removed; positive remote call preserved. Corpus extraction regression +3.2% (within 10% gate), retained bytes -0.8% (7.05 MB vs 7.10 MB), usages 82,526 vs 83,089. Extraction/binding tests added.
- **E9 ACCEPTED (quality — cross-file display de-duplication):** compact feedback shows up to two distinct affected paths instead of two usages from the first file. Extension test added; R4 H1 follow-up: candidate feedback exposed `src/b.js` and hidden `src/c.js`, and the task passed (9 tool calls, 13,529 tokens, 17.8 s) where initial all-condition matrix failed H1.

### R4 harder-suite result (`.cache/m21/r4/summary.json`)

Initial frozen 6-task matrix (18 trials): native 5/6, baseline 5/6, candidate 5/6 verified; all failed `H1_hidden_multi_rename` because feedback showed two `src/b.js` usages and hid distinct `src/c.js`. Candidate removed observed local/member false positives: H2 cross candidates 4 -> 2; H3 1 -> 0 (member false positive removed); H4 cross display exposed distinct `src/b.js`/`src/c.js` but candidate missed later qualified `c::hidden()` call due E5 limitation; H5 unrelated noisy workspace silent for all; H6 candidate used 11 vs baseline 13 tool calls. Aggregate initial metrics: native 34 calls/56,573 tokens/78.0 s/max RSS 133,256 KiB; baseline 37/61,199/74.3 s/216,632 KiB/7 cross notes; candidate 34/56,076/68.4 s/145,344 KiB/5 cross notes. Post-E9 candidate follow-up H1 passed (6/6 candidate tasks); native/baseline H1 historical result remains failed. Bounded readiness only; no general-superiority claim.

### M21 gate disposition

1. R1 forensic: PASS (measured per-process RSS/PSS and scaling).
2. Accepted measured improvements: PASS (E7 performance; E5/E6/E9 intelligence quality; rejected E8/E8b documented).
3. Correctness/fresh equivalence/contracts/full verification: recorded in `QUALIFICATION.md`; targeted tests and full canonical verification pass.
4. R4 harder suite: candidate final 6/6 after E9, useful hidden-file finding and local/member false-positive reductions; H5 silent; limitations documented; historical M5/M16 unchanged.
5. No new frontend/dependency/unsafe/default change.
