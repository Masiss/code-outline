# Wave 4 — Error recovery and Gate E development measurement (2026-12-28)

Development evidence only; **no formal PRODUCT gate or milestone changed**.
M32 remains **OPEN**. Historical records/verdicts are preserved.

## Recovery implementation

- Generated brace/semicolon languages (`shared/simple_recovery.rs`):
  - Structural item salvage keeps a lossless error envelope but recursively
    parses balanced/nested block bodies, preserving complete declarations when
    a truncated namespace/class/function causes the whole-item LR parse to fail.
  - Synthetic zero-width closing-delimiter completion retries a failed item
    before structural salvage; synthesized closers are marked synthetic and the
    outcome is reported `Recovered` with `MissingToken`.
  - Java/C# member wrapper recovery (`class __Recovery { ... }`) recovers
    complete methods from truncated compilation units where the grammar entry
    does not accept bare members.
  - Mapping failures during recovery attempts return `None` so the original
    lossless error item remains and later declarations stay reachable.
- C/C++ preprocessor validation: unmatched `#if/#ifdef/#ifndef` at EOF and
  unterminated directives/strings/comments are diagnosed through the clean
  document validation hook (including all-trivia documents), without changing
  valid parses.
- Go/JS generated frontends: synthetic closing-delimiter completion on failed
  items; automatic-semicolon insertion recognizes synthetic closing tokens.
- JavaScript/TypeScript recovery repairs: unclosed raw/user-delimited blocks
  and truncated `export *`/type/annotation/declaration forms report diagnostics
  while preserving lossless/schema invariants; Rust unclosed `pub(...)`
  restriction is diagnosed; JS parser export helpers moved to `parser/exports.rs`
  and shared item scanning to `shared/simple_scan.rs` to satisfy size budgets.
- New regression suite: `tests/core_recovery_qualification.rs` (9 passed).

## Error recovery comparator (development rubric)

Frozen M32 malformed corpus (60 cases/language, manifest sha256
`d71ee941c226bd437347b331defdbfbc6c5b6b3d10ad9c00d0c8ea2c86ee735e`) with
pinned Tree-sitter C ABI libs under `.cache/wave3/tslibs` and pinned C probe
`.cache/wave3/ts_recovery_probe` sha256
`e73aeee56c26609a25dbda8bffc3ed746f3d665f42b6135ba46ce4bcf95f3b6b`.
Rubric: (1) error-detection parity on malformed cases; (2) 100%
lossless/schema/full byte coverage; (3) declaration-query capture recovery vs
Tree-sitter (same query per language). Raw result:
`.cache/wave3/gate_e/recovery_results.json` sha256
`5fa34c2e8291d7464683aae10758a6f5b0899f421faf39ea49d10d0880adede8`.

| Frontend | detected / TS | miss / extra | lossless/schema/cover | captures / TS | ratio |
|---|---:|---:|---:|---:|---:|
| c-generated | 59/60 | 1 / 0 | 60/60/60 | 442/397 | 1.113 |
| cpp-generated | 60/60 | 0 / 0 | 60/60/60 | 489/420 | 1.164 |
| csharp-generated | 48/47 | 0 / 1 | 60/60/60 | 175/124 | 1.411 |
| go-generated | 51/51 | 0 / 0 | 60/60/60 | 108/110 | 0.982 |
| java-generated | 60/60 | 0 / 0 | 60/60/60 | 163/124 | 1.315 |
| javascript (legacy) | 57/57 | 0 / 0 | 60/60/60 | 60/71 | 0.845 |
| javascript-generated | 57/57 | 0 / 0 | 60/60/60 | 81/71 | 1.141 |
| python (legacy) | 43/41 | 0 / 2 | 60/60/60 | 540/533 | 1.013 |
| python-generated | 43/41 | 0 / 2 | 60/60/60 | 481/533 | 0.902 |
| rust-generated | 50/50 | 0 / 0 | 60/60/60 | 251/239 | 1.050 |
| typescript | 57/57 | 0 / 0 | 60/60/60 | 196/190 | 1.032 |
| vue | 60/60 | 0 / 0 | 60/60/60 | 56/0 | query incomparable |
| svelte | 60/60 | 0 / 0 | 60/60/60 | 61/22 | 2.773 |

Notes: sole C detection miss is `malformed/c/011_exponentiation.c`, whose
valid counterpart also errors under pinned Tree-sitter (baseline false
positive); C#/Python extras are files where our parser reports recovered while
Tree-sitter reports clean. Vue/Svelte declaration-query counts are not
comparable because pinned Tree-sitter component grammars do not expose the
`script_element` query node used by our component scripts. Residual
below-baseline capture ratios: `go-generated` (4 files -1), legacy
`javascript` (raw method/arrow-body representation omits nested declarations
even on valid input; generated JS exceeds baseline), `python-generated` (16
files lower). Formal Gate B error recovery remains **OPEN/NOT PASS**.

## Gate E paired development measurements (same source)

Workloads frozen under `.cache/wave3/gate_e_latency/manifest.json` sha256
`40db79c1d41b55c41cfb5615fc9464b223b7e1fa19027d18a4d8418fa8282e79` and
`.cache/wave3/gate_e_frozen/manifest.json` sha256
`b058696469d6be306e72a098f1d4c0907e029d9cd49388aeaeaf5fe17177b181`;
probe `.cache/wave3/gate_e_probe/target/release/gate_e_probe` (`grammar-dev`).
These are temporary development workloads, not an owner-confirmed formal
qualification contract.

- Latency/query 3 paired batches (`latency_results.json` sha256
  `8a65b581a526efbf302783c5dae720f3dbd8be78dc9c42dd68a470e12e30ee2d`):
  worst-batch full parse median/p95 0.847/0.733 (Go), incremental
  median/p95 0.083/0.141 (C), query median/p95 0.331/0.343 (Python); all
  capture counts match baseline in every batch/language (600/600 for
  full-file corpora, 1/1 for Vue/Svelte `script_element`).
- Peak-memory 3 batches (`memory_results.json` sha256
  `54df8d17d7022a1957762600fb1074e08fed0384e5015f5fe3315452f5d2536b`):
  all total and delta ratios <1; worst Go total 0.932 / delta 0.910, Svelte
  total 0.195 / delta 0.147. Go requires the ~1.4 MB workload because its
  canonical LR(1) table dominates RSS on tiny inputs.
- Gate E remains development-only **NOT MEASURED/NOT PASS** as a formal
  product gate; no owner-confirmed final comparator/coverage contract exists.

## Verification

Canonical `tools/check.sh` exit 0; receipt under ignored `.cache/wave3/`:
`tools-check-wave4.log` sha256 `0fdedc4886b20fc1975e9fc43ed6b20051137552ebe31a04d787f96707e4cbc9`. See
[../EVIDENCE.md](../EVIDENCE.md) and [../QUALIFICATION.md](../QUALIFICATION.md).
