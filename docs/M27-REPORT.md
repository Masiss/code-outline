# M27 — Architectural Evolution and Live Intelligence Report

Status: implementation and verification report for the frozen scope in
[M27-SCOPE.md](M27-SCOPE.md). Raw receipts are under `.cache/m27/receipts/`
(ignored, not committed); this report records the results and limitations.

## H1/H2 — Localized incremental root reconstruction and in-place lex splice

- `src/engine/session.rs`, `src/engine/session/localized.rs`,
  `src/engine/session/reuse_collector.rs`, and
  `src/engine/lex_incremental/splice.rs` add bounded local root reconstruction
  and in-place length-changing lex splicing with convergence fallback.
- Frozen 5 MiB release edit probe (`h1-h3-measurements-20261224.txt`):
  identifier edit 49–53 ms → 17.4–17.9 ms (`bytes_reparsed=34`, target ≤20 ms);
  newline insertion 92–96 ms → 30.5–32.8 ms and space deletion 89–90 ms →
  32.3–33.2 ms (target ≤45 ms). Lex phase remains 8–15 µs with fresh-tree
  equivalence covered by `tests/core_incremental_inplace.rs` and the
  incremental/checkpoint suites.
- Literal/number edits remain on the zero-reparse reuse path (~6 ms); general
  fallback remains available when convergence or region invariants fail.

## H3/H4 — 11-language relationship intelligence and Pi live feedback

- `src/application/relationship/lexical/` now covers all 11 languages with
  explicit imports/exports, parameter/local/block bindings, qualified facts,
  and conservative unresolved/ambiguous evidence. `resolve.rs`, workspace
  resolution, helper protocol feedback, and the Pi extension consume
  import/scope-aware cross-file impact.
- Frozen scenarios (`tests/application_relationship_scenarios.rs`, helper
  protocol suite, extension suite) cover import aliases, import sites,
  shadowed/local/member suppression, and unrelated-edit silence across
  JS/TS, Python, Rust, Go, Java, C#, C, C++, Vue, and Svelte.
- H3 32 KB extraction/delta probe: baseline snapshot median 1.295 ms vs current
  1.496 ms (+15.5%, within the 20% gate); delta 3.782 ms → 4.160 ms (+10.0%).
  On the 50k corpus, 11-language coverage intentionally analyzes languages
  that the baseline skipped (usages 6.6M → 13.0M), so total relationship
  extraction cost is higher than the pre-H3 baseline; this is an explicit
  feature cost, not an H5 compact-index regression.

## H5 — Compact workspace and relationship representation

Implemented adaptive declaration tiers (11 B tiny for bounded files, 16 B
compact fallback, 24 B wide fallback), single-ownership path tables, a flat
Bloom-assisted open-addressed name index with cached multi-reference buckets,
and compact relationship ownership (interned name arena, reusable free ranges,
single path arena, inline per-file name references, packed membership tables).

Final measurements (`.cache/m27/receipts/h5-helper-final2.jsonl`,
`h5-final-validation.jsonl`, `h5-throughput-paired-50k-v2.jsonl`):

| Metric | M27 baseline | Final | Gate |
|---|---:|---:|---|
| 50k helper HWM RSS | 248,984 KiB | **162,052 KiB** (158.25 MiB) | ≤160 MiB, pass; −34.9% |
| 50k helper retained logical bytes | 283,254,692 | **164,875,148** | 0 rejected files |
| 50k helper indexed files | 50,000 | **50,000** | 0 rejected |
| 10k helper HWM RSS | 53.5 MiB gate | **34,248 KiB** (33.45 MiB) | ≤64 MiB, pass |
| 10k × 10k edit stress | — | warm = final 34,332 KiB | 0.0% growth (≤5%) |
| 50k workspace index elapsed | 4,932 ms | **4,007 ms** | not regressed (faster) |
| 50k workspace upsert-only | 1,918 ms | **1,676 ms** | not regressed (faster) |
| 32 KB workspace update mean | 1.092 ms | **1.079 ms** | not regressed |
| 32 KB relationship update mean | 0.698 ms | 0.899 ms | see limitation below |

Stretch 128 MiB was not reached: the remaining gap is 30,980 KiB (30.25 MiB).
The 32 KB relationship update total includes the expanded H3 11-language
extraction path; the compact relationship replacement itself reuses unchanged
name memberships and the index-only residual is much smaller, but the combined
figure is +28.8% and is reported honestly rather than hidden. Host load and
memory pressure varied during receipts; paired current/baseline runs and host
state are preserved in the receipt files.

## Verification

- `cargo test --features application` (workspace 13, relationships 11,
  scenarios 6, runtime 8), architecture rules 5, Pi helper 31 passed, Pi
  extension 15 passed.
- Full repository gate: see `m27-tools-check.log` receipt (rustfmt,
  architecture, all clippy feature matrices, default/analysis tests,
  application/mixed/serde tests, grammar qualification, package hygiene).
- No new runtime dependency, feature default, language count, or public query
  contract was changed. Unresolved stretch target and the H3-expanded
  relationship extraction cost are the remaining known gaps.
