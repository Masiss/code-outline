# M16-C — Agent interaction architecture and tool economy

Status: **closed out by owner-authorized finite closeout at M16-D start**.
M16-C interface gates are technically qualified; Task A prospective pair met the
20% token/success gate, M16 remains PARTIAL (Pi Lens/memory comparator
unavailable, single pair, no completion tag). M16-D changes stay uncommitted
for owner disposition. No M17, no global Pi configuration change, no package
publish.

## Baseline and preserved failures

- M16-B baseline closed out at commit `9b605c4` (pushed `main`), helper
  binary sha256 `4cc4df2d…`, extension `c71c9662…`.
- Historical M16 Task 1 failure, M16-B deterministic qualification and the
  prospective M16-B token-gate failure are preserved unchanged.
- M16-B prospective pair: native 15,668 vs augmented 25,456 tokens (+62.5%),
  tool calls 11 vs 8, turns 6 vs 9, tool-result chars 8,796 vs 7,550,
  elapsed 16.929 s vs 17.302 s; candidate answer correct, baseline byte/line
  ranges wrong.

## M16-B forensic root causes (evidence)

Reconstructed from `.cache/m16b-20261223/trial/{standard,augmented}.jsonl`:

- Native Pi grouped 3+3+3+1+1 = 11 tool calls into 5 tool turns (6 assistant
  turns including final answer). M16-B issued exactly one call in each of 8
  tool turns (9 assistant turns including final answer).
- M16-B fixed overhead: system `tools` section 143 vs 736 chars; serialized
  tool definitions `toolsAdded` 1,869 vs 5,013 bytes; turn-1 provider input
  tokens 978 vs 1,627 (**+649 tokens every request**), roughly four extra
  model-facing tool schemas/snippets.
- M16-B dependencies: `symbol_search(open_backend)` → `context(open_backend,
  offset 12051)` was a mandatory two-step sequence because search did not
  return source; then `verify` returned no new fact (`revision 1 current`);
  `grep parse_outline` and a second runtime read repeated facts already in the
  returned `open_backend` source. Native `read`/`grep` were preserved in both
  conditions.
- Stochastic single-call-per-turn behavior in the M16-B session is VERIFIED as
  observed model behavior; whether it would group calls in another sample is
  UNKNOWN. The interface-forced two-step dependency and fixed schema overhead
  are VERIFIED causes independent of sampling.

## R1–R8 research dispositions

| Ref | Disposition | Evidence / rationale |
|---|---|---|
| R1 tool necessity | **IMPROVE**: remove model-facing `code_outline_verify`; consolidate search/context/outline into one intent tool `code_outline` | Verify returned only a revision check already enforced by edit hook; stale protection remains in hooks. 4 schemas cost +649 tokens/request; observed outline 0 calls, verify 1 uninformative call in Task 1. |
| R2 consolidated intent | **KEEP**: single `code_outline` with `symbol`/`symbols`, optional `path`, `offset`, `source_start/end`, `include_source`, `outline`, `max_bytes`; extension orchestrates helper search+context internally | Eliminates mandatory search→context dependency: an exact symbol implementation request completes in one model call; no multi-tool schema growth. |
| R3 batched retrieval | **KEEP (bounded)**: `symbols` array up to 8 names, per-item found/ambiguous/not-found, global text budget 12,000 chars; metadata only for batch (source requires single unambiguous symbol or path retrieval) | Reduces round trips on multi-file symbol tasks; bounds per-item errors/association and prevents accidental bulk bodies. |
| R4 native augmentation | **KEEP/RETAIN**: native grep/read untouched; no automatic outline injection into read; edit hooks remain the only native modification | Docs show no safe/needed read override; auto-attaching metadata would violate progressive disclosure and surprise native semantics. |
| R5 progressive disclosure | **KEEP**: symbol lookup defaults metadata/signature; `include_source=true` returns complete bounded declaration source in same call; `outline=true` only explicit; focused source default 3,072 B/max 4,096 B with continuation | Directly addresses M16-B interaction dependency without dumping full-file outlines or bodies by default. |
| R6 evidence design | **KEEP/IMPROVE**: compact text, exact byte + 1-based line ranges, candidate/evidence/coverage/status/diagnostics/revision; no vague prior-reference; uncertainty explicit | M16-B compact renderer retains these; merged tool keeps one header/evidence line and avoids duplicate metadata. |
| R7 selection economy | **IMPROVE**: one tool description/promptSnippet states exact use vs native grep/read and compiler/LSP; no workflow essay | Tool count 4→1; guidance short, no "always use code-outline"; task E tests native-appropriate control. |
| R8 lifecycle economy | **KEEP/IMPROVE**: no bash notice; at edit time verify actual disk identity instead of blanket shell staleness; allow unchanged tracked files to be edited after shell; block actual changes with refresh instruction; post-edit feedback only actionable | Removes unnecessary manual refresh after benign shell commands without bypassing stale identity checks; preserves stale candidate/edit integrity. |

