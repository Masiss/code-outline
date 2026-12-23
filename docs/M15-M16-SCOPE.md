# M15–M16 — frozen Pi integration and dogfooding scope

**Frozen: 2026-12-23T09:12:23Z**, before substantive implementation or comparative trials. This file is the immutable acceptance baseline; the final section may append results without changing gates or thresholds.

## 1. Baseline and environment evidence

- Repository baseline: `e1b78fc1fbc68c9fbde04ffd813eb795c9bf49fb`, branch `main`, annotated tag `m14-workspace-intelligence` (tag object `712d13faf5926e5bd282ba51701294247a449ea3`, peeled to baseline). No tracked changes at audit start. Preserve the pre-existing untracked `docs/archive/HANDOFF-20261220.md`.
- M14 is owner-accepted COMPLETE in frozen scope, with the disclosed measurement-sequencing deviation. M5 remains IMPLEMENTATION READY; Gate C OPEN / NOT PASS; F2/F3 OPEN.
- Pi is `1.10.0`; version-matched extension, package, CLI integration and RPC documentation was read from the installed 1.10.0 package. Node `v26.8.2`, npm `11.19.1`, Rust/Cargo `1.98.1`.
- Pi Lens is **not active or installed in current Pi package settings**. `pi list` has no `pi-lens`; the `extensionChangelogVersions` setting retains an old `4.4.8` record, not an install. `~/.pi-lens/config.json` is historical/local data and is not loaded by Pi; this repository has no `.pi/settings.json` or `.pi-lens.json`. Do not modify global settings or remove any owner configuration. Public upstream source was pinned/read at `apmantza/pi-lens` commit `ae50974dd4ec753433fdf458394bb8a7c18efc34`, package version `4.7.0`; its documented workflow already covers LSP, format/lint, read-guard and edit feedback. M15 will add structural declaration/context and revision-aware application feedback, not claim to replace those services. Pi-Lens comparison B is unavailable unless a safe, isolated setup becomes necessary and is separately qualified.
- `rust-analyzer` and `ty` executables exist, but no rust-analyzer, `ty server`, Pyright or TypeScript LSP process was running at audit. They are not an active Pi LSP workflow. Compiler/test commands remain correctness fallbacks, not competitive LSP measurements.
- Application routing currently uses Incremental Core for JavaScript, TypeScript and Python; the other eight application languages, including Rust, use OutlineOnly. Generated Rust is registered only under `grammar-dev`. M15 may route Rust to that generated Core only in explicitly feature-enabled builds; default features and production routing must remain unchanged. No grammar expansion is in scope.

## 2. Frozen accounting

- Campaign clock started `2026-12-23T08:50:37Z`; target end `12:50:37Z`; hard stop `14:50:37Z`. No extension without new owner authorization.
- Ceiling: 12 ordinary implementation work packages; at most 2 implementation experiments per speculative hypothesis; at most 5 simultaneously active backlog candidates. Accounting definitions are frozen in `.cache/m15-m16-20261223/CAMPAIGN-STATE.md` and are not retroactively changed.
- At freeze: **0** implementation work packages, **0** implementation experiments, **0** compile-only sketches, **0** formal qualification runs. Read-only environment/API/source audit is diagnostic discovery, not an implementation experiment. The matched M16 A/C run is a qualification trial, not an implementation experiment.
- No global Pi changes, package publishing, new language, default-feature changes, full LSP/compiler semantics, arbitrary helper commands, external workspace access, or new parser/grammar research.

## 3. Bounded vertical slice

1. Reuse M14 `ApplicationRuntime`, `WorkspaceIndex`, feedback DTOs and source identity/revision contracts; do not rebuild indexing or parsing in TypeScript and do not transfer syntax trees.
2. Provide a Rust JSONL stdio helper, one child per active Pi extension session, with explicit protocol version, handshake, request IDs, structured errors, size/resource bounds, in-workspace path validation, timeout/cancellation, crash recovery and graceful shutdown. No listener or helper-command execution API.
3. Provide a project/session opt-in Pi extension loaded as a local `-e` path. Keep the tool group small: structural context, declaration search, and current-document verification. Preserve exact path/range/revision, ambiguity, coverage and unsupported/uncertain evidence.
4. Register only supported source files under the workspace root using bounded discovery. Respect ignores/excludes; skip dependency/build/cache trees, secret-like files, non-regular files and paths outside the canonical root. Use M14's workspace bounds (256 files, 1 MiB/file, 16 MiB logical index, 32 results, 256-byte context) and document limits. Keep document sessions lazy and bounded. Treat duplicate/out-of-order/failed events as non-current; update/remove known changed files and conservatively invalidate when a shell mutation's affected path is unknown.
5. On a native Pi `edit`/`write`, guard only when the extension has a current source identity: block stale state, never block solely because syntax is unsupported/recovered, and never treat call input as committed source. After success, reread actual disk contents, reconcile revision/index and attach one compact feedback result; failed mutation must not advance state. External mutation detection limits must be explicit. Feedback distinguishes introduced/existing/shifted/resolved/uncertain/unsupported and structural change; type/name/borrow/macro semantics still go to a compiler/LSP on demand. No expensive automatic workspace-wide compiler call after an edit.
6. Default application route remains JS/TS/Python Core, Rust OutlineOnly; an explicit `grammar-dev` build may use generated Rust Core with conservative uncertainty. Other eight fallbacks remain as-is. No broad grammar fixes unless a concrete dogfood blocker is reproducible and separately scoped within this campaign.

