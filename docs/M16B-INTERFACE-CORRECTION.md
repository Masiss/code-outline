# M16-B — Agent context economy and tool-interface correction

Status: **closed out by owner-authorized finite closeout at M16-C start**.
M16-B interface gates A-E are technically qualified; the prospective token gate
failed and M16 remains PARTIAL (no M16 completion tag). M16-C implementation is
kept uncommitted for owner disposition.

## Why this campaign exists

The historical M16 Task 1 pair is preserved unchanged and remains **FAIL / PARTIAL**.
Its matched treatment was a **tool replacement** (the code-outline condition
had only `code_outline_symbol_search` and `code_outline_context`; native
`read`/`grep` were absent), not an augmentation, and the trace was produced
before the committed extension revision. Neither fact is retroactively changed.

Independent forensic audit of that evidence (`docs/M16B-INTERFACE-NOTES.md`)
established that the interface, not engine parsing, caused the context
amplification:

- each focused `code_outline_context` returned the complete file declaration
  list (25 declarations, 12,515 of 15,001 pretty-printed JSON characters);
- the requested source evidence was a fixed 256-byte excerpt, so three offset
  calls returned identical declaration lists, duplicate `focus`, and
  overlapping 256-byte source windows;
- internal DTO metadata (per-declaration document/revision/language/evidence,
  scope indices, signature ranges, snapshot `work`, index bookkeeping) reached
  the model; about half of declaration bytes were such metadata;
- truncation sliced serialized JSON rather than items, and focus was selected
  after declaration truncation;
- successful `bash` results always carried a repeated invalidation notice, and
  every successful edit carried a boilerplate parser-boundary note.

Historical M16 Task 1: standard 15,966 vs code-outline 31,467 assistant tokens
(+97.1%), output/reasoning actually lower, task success failed (two incorrect
claims caused by incomplete source evidence). This is n=1 diagnostic evidence,
not a general performance claim.

## Frozen M16-B scope (6 work packages, <= 90 min target, 2 h hard cap)

1. Freeze scope and deterministic pre-change measurements.
2. Separate machine DTO from model presentation; compact allowlisted rendering;
   item-aware bounded structured results.
3. Explicit retrieval semantics: symbol discovery, explicit file outline,
   focused declaration + bounded source (default 3,072 B, max 4,096 B,
   continuation/truncation/native-read guidance), UTF-8-safe byte and 1-based
   inclusive line mapping, focus before truncation.
4. Native-tool augmentation and tool-selection guidance; preserve native
   `read`/`grep`; small non-overlapping tool surface.
5. Feedback economy: keep stale protection and edit correctness; no repeated
   notice on every successful bash; no boilerplate note when no confirmed issue,
   change, or uncertainty exists.
6. Deterministic interface qualification and one prospective corrected-protocol
   comparative pair (freeze, then run); report honestly.

No parser/core optimization, no new frontend, no production-default change, no
native-tool removal, no global Pi config, no publish, no M17.

## Frozen deterministic targets (before implementation)

Baseline is the historical repeated-context sequence reproduced deterministically
on the pinned source workspace (Task 1 prompt sequence: `symbol_search`
`open_backend`, then `context` offsets 12051, 12400, 12650).

Targets frozen:

- Model-visible response bytes for that sequence **<= 30% of baseline**
  (>= 70% reduction), while useful unique source coverage **>= baseline**
  (baseline 727 bytes; target must cover the full `open_backend` declaration,
  898 bytes, with line ranges).
- Focused `code_outline_context`: at most **one** declaration item; never a
  full-file declaration list; no duplicated focus declaration; no internal
  bookkeeping fields (`document_id`, `work`, envelope/protocol fields, index
  outcome, open/edit bookkeeping); default source window **3,072 bytes**,
  maximum **4,096 bytes**, explicit truncation + continuation/native-read
  guidance; model-visible text **<= 6,000 chars**.
- Explicit `code_outline_outline`: full declaration list only when explicitly
  requested; at most 32 declaration items; item-aware truncation with explicit
  flag and guidance; model-visible text **<= 14,000 chars**.
- `code_outline_symbol_search`: at most 32 candidates; compact candidate
  records; explicit coverage/truncation/evidence; model-visible text
  **<= 12,000 chars**.
- Every structured helper result remains valid JSON after any bounded field;
  status/diagnostics/uncertainty/revision safeguards are always preserved and
  rendered before optional lists.
- Focus selection uses the complete applicable declaration facts before any
  result truncation; an offset with no enclosing declaration must not silently
  fall back to an unrelated declaration.