## Selected architecture (candidate C)

**One model-facing tool** `code_outline` (native `grep`/`read`/`edit` preserved).
Modes by parameters:

1. Symbol discovery/implementation: `symbol` (or `symbols` ≤8). Default:
   candidate metadata/signature (never body). Single unambiguous `symbol` +
   `include_source=true`: return declaration metadata + bounded source in the
   same result (one model call). Ambiguous matches return candidates without
   source; optional `path` disambiguates.
2. Focused source: `path` + optional `offset`/`source_start`/`source_end`/
   `max_bytes`; returns one enclosing declaration + bounded source.
3. Explicit outline: `path` + `outline=true`; ≤32 declaration items + truncation.
4. `code_outline_verify` is removed as model-facing tool; revision safeguards
   stay in result headers + automatic edit hook.

Helper protocol operations (`search`, `context`, `outline`, `sync`, `verify`,
`verify_index`) remain machine-facing; extension composes them into one
model-visible result. Shared mutable state remains serialized
(`executionMode: "sequential"`). All outputs are allowlisted text, item-aware
bounded and valid structured JSON in helper responses.

## Frozen deterministic qualification targets

- Registered tool count: 4 → **1** (plus unchanged native grep/read).
- Extension tool-definition JSON bytes (registered tools): ≤ **40%** of M16-B
  (M16-B measured 5,013 bytes in real Pi `toolsAdded`; deterministic schema
  target ≤ 2,000 bytes).
- Exact symbol + `include_source=true` implementation: **1 model-facing
  invocation**, full `open_backend` 898 B source + lines 335–361 covered;
  result ≤ 6,000 chars.
- Symbol metadata-only single candidate: ≤ 1,200 chars; batch (2 symbols)
  ≤ 12,000 chars with per-item status/ambiguity; no bodies in batch.
- Focused context ≤ 6,000 chars; outline ≤ 14,000 chars with ≤32 items and
  explicit truncation; focused response never contains unrelated declaration
  list or duplicate focus; no internal DTO bookkeeping fields.
- No model-facing verify tool; edit guard blocks stale/changed source and
  allows unchanged tracked edit after shell without manual refresh; post-edit
  feedback omitted for no-change edits, present and ≤400 chars for actionable
  changes; bash still appends no notice.
- Mandatory deterministic cases: exact symbol signature-only; exact symbol
  complete implementation; ambiguous symbol across files; multiple independent
  symbols (batch); focused source; outline >32 declarations; large declaration
  continuation; UTF-8 boundaries; native read/grep preserved; unsupported
  syntax status; stale document/candidate; file modification between discovery
  and retrieval; failed helper; no-change edit; introduced syntax issue.
- No claim that deterministic operation count equals model turn count.

## Frozen representative task suite and comparative design

Isolated workspaces, fresh session per run, pinned Pi 1.10.0, model
`openai-codex/gpt-6-luna`, `--thinking medium`, same prompts/source hashes.
No retries; no sharing of answers/session state. Order frozen per table.