## 4. Frozen M15 gates

All M15 gates are mandatory for M15 COMPLETE. No acceptance threshold may be relaxed after seeing results.

- **M15-A, actual Pi:** Load via the real pinned Pi 1.10.0 extension loader, call custom tool(s), exercise automatic mutation feedback, complete a real Pi turn, and shut down. Mock tests alone do not pass.
- **M15-B, helper lifecycle:** Pass helper startup/handshake, query, update, structured failure, cancellation/timeout, unexpected exit/restart, graceful shutdown, no-orphan and repeated/concurrent-instance lifecycle tests. Enforce bounded JSONL requests/responses and sessions.
- **M15-C, workspace correctness:** Reuse the exact M14 frozen 148-source input set (2,374,855 bytes) and its original manifests/receipt identity. Preserve exact per-language counts and ranges; verify add/update/remove, duplicate and stale candidates, content identity/revisions, bounds, ignored/secret/path/symlink exclusions, and invalidation. Never return a stale candidate as current confirmed data.
- **M15-D, guard correctness:** Frozen adversarial cases: valid edit; known new syntax issue; existing issue; shifted issue; resolution; recovered/unsupported syntax; declaration structural add/remove (not automatically an error); stale identity; duplicate/out-of-order event; failed write; file delete/rename; shell mutation with unknown path. No known false-confirmed issue; uncertainty must be explicit and existing diagnostics must not be forced into repair loops.
- **M15-E, resources:** On the frozen representative workload, startup+handshake p95 ≤200 ms (excluding indexing), changed-file feedback p95 ≤50 ms, helper peak RSS ≤32 MiB. Capture full relevant helper/extension process evidence, CPU, RSS/PSS, startup/indexing, response bytes, retained state and cleanup. p95 sample protocol: 30 cold starts for handshake and 30 warm changed-file feedback operations, nearest-rank p95, one host window with immediate before/after host and process snapshots. Allocator counters, logical retained bytes, RSS and PSS are distinct.
- **M15-F, preservation:** `tools/check.sh`, full serial application + `grammar-dev` suite, `application-serde` build/tests, `cargo check --no-default-features`, independent language oracles, frozen corpus hashes, incremental/checkpoint, mixed mapping and application regressions pass. No default/11-language/historical qualification debt changes.
- **M15-G, usability:** Installation/loading, enable/disable, permissions, bounds, capability matrix, fallback, troubleshooting and helper-unavailable behavior are documented. Once loaded, ordinary successful Pi edits need no manual extension command.

## 5. Frozen M16 task and comparison plan

- **Task 1, matched retrieval pair:** With Pi model `openai-codex/gpt-6-luna`, explicit `medium` reasoning, identical source baseline and prompt, compare A (Pi 1.10.0 with standard tools only) to C (same Pi plus code-outline tools). Ask for the exact `ApplicationRuntime` Rust backend-routing implementation and source range; no edit/compiler call. Use separate clean workspaces and no session reuse. Record task success, tool calls, files/source bytes read, context/result bytes, actual tokens if exposed, elapsed time and process-tree resource evidence. One pair only; no statistical-superiority claim. Freeze context-token target at ≥20% reduction on this applicable structural retrieval task; task success must not be below baseline and there must be no unexplained material latency regression (>20% in measured elapsed time after excluding provider outage). If exact token counters cannot be obtained, the token gate is unmeasured, not inferred from byte savings.
- **Task 2, actual treatment dogfood:** Use code-outline tools in a real Pi turn to inspect then make one bounded, reviewable M15 source/test change in the primary code-outline repository or an isolated copy of its exact baseline. Independently run the relevant test/compile; record repair iterations, feedback, failures and actual outcome. No broad or unbounded refactor.
- **Task 3, stale-state guard:** In an isolated workspace, capture current context/revision, change the file outside the extension, then attempt a Pi native edit based on the old content; require a clear stale block and no file mutation. Unit tests do not substitute for the real Pi guard smoke.
- **Task 4, semantic boundary:** Include a bounded example where syntactically valid code has a type/borrow error; report code-outline's syntax status without semantic claims and verify with `rustc`/`cargo` only on demand. This task is a boundary check, not an LSP comparison.
- Configuration B (Pi + Pi Lens/LSP) is currently unavailable and is not installed just for benchmarking. Do not claim LSP parity or ≥70% memory reduction without a comparable, actual LSP workload. Report B and the applicable memory target blocked if no safe comparable configuration is established. D (on-demand semantic fallback) is the agent's explicit compiler invocation; measure its child resources when used.
- M16 gates remain the user's frozen definitions: A real dogfooding; B correctness/trust; C practical value; D applicable resource comparison; E usability; F engineering preservation. If the mandatory comparative/resource evidence cannot be produced, M16 is PARTIAL/BLOCKED, not COMPLETE.

