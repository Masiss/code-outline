# M31 — System-wide Scalability & Core Evolution Scope (frozen before remediation)

**Baseline:** `ed09510` (M30 records; source identical to `849cfe4`/`93c3de1`).
Normative docs: `PRODUCT.md`, `DESIGN.md`, `ARCHITECTURE.md`, `AGENTS.md`.
M30 baseline/root causes: `docs/M30-REPORT.md`, `docs/M30-SCOPE.md`.
This document freezes workloads, boundaries, effective configuration and
qualification criteria **before** M31 remediation. No capability coverage or
feature default may be reduced to pass a gate.

## 1. Mandatory gates (all must PASS for M31 COMPLETE)

| Gate | Frozen measurement boundary / workload | Pass criterion |
|---|---|---|
| 50k workspace HWM | Helper `new_scaled` registration/sync of frozen `.cache/m22-scale/corpus-50k` manifest (50k files, ~507 MB source), VmHWM after completion; attribution also recorded for application `WorkspaceIndex` alone and compact `RelationshipIndex` alone | ≤128 MiB (131,072 KiB) |
| 5 MiB general edit end-to-end p95 | Helper `sync` on frozen 5 MiB `.cache/m22-scale/large-5m/src/large.js`, deterministic representative general-edit stream (identifier rename, literal edit, inserted/deleted declaration/line, call argument edit; all non-trivia, file stays ~5 MiB). Per-sample time is `Service::handle({"op":"sync","path":...})` after disk write, matching M30 helper boundary. Attribution separately recorded for core session edit, application runtime edit, relationship extraction/update, and checks. | ≤50 ms p95 over ≥20 samples |
| General edit p95 | Helper `edit-bench` on frozen 10k workspace `.cache/m22-scale/corpus-10k` (M22/M30 deterministic general-edit stream; ≥100 samples), measured sync end-to-end | ≤10 ms p95 |
| Cross-file impact p95 | Helper `edit-bench-cross` on same 10k workspace, sync response including cross-file impact, ≥100 samples | ≤20 ms p95 |
| Idle / 1k / 10k memory | Helper idle, 1k corpus, 10k corpus registration/sync peak VmHWM (M22/M30 `scale-helper`) | ≤16 / 32 / 64 MiB respectively |
| 100k edit memory growth | Existing M22 1k×100k and 10k×10k edit stress harness on current source (or bounded equivalent if harness must be rerun), VmRSS/VmHWM delta after 100k edits | ≤5% |
| Cooperative cancellation | Public core/application task API that accepts a cancellation token/flag checked at bounded work intervals; cancelled parse/analysis/relationship/check operation returns explicit `Cancelled`/cancelled coverage status, preserves previous committed state, and is covered by deterministic tests starting mid-work | Verified by tests (no silent partial result, no corruption, bounded stop latency) |
| Budget recovery | After a resource-budget failure (`ResourceExceeded`/`LimitExceeded`/truncated+certain statuses), a new/retried operation with larger or sufficient budget/config succeeds on the same or new session without corrupting source/state; verified by tests at core/application boundaries | Verified by tests |
| Correctness, freshness, regression contracts | `tools/check.sh` equivalent plus relevant serial grammar-dev/application/helper/extension suites on changed source; losslessness/freshness/stale classes preserved | PASS (existing contracts continue; no weakened tests) |

## 2. Stretch gates (attempt only after mandatory gates pass)

| Gate | Criterion |
|---|---|
| 50k workspace HWM | ≤64 MiB |
| 5 MiB general edit end-to-end p95 | ≤15 ms |
| General edit p95 | ≤3 ms |
| Cross-file impact p95 | ≤5 ms |
| 100k edit memory growth | ≤1% |

## 3. Representative general-edit stream (5 MiB)

Frozen script deterministic over the original file, cycling 20 samples:
1. rename a mid-file function identifier to same-length different identifier;
2. change a numeric literal to another same-length literal;
3. insert a new one-line declaration and then delete it on the next sample;
4. change a numeric call argument to another same-length argument;
5. rename the identifier back (restoring original naming pattern) while retaining
   exact byte length on every sample.
All edits are non-trivia and keep the document parseable JS; sample times record
only the helper `sync` round trip after the write (matching M30). Core/application
attribution uses the same edits. Frozen copy/script lives ignored under
`.cache/m31/`; corpus `.cache/m22-scale` inputs are not modified permanently
(restored after runs; receipts record before/after hashes).

## 4. Effective configuration

- Resource/helper scale: `Service::new_scaled` (`max_files=60_000`,
  `max_source_bytes=5_000_000`, `max_registered_files=60_000`, retained limit
  2 GiB as probe configuration); helper edit stream uses scale profile.
- Parser/application/helper built with `application` + `grammar-dev` (probe),
  matching M30; helper via its normal Cargo features.
- Host snapshots (load, memory, competing processes) recorded before/after each
  measurement batch; single-run/shared-host caveat applies, and any gate near a
  threshold is remeasured after load stabilizes.
- Root causes/optimizations are evidence-driven: phase attribution, allocation
  representation analysis, complexity review, incremental/ownership changes.
  Unchanged capability coverage and defaults are checked by regression tests.

## 5. Gate matrix maintenance

`docs/M31-GATE-MATRIX.md` is the living gate matrix for M31 (initial M30
baseline, then measurements after each verified checkpoint). Raw receipts are
ignored under `.cache/m31/receipts/`. A gate is not declared PASS until its
frozen workload/boundary has current-source evidence. M31 is COMPLETE only when
all mandatory gates PASS.