| Task | Prompt focus | Verification | Configs (frozen order) |
|---|---|---|---|
| A exact implementation | Historical `open_backend` question verbatim (byte+line range, mapping, feature gate, fallback) | exact `[12051,12949)`, lines 335–361, grammar-dev gate, parse_outline/Outline fallback | A native, B M16-B, C M16-C |
| B multi-file symbols | Definitions/call sites of `core_language_id`, `language_id`, `open_backend` across frozen `runtime.rs`/`types.rs` with paths, lines, signatures | exact paths/ranges from pinned source | C, then A |
| C structural navigation | Declarations inside `impl ApplicationRuntime` in `runtime.rs`, names + line ranges + impl range | exact names/ranges from pinned source | A, then C |
| D bounded edit | Isolated minimal Rust crate: fix a small function bug, run tests | independent `cargo test` pass; bounded diff | C, then A (native tools `grep,read,bash,edit`) |
| E native-appropriate | Find every line containing exact string `SourceByteLimit`; report file:line; no edit | exact matches from pinned source | A, then C |

- A = native Pi (`--tools grep,read`; Task D adds `bash,edit`).
- B = same native tools + M16-B extension/helper archive
  (`.cache/m16c-20261223/m16b-ext`, helper `4cc4df2d…`), Task A only.
- C = same native tools + M16-C candidate `code_outline` (plus `bash,edit`
  for Task D).
- Trial count: **11 runs** (Task A: 3; B–E: 2 each), one per cell, no retries.
- Primary Gates: A-G per campaign; original M16 applicable task-success and
  total-provider-token reduction ≥20% on Task A (C vs A) remains unchanged;
  M16 remains PARTIAL if it fails. Per-task correctness evaluated before
  efficiency; raw token accounting splits input/cache-read/cache-write/output/
  reasoning/total. No statistical-superiority claim from one cell.

## Work packages (max 8) and budget

- WP1: forensic + R1–R8 + freeze scope (this doc) + persistent state.
- WP2: extension unified `code_outline` tool + renderers + docs/types.
- WP3: helper/extension deterministic qualification tests (mandatory cases).
- WP4: lifecycle economy (verify removal hiding, stale reconcile) + tests.
- WP5: deterministic measurement and schema/payload comparison.
- WP6: real Pi smoke + pinned comparative task suite.
- WP7: full verification and final evidence.
- WP8 reserve: targeted remediation if mandatory gate fails.

Target execution 3h, hard cap 4h, 30 min reserved final verification; max 5
active candidates (1 active); max 2 experiments per speculative hypothesis;
max 6 interaction experiments (1 implementation candidate + 1 comparative
suite); stop when frozen goals/evidence complete or budget/blocker reached.

---

## Results (appended after implementation and frozen trials)

### Changes

- `integrations/pi/extension.ts` (sha256 `76030610…`): replaced four tools with
  one `code_outline` intent tool (symbol/symbols, path+offset/source_start,
  outline=true, include_source, max_bytes); removed model-facing verify tool;
  extension composes helper `search`+`context` internally so a single
  unambiguous `symbol` + `include_source=true` returns implementation source in
  one model call; added `symbols` batch (<=8, metadata only); fixed untracked
  file discovery (`--untracked-files=all`) so new files in untracked directories
  sync; removed blanket bash stale marking and verify actual disk identity at
  edit time (allows unchanged tracked edits after benign shell, blocks changed
  files); retained actionable-only post-edit feedback and no bash notice.
- Helper machine operations (`integrations/pi-helper/src/*.rs`, helper binary
  sha256 `4cc4df2d…`) unchanged from M16-B; all 19 protocol + 3 process tests
  remain green. `docs/PI-INTEGRATION.md`, `docs/README.md` updated; historical
  M15/M16 and M16-B failure evidence untouched.

### Deterministic interface qualification

Receipts: `.cache/m16c-20261223/interface_probe.json`, `schema.json`.

