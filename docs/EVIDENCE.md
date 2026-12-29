# Evidence and Reproducibility Register

> **Record only (non-normative).** Evidence/receipt register; authoritative guidance is in the four root documents. Do not rewrite historical identities.

Status: living index of source identities, report hashes, receipt bundles,
benchmark/qualification history, and evidence limitations for the M3
stabilization. Historical measurements are preserved with their original
conditions and are not rewritten to fit newer architecture.

## 1. Evidence policy and storage

- Frozen reports live in [archive/](archive/README.md); their byte-for-byte
  SHA-256 hashes are listed in §4. They retain historical paths/status wording.
- Raw receipts, logs, manifests, tarballs, and source checkpoints are kept under
  the ignored workspace cache
  `.cache/code-parser-20261215/phase12-20261217/receipts/<bundle>/`. `.cache/`
  is excluded by `.git/info/exclude`; these raw artifacts are **not in Git** and
  may be absent from a fresh clone. Reports/hashes in this file preserve the
  recorded identities; `tools/` and test probes provide the reproducibility
  path for new runs.
- No raw evidence was modified during documentation consolidation. Only report
  file locations moved into `docs/archive/`; operations that changed only docs
  do not invalidate M3 runtime results.
- Current verification commands/protocol are in [QUALIFICATION.md](QUALIFICATION.md)
  and [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md). Add new
  receipts/identities here rather than editing archived measurements.

## 2. Git and current source identity

| Identity | Value |
|---|---|
| Repository remote | `https://github.com/Masiss/code-outline.git` |
| Git history through M3 | `d84225a` initial crate → `9e84b71` analysis/feature-gate consolidation → `7001599` (`v0.1.0`, unified JS/TS pilot) → `b4ce579` 2026-12-16 handoff (last pre-M3 commit, `origin/develop`) → `cd13f40` M3 stabilization (`origin/main`) |
| M3 commit | `cd13f40d7be22c52e44bc34a3bd9be775abeaef5` — `feat: consolidate and stabilize parser framework` |
| Annotated tag | `m3-stabilized-framework` → tag object `0b0cc2a907fe18f228cd4d8955bc6edf6ac1e844` → commit `cd13f40d7be22c52e44bc34a3bd9be775abeaef5` |
| M4 commit | `6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0` — `feat: deliver M4 generalized parsing framework` (committed, tagged, pushed to `origin/main`) |
| M4 annotated tag | `m4-generalized-framework` → commit `6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0` |
| M3 commit content | 297 changed files (`+113,589 / −3,975`); 346 files verified equal to stabilized source checkpoint; no cache/build/receipt artifacts committed |
| Official source checkpoint | `.cache/.../receipts/stabilization-20261219/current-source-checkpoint.tar.gz` — SHA-256 `f0aad4699073d4878a779108dfdf496f356ef49d22800a243b149f9b54dcca20` (manifest: `source-manifest.sha256`, 350 entries; report hash: `report.sha256`) |
| M3 report | [archive/STABILIZATION-20261219.md](archive/STABILIZATION-20261219.md), SHA-256 `15573f5185f2d9012b88a6608a07b8dd5b520ab3f78ea968010d669522cd8094` |
| Toolchain recorded for M3-era receipts | `rustc 1.98.1 (48a229cea 2026-09-01)`, `cargo 1.98.1 (797e8a9bc 2026-08-05)`; toolchain/host details in each bundle's `toolchain-and-git.txt` |
| Post-M3 documentation consolidation | Documentation-only commit after `cd13f40`; source/grammars/tests/feature defaults unchanged. Do not use the docs commit as a runtime source identity. |

The source manifests inside older receipts include docs/README/AGENTS/MEMORY
files; after the documentation-only archival move they no longer all hash-match
the current working tree by design. Runtime source identity is unchanged from
M3 and validated by Git diff (docs-only changes). Verify checkpoint archives
against their own recorded `.sha256` files when present.

## 3. Source checkpoint chain (ignored receipt cache)

Each checkpoint is relative to
`.cache/code-parser-20261215/phase12-20261217/receipts/<bundle>/`; hashes were
verified against the `.sha256` files and archive contents where present.

| Bundle | Snapshot role | Archive SHA-256 | Report / SHA-256 |
|---|---|---|---|
| `consolidated-milestones-20261219` | M2-era pre-benchmark / with-harness / final | pre `158b5710ef630483d156339e7632925ea9550e265c0d2a2c1f41cc4ae8b125d8`; with-harness `55ce8b82326ccd1eef356e9d8bdfffb2963f6d0db353220ad0c4b1ad8489e7fd`; final `fb0b928b3dbd1ffe8901be096304e06deeb4a15dd84f50a1d7aa5f6d84e3f9f2` | `CONSOLIDATED-MILESTONES-COMPARISON-20261219.md` — `60f9ffd6d88a44334efb401ac5d6e9e99a7d1eec8108aaeca1cd52ab08ccee20` |
| `consolidated-followup-20261219` | Follow-up pre-benchmark / final | pre `e7d29495961654a2497c9939e6fd960cf3f342c458d5184f17a4672332123f0a`; final `c93319ffe8cfbc9b160f62e80e3c9226043c351c6340b511d5d5f21b4c26250a` | `CONSOLIDATED-FOLLOWUP-20261219.md` — `3e5eddc7c14e150bbff30c3d3d7f16a3e9758257e6e33ce72418ec3baa9c92a3` |
| `transparent-cache-and-real-world-20261219` | Cache + initial real-world coverage | `3c5f0e05fe850d740ef58424859c62cdd97964683941a3a5cff2bb8e3e12733f` | `CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md` — `e45cccf15937b60106569778330615fb143e65cedcc32ede5099e6718329b7d8` |
| `real-world-js-modern-20261219` | Modern JS subset / table cleanup | `5ae230436ef30585792caa76c33934847a292c9ee9f25e047853276b3056a746` | `CONSOLIDATED-REAL-WORLD-JS-20261219.md` — `653cf300a27294c3dd085552d3bd9481978c91132a8946d826099e061351a3d7` |
| `contextual-terminals-and-python-modern-20261219` | Contextual terminals + Python modern | `f65f791388d14303c14850d7b898dd84539edf97d47bddd33e9e7d040bebb023` | `CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md` — `8b21cdf7b2ad2fe4ac3e344693aa603e84c1a4c07d63bc190877a0c8e988a51f` |
| `structural-consolidation-and-nested-interpolation-20261219` | M2-final / review baseline | `6d5fbb8be0d28f5f98dfbcb9e2380c52fd8336ca51b35becaec6ef7a9511df70` | `CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md` — `f781342614becf779caa94c5af2802ab45c000604f2775b4ffbac0effdbc6c58` |
| `stabilization-20261219` | M3 stabilized source | `f0aad4699073d4878a779108dfdf496f356ef49d22800a243b149f9b54dcca20` | `STABILIZATION-20261219.md` — `15573f5185f2d9012b88a6608a07b8dd5b520ab3f78ea968010d669522cd8094` |

Historical source availability caveat (recorded in
[CONSOLIDATED-MILESTONES-COMPARISON-20261219](archive/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md)):
M0/M1 source snapshots were not found in the workspace/git/cache; their rows are
frozen raw log references, not reruns. Earlier test receipts under
`baseline-20261217`, `final-20261217`, `integrated-qualification-20261218`, etc.
retain their own manifests/logs/checksums where present, but there is no
single uniform checkpoint archive for every phase.

## 4. Frozen archived report hashes

All 30 archived reports below match their pre-archive content byte-for-byte
(verified against `HEAD:docs/<name>` before the documentation commit). This
includes the M3 report and architecture review.

| Archived report | SHA-256 |
|---|---|
| `ARCHITECTURE-DEBT-AUDIT-20261217.md` | `33cb4acfe43170b18747f81c9270f11aa73ff6ab26f853d653fc001357d7bb1d` |
| `ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md` | `8c67fd5fd193384e6109b55938d3ef77f0530a1f991255b9a5d2882bcaf375f1` |
| `CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md` | `8b21cdf7b2ad2fe4ac3e344693aa603e84c1a4c07d63bc190877a0c8e988a51f` |
| `CONSOLIDATED-FOLLOWUP-20261219.md` | `3e5eddc7c14e150bbff30c3d3d7f16a3e9758257e6e33ce72418ec3baa9c92a3` |
| `CONSOLIDATED-MILESTONES-COMPARISON-20261219.md` | `60f9ffd6d88a44334efb401ac5d6e9e99a7d1eec8108aaeca1cd52ab08ccee20` |
| `CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md` | `561c334c862dcf4f1954b9704da437c48ab4d0906cbdaa684b4e47d54889b517` |
| `CONSOLIDATED-REAL-WORLD-JS-20261219.md` | `653cf300a27294c3dd085552d3bd9481978c91132a8946d826099e061351a3d7` |
| `CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md` | `f781342614becf779caa94c5af2802ab45c000604f2775b4ffbac0effdbc6c58` |
| `CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md` | `e45cccf15937b60106569778330615fb143e65cedcc32ede5099e6718329b7d8` |
| `CORE-DESIGN.md` | `5dbf1c60585ab27598918dc83ef91d37affb5021a0808c1a670c567af6fc5dfe` |
| `CORE-IMPLEMENTATION-20261216.md` | `d71b5c0d54739aac1a3e31211afe8231bc4bfcb74ecf628db70a04cc14754475` |
| `CORE-INDEPENDENT-REVIEW-20261216.md` | `95d28c8fe116aba5d104875343c89cd0501a2a9ff2cc9f3d14a6251d77a4a0f2` |
| `CORE-PLAN.md` | `0e33fefba652db7674d3e20a09786683e9126b18dacce71e1794a07121df162e` |
| `CORE-QUALIFICATION-20261217.md` | `3d2ca5f3292f63b1649c6897ae080d95f9db6b2a73d98dd081f090492c236548` |
| `CORE-QUALIFICATION.md` | `d12f9a8789aa624a019c1d97c200a28920cb461c31be010021a9ec50804021e6` |
| `CORE-REVIEW-20261216.md` | `07123daa9b51d72f7384a43155e5d2d4c1e740d932fbeadbe1afdff7eb31a53e` |
| `CORE-ROADMAP-20261217.md` | `7546f307e7c56a6bee7607c4a8056eca95173ca83ec9bd6bc70705c37358533e` |
| `CORETREE-JS-FEASIBILITY-20261217.md` | `d8f7706ee791136189ec56e45fdaad71ae40dbd730a8d8825ac496b4400eac5e` |
| `CORETREE-JS-STAGE45-20261217.md` | `f21c8950b58bd5338499f9dd660a039c32af231554cd5e5deb0b79e5e3f7609b` |
| `CORETREE-JS-STAGE6-20261217.md` | `2b26001c1ba435d6829cbd46efb946a454f8b7f04570d589ef8ca6124c9ff060` |
| `HANDOFF-20261216.md` | `22e018653f74ed782c698c55d28bc957ba7a979eb572cdfc30296eb55e7477dc` |
| `HANDOFF-20261217.md` | `84d02fa6004717dfbe222a570018bc393156391479b4b4592c5433cd72b71708` |
| `PHASE12-ARCHITECTURE-AUDIT-20261217.md` | `1cb8957cb7990c1feeafe63b553b6346d68076890fbdf9ca3896e927e39683bf` |
| `PILOT-UNIFY-JS-20261216.md` | `f3a8b2c6737d97d6f3626c5cd36878f2c2783d079135da801e837e2c93720e3e` |
| `RUNTIME-INFORMATION-DENSITY-PYTHON-20261218.md` | `47d0549f35326abdc5c8ff488596e4311ed85c3dda842ef33b6dee7367f89f8f` |
| `RUNTIME-REPRESENTATION-AND-GENERALITY-20261218.md` | `5fcd6d4ffebfe94883d1e5fce237cf9df5996fe288d029aa792f94bc72f0fa33` |
| `RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md` | `4c8c737e88f9f5e3f67fa6d5b53589977fab7df4690160964248575137a56903` |
| `SEMANTIC-REPRESENTATION-RESEARCH-20261218.md` | `cc1aa12c907648d41acb06e0d606b4ffcb0f718d83888bda7f940bc5ac36d866` |
| `STABILIZATION-20261219.md` | `15573f5185f2d9012b88a6608a07b8dd5b520ab3f78ea968010d669522cd8094` |
| `TREE-SITTER-STUDY-20261217.md` | `41fabbcbf9c4f6d2e632c84a71dcb5476aac5b9242caa7666c5078df43e6f140` |

## 5. Receipt bundle inventory

43 receipt bundles were present under
`.cache/code-parser-20261215/phase12-20261217/receipts/` at M3 close:

```text
architecture-consolidation-20261219
attribution-20261217
baseline-20261217
consolidated-followup-20261219
consolidated-milestones-20261219
contextual-terminals-and-python-modern-20261219
coretree-direct-construction-20261217
coretree-direct-profile-20261217
coretree-feasibility-20261217
coretree-js-feasibility-20261217
coretree-js-stage45-20261217
coretree-stage6-measurement-20261217
e1-canonical-f3-opt-20261217
e1-direct-closure-stress-20261217
e1-f2-opt-20261217
f2-unary-closure-matched-20261217
f3-integrated-workloads-20261218
f3-qualification-followup-20261218
final-20261217
fused-compact-20261218
fused-table-build-qualification-20261218
glr-recovery-incremental-20261217
integrated-completion-validation-20261218
integrated-qualification-20261218
iteration-close-baseline-20261218
kernel-hw-counters-20261217
kernel-v0-ab-20261217
kernel-v0-f3-stress-20261217
p1-core-opt-20261217
p1-core-opt2-20261217
post-consolidation-20261217
real-world-coverage-20261219
real-world-js-modern-20261219
representations-20261218
runtime-density-python-20261218
runtime-representation-generality-20261218
scaling-redundancy-20261217
semantic-profile-scaling-20261217
semantic-representation-research-20261218
stabilization-20261219
stage6-checkpoint-20261218
stage6-qualification-20261218
structural-consolidation-and-nested-interpolation-20261219
transparent-cache-and-real-world-20261219
```

Common receipt contents vary by bundle: commands/configuration, host and
pressure snapshots before/after, raw stdout/stderr, `/usr/bin/time -v` stats,
source manifests, toolchain/git snapshots, `SHA256SUMS`/`.sha256` files, and
sometimes source checkpoint tarballs. Structural/work/memory equality logs are
deterministic evidence; timing values are host-conditioned.

## 6. Benchmark history and caveats

| Phase / report | Key recorded outcomes | Conditions / interpretation |
|---|---|---|
| Phase 12 baseline qualification ([CORE-QUALIFICATION-20261217](archive/CORE-QUALIFICATION-20261217.md)) | Core contracts/qualified bounded scope; historical F2/direct-codegen and F3 experiments documented; top closeout banner records bounded-scope F2 PASS/Phase 12 complete at that date | Shared host, `powersave`, pinned CPU 19 where noted; historical gate claims are **not** M3 stable-host hardware certification. Later review says F2/F3 stable-host gates/open limitations are not waived |
| Semantic representation research ([SEMANTIC-REPRESENTATION-RESEARCH-20261218](archive/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md)) | Clean whole-document path, zero-copy input trade-off (latency +2.7–4.0% for allocation −32.9%/peak extra −40.9%), recovered prefix reuse, allocation/peak reductions | Shared/unpinned; zero-copy A/B matched 64 interleaved runs, 6 KB; not all changes additive. Source checkpoints for this phase are not uniformly archived |
| Runtime representation/generality ([RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218](archive/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md), [CONSOLIDATED-PERFORMANCE-BASELINE-20261218](archive/CONSOLIDATED-PERFORMANCE-BASELINE-20261218.md)) | Interned runtime footprint win (~60% JS subset, ~83–87% stress grammars), recognition fusion advantage reduced from 2.05× to ~1.15×, semantic fused ~6% slower than reference, grammar-tier steps +54%/reductions +88% on unchanged JS source, expanded projection/session gaps observed | Matched/shared-host diagnostics; not additive with prior ratios. M0/M1 sources unavailable; closeout baseline frozen |
| M0/M1/M2 comparison ([CONSOLIDATED-MILESTONES-COMPARISON-20261219](archive/CONSOLIDATED-MILESTONES-COMPARISON-20261219.md)) | Generated/procedural JS ratio ~1.67× versus M1 1.43× explained by extra transparent productions (retained tree bytes/nodes unchanged while steps +54.3% and reductions +88.3%); per-reduction F3 reference 267→156 ns; M2 vs M1 absolute run differences confounded by procedural/host drift | Shared unpinned host, `grep`/desktop load; historical M0/M1 source unavailable; do not form cumulative speedup. Final checkpoint `fb0b928b...` |
| Follow-up contract closure ([CONSOLIDATED-FOLLOWUP-20261219](archive/CONSOLIDATED-FOLLOWUP-20261219.md)) | Expanded valid fixtures Complete/0 diagnostics/lossless initial+session parity; M2 → follow-up common medians: JS Full 3.767→2.779 ms (−26.2%), JS Outline 4.934→2.784 ms (−43.6%), Python Full 1.799→1.299 ms (−27.8%), Python Outline 2.773→1.300 ms (−53.1%), expanded JS/Python Full −31.8%/−27.3%; fused storage became 80.1% dense JS (64,760→97,864 B) as an explicit density/layout trade-off; semantic fused ~6.7% slower than reference in stage probe | Shared-host cross-window ratios (report notes host drift); matched stage/recognition evidence only. Final checkpoint `c93319ff...` |
| Transparent-tail cache + real-world ([CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219](archive/CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md)) | Same-process paired cache A/B: JS 24,320 B 1,605,813→1,399,283 ns (0.785×), Python 30,976 B 2,202,863→1,956,483 ns (0.887×); rejected after-every-reduction variant ~0.88×; cache adds no heap/static table bytes (~6 KiB stack). Current-vs-follow-up matched window: common JS Full 2.779→2.458 ms, JS Outline 2.784→2.412 ms, Python Full 1.299→1.120 ms, Python Outline 1.300→1.160 ms, expanded JS Full 3.725→3.256 ms; semantic fused/reference in-window 0.971× (previously 1.067×) | 21 alternating samples; shared host with host snapshots; cross-window absolute drift; template literal initially opaque/Partial (later superseded by nested structural work) |
| Modern JS + contextual grammar cleanup ([CONSOLIDATED-REAL-WORLD-JS-20261219](archive/CONSOLIDATED-REAL-WORLD-JS-20261219.md)) | JS modern fixture Complete; grammar reduction removed duplicated statement tower; intermediate table growth documented (`js_subset` 257→464 states before contextual cleanup), boundary-bug fix, full grammar-dev 281 passed/21 ignored | Shared/noisy host; intermediate 464-state footprint later reduced by contextual capability; not a final footprint claim for later source |
| Contextual terminals + Python modern ([CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219](archive/CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md)) | Grammar/table reduction after contextual capability: JS 464→362 states, 246→187 productions, compact 62,492→46,266 B, codegen 98,393→71,383 B; Python expanded to 349 states/90 terminals/82 NT/213 prod, compact 46,726 B; matched parse within ±~6%; contextual scalar/fused overhead ~10% noted; F3 semantic-profile bug caught/fixed | Five paired windows for table stats, shared host build-time variance; final affected/targeted batches passed, report states no monolithic full grammar-dev run after final bitmask optimization (superseded by structural/M3 full runs) |
| Structural consolidation + nested interpolation ([CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219](archive/CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md)) | Shared JS/Python structural scan/cuts; nested JS templates and Python f-strings Complete/lossless/session parity; check.sh 389 passed/4 ignored; full grammar-dev 287 passed/21 ignored; Tree-sitter accepts all 8 real-world supported/gap/modern/template/f-string fixtures; paired prior/current timings 1.05–1.13× (no demonstrated speedup) | Shared noisy host (unrelated 99.5% CPU grep); equivalent structural equality; no speedup claim. Final checkpoint `6d5fbb8b...` (review baseline) |
| M3 stabilization ([STABILIZATION-20261219](archive/STABILIZATION-20261219.md)) | 389 passed/4 ignored in `check.sh`; 288 passed/21 ignored full grammar-dev; no-default/deslop pass; cold init JS 3.609→2.064 ms (0.572×), Python 2.715→1.869 ms (0.688×); 43 structural/work/memory lines equal baseline; 18-process alternating timing mostly 0.931–0.980×, JS Full 1.023× with overlapping ranges; concurrency 0.962–1.063× | Single cold sample per source; shared unpinned host; structural/work/allocator equality stronger than timing; no speedup claim. Source `f0aad469...` / commit `cd13f40` |
| M4 working tree — language packages + Go ([M4-LANGUAGE-PACKAGE-AND-GO-20261220](archive/M4-LANGUAGE-PACKAGE-AND-GO-20261220.md)) | check.sh PASS (389 passed/4 ignored; 7/7 qualification; package hygiene); full grammar-dev PASS (295 passed/22 ignored); no-default PASS; Go `go/parser` oracle PASS (manual ignored test); deslop default/grammar-dev PASS; static package/table round-trip freshness PASS including Go; no runtime performance benchmark claimed | Source checkpoint `262a99f944d70be46198808dc17db2963eca826b4a5581bf1f5460ec0df7965c`; report SHA-256 `e71da3c3b7a01e94b7e314506339ac43fff331fdf4c547a477893c2c31c12d7a`; receipt `.cache/code-parser-20261215/m4-20261220/` |
| M4 continuation — stateful checkpoints + artifact init ([M4-STATEFUL-AND-ARTIFACT-20261220](archive/M4-STATEFUL-AND-ARTIFACT-20261220.md)) | check.sh PASS (389 passed/4 ignored; qualification 7/7); full grammar-dev PASS (297 passed/24 ignored across 45 suites); no-default PASS; deslop default/grammar-dev PASS; artifact-init alloc calls -67.6% to -72.2% (979-1,002), peak bytes -20 to -26 KiB; checkpoint 6-edit resumed actions -29% but allocated bytes +29-39%; generated_tables 16,071 → 14,789 lines | Shared noisy host; allocation/work counters deterministic, latency inconclusive; no speedup claim; F2/F3 OPEN. Receipt `.cache/code-parser-20261215/m4-deep-20261220/`; report SHA-256 `16a31edcf5b3392d60a9813a29997c94c3632f42bf702190131e6b9abc7d55f9` |
| M4 allocation attribution ([M4-RETAINED-ALLOCATION-20261220](archive/M4-RETAINED-ALLOCATION-20261220.md)) | check.sh PASS (389 passed/4 ignored; qualification 7/7; hygiene); full grammar-dev PASS (297 passed/25 ignored across 45 suites); no-default PASS; deslop default/grammar-dev PASS (`ok: true`, 0 diagnostics); retained checkpoint bytes at open -65.5 to -68.5%; continuation edit2/edit7 bytes -18.2 to -26.1%; item projection bytes -24.7 to -37.6%; JS incremental-lex bytes 120,703 → 41,609 (-65.5%) with Python/Go small headroom overhead; chunked sequence snapshot rejected | Single-run serial release probes on shared noisy host (load average 3.92-6.04); allocation/work counters deterministic, latency inconclusive; no speedup claim; F2/F3 OPEN. Receipt `.cache/code-parser-20261215/m4-final-20261220/`; report SHA-256 `7c279e7e661d13319ab87e9728b13bcc695e320a003003598cdfbd1a82ef316d`; source checkpoint `cca26451f8a146eeb56f9434177b37f742d5e10664eae91362ff665c14d88734` |
| M4 closeout audit ([M4-CLOSEOUT-20261220](archive/M4-CLOSEOUT-20261220.md)) | **M4 READY FOR CLOSEOUT** (uncommitted, no tag/default change); check.sh PASS (389 passed/4 ignored; qualification 7/7; hygiene); full grammar-dev PASS (297 passed/25 ignored across 45 suites); no-default/deslop PASS; Go `go/parser` 1/1, Python AST/stdlib 2/2 (64 files), Tree-sitter JS/Python probe PASS; matched M3→M4 consolidated probe PASS both assertions with identical table digests/invariants; retention audit added leading-trivia heap + allocation-free evidence scratch; F2/F3 OPEN | Shared noisy host; latency inconclusive; no speedup claim; receipt `.cache/code-parser-20261215/m4-closeout-20261220/`; report SHA-256 `c1d77043f755f78c97b87b11ea242a15a0a328f789b4eae7ca84b4a861eb164c`; source checkpoint `128f0799b13a3f5f3795f11bdc99cb6b2449c966f37c971de569affda0687b33` |
| Post-M4 core-hardening audit ([CORE-HARDENING-20261220](archive/CORE-HARDENING-20261220.md)) | Post-M4 hardening increment on top of M4 (no new milestone tag/default change); check.sh PASS (389 passed/4 ignored; qualification 7/7; hygiene); full grammar-dev PASS (301 passed/25 ignored; 45 integration targets + library); no-default PASS; deslop default/grammar-dev PASS (`ok: true`, 0 diagnostics); package resolver reserved-id/recovery-coherence fixes + artifact schema validation; 3 adversarial package tests + 1 cross-frontend provenance test; no latency/speedup claim; F2/F3 OPEN | Report SHA-256 `87490f3c7eff870acce12e5335f441173d763af0c6bceb38b5d90507ccc9e5c3`; receipt `.cache/code-parser-20261215/core-hardening-20261220/` |
| Post-M3 docs consolidation | Documentation-only changes: archived reports verified byte-for-byte, canonical links/inventory rewritten, root docs reconciled | No runtime tests/measurements required or re-run for code (none changed); link/consistency/hash checks recorded in [QUALIFICATION.md](QUALIFICATION.md) §Post-M3 documentation consolidation check | Documentation-only changes: archived reports verified byte-for-byte, canonical links/inventory rewritten, root docs reconciled | No runtime tests/measurements required or re-run for code (none changed); link/consistency/hash checks recorded in [QUALIFICATION.md](QUALIFICATION.md) §Post-M3 documentation consolidation check |

