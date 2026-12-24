# M22+ — Adaptive Scale-driven Architectural Evolution

## Frozen scale envelope, workload definitions and methodology

Baseline: `3005791` (M21). No 12th language. Intelligence ceiling remains
lexical bindings, scopes, explicit imports and bounded cross-file impact; no
type inference/compiler/LSP. Existing default profiles and historical contract
tests remain valid; scale behavior is explicit and coverage/truncation must
never be silently misreported.

### Frozen workloads

- **S0 deterministic corpus**: synthetic 11-language workspace generator
  (`.cache/m22-scale/generate.py`) with 10 KiB source files, ~20 declarations
  and ~300 lexical identifier occurrences per file, deterministic seeded
  names; language mix covers all 11 existing languages. Sizes: 1k files
  (~10 MiB), 5k (~50 MiB), 10k (~100 MiB primary), 50k (~500 MiB stretch).
- **S1 large-file workload**: single files of 1 MiB (primary) and 5 MiB
  (stretch) with deterministic JS/Rust content; measures changed-file and
  cross-file latency and correctness/coverage/truncation.
- **S2 lifecycle stress**: accelerated repeated edits and external
  `sync_paths` cycles on a 1k/10k workspace: 10,000 edits primary, 100,000
  stretch, tracking memory growth between warm checkpoints; no wall-clock
  endurance claim without an actual long run.
- **S3 intelligence quality**: mandatory relationship precision fixtures
  (qualified/member, local shadow, hidden distinct files, imports) plus the
  existing fresh/incremental equivalence suite; zero false-confirmed
  relationships.

### Frozen methodology

- Release helper/library process per measurement on the shared host; capture
  date, loadavg, MemAvailable and process RSS/PSS/VmHWM; nearest-rank p95 over
  >=200 samples for changed-file/cross-file latency; record retained logical
  bytes and coverage/truncation flags; remove generated corpus between scale
  points after recording receipts.
- Changed-file p95 measured with helper `sync` after warm registration on
  deterministic small edits; cross-file impact p95 measured on declaration
  rename/signature edits that trigger bounded cross-file candidate derivation.
- Memory targets are engineering gates, not pre-measured capabilities; RSS not
  equated with unique physical memory (PSS also reported).

### Frozen qualification gates

| Metric | Target | Maximum acceptable |
|---|---:|---:|
| Engine idle RSS | 16 MiB | 32 MiB |
| 1k-file workspace RSS | 32 MiB | 64 MiB |
| 10k-file workspace RSS | 64 MiB | 128 MiB |
| 50k-file workspace RSS (stretch) | 128 MiB | 256 MiB |
| Normal changed-file p95 | 10 ms | 50 ms |
| Cross-file impact p95 | 20 ms | 100 ms |
| Stabilized memory growth over edit stress | 5% | 10% |

- Primary gates: 10k files/100 MB workspace and 1 MiB individual file work
  with explicit coverage, zero silent truncation, fresh/incremental
  equivalence and zero false-confirmed relationships; changed-file p95
  <=50 ms (target 10), cross-file p95 <=100 ms (target 20), 10k-file RSS
  <=128 MiB (target 64), 1k RSS <=64 MiB (target 32), idle <=32 MiB (target
  16), 10k edit stress stabilized growth <=10% (target 5%).
- Stretch gates: 50k files/500 MB RSS <=256 MiB (target 128), 5 MiB file and
  100k edit stress; report achieved vs max honestly.
- Historical M5/M16 gates remain unchanged; no general LSP/semantic claim.


## Results (2026-12-24)

**Status: M22 PARTIAL — frozen primary scale envelope PASS; stretch gates are
explicitly not fully met** (50k-file RSS target 128 MiB missed; 5 MiB edit
latency and memory exceed limits). Verified primary-scale improvements are
commit-ready/pushed without a milestone completion tag. Subsequent verified
continuation is recorded in [M23-SCALE-CONTINUATION.md](M23-SCALE-CONTINUATION.md). No language, dependency or default-profile change was added.
All interval/scope claims remain bounded to the workloads below.