## 6. Exit discipline

M15 and M16 are assessed separately. A verified useful M15 slice may be committed with explicit partial status if a gate is blocked; no completion tag unless all phase gates pass. Do not let M16 hide a failed M15 gate or turn byte reductions into token/resource claims. Append evidence and dispositions below without changing this frozen section.

## 7. Results

### 7.1 M15 disposition — COMPLETE in the frozen bounded Pi-integration scope

The five frozen implementation work packages are implemented and qualified; no
feature default, 12th language, LSP, full semantic resolver, or persistent
service was added.

- **A — real Pi lifecycle and tools: PASS.** A final Pi 1.10 RPC session
loaded the explicit local extension, called `code_outline_context` and a
native edit, shut down cleanly, and left no process group. The current code's
real Pi stale-edit check blocked an edit after external disk mutation without
changing the stale checkpoint; after one context refresh, the native edit
succeeded and received one automatic syntax/outline-only feedback message.
- **B — helper/client behavior: PASS.** The final Node suite passed 6/6. The
Rust helper passed 18/18 (15 protocol, 3 process lifecycle, including two
concurrent helper instances); `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`, and the default helper build passed. Tests cover
cancellation/timeout/restart, unexpected exit, request correlation, graceful
shutdown, and child cleanup.
- **C — frozen bounded workspace: PASS.** The final workload registered all
148 frozen inputs (2,374,855 source bytes), indexed 5,629 declarations, and
rejected none. All four M6/M7/M9/M11 fixture manifests matched: 196 file
hashes checked, zero failures. The existing M14 source-input disposition
manifest and historical receipts were not rewritten; a current check differs
only for the two later M15-owned inputs `src/application/types.rs` and
`tests/application_runtime.rs`. The helper reports truncation explicitly and
does not claim an incomplete index is exhaustive.
- **D — guarded edits and focused dogfood: PASS.** Unit/protocol tests and the
real Pi run verified stale tracked edits are blocked, failed edits do not
advance revisions, and refreshed successful edits yield bounded feedback.
The feedback identifies only parser status/range/structural observations and
disclaims type/name/borrow/macro/build correctness.
- **E — performance/resource gate: PASS.** One final, unmodified 30-cold/30-
warm run on the frozen corpus measured cold startup+handshake p95 **2.616 ms**
(threshold 200 ms) and warm changed-file feedback p95 **7.285 ms** (threshold
50 ms); index registration took 336.890 ms and was kept separate from cold
startup. Responses were 370 B cold and 2,218 B warm at p95. All 30 cold
processes and the warm helper process exited cleanly with no orphan. The
helper's sampled maximum `VmHWM`/RSS was 7,060 KiB
warm (4,316 KiB cold); maximum PSS was 5,246 KiB warm and 2,500 KiB cold.
The warm process accumulated 50 observed CPU ticks; cold helpers summed to 0
`/proc` ticks at that sampling granularity. Retained logical index accounting
was 757,972 B; 148 files and
5,629 declarations remained registered. The real Pi session was sampled at
56 points for 14.805 s: Pi max `VmHWM` 188,928 KiB / PSS 175,257 KiB / CPU
67 ticks; helper max `VmHWM` 4,844 KiB / PSS 3,029 KiB; no process group
remained. These are one-host measurements, not cross-host or LSP comparisons.
- **F — regression/feature gate: PASS.** Final `tools/check.sh` exited 0;
the complete serial `application,grammar-dev` suite passed **356**, failed
**0**, ignored **25**. The no-default and application-serde checks passed.
Independent frozen Go, Java, Vue, and Svelte oracles passed. The 25 ignored
cases remain ignored (including environment-gated/manual cases); they are not
claimed as run. An earlier combined-suite run found two existing assertions
that incorrectly expected the Rust legacy fallback under `grammar-dev`; only
those test expectations were corrected to match the already-frozen feature
route, and the complete suite plus `tools/check.sh` then passed. The fallback
case now uses Go (which remains outline-only in every build); the 11-language
matrix asserts each expected backend/range, and a dedicated test asserts Rust
is legacy-outline by default and generated-Core only with `grammar-dev`. No
test was removed or weakened, and no production gate was weakened.
- **G — usability documentation: PASS.** `PI-INTEGRATION.md`, application
integration, architecture, README, qualification, evidence, roadmap, and
changelog now describe the shipped boundary, exact build/enable steps,
limits, fallback behavior, uncertainty, and closeout state.