## 7. Qualification history summary

| Date/phase | Recorded verification scope | Link |
|---|---|---|
| 2026-12-16/17 | Early implementation/qualified core, fuzz/incremental/GLR/predeclared protocol and E1 experiments; test counts vary by checkpoint | `archive/CORE-QUALIFICATION.md`, `archive/CORE-QUALIFICATION-20261217.md` |
| 2026-12-18 | Semantic/runtime research, integrated/recovery/depth boundary validation, generated Python/JS stage qualification; targeted logs often used instead of a clean monolithic run | `archive/SEMANTIC-REPRESENTATION-RESEARCH-20261218.md`, `archive/RUNTIME-*`, receipts `integrated-qualification-20261218`, `f3-qualification-followup-20261218`, `stage6-qualification-20261218` |
| 2026-12-19 follow-up | `check.sh` pass; full grammar-dev 275 passed/21 ignored; no-default/deslop pass | `consolidated-followup-20261219/README.md` |
| 2026-12-19 real-world JS/contextual | 281 passed/21 ignored after JS modern; later targeted batches after contextual fix; intermediate runs not directly comparable counts due added tests | `real-world-js-modern-20261219/README.md`, contextual report §6 |
| 2026-12-19 structural | `check.sh` 389 passed/4 ignored; full grammar-dev 287 passed/21 ignored; no-default/deslop; Tree-sitter 8-fixture probe | `CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md` |
| 2026-12-19 M3 stabilization | `check.sh` 389 passed/4 ignored; full grammar-dev 288 passed/21 ignored; no-default/deslop; package hygiene; final source checkpoint `f0aad...` | [QUALIFICATION.md](QUALIFICATION.md), `stabilization-20261219/README.md` |
| 2026-12-20 M4 language package + Go | `check.sh` 389 passed/4 ignored; full grammar-dev 295 passed/22 ignored; no-default/deslop; Go `go/parser` oracle manual PASS; package freshness; source checkpoint `262a99...` | [QUALIFICATION.md](QUALIFICATION.md), [M4 report](archive/M4-LANGUAGE-PACKAGE-AND-GO-20261220.md), `m4-20261220/` |
| 2026-12-20 M4 continuation | `check.sh` 389 passed/4 ignored; full grammar-dev 297 passed/24 ignored across 45 suites; no-default/deslop; freshness; artifact init alloc calls 1,002/979/1,000; checkpoint actions -29% with documented memory trade-off | [QUALIFICATION.md](QUALIFICATION.md), [continuation report](archive/M4-STATEFUL-AND-ARTIFACT-20261220.md), `m4-deep-20261220/` |
| 2026-12-20 M4 allocation attribution | `check.sh` 389 passed/4 ignored; full grammar-dev 297 passed/25 ignored across 45 suites; no-default/deslop (`ok: true`); freshness; node accounting retained dedup; projection/lex allocation reductions; chunked snapshot rejected | [QUALIFICATION.md](QUALIFICATION.md), [allocation report](archive/M4-RETAINED-ALLOCATION-20261220.md), `m4-final-20261220/` |
| 2026-12-20 M4 closeout audit | `check.sh` 389 passed/4 ignored; full grammar-dev 297 passed/25 ignored; no-default/deslop; Go/Python/Tree-sitter oracles; matched M3→M4 probe; retention accounting audit fixes; M4 READY FOR CLOSEOUT with F2/F3 OPEN | [QUALIFICATION.md](QUALIFICATION.md), [closeout report](archive/M4-CLOSEOUT-20261220.md), `m4-closeout-20261220/` |
| 2026-12-20 Post-M4 core hardening | `check.sh` 389 passed/4 ignored + qualification 7/7; full grammar-dev 301 passed/25 ignored; no-default/deslop both ok 0 diagnostics; package reserved-id/recovery/schema validation fixes; adversarial package/provenance tests; core ready for autonomous in-tree extension (no isolation/plugin ABI; F2/F3 OPEN) | [QUALIFICATION.md](QUALIFICATION.md), [hardening audit](archive/CORE-HARDENING-20261220.md), `core-hardening-20261220/` |

Counts are not monotonic across phases because suites/tests were added or
reorganized. Manual/ignored probes, Python AST and Go `go/parser` oracle checks, and
Tree-sitter comparisons are not part of default Rust pass counts unless
explicitly run; see
[QUALIFICATION.md](QUALIFICATION.md).

## 8. Known evidence gaps and unresolved discrepancies

- **Raw receipts are local-only and excluded from Git.** A fresh clone has
  reports/documentation but not `.cache/` logs/tarballs. Re-running manual
  probes requires their environment/tooling; some historical logs cannot be
  regenerated byte-identically (host/order/time). This is a reproducibility
  limitation, not hidden evidence.
- **M0/M1 historical source snapshots are unavailable** per the consolidated
  milestone receipt; their numbers are reference logs only and no cumulative
  speedup multiplier is valid.
- **F2/F3 gate wording differs by historical date/scope.** The archived
  2026-12-17 qualification report's top closeout banner records bounded-scope
  F2 PASS/Phase 12 complete; later 2026-12-19 architecture review/project
  baseline explicitly keeps F2/F3 stable-host gates and open qualification
  limitations unwaived. [QUALIFICATION.md](QUALIFICATION.md) treats formal M3
  stable-host gates as OPEN for release claims. Do not flatten these into one
  timeless claim.
- **Shared-host timing limitations:** host load/order effects were recorded in
  receipts; absolute cross-window latency and cumulative speedup claims are
  invalid. Independent probes count different things (recognition, semantic,
  full trees, table build); compare matched probes only.
- **Intermediate verification gaps are explicit:** contextual report did not
  rerun a monolithic full grammar-dev suite after its final bitmask fix;
  subsequent structural/M3 runs supplied final full-suite evidence. Earlier
  reports have their own caveats preserved in archive.
- **Archived links/path strings** refer to pre-archive `docs/...` layout and are
  intentionally unchanged to preserve report hashes. Use
  [archive/README.md](archive/README.md) to map names.
- **M3 manifest vs current docs:** source manifests/hashes from the frozen M3
  source are valid for the checkpoint archive; current docs/README/AGENTS/MEMORY
  have changed in this documentation-only consolidation. No stale historical
  values should be "fixed" in archive.

## M5 capability increment (2026-12-20, working tree)

- **Baseline:** `code-outline` `981eba35ef63244b1c630e82837e1fd012793a43`;
  Tree-sitter reference clone commit
  `e1cd46a8f2b029821a8bbd049b56d436bf37ce37` (grammar-dev crate baseline:
  tree-sitter-javascript/python/go 0.25.0 with git SHAs recorded in the M5
  audit).
- **M5 audit/frozen scope:** `docs/archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md`
  SHA-256 `5bded09dc33d7872732c23d8b3ceef1895a6fff0159eade686ee5caa6663f5ac`.
- **M5 qualification report:** `docs/archive/M5-QUALIFICATION-REPORT-20261220.md`
  SHA-256 `d1c3ff50e921928da8da04d7f05698121e4d23d273fbea919c0a6506e46e0ded`.
- **Frozen real-world corpus hashes:** `tests/fixtures/m5/SHA256SUMS` SHA-256
  `8e55b5730d922be3c433bc6f5fa4f78fbfcdd0b65ba636f938aace44287f86dc`
  (3 JS, 4 Python, 1 Go licensed files; see `tests/fixtures/m5/README.md`).
- **Source checkpoint manifest:** `.cache/m5-20261220/receipts/source-manifest.sha256`
  SHA-256 `8c97768750d4617260249b7e7b4177fe7df6d21e464e8e5b165536920e2ab799`
  (ignored raw receipt; covers `src/`, `grammars/`, `tests/`, `examples/`).
- **Receipt bundle:** `.cache/m5-20261220/receipts/` (`check.log`/`check.exit`
  exit 0, `full_grammar_dev.log`/exit 0, `no_default.log` exit 0,
  `python_oracle.log`, `go_oracle.log`, `deslop_default.json`,
  `deslop_grammar.json`, `report.sha256`, source manifest).
- **Verification:** `tools/check.sh` PASS (default 183+2 ignored, analysis
  202+2 ignored, qualification 7/7); full grammar-dev serial PASS 310 passed /
  0 failed / 25 ignored; no-default PASS; Python/Go reference oracle ignored
  tests PASS; deslop default/grammar-dev `ok: true`/0 diagnostics; doc link
  check PASS. M5 implementation commit/push: `cd2365158b7c5217f67e6684b850eee78368a1a8`.
  M5 final status **IMPLEMENTATION READY**, no milestone tag.
- **Gate C formal attempt (2026-12-22):** `docs/archive/M5-GATE-C-QUALIFICATION-20261222.md`
  SHA-256 `ab0aef6e2e85f62c1764e451d6b59a8d4a952325fd1f6c3c03056f34c9d1b967`.
  Predeclared plan, 77 child conditions, 300 timed samples/condition, valid
  stable-host guard (load1 max 1.50; CPU/memory/IO PSI within limits); all
  correctness checks passed. Full-parse median/p95 and two advantage metrics
  passed, but per-frontend non-regression failed for `go-generated` incremental
  median 1.994x / p95 2.184x and `javascript-generated` peak-memory delta
  1.431x. Evidence: `.cache/m5-gate-c/PRE-DECLARATION.md` SHA-256
  `6986bfd4c872f808e2038a8b6de13cc8464d1de07d39231e1515acfa2d33e328`,
  `.cache/m5-gate-c/summary.json` SHA-256
  `a176abfe97b7b77e9ccfd2203db398619b0150554dff51b526022400353f4659`,
  `.cache/m5-gate-c/SHA256SUMS.txt` SHA-256
  `10b9a6330e0ece3b858f368a84c62f38337c5cb06165819440b0249342e245ad`.
  Gate C remains **OPEN / NOT PASS**; F2/F3 remain OPEN; no threshold/workload/
  implementation/default change and no M6/tag.

## M5 final Gate C remediation (2026-12-22)

- Final bounded qualification report:
  `archive/M5-GATE-C-REMEDIATION-20261222.md`, SHA-256
  `ff74e5bb32a0fd87160570a4ca31453cf43f5998c799d009e0b1efa45d464eee`.
- Frozen predeclaration SHA-256:
  `6986bfd4c872f808e2038a8b6de13cc8464d1de07d39231e1515acfa2d33e328`;
  frozen workload manifest SHA-256:
  `4a3449671addc3ae6b79cdfdacfbaac617012195a884ae0b580abad3f5cf0755`.
- Final raw batch: `.cache/m5-remediation-20261222/final_receipts/` (77
  conditions; no nonzero exits); analyzed summary:
  `.cache/m5-remediation-20261222/final_summary.json`; artifact manifest:
  `.cache/m5-remediation-20261222/final_manifest.txt`, SHA-256
  `2dc888be7f25dc7c549585c9e5bfadb6eeb2706875421518825c6d2197f2238b`.
- Final Gate C is NOT PASS: Go generated incremental median/p95 1.956x/1.602x;
  JS generated peak-memory delta 1.562x; Go generated peak-memory delta
  1.1105x. Independent advantages pass; see the report for complete results,
  host guard, verification and interpretation. M5 is not COMPLETE.


## M6-WP1/WP2 generated frontend qualification (2026-12-22)

- Scope and gate definitions: `ROADMAP.md` (M6-WP1 Go function types and
  M6-WP2 Python class patterns). Both scoped work packages pass; M6 as a whole
  remains open.
- Source fixtures: `tests/fixtures/real_world/go_function_types.go` and
  `tests/fixtures/real_world/python_class_patterns.py`; grammar/model/test
  sources: `grammars/go_subset.gr`, `grammars/python_subset.gr`,
  `grammars/python_subset.pkg`, `src/engine/grammar/e1_models.rs`, and
  `tests/real_world_frontend_coverage.rs`.
- M6-WP1 full verification: `.cache/m6-wp1/receipts/`; Go parser oracle output:
  `.cache/m5-remediation-20261222/go_oracle.log` (covers both Go fixtures).
  Reproducible prevalence script/output: `.cache/m6-wp1/goroot_type_scan.py` and
  `goroot_type_scan.log` (Go 1.27.5; 189 simple named function-type lines in
  156/8099 `.go` files).
- Final M6-WP2 verification receipts:
  `.cache/m6-wp2/receipts/`; Python AST oracle script/output:
  `.cache/m6-wp2/ast_oracle.py` and `ast_oracle.log` (Python 3.14.10, 8
  `MatchClass` nodes). The reproducible bounded stdlib audit script/output is
  `.cache/m6-wp2/stdlib_pattern_audit.py` and
  `stdlib_pattern_audit.log` (6,601 files parsed; 121 class nodes in 13 files,
  5 explicit `as` nodes in 5 files).
- Earlier pre-pruning M6 manifest is retained at `.cache/m6-wp2/manifest.txt`;
  current accepted source and post-pruning receipts are described by the
  closeout manifest below.
- Final post-disposition verification: `tools/check.sh` 397 passed / 0 failed /
  4 ignored; serial full grammar-dev 312 passed / 0 failed / 25 ignored;
  no-default, Go oracle, generated-table freshness, real-world/incremental tests
  and both deslop checks pass. New Go/Python fixture edits are in the
  incremental-vs-fresh suite.

## Post-remediation source disposition

The Gate C candidate was not adopted wholesale. The owner-reviewed disposition
and rationale are recorded in `QUALIFICATION.md` / E-19 in `EXPERIMENTS.md`.
The pre-closeout working patch (including then-current M6 changes) is retained
at `.cache/m5-remediation-20261222/pre-owner-closeout-working-tree.patch`,
SHA-256 `b1bbd954cada32d457deacc5552f9c078cdcdba550dbc139fa13c06eccaec7e7`.
The original M5 candidate patch is preserved at
`.cache/m5-remediation-20261222/candidate-working-tree.patch` (SHA-256
`28af01bef9ee4911b8148ffcaca23585e1daaadf157648198cc89ecadfbdb82f`). These
patches are archival evidence; failed M5 optimizations are not current code.


## Final source audit after M5 experiment rejection

- Final accepted working-tree manifest (sources, docs, evidence and post-pruning
  verification receipts): `.cache/m6-closeout/manifest.txt`, SHA-256
  `bcb2aa259b5688f141ea42b9f1d7122f192f62e3f367e291826a49e9e8f8243a`.
- M5 performance candidate patch and pre-owner-closeout patch are retained only
  as evidence; see `QUALIFICATION.md` E-19 disposition. No formal benchmark was
  rerun. M5 Gate C and F2/F3 remain open.


## M6-WP3 fixed-corpus baseline and failure audit (2026-12-22)

- Corpus: `tests/fixtures/m6/corpus/` (60 files; exact source/license
  provenance and SHA-256 in `SOURCES.md` / `SHA256SUMS`). Manifest hash:
  `582e4b705e14a6900838b91bd99a1658ac701b974155c3c31c28a6b7c7c48d0b`.
- Freeze and analysis: `.cache/m6-wp3/FREEZE.md`, `selection.tsv`,
  `summary.md`, and `RUNLOG.md`. The log documents a first wrong-working-dir
  invocation; it was excluded. The retained corrected baseline and candidate
  each ran once in their respective detached worktrees, with separate Cargo
  targets.
- Probe receipts: `.cache/m6-wp3/receipts/{baseline,candidate}_probe.tsv`
  (120 records each, two parse plans/file); corresponding build logs are
  adjacent. Independent oracle receipts are `python_oracle.tsv`,
  `go_oracle.tsv`, and `js_oracle.tsv` (20 accepted files each).
  SHA-256: baseline probe `04a324ae68cfc6b159f980641aae1732312f3f379257472c5f9084435c07d22d`,
  candidate probe `440538598ffd64e8327390f5ab3df2f591bf03491806e6d8e8ce9cc192c6db28`;
  Python oracle `be96e505120c8028d92572596ac72e42697b655693043ba54018b7ebe2fb85a8`,
  Go oracle `ac1ce47edc56afce39fdcfe44ac33436f118459dd2ca3234c8cb3a4ba694b307`,
  JS oracle `1c4aee0fdf272e40e2d700dadbd293b8b986f6b6a41dd3d75663ca9b93839a81`.
- Baseline `7175095`: FullSyntax Complete/0diag 1/60; FullSyntax diagnostic
  totals JS 49, Python 420, Go 688; Outline totals JS 45, Python 207, Go 424.
- Candidate `9a82f91`: FullSyntax Complete/0diag 1/60 (no new Complete files);
  diagnostic totals JS 49, Python 420, Go 666; Outline totals JS 45, Python
  207, Go 386. All 240 observations have exact lossless yield, valid schema,
  and zero invalid source ranges. The candidate combines WP1/WP2 with the
  accepted M5 FullSyntax walk skip; no isolated causal attribution is claimed.
- Coverage outcome: the global gate's requirement of six new Complete files,
  at least one per language, is **NOT PASS**. No performance, memory, or M5
  qualification measurement was run.
- Root-cause clusters and WP4 predeclaration: see `EXPERIMENTS.md` and
  `.cache/m6-wp4/FREEZE.md`.

## M6-WP4 generated Python same-line suite (2026-12-22)

- Scope/predeclaration: `.cache/m6-wp4/FREEZE.md`; outcome and per-language
  tables: `.cache/m6-wp4/summary.md`. The frozen WP3 corpus and its manifest
  were not edited.
- The one candidate probe produced 120 FullSyntax/Outline observations. Its
  SHA-256 is
  `4bf4b04744999b53a62e2998e0424b51ab402a71d988e13360a19001d9a3626c`.
  Only `dataclasses.py` FullSyntax changed (Recovered, diagnostics 2 to 35);
  `error@5537-71537` disappeared, while `FrozenInstanceError` and a later
  `_tuple_str` function became reachable. No other file status/diagnostic
  changed, and all observations remained schema-valid, exact-lossless, and
  range-valid. Full results remain in `.cache/m6-wp4/receipts/`.
- Codegen log SHA-256:
  `70117f6c680a558cb5accd38f5ac87e87c1a9a9c92d4aacad7e05299b164db6e`;
  Python LALR table: 442 states, 271 productions, zero conflicts.
- The first full grammar-dev attempt exposed a missing production-coverage
  fixture (`suite` production 170). Added one-line `if`, `class`, and `def`
  examples to the separate E1 qualification corpus (not the frozen 60-file
  sample); targeted coverage then passed. The initial failure is preserved at
  `.cache/m6-wp4/receipts/full_grammar_dev_precoverage.log` (SHA-256
  `6811865294c1268fd44b94bbc5aa0a1316554d2f89aef482712872692c42973b`).
- Final serial full grammar-dev receipt SHA-256:
  `a09f585487846d934371666e3a6e07e22a8a9246634ed3b40151605c8b84de64`; 315
  passed, 0 failed, 25 ignored. The targeted production-coverage receipt is
  `coverage_regression.log` (SHA-256
  `3091314a40c66957d628f01e7e5f3a1388d37f3881f53c55714c30f0a76e4fba`).
- No benchmark or M5 requalification was run. M6 global Complete remains 1/60;
  the M6 global coverage gate remains OPEN / NOT PASS.
- Repository closeout: `tools/check.sh` exit 0, including rustfmt, architecture
  rules, all three Clippy configurations, default/analysis tests, grammar
  qualification, and package hygiene. Combined checks: 397 passed / 0 failed /
  4 ignored. Receipt SHA-256
  `4edd3d153e0efcc1dde72b1ca65b2a0e474568a3dde2e5092bb82f82b486650c`.
  `cargo check --no-default-features` also passed; receipt SHA-256
  `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`.

## M6-WP5 generated JavaScript ASI (2026-12-22)

- Frozen scope/predeclaration: `.cache/m6-wp5/FREEZE.md`; final run log and
  reproducible analysis: `.cache/m6-wp5/RUNLOG.md`, `.cache/m6-wp5/summary.md`,
  `.cache/m6-wp5/analyze_final.py`. The committed WP3 corpus hashes verify
  unchanged (`.cache/m6-wp5/receipts/corpus_hash_check.log`, exit 0).
- The final 120-observation probe compares the WP4 candidate (SHA-256
  `4bf4b04744999b53a62e2998e0424b51ab402a71d988e13360a19001d9a3626c`) with
  WP5 (`.cache/m6-wp5/receipts/candidate_probe.tsv`, SHA-256
  `03475979240958b2dc069f60ad1c2d00d4f77f172538a76595df81c194287dc3`).
  FullSyntax Complete moves 1/60→3/60; both new Complete files are JS
  (`cmd-list.js`, `validate-lockfile.js`). JS FullSyntax diagnostics fall
  49→23; Outline diagnostics fall 45→22. There are 141 additional non-error
  top-level nodes across 19 JS files, 17/20 JS files improve, and zero regressions.
  Python/Go are unchanged. All 120 observations are exact-lossless,
  schema-valid, and range-valid.
- Node v26.8.2 `--check` accepts valid multiline assignment/prefix-update
  examples and rejects malformed throw, arrow, incomplete assignment, and
  same-line missing-separator examples. Node acceptance is syntax-oracle
  evidence only, not generated-tree parity. The same-line `do ... while`
  nested-body case remains a documented deferred limit.
- Exact final-code serial grammar-dev suite: **318 passed / 0 failed / 25
  ignored**, receipt SHA-256
  `ce2c8d2a0cc8c7f4398bd39f6f2d162748da21e9b875282e7466a59a749ada50`.
  `tools/check.sh`: **PASS**, 397 passed / 0 failed / 4 ignored, receipt SHA-256
  `9dd9c891b96b0170263c6c35f1480767fefb20ad5eb733c143276fefd55cf532`.
  Focused ASI/package/canonical-parity tests pass (receipt SHA-256
  `8655915bdf0a36b66a833e2ab304ecc7206136bef04972d6d607fb2b37b2d8fc`), as
  does `cargo check --no-default-features` (receipt SHA-256
  `6d77f64dfc8c5325b90fdbe05d8be367bdd578bcccec24f275c5ffee7d03dd6e`).
  Generated-table codegen/freshness is verified (codegen log SHA-256
  `57780b6a0cf412d5af00f411c36d8163c1188e369d4e2f477a38c9e964efcd3f`).
- Complete WP5 artifact manifest: `.cache/m6-wp5/receipts/MANIFEST.sha256`
  (62 entries, SHA-256
  `f159ba6f2452e319ee632077de5d5228c6eb9bec4a7aa04ae7ac1c1e43440229`); all
  entries verified. No benchmark, M5 Gate C requalification, threshold change,
  corpus expansion, or production-default change was made. M6 global coverage
  remains OPEN / NOT PASS; M5 remains IMPLEMENTATION READY, Gate C NOT PASS,
  and F2/F3 OPEN.


## M6-WP6 bounded capability batch and global gate (2026-12-22)

- Baseline is the unchanged WP5 candidate probe
  (`.cache/m6-wp5/receipts/candidate_probe.tsv`); candidate probe receipt is
  `.cache/m6-wp6/receipts/candidate_probe.tsv` (120 observations, SHA-256
  `1db5dde663a9a3c5d5f9894b6d4562c4eb1c79b2ae2a627b48f536663846d41a`).
  Frozen corpus `SHA256SUMS` verified unchanged (exit 0, receipt
  `.cache/m6-wp6/receipts/corpus_hash_check.log`).
