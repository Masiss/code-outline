# M26 — Scale Evolution: Parse-Invariant Literal Reuse and Suffix Convergence

## Status and baseline

**Status: PARTIAL checkpoint — H7 and H8 accepted; general non-trivia code and
insertion/deletion reconstruction, 50k representation and relationship recall
remain open.** Baseline `243e01d` (M25) and all frozen evidence preserved.

## Hypotheses and implementation

- **H7 parse-invariant literal tree reuse:** extend verified document-invariant
  direct tree reuse from trivia to same-length edits wholly inside JS/TS
  number/string/regex literal tokens whose lex document is unchanged. JS parser
  decisions consult token kinds/spans, not literal text; identifiers stay on
  the normal parser path. `PrefixPreservingLex::parse_tree_invariant` marks the
  guarded set; session still requires `document_unchanged` and no parser state.
- **H8 early suffix convergence:** for same-length in-place edits, stop the
  suffix lex/validation loop at the first relexed token boundary at/after the
  edit end whose state matches an old restartable checkpoint and whose remaining
  source bytes equal the old suffix. This removes full-suffix arena work for
  middle edits while proving the unchanged-prefix/document contract. Generic,
  append and insertion/deletion paths remain unchanged.
- Added middle-of-file test coverage: comment direct reuse, number literal
  direct reuse (`bytes_reparsed=0`), identifier edit still reparses
  (`bytes_reparsed>0`), plus existing randomized fresh-tree/revision suites.

## Representative non-trivia edit profile (5 MiB, release)

`m26-editprobe-5m.log` (fresh session per edit, shared host):

| Middle edit | Before M26 | M26 | Notes |
|---|---:|---:|---|
| number literal, same length | 76.18 ms | **6.75 ms** | direct reuse, lex 7 bytes, `bytes_reparsed=0` |
| identifier, same length | 130.11 ms | **61.66 ms** | normal reparse, lex 10 bytes (convergence) |
| insertion newline | 103.83 ms | 114.95 ms | general token/tree reconstruction |
| deletion space | 111.35 ms | 106.68 ms | general token/tree reconstruction |

M26 does not over-claim insertion/deletion: those remain dominated by general
full-document token/tree reconstruction and motivate localized incremental
root/tree reconstruction. Existing marker/append benchmark p95 is not the
acceptance target here; representative middle edits and fresh-tree evidence are.

## Verification and remaining frontier

Final `tools/check.sh` exit 0 (all feature Clippy combos `-D warnings`,
default/analysis/application/application-serde/mixed tests, grammar-dev
qualification 7 passed in 315.2 s, package hygiene); helper tests 29 and
extension tests 14 exit 0. The profile receipt rerun during verification shows
shared-host sensitivity (number 11.49 ms, identifier 155.8 ms, insertion/
deletion 190.0/146.1 ms) while preserving the relative H7/H8 gains; the table
above is the quieter pre-verification run. Remaining ranked candidates:
localized non-trivia insertion/deletion tree reconstruction; 50k columnar
workspace/name representation; explicit import/qualified relationship binding
facts; preserve 11-language grammar/relationship qualification. M26 remains
PARTIAL; no completion tag.
