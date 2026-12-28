# Wave 5 — Residual recovery closure (2026-12-28)

Development evidence only; **no formal PRODUCT gate or milestone changed**.
M32 remains **OPEN**. Historical records/verdicts (including Wave 4) are
preserved.

## 1. Changes

- **Legacy JavaScript/TypeScript structural bodies**: full-syntax parsing now
  parses arrow, object/class method, and function-expression bodies
  structurally through a scratch `EventBuffer` (`parser/body.rs`), instead of
  keeping raw token bodies. Summary and projected plans retain the compact
  raw-block path for performance/projection behavior. Nested function
  declarations and other body statements are now visible to Core queries and
  declarations lowering.
- **TypeScript type-only exports**: `export type { ... }` and `export type *
  from ...` are handled without false `UnexpectedToken` diagnostics on valid
  sources.
- **Go generated recovery**: failed top-level `func` items keep a recovered
  `function_declaration` / `method_declaration` envelope (based on receiver
  syntax) over the lossless error body, preserving declaration-query recovery
  when truncation occurs inside an incomplete expression.
- **Python generated structural salvage**: failed class/definition items
  recursively salvage suite items (complete methods/members) and use a
  recovered `function_definition` / `class_definition` envelope when the failed
  item header identifies one, preserving outer declarations and nested methods.
- **Regression coverage**: `tests/core_recovery_qualification.rs` extended to
  13 passing tests (including legacy JS/TS nested declaration queries, Go
  incomplete-expression header recovery, generated Python truncated class
  salvage, and TypeScript type-only exports). `parser/body.rs` split keeps
  `core.rs` within the 600-line review band.

## 2. Error recovery comparator (updated)

Same frozen M32 malformed corpus and pinned Tree-sitter comparator as Wave 4;
raw result `.cache/wave3/gate_e/recovery_results.json` sha256
`bc06525fbca3ab28ca2f3aaec4495b8cb906093c12264c40232a2fd6c9baf325`.

| Frontend | detected / TS | miss / extra | lossless/schema/cover | captures / TS | ratio |
|---|---:|---:|---:|---:|---:|
| c-generated | 59/60 | 1 / 0 | 60/60/60 | 442/397 | 1.113 |
| cpp-generated | 60/60 | 0 / 0 | 60/60/60 | 489/420 | 1.164 |
| csharp-generated | 48/47 | 0 / 1 | 60/60/60 | 175/124 | 1.411 |
| go-generated | 51/51 | 0 / 0 | 60/60/60 | 116/110 | 1.055 |
| java-generated | 60/60 | 0 / 0 | 60/60/60 | 163/124 | 1.315 |
| javascript (legacy) | 57/57 | 0 / 0 | 60/60/60 | 86/71 | 1.211 |
| javascript-generated | 57/57 | 0 / 0 | 60/60/60 | 81/71 | 1.141 |
| python (legacy) | 43/41 | 0 / 2 | 60/60/60 | 540/533 | 1.013 |
| python-generated | 43/41 | 0 / 2 | 60/60/60 | 534/533 | 1.002 |
| rust-generated | 50/50 | 0 / 0 | 60/60/60 | 251/239 | 1.050 |
| typescript | 57/57 | 0 / 0 | 60/60/60 | 210/190 | 1.105 |
| vue | 60/60 | 0 / 0 | 60/60/60 | 56/0 | baseline 0* |
| svelte | 60/60 | 0 / 0 | 60/60/60 | 61/22 | 2.773 |

\*Pinned Tree-sitter malformed Vue corpus yields zero `script_element`
captures (malformed scripts become errors), while ours preserves 56; the
capture ratio is therefore reported as no worse than baseline rather than a
numeric ratio. All frontend totals now meet or exceed baseline; individual
files remain below by 1-3 captures in a few entries (e.g. Python-generated 2
files, Go/JS/TS/Java/C# none below total; formal per-file oracle not frozen).

## 3. Gate B frozen corpus regression check

Receipt `.cache/wave3/gate-b-wave5.json` sha256
`0081f8af6df728665db5eb1c18ae26d12f2d41b34f27a161ce959f64f66d292b`:
all 13 frontend entries retain valid Complete 108/108 (C# 111/112 = 99.1%,
unchanged), valid lossless/schema 100%, malformed lossless/schema 60/60, and
incremental 108/108 sequences / 324/324 edits (C# 111/112 / 333/336, unchanged).
Malformed status distributions remain detection-complete except existing
`Partial` width/opaque cases (JS 2 partial-width, TS 1 partial-width,
JavaScript-generated 2 opaque-unsupported); lossless/schema remain 100%.

## 4. Gate E development measurements (updated current source)

- Latency/query 3 paired batches (`latency_results.json` sha256
  `9fe20bfe96faa8328ef8181940e6f915cd33ceb9d681759d7ce385986711009f`):
  worst-batch full median/p95 0.708/0.682 (Go), incremental 0.080/0.134 (C),
  query 0.327/0.351 (Python); query capture equality 0 mismatches across all
  batches/languages.
- Peak memory 3 batches (`memory_results.json` sha256
  `ff6c34ac37b6d76d95211a6cc0318dfe0b031862d0cb52d165cc4785df2efdc8`):
  all total/delta ratios <1; worst Go total 0.932 / delta 0.911.
- Still development evidence only; formal Gate E contract remains
  NOT MEASURED/NOT PASS.

## 5. Verification

Canonical `tools/check.sh` exit 0 receipt `.cache/wave3/tools-check-wave5.log`
sha256 `f164f1175127d409c2801fe880ed59fc37184ae3a7ea791a91b71c747dbf6947`. Record linked from
[../EVIDENCE.md](../EVIDENCE.md), [../QUALIFICATION.md](../QUALIFICATION.md)
and [../M32-GATE-MATRIX.md](../M32-GATE-MATRIX.md). Formal Gate B/C/D/E/F/G
statuses remain OPEN/NOT MEASURED as recorded; M32 OPEN.
