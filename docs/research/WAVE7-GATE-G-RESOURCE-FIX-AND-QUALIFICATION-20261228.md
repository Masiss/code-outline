# Wave 7 — Gate G resource fix and integrated qualification (2026-12-28)

Development/integrated verification record; M32 remains **OPEN** overall because
formal Gate C/D/E/F requirements remain open/owner-blocked, but **Gate G is
PASS on the measured current source** with the evidence below.

## 1. Gate G 5 MiB helper spike root cause and fix

Profiling helper sync on the frozen 5 MiB JS workspace showed:
- Insert/delete-line edits were rejected by `incremental_outline_parse` (the
  previous soundness fallback for line insertion) and by compact
  `ActiveSnapshot::patch_token_edit` (token-only patcher), causing full
  relationship recomputation (~500–900 ms).
- Repeated-name identifier edits (e.g. `shared_0`/`shared_1` usage rename)
  were rejected by `token_edit`, also causing fallback.

Changes:
- Restored a **sound certified line-insertion/deletion certificate** in new
  `src/application/incremental_lines.rs`: line insertion is accepted only at a
  line boundary coinciding with an existing top-level declaration start (no
  declaration/documentation range may contain the position, nested/contained
  scopes rejected). Line inside block-comment/string still falls back (existing
  regression test `outline_line_insertion_inside_block_comment_falls_back`
  passes).
- Added compact active-snapshot line insertion/deletion patching in new
  `src/application/relationship/active_snapshot_lines.rs`, shifting compact
  declaration/usage/binding/import/export ranges and preserving `NONE`
  sentinel indices (the initial implementation exposed and fixed a
  `NONE - removed_count` corruption for repeated edits).
- `try_incremental_active` restores the active snapshot when a token patch is
  unsupported instead of silently dropping it.
- Same-length usage rename in `token_edit` now conservatively adopts the
  uniform target/evidence state of existing usages with the new name (rejecting
  only inconsistent states) instead of always falling back.
- New regression test
  `compact_scale_index_patches_line_insert_delete_and_usage_rename` covers
  insert/delete/repeated usage rename on the compact scale index.

## 2. Gate G resource remeasurement (current source)

Rebuilt release probes; receipts under ignored
`.cache/m32/receipts/gate-g-resource/` (Wave 6 prior preserved):

| Metric | Target | Measured | Verdict |
|---|---:|---|---|
| 5 MiB helper general-edit p95 | ≤50 ms | **31.80 ms** p95 (p50 23.71, max 224.18 cold first; HWM 193,900 KiB) | **PASS** |
| 5 MiB core / application p95 | attribution | 14.79 / 15.59 ms | recorded |
| 50k helper HWM | ≤128 MiB | 87,244 KiB (~85.2 MiB) | **PASS** |
| 50k application HWM | ≤128 MiB | 115,732 KiB (~113.0 MiB) | **PASS** |
| 10k general edit p95 | ≤10 ms | 0.69 ms | **PASS** |
| 10k cross-file impact p95 | ≤20 ms | 6.02 ms | **PASS** |
| Idle / 1k / 10k HWM | ≤16/32/64 MiB | 3,432 / 7,628 / 21,780 KiB | **PASS** |
| 100k edit memory growth | ≤5% | 0 B (HWM 8,032 KiB constant) | **PASS** |
| 5 MiB components attribution | — | check 24.35 ms, parse 56.68 ms, upsert 122.63 ms; 104,694 declarations, 0 findings | recorded |

Key receipt hashes: `helper-5m.json` sha256
`07469014ddf47b1316a2b67cc09c61c1e39a07de74eaf2ed113e825c1cdf1c1e`;
`5m-components.json` sha256
`a4d9f2a081c4b9303b023517ae7df6e20468a3a7beba78fdedbe0c905f88f9ec`;
`50k-helper.json` sha256
`881cd8932f6b95462de05df3f9f3617919e6562e355e003547e5708ac2a2aac0`;
`10k-edit.json` sha256
`5220e4ab086ef6bfa7ba89f332bd144e49ba4023a0d8d95a22a7169918655b6b`.

## 3. Integrated qualification suites

- Canonical `tools/check.sh`: **exit 0**; receipt
  `.cache/wave3/tools-check-wave7.log` sha256 `3e4ad5955d8e4e7629cfc6c961c5fd82585cfc482c51dc6fbffc84102634cbd6`.
- Full serial release grammar-dev suite
  (`cargo test --features grammar-dev --release -- --test-threads=1`):
  **exit 0 complete**; receipt `.cache/wave3/full-grammar-dev-release-wave7.log`
  sha256 `0956a87b107ced05baf54fb97f6b16a9fee20800fdc653ddc1d9d15313e06530`.
  Debug-mode full serial remains impractical (>30 min table-build targets);
  canonical gate still runs debug default/analysis/application suites and
  release grammar qualification.
- Full serial release application+grammar-dev suite
  (`cargo test --features application,grammar-dev --release -- --test-threads=1`):
  **exit 0 complete**; receipt
  `.cache/wave3/full-application-grammar-release-wave7.log` sha256
  `c2e15160101bab76cc01de5a2f7e98796c6ec15c3c4437a7ed8c404637dc85fb`.
  `m31_cancellation` edit tests now use deterministic pre-cancel polling
  (`new_after_polls(1)`) so release fast paths do not race the intended
  cancellation/rollback contract.
- Pi helper tests: **exit 0**; receipt `.cache/wave3/pi-helper-tests-wave7.log`
  sha256 `f3d88c5335e3a75be3e5fa028419767552527454e0f45ff2adbbced4b0a64ea2`.
- Pi extension tests (`node --test integrations/pi/extension.test.ts`): **17
  passed, 0 failed**; receipt `.cache/wave3/pi-extension-tests-wave7.log`.

## 4. Gate status

- **Gate G: PASS on current measured source** (canonical check, full serial
  release grammar-dev and application+grammar-dev suites, helper and extension
  tests, current-source resource remeasurement all pass).
- **Gate B**: valid/lossless/schema/incremental regression still 100% on frozen
  corpus; error recovery development comparator meets/exceeds baseline totals
  but lacks owner-confirmed formal rubric/oracle -> OPEN/NOT PASS.
- **Gate C/D/E/F**: formal independent corpora/oracles, owner-frozen
  comparator/workload contract, and out-of-tree package distribution/format
  decisions remain owner-blocked -> NOT MEASURED/OPEN. M32 remains **OPEN**.