- FullSyntax Complete moves 3/60 -> 11/60 (+8; JS 2->8, Python 0->1, Go 1->2)
  with zero baseline-Complete regressions. New Complete files:
  `javascript/{cli/entry.js,cli/exit-handler.js,commands/install.js,core/arborist-cmd.js,core/lifecycle-cmd.js,core/package-url-cmd.js}`,
  `python/parsing-config/parser.py`, `go/runtime-server-testing/once.go`.
  FullSyntax diagnostics change JS 23->16, Python 453->283, Go 666->443;
  Outline diagnostics change JS 22->8, Python 207->87, Go 386->193. Added
  non-error top-level nodes: 422 (JS 7/7 files, Python 133/20 files, Go
  282/19 files). All 120 observations remain exact lossless, schema-valid,
  range-valid; one pre-existing Python Outline `Partial` observation is
  unchanged. One incomplete Go file (`common.go`) diagnostics rise 15->24 as
  earlier barriers stop hiding later unsupported constructs.
- Reuse gate: Go's package-declared automatic-semicolon policy reuses the
  shared WP5 generated runtime for omitted semicolons before `}`; Python's
  layout-boundary fallback hook is a generic default-off `Frontend` trait hook.
  The remaining failures are language-specific grammar gaps; no new
  cross-language abstraction was forced.
- Independent fixture oracles accepted the new-capability fixtures: Node
  v26.8.2 `--check`, Python 3.14 `ast.parse`, and Go 1.27.5 `gofmt -e`
  (receipts `.cache/m6-wp6/receipts/newcap.{js,py,go}`, `oracles.log`). They
  establish source syntax validity, not generated-tree parity.
- Focused regression:
  `generated_frontends_cover_added_capability_families_and_incremental_parity`
  covers all three generated frontends, FullSyntax/Outline lossless/schema/
  range contracts, and FullSyntax incremental-vs-fresh parity.
- Final verification: `tools/check.sh` PASS (397 passed / 0 failed / 4
  ignored; receipt `.cache/m6-wp6/receipts/check.log`, SHA-256
  `f0b8957e16f28bcbb7b60c2639c398e23bef0dcbd699d58928231b2e730c861c`);
  serial full `cargo test --features grammar-dev -- --test-threads=1` PASS
  (319 passed / 0 failed / 25 ignored; receipt
  `.cache/m6-wp6/receipts/full_grammar_dev.log`, SHA-256
  `e72e42f2214779f6120957d8bf07932a62b252f6cf2fad32311ff46c52f00dee`);
  `cargo check --no-default-features` PASS (receipt SHA-256
  `23b9a21bbaf189889e08dc27ed8eba521021280c5852db22205f721db08b2c7c`).
  No benchmark, M5 requalification, production-default change, or corpus
  expansion was performed. M5 remains IMPLEMENTATION READY / Gate C OPEN-NOT
  PASS / F2-F3 OPEN; M6 global coverage/reuse gate is PASS for this bounded
  scope, without a full-language parity claim. Project owner accepted M6
  **COMPLETE** within this frozen bounded coverage/reuse acceptance scope
  (2026-12-22; annotated tag `m6-coverage-reuse-qualified`).


## M7 first-checkpoint evidence (2026-12-22)

- Frozen scope/gates: `docs/M7-SCOPE.md`, SHA-256
  `46ae7f5017672d110a970b0c4523cd2b6bbd28452075ac5aa888587b34be8388`
  (frozen at M6 closeout baseline `ce838782992acf284071e4e93a11e59d67e75c36`;
  criteria not changed after implementation).
- Frozen fixture hashes: `tests/fixtures/m6/corpus/SHA256SUMS`
  SHA-256 `582e4b705e14a6900838b91bd99a1658ac701b974155c3c31c28a6b7c7c48d0b`;
  `tests/fixtures/m7/SHA256SUMS` SHA-256
  `2094ab6477e10255e5ee95040e929e0aa4c8938585cd8a245d5ce6b86f16701e`.
- Baseline probes (ignored receipts): `.cache/m7/baseline_m7.tsv` SHA-256
  `d383ac55d783054644a75166a37f93ec2a8f3552883ef6eb184a4e20f85c4a8c`;
  `.cache/m7/m6_probe1.tsv` SHA-256
  `eaa894dcfc78e33fada96297bb274c4389e398e5b59ecf0c7a42037df9654fa5`.
- Final candidate probe: `.cache/m7/receipts/final_probe.tsv` SHA-256
  `5c71fdcef300aee9cc844df6f1465b11d1b55195c4ffc9b3b38a36041a2cc9fe`
  (182 observations; all lossless/schema/range-valid).
- Independent fixture-validity oracles (frozen before implementation, receipts
  `.cache/m7/oracle/`): Rust `rustfmt --edition 2024` exit 0 (receipt exit
  SHA-256 `9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86eaa`,
  log SHA-256 `072890c72789fdadb6100aaeb40e2410583f49baa80756ca9dcf2e42c05b6709`);
  C# Roslyn preview parse zero diagnostics (exit SHA-256
  `9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86eaa`, log
  SHA-256 `e33bc1b8c2fd2eb2296f10b5b5f0fc486d694e06063b077f59ede8a105980b4c`);
  TypeScript compiler API zero parse diagnostics (exit SHA-256
  `9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86eaa`, log
  SHA-256 `4818e7e100ead274f6281b4903800b668fec7dcaa81fc8d73ea3f715ab952a3b`).
  Oracles establish input syntax validity, not parser-tree equivalence.
- Verification receipts: `tools/check.sh` PASS, SHA-256 `ea882e75ba8873900b3438647fc24eab0d38a5d96d8c4f6936665ee1475b317f`
  (`.cache/m7/receipts/check.log`); final probe SHA-256 above; serial full
  grammar-dev test receipt SHA-256 `fc2224c198c4f42e9a8746ced696883f540d361f1985a1fe977420840aa30e5f`; no-default-feature
  check SHA-256 `42d77d285d81531bcec72e514a2ce703c7237b03b240bc458e3c6ef3bed04316`. New source artifacts:
  `src/engine/frontends/rust/`, `src/engine/frontends/csharp/`,
  `src/engine/frontends/simple_generated.rs`, `grammars/rust_subset.{gr,pkg}`,
  `grammars/csharp_subset.{gr,pkg}`, `tests/m7_frontend_qualification.rs`, and
  `tests/fixtures/m7/`; generated artifacts are checked in
  `src/engine/grammar/generated_tables.rs` and must remain codegen-owned.


### M7 first-checkpoint closeout audit (2026-12-22)

- Frozen scope identity unchanged: `docs/M7-SCOPE.md` SHA-256
  `46ae7f5017672d110a970b0c4523cd2b6bbd28452075ac5aa888587b34be8388` before and
  after implementation/closeout; criteria were not modified after results.
- Audit PASS: final probe 182/182 observations lossless/schema/range-valid;
  Rust/C#/TypeScript conformance complete with zero diagnostics and no opaque
  FullSyntax fallback; targeted freshness/round-trip and M7 qualification tests
  pass (hashes in `QUALIFICATION.md`); five generated frontends are gated under
  `grammar-dev`, TypeScript remains the unconditionally registered shared
  procedural frontend; production defaults, corpus hashes and historical
  qualification evidence preserved. No rejected trial/debug/probe source files
  remain in the candidate; only pre-existing untracked
  `docs/archive/HANDOFF-20261220.md` is excluded from the milestone commit.
- Frozen gate-by-gate audit:
  1. **Framework qualification — PASS:** registered engine frontends/specs for
     Rust, C# and shared procedural TypeScript; FullSyntax/Surface/Outline
     deterministic observations; 182/182 probe invariants; conformance fixtures
     Complete/zero diagnostics; real-world Rust 12/12, C# 4/4, TypeScript 9/12
     Complete with no baseline-Complete regression; incomplete files lossless
     with explicit diagnostics.
  2. **Recovery/incrementality/queries — PASS:** malformed inputs lossless with
     explicit diagnostics and reachable later declarations; incremental edits
     match fresh parse for all plans; structural queries capture language
     nodes/ranges; no opaque-region fallback on FullSyntax conformance.
  3. **Existing practical coverage — PASS:** frozen M6 corpus 11/60 → 15/60
     (>=14/60), newly Complete in each JavaScript/Python/Go, zero
     baseline-Complete regression; all 120 observations retain
     lossless/schema/range invariants; remaining files retain explicit
     diagnostics.
  4. **Reuse — PASS:** TypeScript reuses shared JS/TS procedural
     scanner/parser/spec core; Rust/C# reuse shared generated-document,
     recovery, projection, checkpoint/session and `simple_generated` machinery;
     language-specific lexers/schemas/cut markers stay explicit.
  5. **Scope/claims — PASS:** no full-language, comprehensive Tree-sitter parity,
     production-default, M5, or M8 claim/change; no optimization/benchmark
     campaign; rejected trials removed from candidate; historical evidence and
     corpus/oracle hashes preserved.
- Owner accepted **M7 COMPLETE** within the frozen six-language first-checkpoint
  scope; annotated milestone tag `m7-six-language-checkpoint` targets the final
  closeout commit. M5 remains IMPLEMENTATION READY / Gate C OPEN-NOT PASS /
  F2/F3 OPEN; M8 is not opened. Existing M8 bottleneck evidence is consolidated
  in `ROADMAP.md` without new M8 implementation.

## M8–M12 bounded scale corpus and verification register (2026-12-22)

- **Frozen corpora (committed):** `tests/fixtures/m9/corpus/` (12 C, 12 C++,
  12 Java; provenance `SOURCES.md`, license copies `LICENSES/`, manifest
  `SHA256SUMS` SHA-256 `e280364174c965f409b0fed1cf1a98ada7a3836e95dc44ea9a1be41a72647dc6`);
  `tests/fixtures/m11/corpus/` (12 Vue, 12 Svelte; provenance `SOURCES.md`,
  license copies `LICENSES/`, manifest `SHA256SUMS` SHA-256
  `7f553f3056a75ea55a9e749d9a4bd778d5a3e55e61577b066b8f47387105a80c`).
- **Independent syntax oracles (committed tools):**
  `tools/java_parse_oracle.java` SHA-256
  `946128af57536dc65180391278ca9f3bfba89fcbd7fb2b913d8b177b485c3e18`;
  `tools/vue_parse_oracle.mjs` (`@vue/compiler-sfc`) SHA-256
  `57e1911d4b47bb2bbcaef4dcf0ea9e6dd0b2a76eb0e9559d2a359243405efb99`;
  `tools/svelte_parse_oracle.mjs` (TypeScript compiler API + independent
  region state machine) SHA-256
  `5f0f58026480950c1c0a1a2b1afa5d58ff5a371a3c9813842f2abdd5651b0892`.
  Oracles establish input syntax validity, not parser-tree equivalence.
- **Oracle result logs (ignored):** `.cache/overnight-20261222/m9-oracle/`
  (`c_oracle.txt` SHA-256 `fd1274ebf9b4e6dad51c5a96a19ea5b3329d6622f584080b88af1a096e31d74c`,
  `cpp_oracle.txt` `08b77c196665e686e1856021abaab45d66bbd255c1eb070f73285c624edbed17`,
  `java_oracle.txt` `ba964d53a007bf3e6792df35606a4f59760bef7e7efca662166e99bd0a8a24ac`);
  `.cache/overnight-20261222/m11-oracle/`
  (`vue_oracle.txt` `45e8760c76fc69779ae895006956c6ee3c7e9233b85dd607882ac6c67d612a34`,
  `svelte_oracle.txt` `d105cd299cc1a423ab807c367293c857d8c54cc4c32651ab876ab6516a515216`).
- **Qualification results:** M9 conformance Complete/0 diagnostics under all
  plans; frozen M9 corpora 12/12 FullSyntax Complete each; M11 conformance
  components Complete/0 diagnostics under all plans; frozen M11 corpora
  document FullSyntax Complete 12/12 each, embedded scripts Vue 10/12 and
  Svelte 12/12 Complete with explicit diagnostics on incomplete results; all
  document/embedded lossless, schema, range and source-map invariants pass.
- **Verification receipts (ignored):**
  `.cache/overnight-20261222/receipts/check-m8-m12.log` SHA-256
  `46cdb58efbee0743fc166538971a59d9a5c4b02a4ae96572d33fd445fa230c34`
  (`tools/check.sh` PASS: default 184/2 ignored, analysis 203/2 ignored,
  architecture 5, grammar qualification 7);
  `.cache/overnight-20261222/receipts/full-grammar-dev.log` `333228d2b8572e0fed61e685f9775c8f5e0eb82b9a11297bf6848bb7cfdeb6a7`
  (335 passed / 0 failed / 25 ignored);
  `.cache/overnight-20261222/receipts/no-default.log` `7b4da7f4a5cc41c9c07c09272c104f957379efa3652be516f0b4e27389d75cdc`
  (`cargo check --no-default-features` PASS).
- **Deslop:** `deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json` PASS with zero diagnostics (receipt `.cache/overnight-20261222/receipts/deslop.json` SHA-256 `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`).
- **Non-claims / open debt:** No performance measurement or optimization
  claim was made; M5 Gate C/F2/F3 remain OPEN/NOT PASS; incomplete embedded
  scripts and template/style opaque regions remain explicit limitations.

## M13-A core evolution register (2026-12-23; COMPLETE in bounded Core Improvement scope)

- **Baseline:** `f406298ebb135bfd999d12b8debda06a9fbbb60f` (implementation
  `9e0f451`, tag `m8-m12-eleven-language-scale`), preserved preexisting
  untracked `docs/archive/HANDOFF-20261220.md`.
- **H1 candidate patch:** `src/engine/lex_incremental.rs` change SHA-256
  `71ab4996df5dbf72fc17532c1b639b397cf55b9a4b61bbd9c0722593eea69ecd`;
  baseline/candidate probe binaries SHA-256 `fc43e69250edbebb8a3bf9fd2f6c29e3b31305601ab912ab5dd1a55ff5588cb5`
  / `9c2c204775d92b6cd6ab8a4be2aa15d576530df4abbba2e010228c4d4b4f431e`.
- **Paired evidence (ignored):** `.cache/m13-20261223/exp1/paired_results.json`
  SHA-256 `41fd1eacac1befa7c24a2a12eb08753f5abf12165265f04d1005767a7c74fab1`;
  fresh non-regression `fresh_results.json` SHA-256
  `16016810a686ed23f96a5ff19dc1701b5a89c5786fc45277f13cb85c14627ab6`;
  raw samples in `exp1/pairs/` and `exp1/fresh_pairs/`; host trace
  `pairs/host_trace.jsonl` SHA-256
  `5544cf44ba3ecde8c518da7892db624469c79f3029f6aeb02d48820ca228ba5c`.
- **Baseline/audit evidence (ignored):** parse TSV SHA-256
  `1da9bcd5c7907d1761a6c5e4b28d7d8946f517b4cc7268f8818797438c285961`;
  edit TSV `816c95926d191f225e262647cc701269ae8af80c4af1bfc9bf9f45fa2bd374cb`;
  lifecycle `f5e09b3d86722b32af2ec6d9a566df4d01a24641445569ccb5562f1a98b5dcfe`;
  multi-frontend lifecycle `8f8ad2c5f296329ae49ffa45641c230fc6081d5d604ccb172712459d416161da`;
  mixed `43d1007adc2c1de368b9bbf913e4c6dc016c3dd14b10322915a772d5cc6b520e`;
  query `db86bab98190a1883f578ceff21b3591bfffa26742c57d271eea9c7db4c4e161`.
- **Final verification receipts (ignored):**
  `.cache/m13-20261223/final_receipts/check.log` SHA-256
  `1c5727f9bc86403762cdeeae1140a2b0073c24d540c891e1c089c15530b41823`
  (`tools/check.sh` PASS: default 184/2 ignored, analysis 203/2 ignored,
  architecture 5, grammar qualification 7);
  full grammar-dev log `86be74ba86636e69799442b19c963b9409861983f6f95589aa2279701af6e114` (335 passed / 0 failed / 25 ignored);
  no-default log `db96a7b00a1a6e1bd4587653dcc2451d74608c6e678b3c2769c39a4e01c9c0ec` (PASS);
  deslop SHA-256
  `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`
  (0 diagnostics). Oracle logs: Vue `826aa556dac87ee6699c46c0bc3f27deee2c53903cad38240e0034741f3e0b14`,
  Svelte `c6fd99fdee9b79e92099df8894003552ebf6a8719594ca4028206b111edf2fe7`,
  Java `f0430c75c1a38d3c842324aad2497a2003ae5e25baa70895c7e13af326c617de`,
  C/C++ `d1c58e333be6175a97996330a680162f534fb6b808473a803d808f992f8209ef`.
- **Closeout audit receipt (ignored):**
  `.cache/m13-20261223/final_receipts/closeout_audit_tests.log` SHA-256
  `b7b4c8062ee4365c1f41a970b4d7e18f250639e07d5b4cb92b89332645eb52e2`
  (targeted `core_incremental_lex` 5 + `core_grammar_session_checkpoint` 3 +
  `core_grammar_stage6_checkpoint` 4 + `m4_stateful_convergence` 2 = 14 passed
  / 0 failed, serial). H1 implementation/state-rebase audit found no concrete
  blocker.
- **Gate/closeout status:** M13 **COMPLETE** in the frozen bounded Core
  Improvement scope; project owner accepted Gate A PASS in frozen scope
  2026-12-23 after finite closeout audit; annotated closeout tag
  `m13-core-evolution-qualified`. M5 remains IMPLEMENTATION READY, Gate C OPEN
  / NOT PASS (no formal M13 batch), F2/F3 OPEN; M14 not opened; no production
  default or language-count change. Provenance limitation (one exploratory H1
  diagnostic preceded the consolidated scope record) retained in
  `docs/M13-SCOPE.md`. Allocation bytes/peak are counting-allocator accounting,
  not physical RSS; H1 diagnostic latency improvements are not a formal Gate C
  PASS.

## M13-B final evidence register (2026-12-23; owner-approved scope exception)

- **Status/baseline:** **TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION**. Baseline is accepted M13-A commit `1ef0bdc12f78bc03e1e249dcc301fdb3d555b55e`, tag `m13-core-evolution-qualified`. The frozen H4 one-implementation cap remains exceeded; two earlier compile-only sketches have unpredeclared experiment classification. Campaign-level budget compliance is not declared PASS. This does not alter the frozen criteria or historical M13-A record.
- **H3:** checkpoint-offset invariant preflight: zero mismatches across 476,334 checkpoints. H1 baseline binary starts `9c2c2047`; H3 candidate SHA-256 `8733e601643f05ab0041756aa2df90835367f642c03d7d570b11ba152a93c644`. Frozen JS/Python/Go workload hashes and raw host/process trace are under ignored `.cache/m13b-20261223/measurements/`; reproducible probe: `examples/m13b_research_probe.rs`. Logical bytes and allocator counters are not physical RSS.
- **H4 v1 rejected:** H3 baseline SHA-256 `8733e601643f05ab0041756aa2df90835367f642c03d7d570b11ba152a93c644`; v1 candidate `e2496ae9a3f7dc9e8691c7341f77e9cd0e203cd506e2287141fc362da11accd2`. Five pairs gave median/p95 0.978/0.988 with allocation/fallback counters unchanged, but the full portfolio test showed checkpoint loss after a method-body edit.
- **H4 v2 owner-accepted technically:** corrected candidate SHA-256 `38bb3b4193a129dbc441c4b9b80eeb28f90e80814eb596293781008ef65d258f`. The top-level/block grammar split preserves the exact Complete/0 schema-valid literal and restores `go_incremental_session_matches_fresh_parse_across_plans` without changing its assertion. Go LALR action+goto is 261,396 B vs H3 251,920 B (+3.76%); one pre-existing GLR cell, zero unresolved. Five alternating pairs on CPU 19/frozen M5 Go edit workload give median/p95 0.966/1.033; allocator calls/bytes/peak and logical checkpoint bytes are unchanged; zero fallbacks. The exact function-literal and generic fixtures parse with standard-library `go/parser`; focused syntax evidence only.
- **H5:** `lr1_not_lalr1` diagnostic contract requires both rule IDs, `lhs -> rhs`, source lines 10 and 11, a nonzero `GrammarDiagnostic.line`, and existing state/action summary. H5 changes no grammar/table source; valid table freshness/digests remain.
- **Final verification receipts (ignored local files):** `check4.log` SHA-256 `1a5987503c63bdb4209ab75dbfb2f454b07f135e79f42952948bbbea95050085`; `.cache/m13b-20261223/final/full-grammar-dev-corrective.log` SHA-256 `22d7d3c7d8fb4e2fbf43cb7dbf0434777d7b71142fe042cdc567e25858a3939a`; `.cache/m13b-20261223/final/no-default-corrective.log` SHA-256 `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`; deslop JSON `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`. H4 table/paired trace/result/oracle hashes are catalogued in the consolidated handoff in `M13-B-SCOPE.md`.
- **Non-claims:** M5 remains IMPLEMENTATION READY, Gate C OPEN / NOT PASS; F2/F3 OPEN. No formal Gate C requalification, physical-RSS improvement, semantic/workspace layer, new default, 12th frontend, M13-C or M14 is claimed. No unqualified process-compliance or campaign-budget PASS is claimed.

## M14 — application runtime/workspace final evidence (2026-12-23)

**Status:** M14 COMPLETE in the owner-accepted frozen bounded scope; annotated
milestone tag `m14-workspace-intelligence`. Gate G carries the disclosed
measurement-sequencing deviation; no unqualified process-compliance claim.

Frozen acceptance-body SHA-256:
`a1e87e92ed2f9a125626aa76f57a80958ea4aa57a9d3bca2392ae40e73f22a76`. This was
recomputed from the original pre-append byte prefix (excluding its append
separator newline); the frozen gates, workload and thresholds were not edited.
Baseline Git identity: commit `7e4dc38dd176fb85c587479ad1d2b1144fc88002`, tag
`m13b-architectural-evolution`. Final appended scope file SHA-256:
`b62290e220affd5bd1dc142b88bc1d0b0fa5d642760b6f096d7b30f42a18f256`.

- **Final source identity:** `.cache/m14-20261223/final/source-inputs-disposition.sha256`
  SHA-256 `4b0516b4d56bfcd2ebb87e77bf68d50dd2f18aad1deeab697d069899f16d3d42`;
  all 15 implementation, test and probe inputs verify (verification log SHA-256
  `829e6315779d633c160ea4fe39041af47982ce31a2a8d32d422c28d6515066d3`).
- **Final verification:** `tools/check.sh` exit 0, log SHA-256
  `214d5ef731f6fad9685b0a3f9443c045173c38bcb4b7c00e1e92b812ae9a2c5f`;
  full serial `application,grammar-dev` suite exit 0, **355 passed / 0 failed /
  25 ignored**, log SHA-256
  `bfb3109aaa3647c3844fb790e26b5af5b175eb96155c88385820c5e370c2da2e`; final
  `cargo check --no-default-features` exit 0, log SHA-256
  `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`.
  Application runtime/workspace/mixed targets are 16/16; analysis 7/7; Serde
  workspace 10/10.
- **Final corrected release build:** `cargo build --release --features
  application --example m14_probe` exit 0. Binary SHA-256
  `57b3f12d7a073a603f78408e06c1b93b314f17bd74c78c8d2ca9b26a03682064`;
  build log SHA-256
  `b0c59ebb0a2449b9dbd3c9193e228524bab5e3467da9f98fa010eee3d5979935`.
  Exactly one process-sampled run on this corrected source returned 0 (five
  `/proc` samples): 148 files, 2,374,855 source bytes, 5,629 declarations,
  757,972 estimated logical retained bytes; cold index 91,639,897 ns, 1,000
  lookups p50/p95 1,685/1,711 ns, and 100 1-KiB edits p50/p95 7,326/8,669 ns.
  The bounded 32-candidate serialized response is 9,278 bytes. Run started and
  ended `2026-12-23T08:30:02Z`; summary SHA-256
  `4cb71846f1cb35de911d03a061487f171018a5e217acdea8a612af9bf421bccf`; probe
  output SHA-256
  `9f3792f2f01e3f4aa8a4b5240867f23bc065d45e4c642ee4daa5b4b8564bc02b`.
- **Memory distinction:** deterministic estimated logical retained bytes are
  not allocator-accounted bytes. No allocator instrumentation was collected.
  The separate process samples show maximum RSS / `VmHWM` 6,996 KiB, maximum
  sampled PSS 5,112 KiB, and swap 0. Process-sample SHA-256
  `33ef09d8409845e5c9de8e2d735b3bedc02a47cb7d13fd74b1a4abe6e388facb`; host
  before/after SHA-256 `abb5a66af95645a8e5d5f39e0e2bd7f9b4fada3d6f429c4cbb5ea4f817f97cdc` /
  `ea3f3f306efe4e448eedd0d3314443544833b729a78ca1b528051d995b3cc682`.
  These are local measurements, not an LSP or M13 memory comparison.
