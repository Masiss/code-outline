# M25 — Scale Evolution: Verified Trivia Tree Reuse

## Status and baseline

**Status: PARTIAL checkpoint — H6 accepted; changed-boundary suffix and 50k
representation remain open.** Baseline `f20a94f` (M24) and all prior frozen
evidence are preserved. No default limits, coverage, languages or verification
contracts changed.

## Frozen H6 hypothesis

When a same-length edit leaves the entire lex document (tokens/checkpoints/
states/diagnostics) unchanged and every changed byte belongs to a trivia token
(whitespace/comment), reuse the immutable tree, diagnostics, ambiguity forests,
opaque regions, source map and status directly, without reuse-candidate walk
or parser reconstruction. Non-trivia edits keep the normal incremental parser
path. Accept if 5 MiB helper p50 improves >=20% or session apply drops >=80%,
RSS is non-increasing, and middle-of-file trivia/code edit + fresh-tree +
revision/parser-state tests pass; else reject/revert.

## Implementation

- `PrefixPreservingLex::document_unchanged` explicitly reports suffix-equal
  document preservation.
- `EngineSession` detects trivia-only overlapping tokens with binary search,
  requires no mutable parser state, and constructs the identical `CoreParseResult`
  with updated revision/work/source while preserving tree span/validity.
- Session now retains `ambiguity_forests` so direct reuse returns the exact
  prior result fields; normal parsed edits update it.
- Added middle-of-file test: comment edit takes direct reuse (`bytes_reparsed=0`,
  reused counters, revision, fresh structural/diagnostic equality) while a
  same-length code edit still reparses (`bytes_reparsed>0`, fresh equality).
- Concrete suffix-span replacement for whitespace-merge appends and
  length-changing comments remains the next general-path opportunity.

## Measurements (release, shared host, single fresh run)

- Isolated 5 MiB `sessionprobe` marker edit: apply ~50 ms -> **0.7–2.7 ms**
  steady (first 5.5 ms), `bytes_reparsed=0`, converged true.
- 5 MiB helper `edit-bench` (`h6-large-edit-5m.log`): p50 **25.06 ms**
  (M24 79.65 ms, **-69%**; M23 112.77 ms), RSS **300.86 MiB** (M24 307.68,
  M23 384.28), hwm 392.4 MiB. p95 remains 144.34 ms due to the initial
  whitespace-merge append and one length-changing comment edit (both still
  general path; samples 1–9 are 22–24 ms).
- 1 MiB helper `edit-bench` (`h6-large-edit-1m.log`): p50 **11.27 ms**
  (M24 18.64 ms, -40%), RSS **64.60 MiB** (M24 65.77).
- Tests: core_engine 17 passed; incremental lex/session 12 passed, including
  realistic middle-of-file trivia/code edits and randomized full-parse
  equivalence.
- Final verification: `tools/check.sh` exit 0 (all feature Clippy
  combinations `-D warnings`, default/analysis/application/application-serde/
  mixed tests, grammar-dev qualification 7 passed in 293.5 s, package
  hygiene); helper tests 29 passed; extension tests 14 passed.

H6 meets the p50 and non-increasing RSS criteria; M25 remains PARTIAL because
changed-boundary general-path p95 and scale/tree/reuse/50k/import frontiers
remain. The direct path reports reused token events as reused-node work events
and `bytes_lexed` from the suffix scan; no correctness contract is weakened.

## Remaining frontier

1. General suffix-span replacement for delta/length-changing comments and
   whitespace-merge appends (currently 130–160 ms boundary samples).
2. Localized reuse discovery and incremental root/tree reconstruction for
   non-trivia middle edits (currently full candidate collection/parse).
3. Columnar 50k workspace/name-index representation (target 128 MiB; current
   ~243 MiB helper; H4 simple compact table rejected).
4. Explicit import/qualified relationship binding facts; preserve 11-language
   grammar/relationship qualification coverage.