- Stale candidate/edit integrity and unsupported/uncertain status preservation
  are mandatory regression gates.
- Automatic post-edit feedback: omitted when there is no confirmed introduced
  diagnostic delta, relevant structural change, or uncertainty requiring
  action; when present, <= 400 chars. Successful bash appends no model-visible
  invalidation notice; stale protection still blocks subsequent tracked edits
  until refresh.

These deterministic byte targets are **not** claimed to equal agent token
reduction.

## Frozen prospective comparative protocol (before trials)

- Design: A = native Pi (`grep`,`read`); B = same native Pi plus code-outline
  (`code_outline_symbol_search`, `code_outline_outline`,
  `code_outline_context`, `code_outline_verify`). Common native tools identical.
- Frozen trial count: **one prospective pair** in isolated clean workspaces; no
  retry for unfavorable results; a provider/tooling failure may be reported as
  an unmeasured gate, not retried ad hoc.
- Pinned: model `openai-codex/gpt-6-luna`, `--thinking medium`, Pi 1.10.0,
  same task prompt as historical Task 1, same two source files
  (`src/application/runtime.rs` sha256 `85cc9eef…`, `types.rs` sha256
  `15a73ab0…`), extension/helper hashes, tool inventories, and environment.
- Historical Task 1 is a diagnostic regression case, never reused as the
  implementation's matched baseline.
- Measured and reported separately: task correctness (exact code-outline
  half-open byte range and 1-based inclusive line range, JS/Python/TS/Rust
  mapping and feature gate, fallback), task success, provider input/cache-read/
  cache-write/output/reasoning/total tokens, tool calls, source bytes read,
  model-visible result bytes, duplicate metadata bytes, elapsed time, optional
  process-tree resource sample.
- Primary token gate (unchanged from M16): provider assistant-total tokens for
  B **<= 80%** of A (>= 20% reduction), with B task success not below A and no
  unexplained material latency regression (> 20%). A failed prospective pair
  leaves **M16 PARTIAL** and does not lower the target. M16-B interface gates
  may be technically qualified independently of an unresolved application
  comparison. No statistical-superiority claim from one pair.

## Acceptance gates (frozen)

A. Model-facing output economy — deterministic byte/field targets above.
B. Correct source retrieval — default bounded focused source; continuation;
   line mapping; no forced 256-byte offset stepping.
C. Native tool preservation — `grep`/`read` remain available in code-outline
   condition; guidance distinguishes discovery, outline, source, text search,
   and semantic verification.
D. Candidate/revision correctness — stale protections preserved; focus before
   truncation; test with >32 declarations; no unrelated fallback.
E. Conservative automatic feedback — bash notice removed; no no-change edit
   boilerplate; actionable issues still surfaced.
F. Full framework/application/Pi verification — `tools/check.sh`, helper tests,
   extension tests, deterministic interface tests.
G. Reproducible qualification evidence — pinned hashes and preserved receipts.

M16 remains PARTIAL/historical gate not met; M17 is not opened.

## Results (recorded after implementation; frozen gates unchanged)

### Source-level changes

- `integrations/pi-helper/src/protocol.rs`: replaced the fixed 256-byte excerpt
  helper with `line_at`, `line_range_json` (1-based inclusive lines) and
  `source_window` (UTF-8-safe bounded window with `truncated`/`next_offset`);
  added default/max source-window limits (3,072/4,096 bytes).
- `integrations/pi-helper/src/service.rs`: `context` now returns one focused
  declaration (selected from complete declarations before any bound) plus
  bounded `source` and compact status/diagnostic/opaque metadata; no full-file
  `declarations`, no internal document/revision-per-item/index bookkeeping.
  Added explicit `outline` operation (<= 32 compact declaration items, explicit
  truncation). `search` returns compact candidates with line ranges and
  enclosing scopes, without internal indices/refresh bookkeeping.
- `integrations/pi/extension.ts`: model-facing text renderers with explicit
  field allowlists and per-tool budgets (6,000/14,000/12,000 chars); new
  `code_outline_outline` tool; `code_outline_context` schema exposes
  `source_start`/`source_end`/`max_bytes`; updated tool descriptions and
  guidance for discovery/outline/focused source/native read/grep/compiler;
  removed serialized-DTO JSON default and JSON string slicing. Bash hook no
  longer appends a notice; post-edit feedback is emitted only for actionable
  observations and is <= 400 chars; stale protection and revision verification
  are preserved. Four tools: `code_outline_context`, `code_outline_outline`,
  `code_outline_symbol_search`, `code_outline_verify` (documentation name
  mismatch reconciled to `code_outline_verify`).