- **Sequencing deviation:** Three physical probe executions occurred. The first
  intermediate binary identity `2cb200de50bf1a7482162e14e09b48148b22c9f4cb4326b27bb1211bb85e845b`
  and output/host/process receipts remain under
  `.cache/m14-20261223/measurements/preliminary/`; the second, pre-correction
  binary `6d4cccefc82da75c8c870bf9abf72b5d991ee5384af2931cb172fb2924ad222c` and
  receipts are preserved under `pre-closeout-fix/`. Both are excluded from
  Gate E. The third is the single qualifying corrected-source run above. No
  A/B, repeated condition on the corrected candidate, threshold or comparator
  change occurred.
- **Other evidence:** M6/M7/M9/M11 corpus manifests verify; their verification
  log SHA-256 values are M6 `18dd832c3b36cafd616cb001cb3c9338eceafa1903b8585899be280367fae230`,
  M7 `0101de9325d52b53500a9e2ee4c9d21f46544bcd057d76e043b9f4d7bc86c716`,
  M9 `4fb4915322df6734b7e97a6696ca2e30a56665c6d9d80a0ee76b20e1681b4a5c`,
  M11 `2aba36e89e141e6592969a61ea36dd8c469771045faa56aea268e8fdf7b68a5b`.
  Independent oracles pass: Go 1/1 test (two fixtures), Java 12/12, Vue 12/12,
  Svelte 12/12. Oracle-log SHA-256: Go
  `da51735ee0aaf7aeb27012ac2e1deec94243574bf93c30deb825fccaedf91571`, Java
  `ba964d53a007bf3e6792df35606a4f59760bef7e7efca662166e99bd0a8a24ac`, Vue
  `45e8760c76fc69779ae895006956c6ee3c7e9233b85dd607882ac6c67d612a34`, Svelte
  `d105cd299cc1a423ab807c367293c857d8c54cc4c32651ab876ab6516a515216`.
  Final-source deslop reports 0 diagnostics; JSON SHA-256
  `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`. Final
  link/path check: 14 changed Markdown files, 231 local links, 0 broken; log
  SHA-256 `15e916d6703bb1ca3508f85f0cebb87558716bc22810c3ab8aca527f5eb690f2`;
  `git diff --check` exit 0.

M5 remains IMPLEMENTATION READY, Gate C **OPEN / NOT PASS**, F2/F3 **OPEN**.
No formal M5 Gate C batch, 12th language, Pi extension, LSP parity, full
semantic resolution or M15 implementation is claimed.

## 2026-12-23 — M15/M16 closeout receipts

Raw logs remain under the ignored `.cache/m15-m16-20261223/`; historical M14
receipts/manifests were preserved. The complete frozen M15–M16 scope file at
freeze had SHA-256
`603789b2be15be72d0c0a13965ab9d7dfef2a3a2ec70bd091bc55c311d21a517`; only its
results section was subsequently filled. Decisive receipts and SHA-256
identities:

- Final `tools/check.sh` (exit 0):
  `tools-check-post-application-fix.log`,
  `fc18c1bc4ee192a54418b4bb328c67b6644ce995717a7a0c95b129e4278c63d4`.
- Full serial application+grammar-dev suite (356 passed, 0 failed, 25 ignored):
  `application-grammar-full-final.log`,
  `82a8f07777ba4b295220749bb5143c0454ee48aa98c3b87fdc650a7274eb8897`.
  No-default log SHA-256
  `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`;
  application-serde test SHA-256
  `29adbded540643096ad97c7786fdd60252e37fb4ee5d09724f6442b4fc316577`.
- Pi extension Node tests (6/6):
  `extension-tests-after-split.log`,
  `2475f60734256fdce2474f46acd08f18bb9095994ca53961b498c1bd649e6e1c`.
  Rust helper tests (18/18: 15 protocol + 3 process, including concurrent
  instances): `helper-tests-concurrent-final.log`,
  `322613c565aad3f067ae125df6af37118283667c3fd8d1de441aa9c4bef7e172`;
  helper Clippy SHA-256
  `6f22310ac2b5974c36327f58812ad332e2c5be0eff8da8bd5661e4d4b8e004a8`.
- Frozen M6/M7/M9/M11 fixture manifests: 196 file hashes across four manifests,
  zero mismatches; `frozen-fixture-manifests-check.log`,
  `85969c801033e0e9f9c4fa104b138b728880302fced1f21c2039d1acf98085f5`.
  A separate current check of the historic M14 source-input disposition file
  reports the two subsequent M15-owned source/test edits
  (`src/application/types.rs`, `tests/application_runtime.rs`) as changed; the
  M14 receipt itself was not rewritten.
- Final 30-cold/30-warm resource result:
  `resource/result.json`,
  `2500f0747a46c34346fa6daf404f96f3ed149987a793374183676047377a8c4d`; console
  log SHA-256 `95a5d2cd358b64e4d73a97449f6040097f4de9b1818b8e00317ef79faab99400`.
  `resource/preliminary-result.json` and
  `resource/pre-final-source-exclusions-result.json` remain preserved and
  excluded.
- M16 Task 2 real-Pi dogfood and repair/test feedback:
  `live/m15-m16-dogfood.jsonl` (one ambiguous 13-match edit rejected; one
  specific retry succeeded; independent focused test passed), SHA-256
  `b15c83dfc8ea6ca4f8a096aa8ecf01a08003bf3c3f7647080ee4b45f2a1b73fb`.
- Final real-Pi stale-guard/edit/feedback session:
  `m16-task3-final/events.jsonl`,
  `3a69298af483ba8cac9769f6584c86227cb69ea00b8619522e3d4a24c3c6e7c9`;
  process-tree receipt SHA-256
  `0b22f8d80386d86c0918ae63aff97e1b4ac0e6aeb6691238e89267881712f585`.
- Independent oracle logs: Go
  `0fb26eb290c8894858dff7b5022688ad2a70f8793f3363c8aa931001288f1cf1`; Java
  `f0430c75c1a38d3c842324aad2497a2003ae5e25baa70895c7e13af326c617de`; Svelte
  `c6fd99fdee9b79e92099df8894003552ebf6a8719594ca4028206b111edf2fe7`; Vue
  `826aa556dac87ee6699c46c0bc3f27deee2c53903cad38240e0034741f3e0b14`.
- M16 Task 1 retained one-pair event logs: standard
  `f9045b4a5ff9b8c4d11526f23194399fecbf707b8c737756b81c1cba31b34e55`;
  code-outline
  `97a26f9f408ef7b2d04b5071c80861950da9f6b68ce77bb6447b4b7a007dea4c`.
  This pair failed the token/task-success gates and did not include process-tree
  sampling; it is not performance qualification.
- M16 Task 4 syntax response SHA-256
  `39faf44d84f264a29c582d4927baa38c96d7cc430a8ec7d04f11d88b862496e9`; measured
  `rustc` `E0308` receipt SHA-256
  `2833ec0bc022b874a78cec0dc3908e9a221fb6b3d48985352b2728b747ccc52b`.

M15 is complete in frozen scope; M16 is partial. The M15 closeout is committed
and pushed under annotated tag `m15-pi-integration`; no M16 completion tag was
created. The M14 measurement-sequencing deviation remains disclosed, and no
unqualified process-compliance claim is made.

- Final documentation consistency check: 10 changed living Markdown files,
  197 local links, zero broken; `git diff --check` passed. Receipt
  `docs-link-check-final.log` SHA-256
  `59554b7af08fac5bcbc55e74c44d422944daaa3b6c415510138ba5785db6633d`.

- M16-D adaptive activation frozen 5-cell suite (no retries, baseline reused
  from M16-C native A cells): `.cache/m16d-20261223/trials/aggregate.json`
  SHA-256 `43208a0f666baa28f461ed1f8e6cc2a0a7ce19e301a3dfcb9387ad9ec722fb51`;
  candidate extension SHA-256
  `a5642bc2a6e9454b9ae67fb3fc3631cc41b026112684b9ba4f25024e7f542bbd`;
  helper binary SHA-256
  `4cc4df2dd6e25ebde325f3fc9c986cb950dca76330a37cd53386ba645758d943`.
  Candidate activation probe receipts: `.cache/m16d-20261223/probe/`.
  Extension tests 8/8 passed (log SHA-256
  `de33140fe9abac3640e2c504ee0e7aaf62c94126ab502b3a92c54b0437607dd3`);
  helper tests 19/19 passed (log SHA-256
  `f78cea2a366a69b233a76de2330b40278560dd2724c60c4aab0df333e9ec0338`).
  M16-D is partial; H2 token conditions were not met, and no completion tag
  or qualification claim is made.

- M16-D final repository verification: `tools/check.sh` exit 0 (receipt `.cache/m16d-20261223/tools-check.log`, SHA-256 `2a8eb3b2d3b1f8a9936517f8ebc4e7bcc9ba568a7fd02c43b8e44d97e6a27095`).

- M16-E final matched 15-cell matrix (A–E × N/D/E; no retries): receipts
  `.cache/m16e-20261223/trials/aggregate.json` SHA-256
  `8211bbd4c8fed92ed17a1f787f3d17a14abcffbcb8f0d4ec6f8da416e9ea36d3`;
  runner log SHA-256
  `aac1a6acc69c934024e757a8f7f6bb2196696bfc6b177d030cec0e6c641eccb5`;
  final candidate extension SHA-256
  `1292aac4fe3bb252f9260239ade1cf5c7732257771e992f7d60e77b869e00a05`;
  helper SHA-256
  `a329a72ded1ee3dd3e4f4045efcb019a0c53202b3dbf6375650e96fe4cd2fb2e`;
  M16-D checkpoint extension SHA-256
  `a5642bc2a6e9454b9ae67fb3fc3631cc41b026112684b9ba4f25024e7f542bbd`.
  Superseded pre-gate-fix matrix retained as diagnostic at
  `.cache/m16e-20261223/trials-superseded-gatebug/aggregate.json` SHA-256
  `e634637b1e668b4f97f5efa59426c1adf5faa89cca6b8026d9fb366486344ba2`.
  Preflight final log SHA-256
  `10ff2db474f31c10e670cdc4311d7db05ea6397901167e60dee0d3d6c140f2e2`.
- M16-E lifecycle/resource receipts: lifecycle summary
  `.cache/m16e-20261223/lifecycle/summary.json` SHA-256
  `a7bdda0394d33d9bab6af15842109ddfd47e81b830307f11adfac4671379522b`;
  resource probe `.cache/m16e-20261223/resource_probe.json` SHA-256
  `6a089da83b221d860279ec7b92341c47a07f370a75cae8a2c8a673ac4a550ff4`.
  Extension tests 9/9 PASS (log SHA-256
  `83fe512987a86cce1efe22be54fe5b92d833b97b508b08ec3b2a0f9c9436234a`);
  helper tests 20/20 PASS (log SHA-256
  `4d15435ab82bf748cc66d05ade908f69d7c6dbcc59092b60041c54bdf6f2e3ce`);
  helper clippy/fmt PASS (log SHA-256
  `027caa0878eaccced5629bfe117adcf8f8ed7048154471c87ac8e97c2bee691a`).
- M16-E final verification (final candidate tree): `tools/check.sh` exit 0
  (`.cache/m16e-20261223/tools-check-final.log` SHA-256
  `5896525143531e2933cd286171b41b302e9169ca46488663a78a535aa79a2bfc`);
  full serial `cargo test --features application,grammar-dev -- --test-threads=1`
  pass 358/358, 25 ignored (log SHA-256
  `d1f365798d6ce9cd3952ebcc6da9766e3f3b89f463a02d39ae6db5eb3c4cf996`);
  `application-serde` pass 204/204, 2 ignored (log SHA-256
  `842d7719a6a289f4398469b341e11d89ab93f93fd147c94c24ed80ad56089c3e`);
  `cargo check --no-default-features` exit 0 (log SHA-256
  `6d77f64dfc8c5325b90fdbe05d8be367bdd578bcccec24f275c5ffee7d03dd6e`);
  Go reference oracle 1/1 pass (log SHA-256
  `316279419fdf2a389e2c900efea957c1357696c8947e2dd1abc6d90e428a04be`);
  deslop default/grammar-dev both `ok:true` 0 diagnostics (hashes
  `106a278bcfe3767fdb915046bc3e7ae668bfcc79b628f301207ca76ac2fff050`,
  `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`);
  frozen M5/M6/M7/M9/M11 SHA256SUMS all OK; docs links 121/0 broken;
  `git diff --check` clean. Pi Lens/LSP comparator unavailable (Pi Lens
  package absent; standalone LSPs present without matched Pi workflow) —
  Gate F comparison target OPEN.

- M16-E owner-disposition closeout (no new model trials): verified partial
  checkpoint committed/pushed, no M16-E or M16 tag; final 15-cell matrix
  (`8211bbd4...`) and superseded gate-bug matrix (`e634637b...`) preserved;
  Task B +159.7% regression retained; Pi Lens/LSP comparator unavailable and
  Gate F OPEN; S5 switch/reload/compaction and tsc typecheck gaps recorded in
  the M16-E closeout section. M16-E PARTIAL; M16 PARTIAL.

- M17 standalone live relationship intelligence (pre-closeout candidate tree;
  owner-disposition closeout follows; no model comparison):
  `tools/check.sh` exit 0 (`.cache/m17-20261223/tools-check-final.log`
  SHA-256 `e2c3e183da2f2e3597c0b93b30308a0dfa7070f794d2a116d90eab393c94d330`;
  default/analysis/application/application+analysis/application+grammar-dev/
  application-serde/mixed tests all pass, 440 individual tests passed/0
  failed/4 ignored across 111 test-result groups including architecture 5 and
  grammar qualification 7); full serial
  `cargo test --features application,grammar-dev -- --test-threads=1` pass
  362/0 fail/25 ignored (log SHA-256
  `084103b53f12f9bec94dcb263315ab168b2c7a01125855aa64c54783d8c312f0`);
  `cargo check --no-default-features` exit 0 and no-default serial tests
  pass/0 fail (log hashes `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`,
  `ba7a0302859633e2d5d46a943ae31d708bc221558daec2f562a1e0fd22bb47e6`);
  helper tests 21/21 pass, helper clippy/fmt pass (log hashes
  `6414c255a9ca3b6b3d0bcdbeea9fdf945ea58e49ea9af224df2b60ba91c45639`,
  `7a6a38043b09c2d8a7e55bc4c135393fd2124a8a43952cdf2ba1c8ae2de3a6d8`);
  Pi extension node tests 10/10 pass (log SHA-256
  `e8e89a4f5de8310115fcf84082b7f0ed670abbb7825f9c35cf383b826bbc7353`);
  actual pinned Pi 1.10.0 native-edit smoke exit 0, tools `read,edit`,
  edit feedback 394 chars with `relationship: renamed:helper->assist;
  affected_usage_candidates=1 [helper@41]` (log SHA-256
  `eaefcc35f6e12574c4d867bf76ce92311dc14ca5810352b2fb82f8c4ab7c8b02`);
  standalone resource probe receipt `.cache/m17-20261223/resource_probe.json`
  SHA-256 `873091eb31fd250466600238da653d4e095599542ae4a93b7e52842fe7a3cb1a`
  and host-state receipt `.cache/m17-20261223/resource_probe_host.log`
  SHA-256 `709695f6bb2a63c0b6315a88c7e9704bf397fbd1dd4dcfbbdd59e5cffa5e6afa`
  (single-run noisy shared host; no external speedup/memory claim); doc
  links 0 broken; `git diff --check` clean; frozen historical evidence,
  production defaults, 11-language cap and M5 Gate C/F2/F3 OPEN preserved.
  M17 gate status and explicit lexical/semantic/Pi/cross-file limitations are
  recorded in `docs/M17-LIVE-RELATIONSHIP-INTELLIGENCE.md`; no LSP/Pi Lens
  comparator was available or claimed.

- M17 owner-disposition closeout (final audited tree; accepted within frozen
  scope): missing deterministic fixture coverage and mandatory closeout
  checks were added before final verification — relationship suite now 6/6
  tests pass (`.cache/m17-20261223/relationship-tests.log` SHA-256
  `9c1d0e74addebe344a9f10847796cc79b18a68a8982df3e5a0446d984a8fb21b`),
  application-serde relationship suite 6/6
  (`5fbb4623a9960d97a7d13608cdaa54318d1ed5aa2a5f6fa2ab04c29bf61a90de`),
  full serial `cargo test --features application,grammar-dev --
  --test-threads=1` pass 364/0 failed/25 ignored (log SHA-256
  `37361844aecf5bee9862fca613e54fa0fbdf1971db6023270c8436d654e6fc7a`);
  `tools/check.sh` exit 0, 440 passed/0 failed/4 ignored across test-result
  groups (log SHA-256
  `74cc1653d6ad4838a8c2786a7b02f046d2dee6c0b26f5c8cf7586352c4b51b39`);
  `cargo check --no-default-features` exit 0 and no-default serial tests
  exit 0 (hashes `a13905646e2aed93ec6ea9ed6ac91490a4e01f91af0215c3965279a910612149`,
  `323ff26dff76e32a8a65efca99e74116c8b429d0d69f227d8191de8cb9bb6c38`);
  helper fmt/clippy pass and helper tests 25/25 pass (protocol 22/22; hashes
  `082dfffd3ef834a0504a0e4f4bb8610fde75ca85db5615a0041d339eb1ea2d70`,
  `58400be54362f01ddc2898dee38e96660358f9da774f993f8e22d8735f4b8e34`);
  extension node tests 10/10 (log SHA-256
  `814368e9c5edbf89e3e2c749decca59ceda67134ae01b7de7e83e3bbd71bcb4e`);
  actual pinned Pi 1.10.0 native-edit smoke remains final-production receipt
  (`eaefcc35f6e12574c4d867bf76ce92311dc14ca5810352b2fb82f8c4ab7c8b02`);
  frozen fixture manifests 204 files OK (log SHA-256
  `ef7e26bb1a20abd20959a89c44a900c0269360ff9a06b0a7835d25ddf2b87ce6`);
  deslop default and grammar-dev both `ok:true`/0 diagnostics (hashes
  `106a278bcfe3767fdb915046bc3e7ae668bfcc79b628f301207ca76ac2fff050`,
  `a59a97bd1db3973cb7a7060cacb77ed8426aa53062f92ac57d7a8f51ebd41d77`);
  docs links 0 broken; `git diff --check` clean; guarded production defaults,
  new-frontend absence, 11-language cap, `.deslop-allow`, historical evidence
  and preexisting untracked `docs/archive/HANDOFF-20261220.md` unchanged; no
  zg dependency/invocation. Final audit confirms lexical candidates are not
  semantic bindings, incremental state is per-file recomputation with cached
  reuse, Pi feedback is same-file only, and no comparative agent qualification
  or full cross-file/LSP claim is made. M17 frozen mandatory gates A–H PASS
  within declared scope; M17 committed/pushed with annotated completion tag
  `m17-live-relationship-intelligence`; M16 remains PARTIAL and M5 Gate
  C/F2/F3 remain OPEN.


## M19 efficiency evidence (2026-12-23)

Accepted E2/E3 probe evidence: `.cache/m18-m20-20261223/receipts/m19/`
(`final-vs-baseline-paired.json`, paired release medians: W1 repeat extraction
0.214x baseline, delta 0.266x, workspace changed 0.364x; W3 sync 0.732x,
register 0.780x, context 1.009x; retained bytes and RSS unchanged). Rejected
E1 receipt `e1-paired.json` preserved; no optimization claim beyond measured
workloads.


## M20 live coding qualification evidence (2026-12-23)

Finite M20 Pi 1.10 RPC matrix (`openai-codex/gpt-6-luna`, retrieval tool
inactive, isolated fresh git workspaces): 18 trials / 6 tasks / 3 conditions
all verified; raw per-trial results `.cache/m18-m20-20261223/m20/results/`,
aggregate `.cache/m18-m20-20261223/m20/summary.json` (candidate 6 cross-file
notes, 0 false positives observed, T5 silent; baseline 3 same-file notes; same
29 tool calls/10 turns across conditions). No matched LSP comparator was
available (recorded blocker); bounded-scope readiness only.


## Bonus E4 rejected evidence (2026-12-23)

148-file frozen corpus `register_paths` paired release median 135.74 ->
121.77 ms (0.897x, below frozen >=20% criterion; counts/bytes/declarations
identical); reverted, no source effect. Receipt
`.cache/m18-m20-20261223/receipts/m19/e4-paired.json`.


## M21 engine optimization/quality evidence (2026-12-24)

- R1 paired Pi process-tree forensic: `.cache/m21-20261223/receipts/r1-pi-forensic.json` (candidate tree RSS 135.0–137.6 MiB vs native 127.5–130.8; helper child ~5.2 MiB; M20 outliers not reproduced; 148-file corpus 7,100,195 retained bytes, helper 14.2 MiB RSS).
- E7 accepted: `.cache/m21-20261223/receipts/e7-paired.json` (W2 warm JS context 0.125 -> 0.049 ms, -61%).
- E8/E8b rejected/reverted: `e8-scanner-paired.json`, `e8-clean-paired.json` (~1–3%), `e8b-paired.json` (1.6%), below frozen 20%.
- E5/E6 accepted: `quality-baseline.json` -> `quality-e5.json` / `quality-e6.json` (member and local-binding false positives removed, positives preserved; E6 corpus retained bytes -0.8%, extraction +3.2%).
- R4 harder suite `.cache/m21/r4/summary.json` and `results-initial/`: initial native/baseline/candidate 5/6 each; H1 failure exposed duplicate-path display; E9 test and post-E9 candidate H1 pass recorded.
- Baseline M18–M20 canonical confirmation: `.cache/m21-20261223/receipts/baseline-tools-check.log` exit 0.


## M22 adaptive scale evidence (2026-12-24)

- Final scale/latency/stress/large-file receipts: `.cache/m22-scale/receipts/`
  (`final-idle.log`, `final-scale-256.log`, `final-scale-1k.log`,
  `final-scale-5k.log`, `final-scale-10k.log`,
  `final-scale-50k.log`, `final-edit-10k.log`, `final-cross-10k.log`,
  `final-stress-10k.log`, `final-stress-1k-100k.log`,
  `final-large-profile-1m.log`, `final-large-edit-1m.log`,
  `final-large-profile-5m.log`, `final-large-edit-5m.log`,
  `final-large-register-5m.log`, `final-host-before.log`,
  `final-host-after.log`, `final-measurements.exit`=0).
- Key achieved values: idle 3.19 MiB RSS; 1k 9.81 MiB; 10k 53.52 MiB / 3.15 s /
  0 rejections; 50k 243.19 MiB / 22.5 s / 0 rejections (stretch >128 target,
  <256 max); 10k edit p95 0.253 ms; cross p95 2.471 ms; 1 MiB edit p95
  40.10 ms; stress 0% RSS growth (10k×10k and 1k×100k); 5 MiB register
  31.50 MiB/335.6 ms accepted, edit p95 426.20 ms / 475.25 MiB explicit
  stretch limitation. Shared host before/after load 5.00/4.52; single final
  run, RSS/PSS per process.
- Comparison baseline receipts retained: `scale-helper-10k-initial.json`
  (271 MiB RSS / 99.46 MB retained at 10k), `scale-helper-1k-initial.log`,
  `rel-compact-50k.log`. See [M22-SCALE.md](M22-SCALE.md) for gates and
  limitations.


## M23 scale continuation evidence (2026-12-24)

- Frozen hypotheses/profile/state: `.cache/m22-scale/CAMPAIGN-STATE.md`
  (H1 scale Core limits, H2 Arc ownership, H3 fast internal identity/component
  skips; baseline `758641d`).
- Isolated probes: `h1-runtime-profile-5m.log`, `h1-helper-profile-5m.log`,
  `h1-large-edit-5m.log` (426.2 -> 211.7 ms, ResourceExceeded -> Complete),
  `h2-helper-profile-5m.log`, `h2-large-edit-5m.log` (187.5 ms,
  393.5 MiB), `h3-components-5m.log`, `h3-helper-profile-5m.log`,
  `h3-large-edit-5m.log` (160.8 ms, 393.6 MiB), `h3-edit-10k.log`.
- Final M23 receipts `.cache/m22-scale/receipts/m23-*.log`:
  `m23-large-edit-5m.log` = p95 144.34 ms / RSS 384.28 MiB (M22 baseline
  426.20 ms / 475.25 MiB), `m23-large-edit-1m.log` = 33.60 ms / 80.90 MiB,
  `m23-helper-profile-5m.log` sync 131–150 ms Complete with 104,694 reused
  nodes, `m23-scale-50k.log` 243.16 MiB / 16.86 s / 50,000 indexed,
  `m23-scale-10k.log` 53.46 MiB, `m23-edit-10k.log` p95 0.137 ms,
  `m23-cross-10k.log` p95 1.737 ms, stress 10k/100k zero RSS growth;
  host before/after load 4.12/3.83; single final run, per-process RSS/PSS.