| Metric | M16-B | M16-C | Result |
|---|---:|---:|---|
| Model-facing tools | 4 | 1 | PASS |
| Registered extension tool-definition JSON bytes (probe incl. snippet/executionMode) | 3,724 | 1,486 | 39.9% (target <=40% PASS); actual Pi custom-tool defs 1,326 vs 3,136 = 42.3%; all Pi `toolsAdded` including shared native tools 3,191 vs 5,013 = 63.6%/36.3% reduction |
| Exact symbol + `include_source=true` (open_backend) | n/a (search+context) | 1 invocation, 1,549 chars | full 898-byte declaration `[12051,12949)` lines 335-361 in one call |
| Symbol metadata-only single candidate | n/a | 630 chars | no body; next-step hint; <=1,200 |
| Batch 2 symbols (open_backend, core_language_id) | n/a | 646 chars | both found, exact lines 335-361 and 329-338, no bodies |
| Focused context | 1,556 chars | 1,566 chars | no material regression; one declaration + full source |
| Explicit outline runtime.rs | n/a | 3,496 chars | 25/25 declarations |
| Synthetic 40-decl outline / focus item_39 / symbol impl | n/a | 2,548 / 569 / 524 chars | 32 shown+truncation; focus item_39 before truncation; impl one call |
| Large UTF-8 declaration continuation | n/a | 2,169 chars | truncated + `source_start` continuation, UTF-8 safe |
| Stale guard / no-change feedback / bash notice | M16-B | preserved | changed file blocked; unchanged tracked edit allowed after shell; no bash notice; no-change edit emits no feedback |

Mandatory deterministic cases are covered by extension tests (7/7) and helper
tests (19+3); schema/prompt overhead reduced from four schemas to one.

### Real Pi integration smoke

`.cache/m16c-20261223/smoke/`: actual pinned Pi with `code_outline` + native
`read,grep,edit`. Tool sequence `code_outline`, `edit` (blocked),
`code_outline`, `edit` (succeeded). External mutation left stale checkpoint
unchanged; refreshed edit produced expected content; comment-only no-change edit
emitted 0 feedback notes (actionable-only rule). Extension loaded/shutdown
cleanly, exit 0.

### Comparative task suite (frozen 11 cells; no retries)

Harness correction disclosed: the first C-cell invocation omitted
`code_outline` from `--tools`, so the tool was not exposed (verified in system
`toolsAdded`: only `grep`/`read`). Those invalid C cells are not counted; C cells
were rerun with the predeclared tool inventory (`+code_outline`). A and B cells
were unaffected. Raw logs: `.cache/m16c-20261223/trials/` (`runner.log` invalid
pre-correction; `runner-c.log` valid C cells; per-cell `events.jsonl` and
`summary.json`; `aggregate.json` A/B; `aggregate-rerun.json` C).

| Task | Config | Turns | Calls | Tool-result chars | Input | Cache-read | Output (reasoning) | Total | Elapsed s | Task success |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| A exact implementation | A native | 6 | 5 | 18,102 | 6,998 | 9,634 | 587 (249) | 17,219 | 23.155 | Incomplete/wrong: line 335-362, byte range unreported |
| A | B M16-B | 10 | 9 | 14,654 | 5,274 | 33,289 | 491 (0) | 39,054 | 20.090 | Wrong byte `[11962,12618)`, lines/mapping/fallback right |
| A | C M16-C | 5 | 4 | 8,904 | 3,714 | 7,977 | 315 (0) | **12,006** | 9.986 | **Correct**: `[12051,12949)`, lines 335-361, mapping/gate/fallback; used `code_outline` once |
| B multi-symbol | A | 3 | 7 | 14,953 | 5,178 | 1,553 | 732 (90) | 7,463 | 18.332 | Call sites right; definition end lines wrong (open_backend 335-340 vs 361) |
| B | C | 3 | 7 | 15,889 | 4,657 | 3,089 | 679 (120) | 8,425 | 15.215 | Call sites right; end lines still approximate (335-358); did not use `code_outline` |
| C structural | A | 5 | 4 | 16,699 | 5,582 | 9,182 | 655 (321) | 15,419 | 24.616 | Mostly right; several end lines +1 off |
| C | C | 2 | 1 | 3,496 | 2,252 | 1,239 | 279 (50) | **3,770** | 7.764 | **Exact**; used `code_outline {outline:true}` once |
| D bounded edit | A | 4 | 3 | 916 | 1,813 | 4,341 | 190 (15) | 6,344 | 9.911 | PASS (`cargo test` exit 0) |
| D | C | 4 | 4 | 1,772 | 2,368 | 5,768 | 187 (0) | 8,323 | 7.852 | PASS (`cargo test` exit 0); tool unused |
| E native control | A | 2 | 1 | 763 | 2,089 | 0 | 98 (0) | 2,187 | 4.233 | Exact 9 matches |
| E | C | 2 | 1 | 763 | 1,431 | 1,227 | 99 (0) | 2,757 | 4.906 | Exact 9 matches; tool unused |

