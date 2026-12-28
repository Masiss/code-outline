# Wave 6 — Gate F consolidation, Gate G regression, owner-contract blockers (2026-12-28)

Development evidence only; no formal PRODUCT gate or M32 status changed;
M32 remains **OPEN**.

## 1. Gate F consolidation / extensibility progress

- Shared recovery/validation ownership consolidated in
  `frontends/shared/{recovery_tokens,simple_recovery,simple_scan}.rs`,
  `document/generated_validation.rs`, and language-owned
  `python/generated/recovery.rs`; legacy JS/TS full-syntax body parsing lives
  in `javascript/parser/body.rs` while summary/projected plans retain compact
  raw bodies. Session and fresh item parsing now share the raw-aware recovery
  finalization hook (`GeneratedEntryAdapter::finalize_item_with_raw`), fixing
  stateless/session recovery parity for Go and generated Python.
- External frontend registration/validation evidence added to
  `tests/runtime_generality_second_language.rs` (2 passed): independent
  out-of-tree `TinyFrontend` registration, lookup, duplicate rejection,
  invalid external spec rejection with registry intact, shared-driver parse,
  and built-in registry isolation.
- Gate F remains **OPEN**: external generated-package artifact loading /
  distribution format does not exist (`build_package_artifacts` remains
  crate-internal), and dual legacy/generated JS/TS/Python plus unqualified
  component style embedding remain recorded debt. Implementing an out-of-tree
  runtime package format requires owner product/format decision.

## 2. Gate G integrated regression evidence

- Wave 5 canonical gate passed (`.cache/wave3/tools-check-wave5.log` sha256
  `f164f1175127d409c2801fe880ed59fc37184ae3a7ea791a91b71c747dbf6947`).
  Current Wave 6 canonical rerun receipt is recorded below.
- Frozen Gate B corpus regression on current source
  (`.cache/wave3/gate-b-wave6.json` sha256
  `94d1037ce441022bf0ade46b4af220e02300bb1b0996d0fda0e31e340f3b3134`):
  valid 108/108 Complete for all except unchanged C# 111/112 (99.1%);
  valid/malformed lossless/schema 100%; incremental 108/108 sequences and
  324/324 edits (C# now 112/112 and 336/336 after shared recovery finalization;
  C++ 135/135, 405/405).
- Full serial grammar-dev attempts exposed four test-contract/fixture issues
  and two real session parity bugs:
  1. `generated_frontend_long_edit_history_reclaims_old_snapshots`: same-token
     content reuse intentionally shares the structurally identical tree root;
     test now uses a width-changing edit so distinct snapshots are reclaimed.
  2. `real_js_incremental_edit_reparses_changed_item_and_reuses_others`:
     test now uses a width-changing edit (`40` -> `100`) so changed-item
     reparsing/reuse accounting is exercised instead of the same-token reuse
     fast path.
  3. Go generated session/fresh divergence after malformed edit: moved
     recovered function/method envelope conversion + synthetic-close recovery
     into the shared raw-aware adapter finalization hook.
  4. Python-generated session/fresh diagnostic and recovered-state fallback
     parity: shared adapter finalization now runs suite salvage in sessions
     too; test asserts explicit `recovered_state_conservative` fallback only
     when the previous state was non-clean, and `None` from clean states.
  All affected targets and remaining grammar-dev test targets were rerun and
  passed in targeted serial batches. A complete single-command full serial
  grammar-dev run was not repeated to completion because debug table-build
  targets alone take >30 minutes (`compact` 241 s, `coretree_stress` 306 s,
  `fused` 444 s, `kernel_contract` 301 s, `kernel_v0` 404 s, plus debug
  qualification); Gate G full serial remains **NOT COMPLETE / NOT PASS**.
  Receipts: `.cache/wave3/full-grammar-dev-wave6.log` sha256
  `847341866adfcf15c5ec9b83f44bc170203a7c6b93fb17709dfd805a19ca28ef`
  (stopped at stress failure before fixes), `.cache/wave3/remaining-quick-wave6.log`,
  `.cache/wave3/remaining-tail-wave6.log`, `.cache/wave3/remaining-tail2-wave6.log`.
- Resource remeasurement on current source (rebuilt release probes; host load
  average 8.22 at start, noisy host; receipts under ignored
  `.cache/m32/receipts/gate-g-resource/`, prior preserved in
  `gate-g-resource-a5cb006-prior`):
  - **5 MiB helper general-edit p95: 554.37 ms FAIL >50 ms** (p50 26.13 ms;
    repeated direct rerun p95 631.63 ms, p50 39.64 ms; outliers on insert/delete
    line edits; HWM 372,488 KiB).
  - core-5m p95 14.73 ms; app-5m p95 15.02 ms (attribution).
  - 50k helper HWM 87,364 KiB (~85.3 MiB) PASS ≤128 MiB; 50k application HWM
    115,680 KiB (~113.0 MiB) PASS; 10k edit p95 0.63 ms PASS; 10k cross-file
    p95 5.22 ms PASS; idle HWM 3,436 KiB PASS; 1k HWM 7,540 KiB PASS; 10k HWM
    21,992 KiB PASS; 100k edit growth 0 B PASS;
    5 MiB components check 24.9 ms / parse 58.6 ms / upsert 134.6 ms,
    104,694 declarations, 0 findings.
- Gate E development remeasurement on current source:
  latency `.cache/wave3/gate_e/latency_results.json` sha256
  `5e0ed97872b191caaccd3bfb07223f23f39b464f9bf2368a93e454a61b60861f`
  (worst-batch full median/p95 0.685/0.682, incremental 0.081/0.081, query
  0.368/0.370; zero query capture mismatches); memory `.cache/wave3/gate_e/memory_results.json`
  sha256 `d03cf2009828a9ceb668275ef016438c7fbb5cc2e246e71fb51e2c59c3459653`
  (all total/delta ratios <1; worst Go total 0.932/delta 0.911). Still
  development evidence only.
- Gate G remains **OPEN / NOT PASS** because the 5 MiB helper p95 gate FAILS,
  full serial grammar-dev is not completed in one run, and final integrated
  qualification contract remains owner-dependent.

## 3. Formal gates requiring owner-frozen contracts before PASS claims

- **Gate C**: independent ≥100 positive + ≥100 negative/ambiguous labeled cases
  per tier per language with independent oracle; currently only M32 pilot
  (3 languages, 96 cases) and targeted tests exist. Owner must freeze corpus,
  oracle labels/denominators, edit workloads, and per-language/capability
  reporting scope.
- **Gate D**: independent frozen L5a corpus/ON-OFF control, repair-fix
  validity set, and matched resource-overhead measurement contract; only pilot
  evidence exists.
- **Gate E**: final pinned comparator/coverage/computation contract, frozen
  representative workloads per language, error-recovery rubric formalization,
  and owner acceptance of the memory workload size/environment policy; current
  measurements are development evidence on temporary frozen `.cache/wave3`
  workloads.
- **Gate F/G**: runtime out-of-tree package distribution/format decision,
  dual-implementation disposition decision (legacy vs generated JS/TS/Python),
  final full-serial qualification scope/cost, and final resource matrix
  (including 5 MiB helper p95 threshold and host-load policy).

No gate is lowered or reclassified; formal verdicts remain NOT MEASURED / OPEN.