- H4 rejected/reverted: `h4-index-50k.log` (194,184 KB RSS vs 191,776 KB
  baseline), `h4-scale-50k.log` (251.4 MiB vs 243.2 MiB helper), `h4-scale-1k.log`;
  workspace tests passed, but high-water reallocation retention outweighed slot
  savings; no production effect.
- Core apply phase trace (temporary, reverted): 5 MiB source 3.0 ms, lex
  53.1 ms, reuse collection 22.4 ms, parser 33.1 ms, assignment 10.1 ms;
  50k components `h3-index-50k.log` 188 MiB + `h3-rel-50k.log` 57 MiB.
  Canonical verification `m23-tools-check.log` exit 0; helper/extension final
  tests saved after checkpoint. See
  [M23-SCALE-CONTINUATION.md](M23-SCALE-CONTINUATION.md).


## M24 prefix-preserving lex evidence (2026-12-24)

- Frozen H5 and M24 state in `.cache/m22-scale/CAMPAIGN-STATE.md`;
  implementation `src/engine/lex_incremental.rs`,
  `src/engine/frontend.rs`, `src/engine/frontends/javascript/frontend.rs`,
  `src/engine/session.rs`.
- Lex parity (`lexprobe`, `large-5m`): general incremental lex 60.16 ms vs
  prefix-preserving 0.011 ms, identical tokens/states, scanned 10–11 bytes;
  append probe 9.95 ms scanning 17 bytes.
- Application measurements: `h5c-large-edit-5m.log` p50 79.65 ms / p95
  143.16 ms / RSS 307.68 MiB (M23 112.77 / 144.34 / 384.28); per-sample list
  shows 18/20 steady 75–89 ms; `h5b-large-edit-1m.log` p95 34.54 ms / RSS
  65.77 MiB; `h5b-edit-10k.log`; `h5b-large-profile-5m.log`; helper profile
  `h5-helper-profile-5m.log`.
- Coverage: `tests/core_incremental_lex.rs` now 11 tests (append in-place,
  same-length suffix document preservation, merge fallback, session fresh-tree
  equivalence/reuse); helper 29 passed; extension 14 passed; canonical
  verification `m24-tools-check.log`/`.exit` exit 0 including grammar-dev
  qualification 7 passed (327.7 s).


## M25 trivia tree reuse evidence (2026-12-24)

- Frozen H6 in `.cache/m22-scale/CAMPAIGN-STATE.md`; implementation
  `src/engine/session.rs`, `src/engine/lex_incremental/prefix.rs`,
  `tests/core_incremental_lex.rs` (12 tests).
- `sessionprobe` 5 MiB marker apply ~50 ms -> 0.7–2.7 ms steady,
  `bytes_reparsed=0`; helper `h6-large-edit-5m.log` p50 25.06 ms, RSS
  300.86 MiB (M24 79.65 ms / 307.68 MiB; M23 112.77 / 384.28), p95 144.34
  from two changed-boundary samples; `h6-large-edit-1m.log` p50 11.27 ms,
  RSS 64.60 MiB.
- Canonical verification `m25-tools-check.log`/`.exit` exit 0 including
  grammar-dev qualification 7 passed (293.5 s); helper 29 passed, extension
  14 passed (`m25-helper-tests.log`, `m25-extension-tests.log`). See [M25-SCALE-EVOLUTION.md](M25-SCALE-EVOLUTION.md).


## M26 literal reuse and suffix convergence evidence (2026-12-24)

- H7/H8 frozen in `.cache/m22-scale/CAMPAIGN-STATE.md`; implementation
  `src/engine/lex_incremental/prefix.rs`,
  `src/engine/frontends/javascript/frontend.rs`, `src/engine/session.rs`,
  `tests/core_incremental_lex.rs` (12 tests).
- Representative 5 MiB middle-edit profile `m26-editprobe-5m.log`:
  number 76.18 -> 6.75 ms (`bytes_reparsed=0`), identifier 130.11 -> 61.66 ms
  (normal parse, lex 10 bytes), insertion newline 103.83/114.95 ms, deletion
  space 111.35/106.68 ms; demonstrates H7/H8 gains and explicitly leaves
  general reconstruction as next frontier.
- Canonical verification `m26-tools-check.log`/`.exit` exit 0 (qualification
  7 passed, 315.2 s); helper 29 passed, extension 14 passed
  (`m26-helper-tests.log`, `m26-extension-tests.log`). Concurrent profile
  rerun in receipt shows host sensitivity; quieter pre-verification values are
  used in the report table. See [M26-SCALE-EVOLUTION.md](M26-SCALE-EVOLUTION.md).


## M27 architectural evolution and live intelligence evidence (2026-12-24)

- Frozen scope and hypotheses: [M27-SCOPE.md](M27-SCOPE.md); report:
  [M27-REPORT.md](M27-REPORT.md). Implementation spans localized incremental
  root reconstruction/in-place lex splice (`src/engine/session/`,
  `src/engine/lex_incremental/splice.rs`), 11-language scope/import/qualified
  relationship analysis (`src/application/relationship/lexical/`,
  `resolve.rs`), import-aware Pi feedback (`integrations/pi-helper/`,
  `integrations/pi/`), and compact workspace/relationship ownership
  (`src/application/workspace/index/`, `src/application/relationship/index/`).
- H1/H2 receipts `h1-h2-edit-measurements-20261224.txt` and
  `h2-lex-measurements-20261224.txt`: 5 MiB identifier edit 17.4–17.9 ms
  (`bytes_reparsed=34`), insertion/deletion 30.5–33.2 ms, lex phase 8–15 µs;
  fresh-tree equivalence covered by `tests/core_incremental_inplace.rs` and
  incremental/checkpoint suites.
- H3/H4 receipts `h1-h3-measurements-20261224.txt`, `scenario-*.json`,
  helper/extension suites: 32 KB snapshot 1.295 → 1.496 ms (+15.5%), delta
  3.782 → 4.160 ms (+10.0%); 11-language scenarios and Pi protocol/extension
  tests pass (helper 31, extension 15). Corpus usages rise 6.6M → 13.0M due
  intentional 11-language coverage.
- H5 receipts `h5-helper-final2.jsonl`, `h5-final-validation.jsonl`,
  `h5-throughput-paired-50k-v2.jsonl`: 50k helper HWM 248,984 → 162,052 KiB
  (158.25 MiB, −34.9%, target ≤160 MiB; stretch 128 MiB not reached, gap
  30.25 MiB); 50k retained logical bytes 283,254,692 → 164,875,148 with
  0 rejected files; 10k helper 34,248 KiB (≤64 MiB); 10k×10k edit stress
  warm=final 34,332 KiB (0% growth); 50k workspace index 4,932 → 4,007 ms and
  upsert-only 1,918 → 1,676 ms; 32 KB workspace update 1.092 → 1.079 ms;
  32 KB relationship update 0.698 → 0.899 ms (includes expanded H3 extraction,
  reported as a limitation in the report).
- Canonical gate receipt `m27-tools-check.log` (full `tools/check.sh` matrix)
  and helper/extension test receipts are preserved under `.cache/m27/receipts/`.


## M28 live integrity checks evidence (2026-12-24)

- Scope/report: [M28-SCOPE.md](M28-SCOPE.md), [M28-REPORT.md](M28-REPORT.md).
  Implementation: `src/application/checks.rs`, `RelationshipWorkspace::checks`,
  lexical comment skip and language-compatible check resolution,
  helper `checks` responses (`integrations/pi-helper/src/service.rs`), and Pi
  extension post-edit/context/outline rendering (`integrations/pi/extension.ts`).
- Baseline `baseline-seeded.jsonl`: 0/11 languages detected seeded semantic
  typos/missing imports/exports/duplicates with parser/relationship delta;
  baseline facts had unresolved usages but no check consumer. Current
  `workflow-current.jsonl`: clean 11/11, typo 11/11, missing export/import
  11/11; `current-seeded-checks.jsonl` records per-language findings.
- Precision/latency (`check-bench.txt`, `corpus-checks6.txt`): frozen 148-file
  corpus 0 certain findings (74 uncertain MissingModule due subset corpus);
  85.9 ms release for all 148 files; synthetic 37.6 KB/149-target check mean
  0.61 ms.
- Resources (`helper-scale-m28.jsonl`): 10k helper HWM 34,228 KiB; 50k helper
  HWM 158,832 KiB (155.1 MiB ≤160 MiB), 50,000 indexed, 0 rejected.
- Tests: `application_live_checks` 6; relationships 11; scenarios 6;
  workspace 13; runtime 8; helper 32; extension 16. Canonical gate
  `m28-tools-check.log` exit 0 (full `tools/check.sh`; grammar qualification
  7 passed); final helper/extension receipts `m28-helper-tests.log`/
  `m28-extension-tests.log`.


## M28 second iteration evidence (2026-12-24)

- Scale/noise/re-export implementation: `integrations/pi-helper/src/checks.rs`,
  `integrations/pi-helper/src/service.rs`, `src/application/checks/`,
  `src/application/relationship/index.rs`, `integrations/pi/extension.ts`.
- Research `undefined-probe.txt`: 3,058 unresolved-call candidates across 148
  corpus files (Python 1,915, C 379, JS 228, Rust 227, Go 212, Java 10,
  Svelte 25, TS 9, Vue 9); root cause is retained-fact/scope-binding gap, not
  a safe checker filter.
- Scale checks + tests: helper protocol 34 passed (scale on-demand typo/missing
  export; preexisting uncertain noise filtering); extension 16 passed;
  application live checks 7 passed. Resource `helper-scale-m28-final.jsonl`:
  50k HWM 158,948 KiB, 10k 34,456 KiB; `check-bench-final.txt`: 148-file corpus
  141.4 ms under load ~7.3, synthetic 37.6 KB 1.00 ms, 76 uncertain / 0 certain.
- Live agent trials `live-trials-final.json` (gpt-6-luna, 9 tasks × 3):
  native 7/9 (42 calls, 123,775 tokens), M27 baseline 9/9 (44, 120,807),
  M28 candidate 9/9 (43, 124,640, 3 check notes). Candidate T2/T7 feedback
  ambiguity bug was found/fixed mid-study; final reruns passed. No incremental
  correctness gain over M27 established in this small suite; recorded as
  limitation.
- Canonical gate `m28-tools-check-v2.log` passed (exit 0) after second
  iteration: rustfmt, architecture rules (5), clippy default/analysis/
  grammar-dev/application/mixed/serde, default/analysis tests, application/
  mixed/serde suites, grammar qualification (7), package hygiene; live checks
  7, helper 34, extension 16 passed.


## M28 third iteration evidence (2026-12-24)

- Foundation: `src/application/relationship/types.rs`, `resolution.rs`,
  `resolution/export.rs`, `lexical/analyzer/{facts,setup,args,nested}.rs`,
  `lexical/syntax/params.rs`, `checks/rules_calls.rs`,
  `checks/rules_imports.rs`, `integrations/pi-helper/src/checks.rs`,
  `integrations/pi/extension.ts`.
- Precision/perf `foundation-measurements-v2.txt` (host load ~5.2): 148-file
  corpus 0 certain / 76 uncertain MissingModule, 0 WrongArity; 96.6 ms corpus
  check pass, 0.71 ms synthetic 37.6 KB, 16.7 MB HWM. `undefined-probe.txt`
  remains the 3,058-candidate root-cause baseline. `helper-scale-foundation.jsonl`
  (host load 6.2–7.6): 50k HWM 159,016 KiB, 10k 34,208 KiB, retained logical
  164,875,148.
- Tests: `m28-foundation-tests.log` (foundation 6, live checks 7, relationships
  11, scenarios 6, workspace 13), `m28-helper-tests-v3.log` (35 passed),
  `m28-extension-tests-v3.log` (16 passed), canonical `m28-tools-check-v3.log` (exit 0).
- Live trials `live-trials-final-v3.json` (16 tasks × 3 = 48 trials):
  native 11/16, M27 baseline 16/16, M28 candidate 16/16; calls 87/98/100,
  tokens 258,743/288,494/286,607, check notes 0/0/7. Distinguishing T20
  hidden-random-caller repeated 3× (`live-t20-run1..3/`): native 0/3, M27 0/3,
  M28 3/3; candidate check note exposed all 3 hidden paths vs M27 truncation.
  T13 scale re-export false `missing_module?` bug found and fixed during the
  study; helper scale re-export test added.


## M28 fourth iteration evidence (2026-12-24)

- Foundation: semantic side table and checks in
  `src/application/relationship/types/semantics.rs`,
  `src/application/relationship/extract/semantics.rs`,
  `src/application/relationship/lexical/analyzer/{annotations.rs,annotations/variables.rs,returns.rs,nested.rs}`,
  `src/application/relationship/lexical/syntax/contract.rs`,
  `src/application/relationship/resolution/typed.rs`,
  `src/application/checks/{rules_types.rs,rules_calls.rs,mod.rs}`,
  `src/application/relationship/index.rs` (`files_using_name`),
  `integrations/pi-helper/src/service.rs` (container-name candidate discovery),
  `integrations/pi/extension.test.ts`; tests in
  `tests/application_semantic_contracts.rs` and helper
  `scale_mode_member_signature_change_checks_typed_receiver_callers`.
- Probes/receipts: `semantic-probe-current.jsonl` (35/35 bad detected, 0/35
  clean false), `resolution-probe-current.jsonl` (14/14 nested/typed receiver),
  `limits-probe.jsonl` (13 documented gaps, 0 findings),
  `corpus-checks16.txt` (148 files, 76 uncertain MissingModule, 0 certain),
  `semantic-measurements.txt` (host load 4.55→6.33; corpus 114.580 ms,
  synthetic 0.779 ms, HWM 19,088 KiB; helper 10k HWM 31,436 KiB, 50k HWM
  141,404 KiB = 138.1 MiB, retained logical 164,875,148, 0 rejected).
- Live trials: `live-semantic-trials.json` and
  `semantic-trials/{run1,run2,run3,visible1,visible2}/` (T21–T23 3 repeats,
  T24–T25 2 repeats): hidden native 0/9, M27 baseline 0/9, M28 candidate 9/9
  (9 notes, all 3 hidden paths); visible 4/4 all conditions; candidate hidden
  calls/tokens 107/142,901 vs baseline 75/112,938 vs native 53/74,545
  (`totalTokens`).
- Tests: `m28-extension-tests-v4.log` (17 passed), `m28-helper-tests-v4.log`
  (38 protocol + 3 process passed); canonical gate `m28-tools-check-v4.log`
  (exit 0; see receipt for clippy/architecture/default/analysis/application/
  mixed/serde/qualification/hygiene counts).


## M28 closure evidence (2026-12-24, checkpoint 0983ff1)

- Implementation checkpoint `0983ff1` pushed to `origin/main`; baseline M27
  `bd076f0` preserved; closure documentation makes no source changes.
- Canonical gate `m28-tools-check-v4.log`: `tools/check.sh` exit 0 (fmt,
  architecture rules 5, all Clippy feature matrices `-D warnings`,
  default/analysis tests, application runtime/workspace, application+analysis
  adapter, application+mixed source maps, application-serde bounds,
  grammar-dev qualification 7 passed in 286.1 s, package hygiene).
- Targeted tests: `m28-application-tests-v4.log` (foundation 6, live checks 7,
  relationship scenarios 6, relationships 11, semantic contracts 8 passed);
  `m28-helper-tests-v4.log` (38 protocol + 3 process passed);
  `m28-extension-tests-v4.log` (17 passed).
- Research/measurement receipts remain `.cache/m28/receipts/`
  (`semantic-probe-current.jsonl`, `resolution-probe-current.jsonl`,
  `limits-probe.jsonl`, `corpus-checks16.txt`, `semantic-measurements.txt`,
  `live-semantic-trials.json`, `semantic-trials/`).
- M28 completion criteria met with unresolved limitations explicitly recorded
  in [M28-SCOPE.md](M28-SCOPE.md) closure record and
  [M28-REPORT.md](M28-REPORT.md): CFG/data-flow/type inference gaps, 3,058
  unresolved-call candidates, 76 uncertain MissingModule, syntactic typed
  receivers, bounded scale candidate discovery, and limited constructed live
  trials. Historical unresolved gates unchanged.


## M29 system-wide intelligence evolution evidence (2026-12-25, checkpoint 9f22257)

- Implementation checkpoint `9f22257` pushed to `origin/main`; baseline
  `e5d8d14` preserved.
- Scope/report: [M29-SCOPE.md](M29-SCOPE.md), [M29-REPORT.md](M29-REPORT.md).
- Source areas: semantic flow/assignment/return propagation, containers,
  heritage/interface/override/overload checks, nullable access checks,
  `CheckFix` in application/helper/Pi extension; generated JS grammar
  object-pattern alias defaults/rest parameters with regenerated tables.
- Receipts: `.cache/m29/qualification/check.log` (`tools/check.sh` exit 0;
  grammar qualification 7 passed in 280.70 s), `measurements.txt` (paired
  check benchmark and helper 10k/50k scale memory; host state before/after),
  `grammar-dev-full.log` (full suite exit 0: 347 passed, 25 ignored), targeted
  application/helper/extension test logs, `no-default-check.log` (exit 0), and
  `.cache/m29/probe` binaries for limits/corpus/frontend probes.
- Key results: limits probe 11/13 M28 gaps closed; corpus zero certain
  false positives (76 uncertain `MissingModule` unchanged); repeated
  11-language workflows 3 cycles each and 14 independent semantic tasks pass;
  generated frontend real-world coverage 14 pass (Python match/walrus/triple/
  nested format and JS patterns/modern fixtures plus projections/incremental);
  helper scale retained logical bytes unchanged and 50k HWM 141,624 KiB.
- M29 completion criteria met with explicit remaining limits (unbound
  identifiers, implicit Go interface satisfaction, no full CFG/type inference/
  macros, bounded check latency overhead, documented generated-frontend gaps).


## M29 continuation and closure evidence (2026-12-25, checkpoint `849cfe4`)

- Final implementation checkpoint `849cfe4` pushed to `origin/main` (chain
  `9f22257` → `20fe670` → `dc62918` → `93c3de1` → `849cfe4`); baseline
  `e5d8d14` preserved. Closure docs reconciled in M29 scope/report.
- Scope/report/qualification: [M29-SCOPE.md](M29-SCOPE.md),
  [M29-REPORT.md](M29-REPORT.md), M29 sections of
  [QUALIFICATION.md](QUALIFICATION.md).
- Continuation source areas: shared path index (`relationship/path_index.rs`),
  bounded workspace knowledge/check cache/reverse dependents
  (`relationship/workspace/`), scoped/indexed scale resolution, initializer/
  assignment expression type flow, Python generated `except*`/async
  comprehensions and PEP 695 type parameters (regenerated tables; Python 564
  states/330 productions/0 conflicts).
- Final receipts (ignored): `.cache/m29/qualification/check-continuation-final2.log`
  (`tools/check.sh` exit 0; qualification 298.63 s),
  `grammar-dev-full-final.log` (347 passed / 25 ignored / 0 failed),
  `helper-tests-final.log` (42 protocol + 3 process),
  `extension-tests-final.log` (17), `no-default-final.log` (exit 0),
  `closure-envelope.txt` (final check/workspace/helper 10k+50k envelope and
  host state), `initializer-flow-tests.log`, `helper-tests-continuation.log`,
  `grammar-coverage-pep695.log`, `frontend-coverage-pep695.log`,
  `workspace-scale-final.jsonl`, and `.cache/m29/live/` actual Pi trial raw
  receipts.
- Key results: gates 1–6 reconciled; 148-file corpus zero certain findings
  (76 uncertain unchanged); final envelope 50k helper HWM 144,152 KiB
  (140.8 MiB <=160 MiB), 10k 32,272 KiB, retained logical bytes unchanged and
  zero rejected; workspace 801-file index 11.983 ms / scoped check 0.012 ms;
  actual Pi hidden-dependent trials native 1/9, checkpoint 7/9, candidate 9/9
  (small single-model sample); limits/frontiers recorded honestly in
  [M29-SCOPE.md](M29-SCOPE.md) and [M29-REPORT.md](M29-REPORT.md).


## M30 product baseline qualification evidence (2026-12-25, docs baseline `80bf037`)

- Scope/contracts: [M30-SCOPE.md](M30-SCOPE.md) sha256
  `50221ba1c06942bdf539f214f18baafcf651f0efc17a19b2692800cb4eead27e`.
  Report: [M30-REPORT.md](M30-REPORT.md) sha256
  `21dc34abf42d96a2e4f4c8e3ef105f7ed5883d830cd3b7bfb25bd7cc13df91d1`.
  Gap matrix: [PRODUCT-0.1-GAP-MATRIX.md](PRODUCT-0.1-GAP-MATRIX.md) sha256
  `aad6dd0e698bd3cb979d597d3cf51b2d1e6e984890196773fef3691ac5eaacc9`.
- Source baseline unchanged from M29 `849cfe4`/`93c3de1`; M30 changed
  documentation records and added ignored measurement probes/receipts only.
- Raw receipts (ignored) `.cache/m30/receipts/`: `l1-l5a-baseline-fixed.txt`
  (148-file L1 coverage + L5a seeded/corpus/freshness), `l5a-overhead.txt`,
  `l5a-pi-suites.txt` (35 application check/semantic/flow/M29 tests; helper 42
  protocol + 3 process; extension 17), `frontend-suites.txt` (30
  frontend/query/recovery tests), `l2-l4-app-suites.txt` (49 application
  L2–L4 tests), `l2-l4-suites.txt` (core_engine 17/query 4/regressions 4),
  `parser/` (per-child host/command/stdout/stderr + `summary.json`; probe
  `parse_probe` sha256 `d5c8144a...`, cached Tree-sitter harness
  `84e55842...`, frozen workload hashes from M5), `resource/*.json` (idle/
  1k/10k/50k helper, application index 50k, compact relationship 50k, 5 MiB
  edit distributions, 10k edit/cross), `resource/large-components.txt`
  (5 MiB component attribution: parse ~0.2 s, relationship_snapshot 52.2 s,
  check_file 60.3 s, workspace upsert 86.5 ms, relationship index 2.7 s), and
  `resource/helper-10k-edit-current.txt` (10k p95 0.844 ms / cross 10.22 ms).
- Probe identities (ignored `.cache/m30/probe/target/release/`): `l1_coverage`
  `cb6a6ca8...`, `l5a_eval` `0fb4b20b...`, `resource_boundary` `db79694c...`,
  `parse_probe` `d5c8144a...` (full hashes in M30-REPORT §1).
- M30 key baseline outcomes: all 148 corpus parses lossless/schema/yield valid;
  L1 Complete coverage far below 99% for most frontends; L5a seeded 30/30
  expected confirmed, 0/30 clean FP, corpus 0 certain/76 uncertain, formal
  independent gate NOT MEASURED; parser JS/Py/Go full+inc median/p95 ratios
  all ≤1.00 vs pinned Tree-sitter in the current batch (other 8 languages/
  memory/query/recovery NOT MEASURED); 50k helper HWM 144,032 KiB (140.66 MiB)
  >128 MiB FAIL (app index alone 133,716 KiB = 130.58 MiB >128); 5 MiB
  trivia/append p95 42.63 ms PASS, core/app p95 23.4/23.2 ms PASS, helper
  general edit >300 s timeout FAIL due 52.2 s relationship snapshot/60.3 s
  check; idle/1k/10k/edit/cross/100k-growth PASS within scope; adaptive active
  cancellation absent; Pi no shared runtime; Pi product gate NOT MEASURED.
  Historical M5 Gate C/F2/F3/M13–M29 verdicts unchanged.

## M31 scalability and core-evolution evidence (2026-12-25, baseline `ed09510`)

- Scope: [M31-SCOPE.md](M31-SCOPE.md) sha256
  `38ed5005cd18ff0e3dc73008747c53f87e2b6209d495c5c66685190d3ef5b01a`;
  gate matrix: [M31-GATE-MATRIX.md](M31-GATE-MATRIX.md) sha256
  `5c94e3d365f5f41d5e7ed2a0912f7b627e7dc7ce644beb0358a801979703e7f7`;
  updated gap matrix: [PRODUCT-0.1-GAP-MATRIX.md](PRODUCT-0.1-GAP-MATRIX.md)
  sha256 `8aa829319a6d13778022d3dbdb5e73e1866eef7d69f9235e722617eb684e1c74`.