- **Gate G primary applicable Task A (C vs A):** total provider tokens
  12,006 vs 17,219 = **30.3% reduction (>=20% PASS)**; task success C correct
  vs A incomplete/wrong (PASS). C vs B M16-B: 12,006 vs 39,054 = 69.3% lower
  and fixes B's wrong byte range. One pair only; no statistical-superiority
  claim. Original memory/Pi Lens qualification remains unavailable, so M16
  remains **PARTIAL** and no M16 completion tag is created.
- Task C: C 75.5% fewer tokens than A with exact ranges (outline tool used).
- Task B: C +12.9% tokens, still approximate end lines; model chose grep/read
  instead of `code_outline` (multi-symbol discovery not adopted in this cell).
- Task D/E (native-appropriate): correctness identical; C incurs fixed schema
  overhead (+31.2% D, +26.0% E) while the custom tool is unused. Remaining
  actionable interface issue: deferred/dynamic tool exposure or selection
  guidance may be needed so native-appropriate tasks do not pay schema cost and
  multi-symbol tasks actually use the tool; not addressed in this frozen cell
  and not chased by rerunning descriptions.

### Verification

- Helper: fmt/clippy PASS; 19 protocol + 3 process tests PASS.
- Extension: node tests 7/7 PASS; Pi real smoke PASS.
- Frozen manifests: m5/m6/m7/m9/m11 `SHA256SUMS` ALL OK.
- Independent oracles: Java 12/12 OK; Vue 12/12 OK; Svelte 12/12 OK.
- `tools/check.sh`: **PASS** (exit 0; rustfmt, architecture rules, all Clippy
  feature configurations, default+analysis tests, application runtime/workspace/
  mixed/analysis/serde suites, grammar qualification 7/7, package hygiene).
  Log `.cache/m16c-20261223/tools-check.log`.
- Full serial `cargo test --features application,grammar-dev -- --test-threads=1`:
  **PASS** (exit 0, `.cache/m16c-20261223/application-grammar-full.log`).
- Full `cargo test --features application-serde -- --test-threads=1`: **PASS**
  (exit 0, `.cache/m16c-20261223/application-serde.log`).
- `cargo check --no-default-features`: **PASS** (exit 0,
  `.cache/m16c-20261223/no-default.log`).
- `git diff --check`: **PASS** (exit 0).

### Budget accounting

6 substantive implementation work packages used of 8 (WP1–WP6: forensic/freeze,
unified tool, deterministic tests, lifecycle economy, deterministic measurement,
Pi smoke + comparative suite); WP7 verification run; 1 architecture candidate
selected from 1 active candidate; 1 implementation experiment + 1 frozen
comparative suite (11 cells); no retries for favorable results; harness
tool-exposure correction reran only invalid C cells; no parser/core changes;
no M16-D/M17; final verification reserved and run before stop. Elapsed within
3 h target / 4 h hard cap.

### Evidence identities / working tree

- Extension `76030610…`, client `b910059f…`, helper binary `4cc4df2d…`,
  helper sources `protocol.rs fed70543…`, `service.rs 26109c2e…`;
  pinned source `runtime.rs 85cc9eef…`, `types.rs 15a73ab0…`.
- M16-C implementation was closed out in the commit following `9b605c4` and
  pushed `main` at M16-D start; M16-B baseline remains `9b605c4`. No M16 tag,
  no package publish, no global Pi config change; preexisting untracked
  `docs/archive/HANDOFF-20261220.md` preserved.