- `docs/PI-INTEGRATION.md`: updated to the compact interface, bounds,
  native-tool augmentation and feedback economy.

### Deterministic interface qualification (pinned source hashes)

Baseline (current-source pre-change extension + pinned historical source
workspace, same historical sequence) reproduced 46,374 model-visible chars,
727 unique source bytes, 15,001/15,001/15,003 context results. After change:
5,123 model-visible chars for the identical sequence (**88.95% reduction**;
target <= 30%), search 455 chars, each focused context 1,556 chars, full
`open_backend` declaration range `[12051,12949)` (898/898 bytes) retrieved in
one focused call with line range 335-361, zero unrelated declarations, zero
duplicate focus declaration, valid structured helper JSON (helper result text
total 5,956 bytes). Minimal corrected sequence (search + one context) is 2,011
chars. Additional deterministic tests cover 40-declaration files (focus item 39
before truncation; outline 32 items + truncation flag), no-fallback for offsets
outside declarations, explicit source ranges/max_bytes validation, UTF-8
continuation, compact search fields, stale candidate/edit integrity, and
unsupported/outline-only status preservation.

### Prospective corrected-protocol comparative pair (frozen one pair)

- A (native Pi, tools `grep`,`read`): 6 assistant turns, 11 tool calls,
  8,796 tool-result chars, elapsed 16.929 s; provider input 4,361, cache-read
  10,778, cache-write 0, output 529, reasoning 0, assistant-total 15,668
  tokens. Answer byte range `[11190,12088)` and lines 335-358 were incorrect;
  mapping/gate/fallback correct.
- B (same native tools + code-outline; tools `grep`,`read`,
  `code_outline_symbol_search`, `code_outline_outline`,
  `code_outline_context`, `code_outline_verify`): 9 assistant turns, 8 tool
  calls, 7,550 tool-result chars, elapsed 17.302 s; provider input 3,714,
  cache-read 21,322, cache-write 0, output 420, reasoning 0, assistant-total
  25,456 tokens. Answer `[12051,12949)` and lines 335-361, mapping/gate/fallback
  all correct.
- Result: task correctness B better than A; token gate **FAIL** (B/A = 1.625,
  +62.5% vs required <= 0.80), latency +2.2% (within 20%). The prospective
  pair was not retried. M16 remains **PARTIAL**; no M16 completion tag. M16-B
  interface gates A-E are technically qualified by deterministic and component
  evidence; the application competition/token gate remains open.

### Verification

- Helper: `cargo fmt --check`, Clippy `-D warnings`, and full helper tests
  (19 protocol + 3 process) passed.
- Pi extension node tests: 7/7 passed (including new economy/outline/feedback
  cases).
- Repository `tools/check.sh`: **PASS** (rustfmt, architecture rules, Clippy in
  default/analysis/grammar-dev/application/application+analysis/application+grammar-dev/
  application-serde, default + analysis tests, application runtime/workspace
  suites, grammar qualification 7/7, package-list hygiene). Log:
  `.cache/m16b-20261223/tools-check.log`.
- Pinned final hashes (matching the prospective trial binary/receipts):
  `extension.ts` sha256 `c71c9662…`, helper binary sha256
  `4cc4df2d…`, `protocol.rs` `fed70543…`, `service.rs` `26109c2e…`,
  `client.ts` `b910059f…`; source files `runtime.rs` `85cc9eef…`, `types.rs`
  `15a73ab0…`.

### Budget accounting (target 90 min, hard cap 2 h)

Investigation + freeze + implementation + deterministic qualification +
one frozen prospective pair + final verification completed within the bounded
campaign; 6 work packages, 1 speculative interface hypothesis with 1
implementation experiment, 1 frozen trial pair, no retries, no core/parser
campaign, no M17. Final verification reserved and run before stop.

### Git status

Changes are uncommitted working-tree edits (scope docs, living Pi guide,
helper source/tests, extension source/tests). Historical M15/M16 scope and
historical Task 1 receipts were not modified. No commit, push, or tag was made.

## Verification state

- Baseline and after deterministic receipts: `.cache/m16b-20261223/baseline.json`,
  `.cache/m16b-20261223/after.json`.
- Corrected prospective pair receipts: `.cache/m16b-20261223/trial/`
  (`standard.jsonl/.summary.json`, `augmented.jsonl/.summary.json`,
  `prompt.txt`); pinned source hashes are in `docs/M16B-INTERFACE-NOTES.md`
  and the receipts. Raw evidence remains ignored under `.cache/`.