The preliminary `resource/preliminary-result.json` probe and the superseded
`resource/pre-final-source-exclusions-result.json` remain preserved but are
excluded from qualifying evidence. The final receipt is
`.cache/m15-m16-20261223/resource/result.json`; the real Pi receipt is
`.cache/m15-m16-20261223/m16-task3-final/events.jsonl` and
`process-tree.json`. The M14 measurement-sequencing deviation is preserved as
published; no unqualified process-compliance claim is made. M15 is complete in
its frozen scope and is committed/pushed under annotated tag
`m15-pi-integration`; M16 remains partial and has no completion tag.

### 7.2 M16 disposition — PARTIAL; Task 1 gate not met

- **Task 1 — matched context comparison: FAIL, one pair only.** Both isolated
runs read the same two source files (30,247 source bytes) and used frozen
prompts/model/options. Standard took 32.956 s, made 7 tool calls, and used
15,966 assistant tokens; code-outline took 24.646 s, made 4 tool calls, and
used 31,467 assistant tokens (**+97.1%**, not the required >=20% reduction).
Tool-result text bytes were 21,190 vs 46,374; serialized result JSON bytes
40,888 vs 52,219. The candidate returned exact half-open source bytes for
`ApplicationRuntime::open_backend` at `[12051,12949)`, but incorrectly
claimed Rust used the generated Core unconditionally and invoked Tree-sitter;
the standard answer correctly identified the `grammar-dev`-gated route (its
inclusive line end was one line too high). Candidate elapsed time was 25.2%
lower, but token reduction and no-lower-task-success gates both fail. No
process-tree resource sample was captured for this pair; the separate real-Pi
process sample above is not substituted for it. No second pair was run.
- **Task 2 — edit dogfood: PASS.** In the real Pi turn, code-outline context
was used to add only the bounded helper regression
`focused_excerpt_offsets_are_utf8_boundaries_and_match_source_slice`. The
first edit attempt was rejected because the target text occurred 13 times; a
more-specific second attempt succeeded (one repair iteration). Post-edit
feedback was `outline_only`, revision 2, structural `added`,
`coverage_uncertain=true`, with no diagnostic delta. The independent focused
test passed, and the full final helper suite passed it too. The edit was test
coverage only, not a production-behavior change.
- **Task 3 — stale guard: PASS.** In the final real Pi run, external mutation
left the stale checkpoint unchanged after the blocked native edit. A later
fresh context allowed one native edit and generated automatic parser-only
feedback.
- **Task 4 — semantic boundary: PASS.** The helper returned Rust syntax status
`complete` with no diagnostics for `let value: u32 = "not an integer";` and
made no semantic claim. On-demand `rustc` reported `E0308`; the measured
compiler invocation took 0.02 s wall / 0.01 s system and 93,868 KiB maximum
RSS. This is a bounded semantic-boundary example, not a performance comparison.

The memory-targeted M16-B workflow could not be run: the required Pi Lens
configuration was unavailable. Accordingly there is no LSP parity or
M16-B evidence. M16 remains partial even though Tasks 2–4 pass; the single
Task 1 pair does not qualify the comparison. No unplanned retry, additional
pair, or platform claim is inferred from the available run.

### 7.3 Campaign accounting and preserved deviations

- **Implementation:** 5 ordinary implementation work packages, all complete
  for M15; 0 implementation experiments; 0 compile-only sketches. The M16
  Task 1 pair is a predeclared qualification comparison, not an intervention.
- **Decisive final formal gates:** one M15-E 30-cold/30-warm batch; one
  final `tools/check.sh` pass; the complete serial application+grammar-dev
  suite had one initial failed attempt (stale test expectations) and one final
  passing rerun; one final real-Pi session (shared by M15-A/M16 Task 3); one
  M16 Task 1 matched pair (gate fail); and one M16 Task 4 syntax/compiler
  boundary check. Component suites/oracles and fixture-manifest checks are
  listed under the corresponding gates above.
- **Diagnostics not promoted:** the preliminary and pre-final resource
  results, the manifest-mismatch diagnostic, and superseded Pi/session runs
  remain preserved under `.cache/m15-m16-20261223/`; none replaces the final
  qualifying resource or Pi receipt. No historical M14 source or measurement
  receipt was edited. The published M14 measurement-sequencing deviation was
  retained, and no unqualified process-compliance statement was made.