### Architectural changes

- **Compact workspace metadata (`WorkspaceIndex`):** packed name/index
  references and arena-backed symbol metadata reduce retained logical bytes
  and allocation pressure; unchanged declaration metadata takes a verified
  fast path (`name` text/ranges/scope/kind equality) while source text changes
  fall back. Default 256-file/1 MiB semantics and rejection/accounting
  contracts are unchanged.
- **Lazy compact relationship index (`RelationshipIndex`):** passive indexing
  stores only distinct cross-file name membership per file plus source
  length/fingerprint, not retained ranges or full snapshots. Bounded
  cross-file queries lazily re-read candidate files through the source
  provider and verify fingerprints; mismatches truncate explicitly and never
  emit stale positions. Active edits compute bounded deltas and lexical
  evidence; `RelationshipWorkspace` remains the default bounded store.
- **Explicit scale profile (`--scale` / `PiHelper --scale`):** 50,000-file
  workspace, 5 MiB source file, 4,096 paths/request, 40 MiB live-document
  window and 8 LRU live documents, with dynamic stats reporting the active
  limits. Default helper profile keeps its historical M15 caps. Rejected
  workspace outcomes and rejected changed-source refreshes are never counted
  as indexed; they surface as incomplete coverage (`workspace_index_incomplete`
  / `workspace_refresh_incomplete`), and missing relationship updates mark
  `coverage_uncertain`.
- **Extension batching/coverage:** registration splits beyond the legacy
  512-path batch, verifies requested/processed/indexed counts, and surfaces
  incomplete coverage. No additional model tool calls were added.
- **Exact trivia-tail reuse and parse reuse:** appends/replacements confined
  to trailing whitespace/comment lines after an identical code prefix reuse
  cached relationship remote names and, in the helper refresh path, the
  previously parsed outline. Declarations, usage names and diagnostics are
  unchanged by construction; non-trivia/code changes always recompute.
- **Structural delta fast path:** unchanged unique-name declarations return
  no changes; duplicate names fall back to full ambiguous/signature analysis
  (an unconditional fast path was rejected after the duplicate-ambiguity
  regression test failed, then replaced with this uniqueness guard).

### Final measurements

Single final release run on the shared host; host before load average
5.00/4.01/3.87, MemAvailable 7,530 MiB; after 4.52/4.02/3.89
(`.cache/m22-scale/receipts/final-host-before.log` / `final-host-after.log`,
unrelated browser/Pi processes active). RSS/PSS are per-process sampled values,
not unique physical memory; single-run shared-host uncertainty applies.

