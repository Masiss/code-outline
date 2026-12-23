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
