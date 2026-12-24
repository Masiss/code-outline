# M24 — Scale Evolution: Prefix-Preserving In-Place Lexing

## Status and baseline

**Status: PARTIAL checkpoint — H5 accepted; large-document reuse/parse
reconstruction and 50k representation remain open.** Baseline `4a8b84c`
(M23 continuation) and all frozen M22/M23 criteria and evidence are preserved.
No language, dependency, default-limit, coverage or verification contract was
removed or weakened.

## Frozen hypothesis H5

For pure end-of-source JS/TS appends whose relexed suffix reproduces the old
token/checkpoint/state prefix, mutate the existing lex document in place and
append only the suffix, avoiding full prefix arena copies. For same-length
edits whose relexed suffix is exactly equal to the old suffix, preserve the
entire lex document without copying or relexing the prefix. All other edits
return `Ok(None)` to the existing incremental/fresh path unchanged.

Acceptance: 5 MiB edit p95 improves >=20% **or** the isolated lex phase drops
>=70%, helper RSS non-increasing, and all fresh/incremental equivalence,
parser-state, reuse and grammar qualification tests pass; else reject/revert.

## Implementation

- New `Frontend::lex_prefix_in_place` hook defaults to `Ok(None)`; only the
  procedural JS/TS frontend opts in with
  `incremental_lex_document_prefix_in_place`.
- Pure EOF append verifies the old token/checkpoint/state/diagnostic prefix and
  then appends suffix arenas in place; same-length suffix-preserving edits
  validate every suffix token/checkpoint/state/diagnostic and keep the document
  untouched.
- `EngineSession` passes the preserved old token prefix slice to reuse
  collection and parser state notes; the general incremental/fresh path is
  untouched and remains the fallback for non-prefix-preserving edits.
- Added deterministic coverage in `tests/core_incremental_lex.rs`: in-place
  append parity/scanned bytes, same-length comment edit parity, last-token
  merge fallback, and full session fresh-tree equivalence/reused nodes.

## Measurements (release, shared host, single fresh run)

- Isolated 5 MiB marker edit lex phase (`lexprobe`, `large-5m`):
  general incremental lex **60.16 ms** vs prefix-preserving **0.011 ms**
  (>99.9% reduction), identical tokens/states, scanned suffix 10–11 bytes.
- 5 MiB append probe (`lexprobe`): **9.95 ms** end-to-end in-place append,
  scanned 17 bytes; 2.198M tokens preserved.
- Application helper `edit-bench` 5 MiB (`h5c-large-edit-5m.log`):
  p50 **79.65 ms** (M23 112.77 ms, -29%), p95 143.16 ms (M23 144.34 ms;
  18/20 steady same-length samples 75–89 ms; the two slower samples are the
  initial append with whitespace merge and one length-changing comment edit),
  RSS **307.68 MiB** (M23 384.28 MiB, **-20%**), hwm 392.5 MiB.
- 1 MiB `edit-bench` (`h5b-large-edit-1m.log`): p50 18.64 ms, p95 34.54 ms,
  RSS 65.77 MiB (M23 80.90 MiB, -19%).
- 10k `edit-bench` (`h5b-edit-10k.log`): p50 0.140 ms, p95 0.209 ms,
  RSS 55.2 MiB (M23 53.9 MiB; shared-host latency noise; workspace tests and
  scale contracts unchanged).

H5 meets its lex-phase >=70% and RSS non-increasing criteria; the 5 MiB p95
criterion is not met because two changed-boundary samples still take the
general path. Accepted on the frozen OR criterion; M24 remains PARTIAL.

## Remaining architecture frontier

- 5 MiB steady marker edit still spends ~50 ms in reuse collection (~22 ms for
  104k candidates) plus parser/tree reconstruction (~33 ms) despite full token
  equality; next candidate is direct immutable-tree reuse/root fast path for
  document-invariant edits, preserving `WorkCounters` and parser-state
  contracts.
- Append edits that merge the final whitespace/comment token still copy the
  prefix; supporting small suffix span replacement without path copying would
  extend H5 to those cases.
- 50k workspace index remains ~188 MiB symbols + ~57 MiB relationship index
  (243 MiB helper; target 128 MiB); H4 simple name table was rejected, and a
  columnar/non-reallocating representation remains a deeper separate
  experiment.
- Qualified/import relationship recall remains limited pending explicit
  module-alias binding facts; 11-language grammar qualification stays green
  and is not narrowed.

## Verification

`tools/check.sh` exit 0 (all feature Clippy combinations `-D warnings`,
default/analysis/application/application-serde/mixed tests, grammar-dev
qualification 7 passed in 327.7 s, package hygiene); helper tests 29 passed;
extension tests 14 passed; architecture size budget kept with
`src/engine/lex_incremental/prefix.rs` split (267 lines) and
`src/engine/lex_incremental.rs` 550 lines. No default limits changed; M24
remains PARTIAL without a completion tag.

## Receipts

`.cache/m22-scale/receipts/h5-*.log`, `h5b-*`, `h5c-*`,
`m24-tools-check.log`/`.exit`, `m24-helper-tests.log`/`.exit`,
`m24-extension-tests.log`/`.exit`; source
`src/engine/lex_incremental/prefix.rs`, `tests/core_incremental_lex.rs`;
baseline M22/M23 receipts preserved.
