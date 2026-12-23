# M19 — Incremental Intelligence & Efficiency

## Frozen scope (written before substantive optimization)

Baseline: accepted M18 checkpoint. Representative workloads are frozen in the
local probe harness (`.cache/m18-m20-20261223/probe`, receipts under
`.cache/m18-m20-20261223/receipts/`):

- W1 relationship corpus: 32 KB Rust, 800 declarations, 2400 usages
  (cold/repeat extraction, fresh delta, workspace changed/alternating update).
- W2 multi-file relationship workspace: 16 files, cross-file edit/refresh.
- W3 helper lifecycle: real `Service` temp-workspace context/sync loop
  (Rust outline backend) exercising indexing, relationship and feedback.

Root-cause leads from code inspection (not conclusions until measured):
`lexical::next_non_ws_byte` uses `iter().skip(start)` for every identifier
(O(n^2) scan); snapshot extraction linearly scans declaration ranges per
usage and per token; the helper parses the same source multiple times per
context/sync across workspace index, relationship snapshot, application
runtime and declaration extraction.

### Frozen experiments

- **E1 — lexical lookahead scan cost**: replace O(n) `skip(start)` in the
  identifier call lookahead with direct indexed scanning. Acceptance: exact
  snapshot/delta equivalence on all tests; >=5x faster W1 extraction/delta;
  no memory regression; no workload regression.
- **E2 — extraction range indexing**: replace per-usage linear scan of
  declaration ranges (`name_ranges` exclusion and `enclosing_declaration`)
  with indexed lookup if E1 leaves measurable cost. Acceptance: >=20%
  improvement in W1 extraction or W3 sync/context and exact equivalence;
  otherwise record rejected.
- **E3 — helper duplicate parsing**: eliminate redundant parse_outline work
  across helper runtime/index/relationship on context and sync using parsed
  outline reuse where it measurably helps. Acceptance: >=15% W3 context or
  sync latency improvement with exact protocol outputs and no correctness
  regression; otherwise record rejected.

### Gates

- At least one meaningful measured improvement on representative workloads.
- Fresh equivalence, cross-file semantics, explicit coverage and existing
  application/helper/extension tests preserved.
- No material regression on measured workloads.
- Accepted and rejected experiments reported with measurements and host state.


## Results — M19 COMPLETE within frozen scope (2026-12-23)

Release probe binaries and paired medians are preserved in
`.cache/m18-m20-20261223/receipts/m19/` (`baseline.log`, `e1-paired.json`,
`e2-final-paired.json`, `e3-final-paired.json`,
`final-vs-baseline-paired.json`, binaries `probe-baseline`,
`probe-e2-final`, `probe-e3-final`). Host during measurements: Linux,
loadavg ~3.4, MemAvailable ~11.5 GB, no probe competing process; one shared
noisy host window per paired series.

- **E1 — REJECTED (hypothesis disproven):** `Slice::Iter::skip` resolves via
  O(1) `nth`, so the suspected quadratic lookahead did not exist. Paired
  medians showed only ~9–19% noisy extraction change (criterion required 5x).
  Reverted to baseline code; preserved receipt only.
- **E2 — ACCEPTED:** indexed name-range exclusion and active declaration-span
  tracking replaced per-usage linear scans. Paired median final/baseline:
  W1 repeat extraction 3.62 ms -> 0.77 ms (4.7x), cold extraction 5.37 ->
  1.19 ms (4.5x), fresh delta 7.68 -> 2.04 ms (3.8x), workspace changed
  update 4.45 -> 1.62 ms (2.7x); W2 changed 0.205 -> 0.164 ms; W3 register
  0.63 -> 0.49 ms. Retained bytes unchanged (319,254 B W1; 406,512 B W2).
- **E3 — ACCEPTED:** shared already-parsed outlines through workspace index,
  relationship snapshots and runtime open/edit, with unchanged-document
  context/sync fast paths. Versus E2: W3 sync 1.017 ms -> 0.844 ms (17%);
  cumulative baseline -> final W3 sync 0.975 -> 0.714 ms (27% faster),
  register 0.629 -> 0.491 ms (22% faster); context 0.0525 -> 0.0530 ms
  (+0.9%, no material regression). Memory ~5.32 MiB RSS unchanged.
- Correctness: fresh-equivalence, relationship/workspace/runtime/helper tests
  preserved; full canonical verification recorded in `QUALIFICATION.md`.
  Memory representation was not compacted in M19 (retained bytes unchanged);
  that remains a measured follow-up candidate only if profile justifies it.
