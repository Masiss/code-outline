# M20 — Live Coding Qualification

## Frozen scope and workloads (written before trials)

M20 evaluates code-outline as a coding-agent support product, beyond parser or
retrieval tests. It does not automatically inherit historical M5/M16 gates.
No zg, Pi Lens, or LSP dependency. Native Pi 1.10.0 RPC with model
`openai-codex/gpt-6-luna` is used for real-agent trials when available; the
deterministic helper/extension harness supplies protocol-level coverage and
checks automatic Code Guard with the retrieval tool inactive. If a matched LSP
comparator is unavailable, record the blocker and continue independent
qualification.

### Frozen finite task set

1. **T1 cross-file signature change** (Rust): change `helper(x: i32)` to
   `helper(x: i64)` in `src/a.rs` and repair call sites in `src/b.rs`; verify
   `rustc --test`/compilation succeeds.
2. **T2 rename and repair usages** (JavaScript): rename exported `helper` in
   `src/a.js` to `assist` and update import/call in `src/b.js`; verify with a
   Node test.
3. **T3 declaration removal** (JavaScript): remove unused declaration and
   repair its remaining caller; verify Node test.
4. **T4 binding/shadowing and import change** (JavaScript): rename exported
   `helper` in `src/a.js` while `src/shadow.js` keeps an unrelated local
   `helper` function; update `src/b.js` import/call and do not corrupt the
   shadow file; verify Node tests.
5. **T5 ordinary unrelated edits** (JavaScript): add a comment and whitespace
   only; verify tests. Expect zero automatic feedback and no extra model work.
6. **T6 long mixed-intent coding session** (JavaScript): multi-step session
   adding, renaming, removing, shadowing and unrelated edits across three
   files; verify Node tests after the session.

### Frozen conditions

- **A — Native Pi**: Pi with standard read/edit/write tools, no extension.
- **B — Pre-campaign accepted baseline**: M17 commit `29624c6` extension and
  helper (`m17-live-relationship-intelligence`), same Pi/tools.
- **C — Final candidate**: current extension and helper after M18–M19.

All conditions use fresh isolated workspaces, same task prompt, no session
reuse, and automatic activation remains request-scoped. Candidate/baseline
prompts avoid structural-lookup intent so the `code_outline` tool is inactive
and only automatic Code Guard/post-edit feedback is present.

### Measurements

Per trial: task correctness (compiler/test result), useful impact findings,
missed findings, false positives, model turns, tool calls, actual tokens if
exposed, elapsed latency, payload/feedback text, and sampled process-tree
CPU/RSS/PSS. Aggregate by condition without chasing token benchmarks or
retrying unfavorable trials.

### Gates

- T1–T6 task correctness is independently checked; automatic Code Guard is
  verified with retrieval tool inactive.
- Candidate useful findings with no material false-positive regression versus
  baseline; unrelated edits stay silent.
- Report bounded vs broad dogfooding readiness honestly, including missed
  findings, resource limits, unavailable comparators and non-claims.


## Results (2026-12-23)

**Status: COMPLETE within the frozen finite bounded scope.** Raw per-trial
JSON is preserved in `.cache/m18-m20-20261223/m20/results/` and aggregate
metrics in `.cache/m18-m20-20261223/m20/summary.json`; baseline helper/extension
built from commit `29624c6` in an isolated worktree.

### Task correctness and automatic feedback

- All 6/6 tasks passed independent verification under all 3 conditions (18
  trials): `rustc` T1, `node test.js` T2–T6. Candidate T1–T4/T6 produced 6
  compact cross-file feedback notes (signature change to `src/b.rs`, rename
  and import/call usages, removal/import, mixed-session rename/removal).
  T5 unrelated edit produced zero notes; T4 `src/shadow.js` was never
  reported (local-target filter held). Baseline produced 3 same-file
  relationship notes and 0 cross-file notes. No candidate false positives
  were observed; T5/T4 shadow silence is the explicit negative evidence.
- All trials ran with `code_outline` retrieval tool inactive
  (`tools_added_first = ["read","edit"]`, calls only `read`/`edit`). Automatic
  lazy pre-edit capture, post-edit sync/feedback and stale Code Guard ran
  through extension hooks only. The stale guard is also deterministically
  asserted in `automatic cross-file feedback works with retrieval tool
  inactive on first native edit` (external mutation blocks the next edit).
- Missed finding limitation: T1's first note reports the signature change and
  cross-file candidate, but Rust outline-only coverage remains marked
  uncertain; small-task agents repaired both files from native reads without
  using the note, so no token/tool-call reduction is claimed.

### Aggregate trial metrics (single pair per task; no benchmark chase)

| Condition | Verified | Tool calls | Turns | Tokens | Elapsed ms | Max tree RSS KiB | Cross-file notes |
|---|---:|---:|---:|---:|---:|---:|---:|
| Native Pi | 6/6 | 29 | 10 | 39,073 | 51,767 | 131,080 | 0 |
| Baseline M17 | 6/6 | 29 | 10 | 37,113 | 59,743 | 203,676 | 0 |
| Final candidate | 6/6 | 29 | 10 | 39,091 | 53,657 | 193,664 | 6 |

Candidate tokens are +5.3% vs baseline and +0.05% vs native (small single
pair, not a token claim); tool calls/turns are identical because the model
solved these small tasks from native reads. Candidate automatic cross-file
findings are the product delta; latency/resources show no material
regression in this finite sample.

### Readiness and limits

- **Bounded dogfooding readiness:** ready for bounded supported-scope edits
  where automatic lexical cross-file candidates help review, with explicit
  candidate/coverage evidence and native tools as fallback.
- **Broad readiness:** not established. Only one model (`gpt-6-luna`), small
  Rust/JS tasks, single trial per cell, workspace registration capped at
  256 files, no large-repo/multi-language/agent long-session study, and no
  matched LSP comparator (no safe active LSP workflow; blocker recorded).
- Historical M5 Gate C/F2/F3 and M16 gates are not passed or re-certified by
  M20. Pi Lens is neither required nor used.