- Raw receipts (ignored) `.cache/m31/receipts/`: final current-source batch
  `final-*.json` with per-measurement host/process/input-hash snapshots
  `final-*-host.txt`; `final-manifest.sha256` records hashes of the scope,
  matrix, gap matrix, receipts and verification logs. Final receipt values:
  50k helper HWM 122,844 KiB (119.96 MiB), app index 113,124 KiB (110.47 MiB);
  5 MiB representative general edit p95 helper 30.904 ms/core 28.589 ms/app
  29.417 ms; whole-file component parse 58.84 ms/relationship upsert 148.23 ms/
  check 22.68 ms; 10k general edit p95 0.638 ms/cross 8.057 ms; idle/1k/10k
  helper HWM 3,340/8,072/28,508 KiB; 1k×100k edit stress RSS/HWM 8,036 KiB
  constant (0% growth); 5 MiB source restored to `.cache/m31/large.js.orig`
  (hash snapshots in host receipts).
- Verification logs (ignored): `tools-check-final.log` sha256
  `f3e0ef085316449153e48ec656d12e3bbed8d883e71eda51e5c64ed01ada3ae4`
  exit 0 (rustfmt, architecture rules 5, seven Clippy configs, default/analysis/
  application/adapter/mixed/serde suites, grammar qualification 7 tests,
  package hygiene); `extension-tests.log` sha256
  `efe29b6cf4294d79a6fb899769a48f99367408b599d1c8d5525768f41165222f`
  (17 passed); helper `cargo test` 42 protocol + 3 process passed; M31
  cancellation/recovery suite `tests/m31_cancellation.rs` 5/5 passed;
  `cargo check --no-default-features` exit 0. Relevant serial grammar-dev
  suites (incremental inplace/lex, language regressions, generated frontend
  coverage): `grammar-dev-relevant-final.log` sha256
  `825be9ddb56fba59283aeecd90b5a533751083df75122311500af485bd2187ff`
  exit 0 (2+12+4+9 passed, 1 ignored). The full serial grammar-dev run was
  stopped during the long debug run after 32/69 test binaries (no failure
  observed); grammar qualification 7 tests and the relevant suites above
  cover the changed engine paths.
- Probe assets (ignored): `.cache/m31/probe/src/bin/helper_sync.rs`
  (representative 5 MiB general-edit stream and deferred helper boundary),
  `.cache/m31/run_final.sh` (host snapshots + measurements), frozen original
  `.cache/m31/large.js.orig`; `.cache/m22-scale/probe/src/main.rs` for 50k/
  10k/1k×100k workloads.

## M31 qualification audit evidence (2026-12-25, after `331097d`)

- The `331097d` M31 5 MiB PASS is withdrawn: it measured a deferred helper
  response (30.90 ms) rather than equivalent M30 capability. Audit source
  removes deferred helper sync paths and restores baseline synchronous
  parse/structural/relationship/workspace computation; M31 is IN PROGRESS,
  mandatory 5 MiB gate FAIL.
- Audit receipts (ignored `.cache/m31/receipts/`):
  `full-helper-5m.json` sha256
  `c9f670ae8c12b9c17c7e0d849172e3298d2dcc46665c09b88eec5aecc5bd82f0`
  (20-sample full sync p95 2,364.33 ms, p50 2,063.79 ms; host/input hashes in
  `full-helper-5m-host.txt`); `full-stage-attribution.json` sha256
  `4f509fd5821a9d728c196a3b81311d90faaf64c420b3841ded8a687fec7d3987`
  (p95 parse 116.77 ms, structural 216.56 ms, relationship 1,859.13 ms,
  workspace 255.53 ms); `full-5m-check.json` sha256
  `1af248ad601a0dfc7936fc4a2bf9f3703cac51b71e997941b16721904cbe3093`
  (direct `check_file` 31.23/49.26 s; snapshot 459.88 ms);
  `full-5m-components-current.json` sha256
  `0f2f7422599dd94c3f529ee0c23f1313a5dcf192d1a2f0880c07a72d85be5e65`
  (parse 54.49 ms, workspace upsert 148.87 ms, workspace-exports check 22.15 ms);
  `full-5m-coverage-probe.json` sha256
  `84fd40c7456f05ce36a93601229fb3d1fa19e79355d3f3f76b4253775636042e`
  (full sync response: no deferred marker, structural/relationship fresh,
  scale checks 0 items/coverage_uncertain=true/truncated=false, index
  indexed revision 2); `deferred-refresh-probe.json` sha256
  `cabaaf516f8f6ee14cb3b16c662ee1e8e12e8025351c5399c5d568f6377da4e2`
  (measured at `331097d`: deferred sync p95 32.02 ms, next context p95
  473.73 ms; no edit structural/relationship delta).
- Verification receipts: `helper-tests-audit.log` sha256
  `e0174c038619823b57700735748580956c73697b17d17597f0dad8aef3cc074b`
  (42 protocol + 3 process passed); `extension-tests-audit.log` sha256
  `c19e9b2f12267662fcf6a222c4a243399d9e95dea9c7d0480506cf0d90da2c37`
  (17 passed); `tools-check-final.log` from `331097d` remains valid for
  unchanged root source (exit 0). Full serial regression suites completed on
  audited source: `full-serial-grammar-dev.log` sha256
  `7cb781a33657af714a499f5b96765779aa6e716e87e9567f1bd00205ad5f0bee`
  / `.exit` = 0 (66 suites, 347 passed, 0 failed, 25 ignored);
  `full-serial-application.log` sha256
  `fc5260b0880abdb28b1bbb957bc9fb9a81414b6eee3359618a6d39b7bad67f07`
  / `.exit` = 0 (64 suites, 283 passed, 0 failed, 2 ignored).
- Final audited docs: [M31-GATE-MATRIX.md](M31-GATE-MATRIX.md) sha256
  `703d109a07e1e15c37b39cf56bb9e3e4b071d1d31c808a93134286d8366f0844`; [PRODUCT-0.1-GAP-MATRIX.md](PRODUCT-0.1-GAP-MATRIX.md)
  sha256 `64947aaf27dd5728e580eefe5a4b69c083ea16c5ee56a8691325835bed175ae0`; [QUALIFICATION.md](QUALIFICATION.md) sha256
  `7aaa76b1024fa99db8deeff0dbe7241fe2ddfb49cc00d43dc53f6f9867cd146c`; frozen [M31-SCOPE.md](M31-SCOPE.md) unchanged sha256
  `38ed5005cd18ff0e3dc73008747c53f87e2b6209d495c5c66685190d3ef5b01a`.

## M31 remediation closure evidence (2026-12-26 checkpoint)

- Current-source full-synchronous 5 MiB general-edit probe
  (`.cache/m31/receipts/final-helper-5m.json`, sha256
  `035a47ca9d8e806a3d936910d1d3e45470518caea00f9f4e8aa122b38c48f0f0`):
  20 representative edits, p50 37.12 ms, p95 **47.685 ms**, max 545.84 ms
  (first cold sample); input sha256 `11480ff08ba50d52790c343d368732c4263842734bc14fde95eca7a4c2e8a29f`.
  Core `final-core-5m.json` sha256
  `a2bba4d09de1bb4b40c268aa6d89d81730bdba75ba6f0d836085dbcc3f4c3d2b` p95
  19.74 ms; application `final-app-5m.json` sha256
  `66528498d72bb64e957a3f5fbc181322e26d6d6e09e6c274d05885b8d948fd66` p95
  20.48 ms. No deferred response or omitted structural/relationship/index
  computation; helper scale >2 MiB live checks retain baseline explicit
  coverage uncertainty.
- Resource/throughput receipts (ignored `.cache/m31/receipts/`):
  `final-50k-helper.json` sha256
  `7de07619b0fb1d7b75b63ccf20359aaeebca0baaa2231556f55e2c540b7ea9ce`
  (125,568 KiB HWM = 122.63 MiB; 50k indexed); `final-50k-app.json` sha256
  `6af7daed8a5eeaf9f79fb2ac70d39d9838f5843347fc1aa05a809a076769dd4c`
  (116,672 KiB = 113.94 MiB); `final-idle-helper.json` sha256
  `8464d1528239e10cf9141f9876b72d5b171fd7b4f7d5e4359aaf090563934072`
  (3,384 KiB); `final-1k-helper.json` sha256
  `b58dc4d7045058948e325d9ea0bcad0f7f703ab0985bc640cbc72ed246ae11f1`
  (8,272 KiB); `final-10k-helper.json` sha256
  `e739c64d05922a2bb8ad8f0450a211aa0047df48b111d24f66ac17ffd91d57e9`
  (29,072 KiB); `final-10k-edit.json` sha256
  `8acc2f68ee8248a90b69517783c56ff487593c0726b4d4ca9f8527540eccb4ca`
  (p95 0.670 ms); `final-10k-cross.json` sha256
  `a5f38e6603573aa6f490f0383c74e4e8f31a7c9ab9ff6d93b33ec5aa25c8023c`
  (p95 9.508 ms); `final-1k-100k-stress.json` sha256
  `1d4412fa5013904d63a22c8adb003292d5922f01fe169cd63079b34919263f53`
  (8,476 KiB warm/final/checkpoints, 0 B growth). Host snapshots accompany
  each receipt in `final-*-host.txt`.
- Current verification receipts: `tools-check-current.log` sha256
  `bba09bc7bb3878d91432111be7f422ab2bbb1a50ed7c66f2b7871029ed68c99`
  exit 0; `full-serial-application-current.log` sha256
  `a7d3444050bc145703266c5950ed8ff15de11ed5153e026a0cef9524ca53df6c`
  (283 passed, 0 failed, 2 ignored); helper manifest current tests 42 protocol
  + 3 process passed; `tests/m31_cancellation.rs` 5/5 passed.
- Implementation record: incremental core lex/session localized edits;
  `incremental_outline_parse`; incremental relationship/workspace patch+shift
  with in-place snapshot update and rollback; lean `minimal_edit` validation;
  shifted structural fast path with scope/ambiguity fallback; helper live sync
  overlaps disjoint runtime/structural/relationship work with ordered workspace
  index update. M31 gate matrix: [M31-GATE-MATRIX.md](M31-GATE-MATRIX.md).
  M32 remains unqualified: [M32-GATE-MATRIX.md](M32-GATE-MATRIX.md).

## Wave 0 conformance baseline evidence (2026-12-28)

- Harness receipts under ignored `.cache/wave0/` (hashes in
  [research/WAVE0-CONFORMANCE-BASELINE-20261228.md](research/WAVE0-CONFORMANCE-BASELINE-20261228.md)):
  `default-outline.md` sha256 `9629513aafd42652c3f90fde631828cf2c9896fdd250622a3667aaf4d48d2342`;
  `application.md` sha256 `1b6b151fc430b4206b52125f7e594c8441d2549548e93483f9245f60a55b6f60`;
  `application-grammar-dev.md` sha256 `4e7ca8192f43473e540562f6c41960c4992889d45e28d140587ccb87a699a8b6`;
  `qualification-release.log` sha256 `5728cc55e450ca51ede5488ddbb4aa0bfd2add21ba11929e77b03f0c260e20d4`;
  `suites-application.log` sha256 `faefa5c68f41bf4e30f06b7536b5f93854350bd24fcc8a07e635887399b9bf2c`;
  `suites-grammar-dev.log` sha256 `b773705a2d9c7ee8b4c4ce3606c1bd7478507c23a8d3ed9376e793c28b34c0bc`;
  `suites-qualification-dev.log` sha256 `e15f071305a46d5fdbdc09bde1296516b1c2f40863a44e2d455657276f936336`.
- Development-only baseline; no PRODUCT gate/milestone status change, M32 OPEN.
- `tools-check.log` sha256 `00609c576990a542b8124bf8f512021dbfa3661bb31154abf30d52b17b2e0fea` (exit 0).

## Wave 1 Core L1/L2 foundation evidence (2026-12-28)

- Receipts under ignored `.cache/wave1/`:
  `tools-check.log` sha256
  `f3777b8893bb9b0b80a33a60c6a22b528475cf8b29b44a54d7742de8e1630f8b` (exit 0,
  includes new grammar-dev frontend suites and application+grammar-dev Core
  runtime suites); `matrix-application-grammar-dev.md` sha256
  `5c7cfb7368440e3c48b81a03d237510055c77514314ab657fc72b8802658e29e`
  (Wave 0 harness rerun: all 11 primary lowerings present, runtime
  IncrementalCore all 11).
- Expected-facts conformance tests: `tests/wave1_l2_conformance.rs` (10 passed),
  `tests/wave1_core_runtime.rs` (1 passed). Development evidence only; formal
  PRODUCT qualification unchanged; M32 OPEN.

## Wave 2 vertical role validation evidence (2026-12-28)

