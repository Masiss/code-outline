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