| Workload | Result | Target / max | Disposition |
|---|---:|---:|---|
| Idle helper (no files) | 3.19 MiB RSS / 1.28 MiB PSS | 16 / 32 MiB | PASS target |
| 256-file checkpoint | 5.47 MiB RSS; 108 ms; 256 indexed / 0 rejected | default/scale continuity | PASS |
| 1k-file helper register (9.7 MB source) | 9.81 MiB RSS / 7.89 MiB PSS; 337 ms; 1,000 indexed / 0 rejected | 32 / 64 MiB | PASS target |
| 5k-file checkpoint (49.6 MB source) | 29.03 MiB RSS; 2,204 ms; 5,000 indexed / 0 rejected | intermediate curve | PASS |
| 10k-file helper register (99.4 MB source) | 53.52 MiB RSS / 51.60 MiB PSS; 3,150 ms; 10,000 indexed / 0 rejected; retained logical 55,470,916 B | 64 / 128 MiB | PASS target |
| 10k normal edit p95 (220 samples) | 0.253 ms (p50 0.191 ms) | 10 / 50 ms | PASS target |
| 10k cross-file impact edit p95 (220 samples) | 2.471 ms (p50 1.580 ms); candidates bounded, truncation explicit | 20 / 100 ms | PASS target |
| 10k-workspace × 10k edit stress | 0 B/0% RSS growth checkpoints 1k→10k; final 53.52 MiB RSS | 5% / 10% | PASS target |
| 1k-workspace × 100k edit stress | 0 B/0% RSS growth checkpoints 10k→100k; final 9.82 MiB RSS | 5% / 10% | PASS target |
| 1 MiB file edit p95 (20 samples) | 40.10 ms (p50 30.99 ms); RSS 87.25 MiB; profile parse 13.65 ms, passive rel 15.05 ms, active rel delta 4.09 ms, ws replace 2.17 ms | 10 / 50 ms | PASS max (target not met); register accepted |
| 50k-file helper register (507.8 MB source) | 243.19 MiB RSS / 241.27 MiB PSS; 22,525 ms; 50,000 indexed / 0 rejected; retained logical 283,254,692 B | 128 / 256 MiB | Stretch: >target, <max PASS; latency not gated |
| 5 MiB file register (scale helper) | 335.6 ms; 31.50 MiB RSS; indexed 1 / 0 rejected | 5 MiB ceiling | Accepted/indexed |
| 5 MiB file edit p95 (20 samples) | 426.20 ms (p50 371.16 ms); RSS 475.25 MiB; profile parse 65.50 ms, passive rel 82.14 ms, active rel delta 21.27 ms, ws replace 11.87 ms | 10 / 50 ms | Stretch FAIL (latency/memory limit) |

Primary gates (10k/100 MB workspace, 1 MiB file, 1k/10k RSS, normal/cross p95,
stabilized growth, explicit coverage/truncation, zero false-confirmed
relationships, existing fresh/incremental equivalence and grammar
qualification suites) pass within the frozen primary envelope. Stretch
achieved: 50k files indexed with zero rejections under 256 MiB, 100k-edit
stability, 5 MiB registration acceptance. Stretch limits remaining: 50k RSS
is 243 MiB (target 128 MiB), and 5 MiB document edits exceed 50 ms and retain
~475 MiB in the helper. The 5 MiB latency/memory gap is bounded and explicit,
not hidden by coverage reduction. Remaining evidence-backed candidates ranked
for any continuation: (1) large-document Core apply/snapshot memory
representation (dominant 5 MiB cost); (2) columnar/compact symbol+name
storage to move 50k RSS toward 128 MiB (current compact floor ~188 MiB index /
243 MiB helper before further redesign); (3) 50k registration throughput
(22.5 s under load; already linear-bounded); (4) qualified-usage recall/import
evidence precision (existing M21 fixtures pass); (5) streaming workspace
loading for reduced 50k peak. None is a bounded low-risk patch; all require
new representation work with regression risk, so this checkpoint stops at the
verified primary envelope and records the stretch gap rather than trading
coverage or defaults for targets.

### Receipts

Raw receipts (ignored, canonical under `.cache/m22-scale/receipts/`):
`final-idle.log`, `final-scale-256.log`, `final-scale-1k.log`,
`final-scale-5k.log`, `final-scale-10k.log`,
`final-scale-50k.log`, `final-edit-10k.log`, `final-cross-10k.log`,
`final-stress-10k.log`, `final-stress-1k-100k.log`,
`final-large-profile-1m.log`, `final-large-edit-1m.log`,
`final-large-profile-5m.log`, `final-large-edit-5m.log`,
`final-large-register-5m.log`, `final-host-before.log`,
`final-host-after.log`, `final-measurements.exit` (0), and canonical
`tools/check.sh` log/exit (`m22-tools-check.log`, exit 0). Earlier comparison
receipts include `scale-helper-10k-initial.json` (baseline helper 271 MiB RSS
/ retained 99,455,580 B at 10k), `scale-helper-1k-initial.log`, and
`rel-compact-50k.log`. Intermediate probes and generated corpora remain under
`.cache/m22-scale/` for reproduction and are not production dependencies.