- New expected-role suite `tests/wave2_vertical_roles.rs` (11 passed) covers
  Core artifact fact parity for all 11 primary frontends and vertical
  L2→L3/L4 roles (TypeScript generic-parameter bindings and cross-file rename
  impact; Vue/Svelte script bindings; Go receiver parent/range relationship
  parity with legacy; Java/C/C++ token-header member/visibility/import/param
  roles; Rust no generic-token declaration leaks; diagnostics-summary initial
  Go/C# cross-item ownership).
- Receipts under ignored `.cache/wave2/`: `tools-check.log` sha256
  `f3a049bc16ebea95949b581ae4f5530c35ff1a08c40e8423ec8d7554c994f51a` (canonical
  gate exit 0, including new vertical suite); `application-all.log` sha256
  `9af4c0bd6ef2fd5468a07acc4989261d479a65d6214a50dc8fbc3c04f76d6d1b`
  (all 16 `application_*` targets under `application,grammar-dev`: 120 passed).
- Remaining role losses/representation gaps recorded in
  [research/WAVE2-VERTICAL-ROLES-20261228.md](research/WAVE2-VERTICAL-ROLES-20261228.md);
  formal PRODUCT qualification unchanged; M32 OPEN.

## Wave 3 member ownership and typed L4 evidence (2026-12-28)

- L2 member facts added for Rust fields/variants (including named variant
  fields) and `impl` method ownership, C/C++/Java/C# enum constants, Java/C#
  record components, and Python direct module/class assignments; Java enum
  grammar now separates constants from trailing members (generated tables
  regenerated; qualification freshness/roundtrip 7/7).
- Typed receiver cross-file impact/resolution added for Go/C#/Java same
  package/directory, explicit imports, and C/C++ includes; binding type
  extraction covers pointer/ref/qualified shapes; M32 Gate C pilot Java
  cross-file gap closed to 96/96 (all pilot metrics 100%/100%/0% false
  alerts/0 stale/0 failures; `.cache/wave3/gate-c-pilot-after-java-fix.json`
  sha256 `678fda0b78af0096cc952b7fe3a6131f5b2fec8b21647653dda9a7744d9d88ec`).
- Go incremental session ambiguity policy parity restored; frozen Gate B
  corpus final runs all valid/lossless/schema and incremental sequences/edits
  100% (`.cache/wave3/gate-b-final.json` sha256
  `0002d9d18077ae92a718fd2a8f283ff41d07f684fd77631f9371d093295e7fac`).
- Verification receipts under ignored `.cache/wave3/`: `tools-check.log` sha256
  `cfa2bdc965b0871cb154a93c8ce67bd641c671f8e5a373591078ea9381ec2f76` (exit 0);
  `application-all.log` sha256
  `432b27f817a2a548815003b4c4f946b2f45f2e620505ab1c9158564916b25495`
  (all 16 application targets under application,grammar-dev: 122 passed).
- Development evidence only; formal PRODUCT qualification remains unmeasured;
  M32 OPEN. Remaining gaps in
  [research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md](research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md).


## Wave 4 recovery and Gate E development evidence (2026-12-28)

- Recovery changes: generated structural item salvage, synthetic
  closing-delimiter completion (C/C++/Rust/C#/Java/Go/JS generated), Java/C#
  member wrapper recovery, C/C++ preprocessor EOF validation, JS/TS truncated
  declaration recovery, synthetic-close ASI handling. New tests
  `tests/core_recovery_qualification.rs` (9 passed).
- Frozen malformed-corpus comparator result under ignored `.cache/wave3/gate_e/`:
  `recovery_results.json` sha256
  `5fa34c2e8291d7464683aae10758a6f5b0899f421faf39ea49d10d0880adede8`;
  M32 corpus manifest sha256
  `d71ee941c226bd437347b331defdbfbc6c5b6b3d10ad9c00d0c8ea2c86ee735e`;
  pinned Tree-sitter probe sha256
  `e73aeee56c26609a25dbda8bffc3ed746f3d665f42b6135ba46ce4bcf95f3b6b`.
  Lossless/schema/full coverage 60/60 all 13 frontend entries; detection miss
  only the baseline-false-positive C case (valid counterpart also errors under
  Tree-sitter); C#/Python report 1/2 extra recovered diagnostics vs baseline.
  Declaration capture ratios: C 1.113, C++ 1.164, C# 1.411, Java 1.315, Rust
  1.050, Go 0.982, legacy JS 0.845, generated JS 1.141, legacy Python 1.013,
  generated Python 0.902, TS 1.032, Svelte 2.773, Vue query incomparable.
- Gate E development measurements on current source: latency
  `latency_results.json` sha256
  `8a65b581a526efbf302783c5dae720f3dbd8be78dc9c42dd68a470e12e30ee2d`
  (worst-batch full median/p95 0.847/0.733, incremental 0.083/0.141, query
  0.331/0.343; capture equality all batches); memory `memory_results.json`
  sha256 `54df8d17d7022a1957762600fb1074e08fed0384e5015f5fe3315452f5d2536b`
  (all total/delta peak RSS ratios <1; worst Go total 0.932/delta 0.910).
- Canonical `tools/check.sh` exit 0 receipt:
  `tools-check-wave4.log` sha256 `0fdedc4886b20fc1975e9fc43ed6b20051137552ebe31a04d787f96707e4cbc9`.
- Record: [research/WAVE4-RECOVERY-AND-GATE-E-DEVELOPMENT-20261228.md](research/WAVE4-RECOVERY-AND-GATE-E-DEVELOPMENT-20261228.md).
  Development evidence only; formal PRODUCT/M32 gates unchanged; M32 OPEN.


## Wave 5 residual recovery closure (2026-12-28)

- Legacy JS/TS full-syntax structural bodies (arrow/method/function-expression
  bodies visible to queries/facts, summary/projected compact path retained),
  TypeScript type-only export handling, Go failed-function recovered declaration
  envelope, and Python-generated suite salvage/declaration envelope; 13
  `core_recovery_qualification` tests pass.
- Frozen malformed comparator result `.cache/wave3/gate_e/recovery_results.json`
  sha256 `bc06525fbca3ab28ca2f3aaec4495b8cb906093c12264c40232a2fd6c9baf325`:
  lossless/schema/full coverage 60/60 all 13 entries; every frontend total
  captures meets/exceeds baseline (Go 1.055, legacy JS 1.211, generated JS
  1.141, Python legacy 1.013, Python-generated 1.002, TypeScript 1.105; Vue
  baseline yields 0 malformed captures vs ours 56).
- Gate B frozen corpus regression receipt `.cache/wave3/gate-b-wave5.json`
  sha256 `0081f8af6df728665db5eb1c18ae26d12f2d41b34f27a161ce959f64f66d292b`:
  all valid Complete 108/108 except unchanged C# 111/112; lossless/schema
  100%, malformed lossless/schema 60/60, incremental 100% (C# 111/112).
- Gate E development updates: latency sha256
  `9fe20bfe96faa8328ef8181940e6f915cd33ceb9d681759d7ce385986711009f`
  (worst full 0.708/0.682, incremental 0.080/0.134, query 0.327/0.351; 0 query
  capture mismatches); memory sha256
  `ff6c34ac37b6d76d95211a6cc0318dfe0b031862d0cb52d165cc4785df2efdc8`.
- Canonical `tools/check.sh` exit 0 receipt `.cache/wave3/tools-check-wave5.log`
  sha256 `f164f1175127d409c2801fe880ed59fc37184ae3a7ea791a91b71c747dbf6947`.
- Record: [research/WAVE5-RECOVERY-CLOSURE-20261228.md](research/WAVE5-RECOVERY-CLOSURE-20261228.md).
  Development evidence only; M32 OPEN.


## Wave 6 Gate F consolidation and Gate G regression/resource evidence (2026-12-28)

- External frontend registry test added (`runtime_generality_second_language` 2
  passed); shared raw-aware recovery finalization added so session/fresh
  recovery trees match for Go and generated Python; snapshot-reclamation and
  incremental-reparse tests updated to reflect intentional same-token tree
  sharing; four targeted regression batches pass.
- Gate B frozen corpus regression `.cache/wave3/gate-b-wave6.json` sha256
  `94d1037ce441022bf0ade46b4af220e02300bb1b0996d0fda0e31e340f3b3134`: valid
  108/108 Complete except unchanged C# 111/112; lossless/schema 100% valid and
  malformed; incremental 108/108 sequences and 324/324 edits (C# now 112/112,
  336/336; C++ 135/135, 405/405).
- Gate G resource remeasurement (current source, noisy host load 8.22; receipts
  `.cache/m32/receipts/gate-g-resource/`): **5 MiB helper general-edit p95
  554.37 ms FAIL >50 ms** (p50 26.13; direct rerun p95 631.63; HWM 372,488 KiB);
  core/app 5m p95 14.73/15.02 ms; 50k helper/app HWM 87,364/115,680 KiB PASS;
  10k edit/cross p95 0.63/5.22 ms PASS; idle/1k/10k HWM 3,436/7,540/21,992 KiB
  PASS; 100k growth 0 B PASS. Full serial grammar-dev exposed/fixed two test
  contract mismatches and two session recovery parity bugs; targeted reruns
  pass, but a single-command full serial run remains incomplete due >30 min
  debug table-build cost.
- Gate E current-source development update: latency `.cache/wave3/gate_e/latency_results.json`
  sha256 `5e0ed97872b191caaccd3bfb07223f23f39b464f9bf2368a93e454a61b60861f`
  (worst full 0.685/0.682, incremental 0.081/0.081, query 0.368/0.370; zero
  query mismatches); memory `.cache/wave3/gate_e/memory_results.json` sha256
  `d03cf2009828a9ceb668275ef016438c7fbb5cc2e246e71fb51e2c59c3459653`.
- Canonical `tools/check.sh` exit 0 receipt `.cache/wave3/tools-check-wave6.log`
  sha256 `1c7f146adc42ac8ed0402668ac83a12fef25ea6991f2a8432efd692ede1f4569`.
- Record: [research/WAVE6-CONSOLIDATION-AND-GATE-G-20261228.md](research/WAVE6-CONSOLIDATION-AND-GATE-G-20261228.md).
  Formal Gate C/D/E/F/G remain NOT MEASURED/OPEN; M32 OPEN.


## Wave 7 Gate G resource fix and integrated qualification (2026-12-28)

- Fixed 5 MiB helper sync latency spikes via sound top-level line insertion
  certificate (`incremental_lines.rs`), compact active-snapshot line patch
  (`active_snapshot_lines.rs`), conservative repeated-name usage rename
  adoption, and active-snapshot restoration on unsupported patch. New test
  `compact_scale_index_patches_line_insert_delete_and_usage_rename` passes;
  relationship suites pass.
- Gate G resource remeasurement on current source: **5 MiB helper p95 31.80 ms
  PASS ≤50** (p50 23.71, max cold 224.18; HWM 193,900 KiB); core/app 14.79/15.59
  ms; 50k helper/app HWM 87,244/115,732 KiB PASS; 10k edit/cross 0.69/6.02 ms
  PASS; idle/1k/10k HWM 3,432/7,628/21,780 KiB PASS; 100k growth 0 B PASS;
  5 MiB components 24.35/56.68/122.63 ms, 104,694 declarations, 0 findings.
  Key hashes recorded in the Wave 7 record.
- Full serial release grammar-dev: exit 0 complete (`.cache/wave3/full-grammar-dev-release-wave7.log`
  sha256 `0956a87b107ced05baf54fb97f6b16a9fee20800fdc653ddc1d9d15313e06530`);
  full serial release application+grammar-dev: exit 0 complete
  (`.cache/wave3/full-application-grammar-release-wave7.log` sha256
  `c2e15160101bab76cc01de5a2f7e98796c6ec15c3c4437a7ed8c404637dc85fb`);
  pi-helper tests exit 0 (`f3d88c5335e3a75be3e5fa028419767552527454e0f45ff2adbbced4b0a64ea2`);
  pi extension tests 17/17 pass.
- Canonical `tools/check.sh` exit 0 receipt `.cache/wave3/tools-check-wave7.log`
  sha256 `3e4ad5955d8e4e7629cfc6c961c5fd82585cfc482c51dc6fbffc84102634cbd6`.
- Record: [research/WAVE7-GATE-G-RESOURCE-FIX-AND-QUALIFICATION-20261228.md](research/WAVE7-GATE-G-RESOURCE-FIX-AND-QUALIFICATION-20261228.md).
  Gate G PASS on current measured source; M32 remains OPEN for Gate B
  error-recovery formal rubric and owner-frozen Gate C/D/E/F contracts.

## Wave 8 correctness remediation and frozen qualification contract (2026-12-28)

- Independent review `REVIEW-20261228.md` counterexamples converted to
  `tests/review_20261228_regressions.rs`; all 7 regressions pass under
  `application,grammar-dev` serial (`cargo test --features application,grammar-dev
  --test review_20261228_regressions -- --test-threads=1`).
- Removed unsound core token-substitution and direct-trivia-reuse fast paths;
  added shared O(line) conservative line-edit certificate for outline and
  relationship patchers; narrowed identifier rename patching to certified
  no-qualifier/no-shadowing/no-collision closure (otherwise full extraction);
  fixed after-revision delta names, usage metadata provenance,
  change/declaration budget checks and workspace parse-uncertainty validation;
  added shared generated trailing-operator validation across C/C++/Java/C#/Rust.
  Development 5 MiB helper preflight p95 29.30 ms ≤50 ms (not formal Gate G).
- Existing suites pass: application lib 129, relationship/active/workspace
  suites, grammar-dev targeted frontend suites (frozen valid corpus unchanged
  except pre-existing C# recovered file).
- Canonical `tools/check.sh` exit 0 on current source receipt
  `.cache/wave8/tools-check.log` sha256
  `c6173fce3348fbe727eca2347c1bb2cdd168672da334f3d3b469590f4d550742`.
- Frozen owner-approved B/C/D/E/F/G methodology:
  [research/WAVE8-QUALIFICATION-CONTRACT-20261228.md](research/WAVE8-QUALIFICATION-CONTRACT-20261228.md).
- Remediation record:
  [research/WAVE8-CORRECTNESS-REMEDIATION-20261228.md](research/WAVE8-CORRECTNESS-REMEDIATION-20261228.md).
  Development evidence only; formal B/C/D/E/F NOT MEASURED; historical Gate G
  PASS is not current evidence; M32 OPEN.
- Independent holdout acquisition lock and oracle pins frozen: `tools/qualification/HOLDOUT-SOURCES.json` sha256 `3319ed4a7df45e3983759295e53f70188e9d89ca53b7a68dfa54e766826c398f` (44 projects, 11 languages, pinned commits/licenses); `tools/qualification/ORACLE-PINS.json` sha256 `1ced78c0b608459da46b814a5f11ca04e60fe30b7a83382bdce16575e90531bd` (tool/compiler/grammar/oracle hashes); `freeze_holdout.py validate`, `pin_oracles.py` and oracle adapter smoke checks pass. File-level manifests, labels and formal B/C/D/E runs remain NOT MEASURED; Gate G remeasurement pending.
- Wave 8 file-level holdout B manifests materialized and validated: valid manifest sha256 `8fa8b91064a689ab78d77dd61c7db00836267234b97019efd1879b6e9ea3cf26` (120/language, 11 languages, 4 projects each, dev-hash excluded), malformed sha256 `e1b518fd792f6462c766ff0b78869d031e98adba8a20fbb5385806edb53fcde2` (60 distinct files/language, 10/group, 660/660 oracle-confirmed invalid), incremental sha256 `7d2b022afdea763bfecccb4312a77e89e55cca35a02652f8b0134a68252e26c5` (120 sequences x 5 edits/language). Updated source lock sha256 `2a05e20bac9b6f266b28f2fcd821e0456673dee83df2b03daffdaef3ebfd5788` and oracle pins sha256 `c63856792f915d786898192064331ca801f07546448481db0c603422cba24909`; `materialize_holdout.py validate` passes. Formal B/C/D/E runs still NOT MEASURED.
- Frozen holdout B probe executed (`examples/holdout_probe.rs`, release, application,grammar-dev): valid receipts sha256 `1a1b341ad0738332c4a5765c3467dfea2cd6dd8b64ffdf68f6713f77385b6014`, malformed `5bc9b388a2820fcfe0603ab1e81c23972560fed6936de5989ee818c7b509d21f`, incremental `c001c6334a946c40558b52c277a41831d15c2630dd4599ef2060f57996968f62`. Measurement shows coverage below 99% for 10/11 languages (Python 100%), malformed detection below 100% for C/Svelte/Vue/C++/Go/Python, and incremental initially mismatched C 594/600, C++ 595/600, Go 599/600, JS 599/600; after validation hook + canonical recovered-result fallback + removal of unproven generated session checkpoints, all 11 languages are 600/600 equal fresh (receipt b-incremental sha256 36c6597abca89379361e3f4ea60749892d318498c9bd89f186aa0309489a18c6). Coverage/malformed detection gaps remain OPEN; no B PASS claim.
- Frozen holdout B malformed manifest regenerated (sha256 `c54af9f6c8bf4f72496b7826c72318d45cd38c292a7d563abb8489c4fe60598e`) after fixing pinned Vue compiler-sfc oracle path; mixed-aware Vue/Svelte probing plus C/C++ `@`/directive validation, Go package-clause validation, Python f-string single-brace rejection now yield malformed detection 60/60 for all 11 languages (660/660). Valid coverage remains below 99% for 10/11 languages (Vue/Svelte mixed style unqualified; TS 79/120). No B PASS claim.
- Refreshed frozen holdout manifests after oracle-filtering valid selection: valid `b0077721b7caa0c0943f764aa593ef3c9865ba5359df80bd92546c263c51c366`, malformed `fd3d961cbb9ba6999296cdb1f888747cfd5242fdd9a9fa0dd0c2742cddb67f89`, incremental `2629bbb132d3f463d9be22ded651a65c32c5225e1910c967c39f6d3189046010`; receipts b-valid `d30f27129fa66c77e05c652367ad8075519b9f8949244e0f274d2e784e9ec0b9`, b-malformed `300c26ffa2a620d8697f77c1732933f87432a42ff504db24e7b66910bcfec17d`, b-incremental `624f772a129a52c38238e368a09c36542d0d239caf1ce5329ecdcaaf6521290d`. Results: valid coverage still below 99% for 10/11 languages (TS 80/120 with 16 partial/14 opaque; Vue/Svelte mixed style unqualified), malformed 659/660 (TS truncation miss), incremental 600/600 all 11 after disabling Go stateful checkpoints. No B PASS.
- Frozen B refresh (final step): TypeScript parser BOM handling and truncated conditional-type validation; malformed detection is now **660/660 all 11 languages**; valid TS 81/120 clean (16 partial/14 opaque), all valid/incremental invariants unchanged; receipts b-valid `e6fdd5236bd215315568acdfcab6f929324134353ef6df7a4a09878f2c633189`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `098a338dff427e4ff866206cfdde59aff1a71eac0509d7379acfc33656f57135`. Valid coverage gaps elsewhere remain OPEN; no B PASS.
- TypeScript parser supports `export import` and object-literal accessor/method return types; TS valid clean rises 81→84/120 (still 16 partial/14 opaque). Malformed remains 660/660 and incremental 600/600 per language. Receipts updated b-valid `f6b81efb795a959d7155ce85eb64b6eff8ea986b1120153e046fd41b9fa7be57`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `9a7f0369b02684acebe64b75cab3c418968de63f9c86d0369655ee034b4b4676`. No B/C/D/E/G PASS.
- TypeScript parser adds definite-assignment assertion, labeled statements and angle-bracket type assertions; TS valid clean rises 84→92/120 (12 recovered, 16 partial/14 opaque remain). Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `0c066fe12a7863a7f6f765a232bdcbdf226d522a3a9c50ffb548ef26258dcf30`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `928a1a4699a053a8b442607fbfcdcbc5a6a4f981711554e75b40de481610a8f4`. No B/C/D/E/G PASS.
- TypeScript generic-call type-argument scanning now handles nested `>>`/`>>>` and object-type braces/semicolons; TS valid clean rises 92→101/120 (3 recovered non-TSX plus 16 partial/14 opaque TSX/JSX remain). Malformed 660/660 and incremental 600/600 per language unchanged; receipts updated. No B/C/D/E/G PASS.
- TypeScript function-expression return annotations now preserve colon token, class-member decorators parse preceding modifiers correctly; TS valid clean rises 101→104/120 (remaining 2 recovered non-TSX + 14 partial/14 opaque TSX/JSX). Malformed 660/660 and incremental 600/600 per language unchanged; receipts updated. No B/C/D/E/G PASS.
- TypeScript object-literal generic method shorthand (`method<T>(...)`) now parses; TS valid clean rises 104→105/120 (all non-TSX except mapBuilders generic class method; 14 partial/14 opaque TSX/JSX remain). Malformed 660/660 and incremental 600/600 per language unchanged; receipts updated. No B/C/D/E/G PASS.
- C# generated grammar adds `record struct`/`record class` declarations with and without bodies; C# valid clean rises 85→87/120. Malformed 660/660 and incremental 600/600 per language unchanged; receipts updated. No B/C/D/E/G PASS.
- Go per-item validation no longer requires a package clause on slices starting after byte 0; Go frozen valid clean rises 99→107/120 (TS 105/120, C# 87/120). Refactored JS parser helpers to restore file-size budget, fixed Go canonical-vs-document fast-path validation and disabled-checkpoint session tests; canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-current.log` sha256 `6ffd2c94cdcec6a627c0737c55ec926d012346f3ceb63678aff86315a308b2cb`). Frozen B receipts refreshed: valid `ecd26cb51b2fec7058f81b21c82d1da99c802b2077e89be5c0675067ee75e783`, malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, incremental `f5cf4a6b32ba0779e7771dda9087b2f98ea5c807805a748e9028b48665f7d6e0`; malformed 660/660 and incremental 600/600 per language unchanged. No B/C/D/E/G PASS.
- JavaScript top-level leading empty statements (`;`) now parse as clean expression statements instead of recovery; JS frozen valid clean rises 110→120/120. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `fd1f7d1a25a42610de876bfd0453752eaf532b17d020528943e353e5b91a8781`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `28c77bbb819abfd05c4b64b885739e17fef90de4342f769c30a2edab0b4dbf15`. No B/C/D/E/G PASS.
- C++ generated grammar/lexer fix folded whitespace-separated operator symbols into identifier tokens, preserved qualified trailing-return types with explicit trailing-return/constructor-list disambiguation, and allowed repeated parameter groups for macro-wrapped function headers; C++ frozen valid clean rises 94→104/120 (remaining 16 largely macro-expanded FMT/GTest/benchmark files). Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `b1f73a76cf622559c5c0fd48c39f61fded8c8deb45accc3b43f0111710b9869f`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `1170ce3c5e1f3547174d2f49ef61212e2b1e5278dd4d8ed93e4425e078e7992c`. No B/C/D/E/G PASS.
- Java lexer/grammar recognizes `@interface` annotation type declarations and accepts standalone `>` in field initializers (lambdas/method refs); Java frozen valid clean rises 112→120/120. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `a278a0d5317fa3074864fa50d59ba3de3f8f0d713d758f91cad07010bd6f276c`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `69adc7ecd6d7c5cf9c1a8a692acd7ac7181c211ff13a95e85c902dbc61559341`. No B/C/D/E/G PASS.
- C lexer/grammar supports repeated function-header parameter groups (function-pointer declarators), folds `__attribute__((...))` groups as lossless trivia, and directive comments spanning lines; C validation also flags unbalanced square brackets. C frozen valid clean rises 108→114/120 while malformed detection remains 660/660 and incremental 600/600 per language; receipts b-valid `10b0e9818b0057fc9c0213673efc7e04656a58a516ca1720e286bd2494154f70`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `8e4225f71f9528632dc7badf58939cfbd63d23f314bd8129869c278fcb68a6a1`. No B/C/D/E/G PASS.
- Rust lexer/grammar fixes hash-prefixed and byte raw strings, `union` context handling across item/atom/declaration positions, and `unsafe trait`/`unsafe fn` signatures; Rust frozen valid clean rises 115→120/120. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `2a2d09333f0cd37ae0bdd8d384993f679ab79d4ff398a0b04ee5dc0e12fccf0a`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `de090ad298fb1e051279e3a37e1052ec5516fd7667f6eea9e8b0bf3d3b4af8d0`. No B/C/D/E/G PASS.
- C# lexer/grammar fix recognizes BOM-preceded directives/attributes, skips alternate preprocessor branches, supports auto-property initializers and parenthesized tuple return types; C# frozen valid clean rises 87→119/120 (≥99%, remaining top-level-statements Program.cs). Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `7b567a650023dcd6ea970c122cb319a10f6130ba21d6a1078b54e922bca0c9bf`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `e2eb0fcbc316a39670b9dbe4ceae62291151bd41da7c42aaa0824d53c3fd8d3e`. No B/C/D/E/G PASS.
- Final current-source canonical `tools/check.sh` exits 0 across the full matrix (receipt `.cache/wave8/tools-check-final.log` sha256 `4a29cb486368da24d1da5fee032f19bed09a1eb60f819abcf89ad44b6c51d231`). Frozen B clean coverage now ≥99% for Python, JavaScript, Java, Rust (120/120) and C# (119/120); C 114, Go 107, C++ 104, TS 105, Vue 1, Svelte 0 remain below target; malformed 660/660 and incremental 600/600 per language. Formal C/D/E/F/G remain NOT MEASURED/OPEN.
- Structured TSX/JSX parsing (elements, attributes, text, expression containers) removes opaque JSX regions; Vue/Svelte style regions parse structured CSS/SCSS/LESS and indented-Sass basics with component template attribute/void/comment handling and bare-decorator recovery; TypeScript object-method return-type braces parse cleanly. Frozen B valid clean is now 120/120 for Python, JavaScript, Java, Rust, TypeScript and Vue; C# 119/120 and Svelte 119/120 (>=99%); C 114/120, Go 107/120, C++ 104/120 remain below target. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `8b6bc5b46935220dc412cf48fab78120c60ac98e78ed02cebb3a47ca146272c5`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `a0378473ffedcc5518915e479ad63c4172be86d5ac0984972a5f4787c4ebdbd3`. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-jsx-css.log` sha256 `1b3296a3267f2c77522f1195fb9af36d8a32f6d5cb4f4f35285c57423dbf08e9`). No B/C/D/E/F/G PASS.
- C grammar recognizes macro-decorated aggregate function headers and function-pointer array initializers; Go grammar handles grouped generic parameters, generic type atoms via GLR, and trailing commas in signature/result/argument lists. Frozen B valid clean is now C 116/120 and Go 110/120; 120/120 for Python/JS/Java/Rust/TypeScript/Vue, C#/Svelte 119/120, C++ 104/120. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `ed8d387d7ae88a23cb7e392b940d3bdf6a6fe7f8fc8a8bcf665dc97d4cec2cde`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `e4e821183773144d5d42c30154a1ae526861836bebbf7772eca06934ec75c525`. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-final-cgo.log` sha256 `bce8239615897f91bbfb01377f25adc5ed2b04eff77af434cc8c743215f880e2`). No B/C/D/E/F/G PASS.
- Go grammar accepts standalone block statements inside function bodies; Go frozen valid clean rises 110→111/120. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `ed691ea6c8e328756805a8db975fa89a8a7de1ab531f57fb4dec2416119775ed`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `05d41266ca2a4a765c5b1b89efdf2b15b8bb6180502ec0e58d59821b941ab8da`. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-go111.log` sha256 `b25f7df85164b24748dab2b984f4ec12b1f4313e6d762b99477f2853d48fab6f`). No B/C/D/E/F/G PASS.
- Go grammar adds literal `new(...)` forms, slice-type generic call instantiation, parenthesized conversions, and elided composite keys; C++ lexer/grammar handles uppercase macro directive/call lines, `[[...]]` attributes, `extern` linkage blocks, and modifier-aware trailing-operator validation; split shared declaration lexer helpers to satisfy file-size budget. Frozen B valid clean rises Go 111→119/120 (>=99%) and C++ 104→119/120 (>=99%); C remains 116/120 below target. Malformed 660/660 and incremental 600/600 per language unchanged; receipts b-valid `06f886ee1bd9174ea3e71ae8a3f6e3ccff94668b9254ef11b27c0836f3b6f984`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `5aadd6c386a4f1ed570072473bf77f5400d7a0dd1a38622621594d5db28c4480`. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-go-cpp.log` sha256 `a1d99dbdff0c12b3a6b0585f830bfb7b1deb8b0e41b350e39dbf5fb6991fdd11`). No B/C/D/E/F/G PASS.
- Structural body-depth development step: shared `structural*.rs` post-pass upgrades common C/C++/Java/C#/Rust bodies into structured statement/expression nodes with language-owned schema/keyword roles and lossless fallback; exposed valid preflight has structured body nodes in c 114/120, cpp 108/120, java 107/120, csharp 92/120, rust 87/120 files. Frozen B preflight counts, malformed 660/660 and incremental 600/600 per language unchanged; canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-structural.log` sha256 `3604b323643b159281c4e109f4a20d2300d59855866c9aaf3e9959d4f458dc3e`). Exposed corpus used only for development/regression; no formal holdout reserve consumed; no B/C/D/E/F/G PASS.
- Structural depth second step: per-frontend language-owned structural role modules; shared post-pass adds do/switch/case, try/catch/finally, Rust loop/match/arms and lossless raw-header/statement fallback; new schema kinds only in C/C++/Java/C#. Development profiling drove outer-block single transform, allocation-free operator matching, Vec-direct green children and parse-scoped LeafCache leaf reuse with reused_leaves accounting; noisy-host min-of-8 largest-exposed-file timings improved from ~108/19/41/38 ms to ~45/8/15/18 ms (C++/Java/C#/Rust; not formal Gate E/G). Exposed frozen B valid structured files: c 115/120, cpp 116/120, java 108/120, csharp 108/120, rust 116/120; frozen B valid/malformed/incremental invariants and receipts unchanged (b-valid `06f886ee1bd9174ea3e71ae8a3f6e3ccff94668b9254ef11b27c0836f3b6f984`, b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, b-incremental `5aadd6c386a4f1ed570072473bf77f5400d7a0dd1a38622621594d5db28c4480`). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-structural-depth.log` sha256 `f2fd2ec72e9b28b1a9f93681e82619ed1a1e358c8abfe6a4658e762a63abea5f`). Development/regression evidence only; no formal B/C/D/E/F/G PASS.
- C macro/preprocessor fix: bare uppercase C macro lines become lossless trivia, C/C++ trailing-operator validation tolerates arbitrary call-like macro argument token lists (control-flow/non-macro remains strict), preprocessor continuation `#` lines no longer misparsed as directives; regression test `c_macro_lines_macro_arguments_and_preprocessor_continuations_validate_correctly`. Exposed frozen B C valid clean 116→118/120; C++/C#/Go/Svelte 119/120, others 120/120, lossless/schema 120/120; malformed 660/660 and incremental 600/600 per language (valid receipt `af2acdae45fdf0fb74286d6d02bee895d999dcc51f66888a4da40d3ec083779e`, malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, incremental `7ceeb2098acd91b9347ee712d879dc42a883047347b1540da4d3b44d5471eeac`). Remaining two C files retained in denominator as contract decisions: oracle-abstain invalid `VisualPng.c` and `#ifdef THIS_IS_THE_PROFORMA` `@` block in `pngvalid.c`; C 118/120 still below ≥99%, Gate B OPEN/NOT PASS. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-c-macro.log` sha256 `770637c8d84d7340b45295191c54a41fc9224d0a50fc57d3b2b1fbc2f277a238`). No formal B/C/D/E/F/G PASS.
- L2/L4 summary consolidation: TypeScript generic function declarations lower with summary/full declaration fact name/range/signature parity (simple function header path; collapsed summary body no longer forces token-stream fallback). Regression `diagnostics_only_typescript_generic_summary_lowers_declarations`; frozen B receipts unchanged (valid `af2acdae45fdf0fb74286d6d02bee895d999dcc51f66888a4da40d3ec083779e`, malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, incremental `7ceeb2098acd91b9347ee712d879dc42a883047347b1540da4d3b44d5471eeac`). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-l2-summary.log` sha256 `95def19a3bf6a43e3b97390e4a515c306971e3b08726a926616ed2432f6f2d4d`). No formal B/C/D/E/F/G PASS.
- Rust structural body roles: syntax atoms carry token kind; Rust policy emits existing schema `macro_invocation` for macro tokens and `try_expression` for postfix `?` (no new schema/product default). Regression extended across five frontends; frozen B receipts unchanged (`af2acdae...` valid, `1f4edb73...` malformed, `7ceeb209...` incremental). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-rust-structural.log` sha256 `beac2c3c6493e401b7d158249e36c5ce765b674d4bb0d5469f662f9f08a455bc`). No formal B/C/D/E/F/G PASS.
- Python assignment ownership consolidation: module/class L2 Value facts now include chained targets, tuple/list destructuring (nested/starred), and control-flow-nested assignments; attribute/subscript/augmented targets declare nothing and function-local assignments remain bindings. Full/summary parity regression plus relationship-role vertical regression added. Frozen B receipts unchanged (`af2acdae...` valid, `1f4edb73...` malformed, `7ceeb209...` incremental). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-python-assign.log` sha256 `716bd0621ba760d48795cfc89b3603cac89b8a617f82490d2e20c457c077296e`). No formal B/C/D/E/F/G PASS.
- C conditional-branch `@` validation: standalone `@` diagnostics are skipped inside preprocessor conditional regions (active non-conditional `@` still rejected; alternate directives close conditional depth correctly). Exposed frozen B C valid clean 118→119/120 (99.2%), all 11 languages meet exposed ≥99% valid clean; malformed 660/660 and incremental 600/600 per language; receipts valid `463b94d88774b6feccf4046f77567596d96508fc95767a6191ddebaa493190a2`, malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`, incremental `814f1249d7b7a0510ded477e9397b37a5930212a68b5ef610ea98b25c83fb4e4`. Remaining C failure is invalid oracle-abstain `VisualPng.c`; formal Gate B still NOT MEASURED/OPEN (independent reserve/labels/oracle decision pending, reserve unconsumed). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-c-conditional-at.log` sha256 `b7233f73ea914ddbf3e9e05b498c5ebdc59d450c039aa515b189547149c20a3e`). No formal B/C/D/E/F/G PASS.
- C-family declaration name-node consolidation: clean C/C++/Java/C# declarations expose schema `identifier` nodes with `name` field via language-owned structural name spans; `callable_name` recognizes function-pointer declarators. Regression `c_family_declaration_name_nodes_are_queryable_and_lossless` plus L2/L4 suites pass; frozen B receipts unchanged (`463b94d8...` valid, `1f4edb73...` malformed, `814f1249...` incremental). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-c-family-name-nodes.log` sha256 `f5c2e74955abac28bb12038395fc49858b90b75fb5adc0734d5006c258904fdd`). No formal B/C/D/E/F/G PASS.
- Gate B label harness `tools/qualification/gate_b_labels.py` `freeze`/`verify` added: deterministic source-feature construct inventory + malformed recovery labels (valid counterpart/diff/error bytes/intact regions/oracle diagnostics) without DS output or reserve consumption; exposed run receipt `.cache/wave8/labels/gate-b-labels.json` sha256 `5a76f942fdbddf3ef1df88b0f6d4c0fa035799ee05afee7120968791b0e2a0c8`; intact-declaration labels explicitly NOT_MEASURED pending independent extractor decision. Owner decision packet `docs/research/WAVE8-OWNER-DECISIONS-20261229.md` prepares C oracle-abstain, Gate F package format, Gate B/C labels/reserve and Gate D/E/G decisions. No formal B/C/D/E/F/G PASS; reserve untouched.
- Frozen independent declaration extractor `tools/qualification/tree_sitter_declarations.py` (ctypes over pinned Tree-sitter runtime/grammars; grammar hashes verified against ORACLE-PINS) integrated into `gate_b_labels.py`: valid declaration inventories and intact-declaration recovery labels (mapped via byte diff) now status FROZEN. Exposed development labels receipt `.cache/wave8/labels/gate-b-labels.json` sha256 `ed72bfda7d612bb5775313910bdbadf8930ddd859619b6c6fe5565051791aeeb`, verify recomputation matches; no DS output used. Owner acceptance of extractor/matching rule and owner-approved reserve split still required (reserve absent/untouched). No formal B/C/D/E/F/G PASS.
- C-family enum/record member name-node completion: C/C++/Java/C# enum members and Java/C# record components expose schema identifier/name nodes; shared record-component token slicing refactor keeps `decl_tokens.rs` at 591 lines. Review regressions 29/29, wave1 10/10, wave2 13/13; frozen B receipts unchanged (`463b94d8...`, `1f4edb73...`, `814f1249...`). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-c-family-member-names.log` sha256 `624cb05a9dae6841641fd15b0e6a79b3e8334e0f28652182d6dc67b5907580b6`). No formal B/C/D/E/F/G PASS.
- C# delegate L2 parity: `delegate_declaration` emits Class fact matching legacy outline kind with callable name, range/signature and queryable schema name node; full/summary parity regression `csharp_delegate_declaration_lowers_with_full_and_summary_parity`. Review regressions 30/30, wave1 10/10, wave2 13/13; frozen B receipts unchanged (`463b94d8...`, `1f4edb73...`, `814f1249...`). Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-csharp-delegate.log` sha256 `7787f63e359987d6c8e1513c8faa5de9b1f5fa7e39e91dfd2b1aa568dbf7086f`). No formal B/C/D/E/F/G PASS.
- Gate C L2 seed-label tooling `tools/qualification/gate_c_labels.py` (`seed-l2`/`validate`) and Tree-sitter identifier extraction added: deterministic independent positive declaration cases + negative non-declaration identifier cases (150/150 per language capped), marked unreviewed_seed_not_formal; L3/L4 and formal_status NOT_MEASURED. Exposed seed receipt `.cache/wave8/labels/gate-c-l2-seed.json` sha256 `282634d9ebe9ee079a30a029d5a27ec04472081819dad61edb25abbad8c2bcf4` (repeat identical); reserve untouched. No formal B/C/D/E/F/G PASS.
- Owner-delegated decisions and reserve preflight fixes: `CORE-0.1-DECISION-RECORD-20261229.md` records oracle/extractor/package/Rust/reserve decisions; `RESERVE-SOURCES.json`, `materialize_reserve.py`, refined C/C++ oracle (pinned Tree-sitter clean when clang abstains), validation and disjoint `reserve-final` manifests/labels frozen before parser runs. General fixes landed for C conditional/macro/preprocessor validation, Rust raw-string macros, Python match subjects, TypeScript const-enum/decorators/type-predicates/type-annotation/`as const`/reuse-boundary safety, Java non-sealed, C# bodyless types/delegates, C++ template macro prefix, Go generics/composites/channel conversions/leading-dot numbers, Vue dynamic slot/template expression validation. Validation split after fixes: C117 (invalid oracle-abstain), C++120, Go119, others120; malformed 660/660; incremental 600/600 all. `reserve-final` preflight (raw receipts `.cache/wave8/results/reserve-final/`, manifest hashes in decision record) still shows remaining gaps (valid C++118/Go112/TS119; malformed Svelte57/TS59/Vue59; incremental C#598/Go597/Rust599); canonical `tools/check.sh` exit 0 receipt `.cache/wave8/tools-check-reserve-fixes.log` sha256 `828dc192127988d67e32bd8462ca4205b6c098ff950beba72bcbe97e5f5a12e0`. No formal B/C/D/E/F/G PASS.
- Reserve-final closure fixes: Go parameter/generic/pointer grammar cleanup and left-recursive argument/composite lists, Java module declarations, Rust left-recursive token lists, C++ multi-character `<`/`>` operators, C# incremental lexer line-start state, JS/TS contiguous `@@` diagnostics + decorator import-equals + namespace-body diagnostics, Vue `v-else` adjacency validation, and newline-preserving qualification materialization. Reserve-final exposed tuning split after fixes: valid 120/120 all 11 languages, malformed 60/60 all (660/660), incremental 600/600 all (6,600/6,600); receipts `.cache/wave8/results/reserve-final/b-{valid,malformed,incremental}-final.json` sha256 `aca5b487cef69b8321b95512d6979055940035d2fe88a0ed9fabfdd74bcaeb1c`, `aa2c7394010e9aee694a7e07f8b36088014bb8e02916b0359751cbc8865b4561`, `38be2dd567ab739d7ceb18996a5490d4bba817706fe45b8e8270043c925fa95a`. Canonical `tools/check.sh` exit 0 receipt `.cache/wave8/tools-check-reserve-final-closure.log` sha256 `ab190de621dc76e0fae362ecf6879ec0d9bc01391d8599790d88cf2291737fa6`. Formal B/C/D/E/F/G remain NOT MEASURED/OPEN.
- Reserve-qual validation closure (2026-12-29): expanded `RESERVE-SOURCES.json` lock sha256 `d1fb084dea4e28348fe488703f14bda4d499d15495b2be06e3851652cb3e6c7d`; disjoint validation split manifests valid `f4e8a7cf2d2ae5af89b6f2ffca1560914ad2c4b1b3818297e8f1167816fc9596`, malformed `956ea6d9be7318e82f02fa7e3e071cc21a15f6ed1bef1a0c379c27c1f475680e`, incremental `6bbc7d32f9c533142d16b068150b73c9ef8d8cd75c0ca82d30b93155275238e1`; labels frozen before parser runs sha256 `1fa16bbac1ffaf678650936f589490d936570da8dc757f876a6889f793a3dbfa`. After root-cause fixes (C preprocessor multi-line comments/alternate branches, Rust raw-ident paths/macros/frontmatter, TS multiline implements/async generic arrows, Python truncated import/raise-from, Java annotation defaults/compact records, Go conversion/composite/new-call grammar ambiguity reduction under default GLR limits), exposed validation split reaches valid 120/120, malformed 60/60, incremental 600/600 for all 11 languages; receipts `.cache/wave8/results/reserve-qual/b-{valid,malformed,incremental}-6.json` sha256 `313e3c052cb2ac26e242cb454daeaf98618a2abd344559803a2e06f4c3a59155`, `fa05a8ee84ae5df23702d08217813bc0e534d7a2d9a543ffa7bc56b77926d02f`, `3823fcdda98088d82575b741f1e6db86e336400e84d0d02be37b27aa662951f5`. Not a formal PASS: reserve-qual was exposed during tuning, so a fresh disjoint reserve is required. `AGENTS.md` process guidance was tightened without changing product contracts, gates, or invariants; `tools/qualification/selftest.py` passes CRLF/UTF-8 offset, label-diff and oracle-separation checks. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-reserve-qual-closure-3.log` sha256 `5867c484d31812a30fcfdf84ff679ee7f3e04006d837f014b7c2c3bead721827`).
- Gate B recovery measurement and locked reserve-formal (2026-12-29): `holdout_probe` now emits compact previews, clean-path lists for construct coverage, malformed diagnostic spans and declaration inventories (with mapped Vue/Svelte embedded diagnostics), and compares incremental query/declaration facts; `tools/qualification/gate_b_evaluate.py` joins receipts with frozen labels. Exposed reserve-qual evaluation receipt `.cache/wave8/results/reserve-qual/gate-b-evaluation-3.json` sha256 `7fa8e1c7a01a174e9763e6fa781d704a3ffa97ef32e4b0e24e52dffb95c88bb6` shows valid 120/120, detection 60/60 and incremental 600/600 per language, but strict intact-declaration recall/precision and localization gaps remain (C 51/60, C++ 58/60, C# 59/60, Python 59/60, Svelte 48/60, Vue 47/60 localized). No formal Gate B PASS. Disjoint `reserve-formal` materialized using `tools/qualification/RESERVE-FORMAL-SOURCES.json` sha256 `7b57b70b91248aa5663bafbd116a6a5105ac696de567aece47f0ec6f131a6821`; manifests valid `0c279dd12ede4fbfbd63492f572b96a303153e923c8958dd22bb8565786cdc26`, malformed `8a6a6c73d9bed6d66baf9c70db509a526ec9b5c8bcb1daa67500f6aba903d9b0`, incremental `9fff75c313e3930157ef02d526b11943640eb324c705e550e2601ec0c52b5d8d`; labels frozen before parser execution sha256 `82d0af0b006d9f486158a8a6ec90ca7c058428da7b1ab378ac0f3b0627f5cb2e`. Reserve-formal remains unconsumed.
- Gate B recovery refinement (2026-12-29, supersedes prior frozen label hash before reserve-formal measurement): recovery-only declaration facts added in `src/engine/facts.rs` with regression `recovered_declaration_facts_recover_intact_top_level_items`; pinned declaration labels exclude declarations nested in callable bodies and reserve-formal labels were re-frozen before parser execution sha256 `c59f9ac7e242007358744880dc2f1d625ea94b57fcd27f5808b1d2a37bb686ec` (reserve-qual validation labels sha256 `3f7296247168d0944c1af11e03cc7adef72d11f402fecaf0d4d669b26e26bce8`). Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-10.json` sha256 `839ea56b65b3361832a9947137f098159692a21e42a058047949d00e27fe6e28`: valid 120/120, detected 60/60, incremental 600/600 all languages; recovery/localization/precision gaps remain (see decision record §7). Gate B OPEN; reserve-formal unconsumed.
- Gate B recovery refinement canonical check (2026-12-29): `tools/check.sh` exits 0 with `CARGO_BUILD_JOBS=1`; receipt `.cache/wave8/tools-check-gate-b-recovery.log` sha256 `6b93226cc61f250f590ba4d1e7630fd4cf29e7281eb438226e4cf5cfea524b77`.
- Gate B localization rubric (2026-12-29): `gate_b_evaluate.py` now accepts uniform synchronization sites (mutation line; EOF for unterminated delimiter/string/comment; opening tag line for removed closing region tags; UnclosedDelimiter diagnostics for truncation) with self-test coverage; labels/manifests unchanged. Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-17.json` sha256 `1b810fb198ca9c19a3a52f65313722ba1eff1abd8c9025e1af90565775c4486f`: valid 120/120, detection 60/60, incremental 600/600, localization 60/60 for 10/11 languages and C 51/60; declaration recovery precision/recall gaps remain. Gate B OPEN; reserve-formal unconsumed.
- C/C++ broken-header salvage (2026-12-29): conditional body salvage before synthetic closes when block open is behind unmatched paren/bracket; regression `c_prepended_broken_header_salvages_body_and_localizes_error`. Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-19.json` sha256 `13411959e552ef869fa7fc0e113e60e6b1b49b79f6401e48f95f7e8587246f6e`: valid 120/120, detected 60/60, incremental 600/600, localization 60/60 all languages; C declaration recall 460/751 precision 0.90 with no regression elsewhere. Gate B OPEN on declaration recovery/precision; reserve-formal unconsumed. Canonical `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-c-salvage.log` sha256 `9c7a05cd0e4c6883dc289524d795dd936c8b197df5f86ebc8f5a345893bc78d6`).
- Member-declaration label completion (2026-12-29, reserve-formal labels re-frozen before parser execution; supersedes prior `c59f9ac7...`): extractor includes Go field/method elements, Rust enum variants/associated types and TS/JS interface/class member signatures/fields; reserve-formal labels sha256 `310a2f3df01f9efb42f919476c4d82fbdced40f7aee5d1fb7244c87cb145a5b8`, reserve-qual validation labels sha256 `62d1beac94c1298621e2b09580e05910a405ea825fe3d2f8be46ac6ba4168d04`. Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-20.json` sha256 `c6cf44267cb6a522a2f8547a83fe5b6a898062de40787037e6a4fc1259a1f022`: valid 120/120, detected 60/60, incremental 600/600, localization 60/60 all languages; member-aware declaration recall/precision Go 1505/1505 (0.99), Rust 1081/1084 (0.99), TypeScript 448/604 (0.94), Vue 123/161 (0.91), Go/Rust/TS/Vue improved; Gate B OPEN on remaining declaration gaps; reserve-formal unconsumed.
- Member labels and embedded Vue/Svelte declarations (2026-12-29, reserve-formal labels re-frozen before parser execution; supersedes `310a2f3d...`): extractor adds Python assignments, JS class fields and C# fields; malformed probe maps Vue/Svelte script-region declaration facts. Reserve-formal labels sha256 `62db09a48d71867cde4cbfb2c71d26cd6d538fcb0ea77ab225ce0f33b8bf00f8`, reserve-qual validation labels sha256 `425ab3ccdf95a63cfe7c45422e9520280b6c36a86bd591bb8b9b6e476aa63566`. Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-23.json` sha256 `9b58147c3bc81b374e9d49657b176f480811d99b22d8259462be76abeec613fd`: valid 120/120, detection 60/60, incremental 600/600, localization 60/60; declaration recall/precision C 460/751 (0.90), C++ 477/571 (0.72), C# 784/794 (0.92), Go 1505/1505 (0.99), Java 459/479 (0.91), JavaScript 242/324 (0.72), Python 977/1059 (0.88), Rust 1081/1084 (0.99), Svelte 155/176 (0.69), TypeScript 448/606 (0.94), Vue 154/161 (0.89). Gate B OPEN; reserve-formal unconsumed.
- C/C++ label normalization (2026-12-29, reserve-formal labels re-frozen before parser execution; supersedes `62db09a4...`): extractor skips bodyless aggregate type references; evaluator accepts `::` qualified names with self-test. Reserve-formal labels sha256 `946a5ad43ddc45b507b966d5be28896713e5c3f391d54216c6ca0cdcd5dde78f`, reserve-qual validation labels sha256 `6145ca16fcf0b8efae052be9d25f2192794deba0bb0ef35d71ffa8fad0f1a5a7`. Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-25.json` sha256 `3024a89dd93f95f3e2257ba9153e773c0ff3d5204eeaa231ecb3135c39f7a303`: valid 120/120, detection 60/60, incremental 600/600, localization 60/60; C 460/520 (0.90), C++ 546/571 (0.83), C# 784/794 (0.92), Go 1505/1505 (0.99), Java 459/479 (0.91), JavaScript 242/324 (0.72), Python 977/1059 (0.88), Rust 1081/1084 (0.99), Svelte 155/176 (0.69), TypeScript 448/606 (0.94), Vue 154/161 (0.89) recall/precision. Gate B OPEN; reserve-formal unconsumed.
- JS/TS destructuring declaration labels (2026-12-29, reserve-formal labels re-frozen before parser execution; supersedes `946a5ad4...`): extractor emits per-binding labels for object/array patterns and adds extractor scope self-tests. Reserve-formal labels sha256 `8089ad52d9495eef36d7a70ee6163fd379a951680a121d94f4d65b40fa3d9eda`, reserve-qual labels sha256 `30719a0e7ff7cc8698d3097cc7a21c3d953b241105c67f0a20e8b5845546b94f`. Exposed reserve-qual evaluation `.cache/wave8/results/reserve-qual/gate-b-evaluation-26.json` sha256 `1a31cb3530d9ecfb29b23caa30e01c8c35a2583ee74d7e481c79541975adfe7c`: valid 120/120, detection 60/60, incremental 600/600, localization 60/60; declaration recall/precision C 460/520 (0.90), C++ 546/571 (0.83), C# 784/794 (0.92), Go 1505/1505 (0.99), Java 459/479 (0.91), JavaScript 261/339 (0.77), Python 977/1059 (0.88), Rust 1081/1084 (0.99), Svelte 220/241 (0.97), TypeScript 452/608 (0.95), Vue 166/173 (0.95). Gate B OPEN; reserve-formal unconsumed.
- Strategy-driven development kickoff and structural postfix slice (2026-12-29): living strategy record `docs/research/CORE-0.1-DEVELOPMENT-STRATEGY-20261229.md`; AGENTS process updated to maintain evidence-updated strategy and treat gates as confirmation. Shared structural postfix operator recognition now uses parsed multi-token operators (`::`, `->`, `?.`, `++`, `--`), cutting exposed-validation raw statement counts C 2485→1509, C++ 3055→1673, Java 397→314; generalized regression `structural_body_pass_structures_multi_token_postfix_operators` covers C/C++/Java/C#/Rust. Development evidence only; no formal gate PASS claimed.
- Structural postfix slice canonical check (2026-12-29): `tools/check.sh` exits 0 with `CARGO_BUILD_JOBS=1`; receipt `.cache/wave8/tools-check-struct-postfix.log` sha256 `1e4c50abbb30ba59c5dca3eb32a8f2807b2201083cd5b324689631133aa45fdd`.

- Structural depth slice 2 (2026-12-29): shared prefix casts for C/C++/Java/C# and generic/template arguments for C++/Java/C#/Rust with optional language-owned schema kinds; regressions `structural_body_pass_structures_prefix_casts` and `structural_body_pass_structures_generic_calls` pass. Exposed raw-statement audit improves C 1509→1343, C++ 1673→1357, Java 314→283, C# 748→528, Rust 889→839. Development evidence only; no formal gate PASS.
- Structural casts/type-arguments slice canonical check (2026-12-29): `tools/check.sh` exits 0 with `CARGO_BUILD_JOBS=1`; receipt `.cache/wave8/tools-check-struct-cast-generic.log` sha256 `3b34bc559ca94d47798e85459461c1c5e640c7905dbf290fabdf941e81291860`.

- Structural depth slice 3 (2026-12-29): shared lambda/closure expressions for Java/C# (`->`/`=>`), C++ capture lambdas and Rust closures; regression `structural_body_pass_structures_lambdas_and_closures` passes lossless/schema/query and incremental-fresh parity across C++/Java/C#/Rust. Development evidence only; no formal gate PASS.
- Independent architecture review re-prioritization (2026-12-29): strategy record updated to pause broad structural coverage and prioritize vertical L1-L4 data-flow implementation/verification (non-destructive summary declaration facts, Core-derived artifact reuse in helper/workspace/relationship updates), controlled canonical-vs-projection/recompute comparison, then consumer-justified structural slices and qualification. No formal gate PASS claimed; reserve-formal remains unconsumed.

- Vertical L1-L4 slice 1 (2026-12-29): non-destructive `DiagnosticSession::declaration_facts_snapshot`, runtime artifact lowering uses snapshots across lower/edit, and Pi-helper active updates reuse runtime Core-derived outline artifacts before legacy fallback. Regression `summary_lowering_preserves_declaration_facts_across_lower_and_edit` passes; helper protocol suite 47/47 passes. Development cost probe `.cache/wave8/vertical-probe.json` sha256 `99db0b988e59e1d6cb90197e93a22eff506f3b5eb8fdb1b8ef96b25861ea748f`: 66 exposed JS/TS/Python files, old legacy-parse edit path 79,695 µs vs new runtime-artifact path 41,767 µs (~1.9x), 0 new fallbacks; declaration parity ignoring scope indices JS 0/74, Python 0/612, TS 2/86 (Core Value vs legacy Function classification on field-arrow/cast-arrow declarations). Development evidence only; no formal gate PASS, reserve-formal unconsumed.
- Vertical slice 1 canonical check (2026-12-29): `tools/check.sh` exits 0; receipt `.cache/wave8/tools-check-vertical-facts.log` sha256 `bf1bb9cd1449e758ae47a88a4c1ab329f3e61651d532624cf512014ca596455b`.
- Vertical slice 1b (2026-12-29): borrowed `declaration_facts_ref` + `outline_from_facts(&[DeclarationFact])`; `ParseResult.coverage_uncertain` propagated into relationship `parse_uncertain` and helper fallback marking; runtime lowers retained Core trees and repaired recovered sessions; helper runtime-artifact path covers generated/mixed languages before legacy fallback. New regressions `relationship_coverage_preserves_explicit_artifact_uncertainty`, `runtime_lowers_generated_and_mixed_artifacts_across_edits`, `recovered_core_document_does_not_publish_cached_lowered_artifact` pass; default helper protocol 47/47; grammar-dev helper protocol now 47/47 after updating the Core-backed C++ profile expectation to `incremental_core`/`complete`. Development evidence only; no formal PASS.
- Vertical slice 1b canonical check (2026-12-29): `tools/check.sh` exits 0; receipt `.cache/wave8/tools-check-vertical-borrow-coverage.log` sha256 `3cd58520c39363dc74311998e51ddbd1dfd7d22f71bc540c862a5377ab444b64`.
- Summary fact retained-memory accounting (2026-12-29): `DiagnosticMemoryStats` exposes `declaration_facts`/`declaration_fact_bytes`, split into `session/diagnostic/memory.rs`; runtime `RuntimeStats` exposes `estimated_facts_bytes` and clears it on close. Regressions `summary_memory_stats_account_for_declaration_facts_across_edits` and `diagnostics_runtime_stats_account_for_fact_bytes_and_close_clears_them` pass. Exposed 69-file JS/TS/Python logical probe `.cache/wave8/memory-probe.json` sha256 `7d51797bd8c1ca0f1b3ba3aac3955db92b8f735eaa9eacd5b4eab5db5b543025`: JS avg facts 328 B (max 1792 B, avg total 24,113 B), Python avg 1,579 B (max 12,544 B, avg total 45,083 B), TS avg 410 B (max 1792 B, avg total 12,277 B); valid-edit retained bytes remain same order. Logical accounting evidence only; not formal RSS/Gate E.
- TS/Core declaration classification policy (2026-12-30): Core is authoritative on clean Complete parses; legacy is fallback only for unsupported/dirty/opaque inputs. Cast-arrow `gc` remains Core Value; generic-arrow class field `x` is recorded as a Core parser/lowering gap, not a legacy-parity override. `ParseResult.coverage_uncertain` carries uncertainty through relationship coverage and marked fallback artifacts; formal reserve remains unconsumed.
- Retained-memory slice canonical check (2026-12-29): `tools/check.sh` exits 0; receipt `.cache/wave8/tools-check-vertical-memory.log` sha256 `f7eaf7f0d04690d1fbbf684e2f5a9d9fe8892c437076f152d51ddcc6faae423a`.
- TS generic-arrow Core lowering fix (2026-12-30): TypeScript prefix parser builds generic arrows directly instead of wrapping `ARROW_FUNCTION` in `TYPE_ANNOTATION`; class-field and initializer generic arrows lower as `Function`. Regression `typescript_generic_arrows_in_class_fields_and_initializers_are_functions` passes; cast-arrow `gc` remains Core `Value` per decision record §14.
- TS generic-arrow quick verification (2026-12-30): `tools/check-quick.sh --features application,grammar-dev --test review_20261228_regressions --test real_world_frontend_coverage --test generated_frontend_coverage --test m7_frontend_qualification --test core_language_regressions` -> 75 passed, 1 skipped; helper protocol default and grammar-dev both 47/47. Full canonical gate scheduled at next checkpoint.
- Workspace/index coverage uncertainty propagation (2026-12-30): shared `ParseResult::is_coverage_uncertain` predicate now drives relationship `parse_uncertain`, candidate `coverage_uncertain`, lookup `uncertain_files` and lazy/eager workspace counters across update/reject/remove; regressions `workspace_propagates_artifact_coverage_uncertainty` and `source_backed_workspace_propagates_coverage_uncertainty` pass. Development evidence only; no formal PASS.
- Gate B recovery declaration lowering (2026-12-30): TypeScript decorated declarations (`@decorator export class`), decorated class members, and `declare module`/ambient module/global blocks now parse and lower through Core declaration facts instead of dropping wrappers; parser accepts ambient string module declarations and import/export/declare statements in TypeScript module/namespace bodies. Exposed reserve-qual malformed probe `b-malformed-24.json` sha256 `208ecd637b1d8796430e06bd4d3bfd6695ba492b822564c6851db9570b2bb69f` improves TypeScript intact-declaration recall 455/608→553/608 (0.748→0.910) and Svelte 220→221 while all languages keep detection 60/60; remaining TS misses are nested inline object-type/object-literal members outside the bounded lowering subset. Valid probe `b-valid-24.json` sha256 `a16d51f53304cef302782874669a03705348a12d8444b9ff02403a24234a377f` remains 120/120 clean/lossless/schema per language; incremental `b-incremental-24.json` sha256 `3823fcdda98088d82575b741f1e6db86e336400e84d0d02be37b27aa662951f5` remains 600/600 matched with zero fallbacks per language. `gate_b_evaluate.py` matching now accepts same-name containment spans (declaration wrappers vs declarator/member spans) with selftest coverage; evaluation `gate-b-evaluation-28.json` sha256 `fbe07028f73d7db4f1b5c07a714b265e7aee729eebb63a9e97cc2ac9e969e574` (tooling sha256 `0dac1e41ec282fee3fe07acc02b11517848a8663cf02cb6912e9428afa5858ea`, selftest sha256 `855c9686b512253a2707db61c8244b9d18a8b4b107646185f887bf415ace4171`). Development evidence only; `reserve-formal` remains unconsumed and no formal Gate B PASS.
- Canonical completion receipt (2026-12-30): `tools/check.sh` exited 0 for workspace coverage-uncertainty propagation + TypeScript decorated/ambient declaration recovery; log `.cache/wave8/tools-check-workspace-ts-recovery.log` sha256 `052bc768a51ff3e91a66dd52618444e66e5cd0641ea5cb3ef3962500c3b22910` (Architecture rules 5/5, full Clippy matrix, all canonical test/qualification suites including release grammar qualification 7/7 and package-list hygiene OK). Development/checkpoint evidence only; `reserve-formal` remains unconsumed and formal Gates B/C/D/E/F/G remain OPEN/NOT MEASURED.
