# M16-E — Retrieval Completeness & Adaptive Lifecycle

## Scope freeze (written before substantive implementation and model trials)

Repository: `Masiss/code-outline`. M16-D verified partial checkpoint: commit
`1f14f61` (`feat: add adaptive Pi tool activation (M16-D partial)`), pushed to
`origin/main`; no M16-D completion tag. Historical M15/M16/M16-B/M16-C/M16-D
evidence and frozen criteria remain unchanged. M16-D is accepted only as a
partial implementation checkpoint (H1/H3/H4 pass; H2 token criteria failed).

### Work packages and budget

Target 2 hours, hard cap 3 hours, final 30 minutes reserved for verification
and handoff. Maximum 5 substantive work packages and 4 implementation
experiments; maximum 2 experiments per speculative hypothesis. No budget reset
after compaction; no automatic extension; no M16-F/M17.

1. WP1: qualified-name lookup (one canonical workspace query mechanism).
2. WP2: declaration/occurrence intelligence research and disposition.
3. WP3: adaptive lifecycle (bounded activation lease).
4. WP4: long-session deterministic qualification (S1–S5) and resource probes.
5. WP5: finite matched prospective suite + full verification + handoff.

### WP1 — qualified-name scope and semantics (frozen)

Supported declaration naming forms:

| Language | Separator | Supported qualified form |
|---|---|---|
| Rust | `::` | `Container::name`, `Outer::Inner::name` |
| C++ | `::` | `Container::name`, `Outer::Inner::name` |
| Python | `.` | `Container.name`, `Outer.Inner.name` |
| JavaScript, TypeScript | `.` | `Container.name`, `Outer.Inner.name` |
| Java, C# | `.` | `Container.Name`, `Outer.Inner.Name` |

The final segment is the declaration name; preceding segments identify the
enclosing declaration/container chain recorded by existing outline facts.
Matching is **declaration-candidate** matching using that chain only; it does
not resolve imports, modules, namespaces, overloads, aliases, generics,
inheritance, or types.

- `exact`: the qualifier equals the complete recorded enclosing chain (and the
  chain was not truncated by `max_scope_depth`).
- `suffix`: the qualifier equals a suffix of the recorded chain (outer scopes
  omitted or truncated); returned as an explicitly uncertain candidate, never
  as exact.
- `bare_fallback`: when no exact/suffix candidate exists, or the candidate's
  language does not support the query separator, bare-name candidates may be
  returned but are explicitly marked fallback; they are not confirmed exact
  matches.
- Invalid mixed/empty qualified syntax returns no exact candidates and reports
  the syntax issue. There is no silent qualifier stripping.
- Existing unqualified `WorkspaceIndex::lookup` behavior and bare lookup are
  preserved. The helper `search` operation uses the canonical qualified query
  result. Source inclusion (`include_source=true`) is allowed in one call only
  for a bare query or a single exact qualified candidate; suffix/fallback
  candidates return metadata with an explicit uncertainty note instead of
  auto-retrieving source.
- C, Go, Vue, Svelte qualified declaration containers are unsupported in this
  bounded scope; matching bare names are marked `bare_fallback`. Historical
  `ApplicationRuntime::open_backend` must return one exact Rust candidate and
  its source in one model-facing call.

### WP2 — declaration/occurrence architecture disposition (frozen)

Audit Task B source and trace before implementation. Candidate alternatives:
native grep/read only; combined declarations + textual occurrences; syntax-
aware usage candidates; CoreTree/query extraction; request-driven enrichment
of native matches; bounded hybrid. If an occurrence capability is implemented,
it must distinguish declaration/textual/syntactic-usage/call-site candidates
from confirmed semantic references, be request-driven (no workspace-wide
reference index), bounded in files/bytes/candidates/response/work, and show
concrete interaction/value improvement over native grep. Otherwise reject or
defer with the actual trace rationale and retain native grep guidance. No
second model-facing tool.

### WP3 — adaptive lifecycle policy (frozen)

Selected policy: **structural activation with a one-request grace lease**.

- `code_outline` remains `defaultActive: false`; native tools are never removed.
- On a user prompt matching the deterministic structural gate, activate
  `code_outline` for that same run and set a lease covering the next user run.
- The next user run keeps the tool active even if its prompt is a short
  structural follow-up without gate keywords (e.g. "read its implementation").
- If the following user run also has no structural intent, deactivate
  `code_outline` before that run's first model request; native-only requests
  thereafter have zero schema/prompt overhead. The tool is re-activated on the
  next structural prompt. The lease is not consumed by assistant/tool-result
  continuation turns or custom messages; only user-run boundaries advance it.
- Explicit user opt-in (`--tools code_outline`/settings) is never deactivated
  by the extension. Limitation: on resume/reload of a transcript that already
  records `code_outline` active, Pi's public API cannot distinguish restored
  policy activation from explicit opt-in; the extension leaves it active (no
  fragile private-state workaround).
- Code Guard hooks, stale protection, revision checks, workspace invalidation
  and post-edit feedback remain registered independently of retrieval
  activation. No helper is started by native read/grep; a helper already active
  stays until session shutdown/switch unless evidence shows retention cost
  requiring eviction.

### WP4 — deterministic lifecycle scenarios (frozen)

S1 native → structural (qualified retrieval), S2 structural → native (schema
removed at the second native run; first grace run documented), S3 structural
follow-up without keywords, S4 edit safety while tool inactive (unchanged
file after shell, external mutation blocked, feedback bounded), S5 repeated
alternation + session start/switch/shutdown reset + process cleanup. Measure
active tools per invocation, schema/tool JSON bytes, activation/deactivation
events, extra turns (must be zero for activation/deactivation), helper startup
count, stale protection, and cleanup.

### WP5 — prospective comparison and accounting (frozen)

Pinned Pi 1.10.0, model `openai-codex/gpt-6-luna`, `--thinking medium`, fresh
session/workspace per run, prompts/source hashes same as M16-C/M16-D A–E, base
helper binary hash unchanged unless WP1 changes helper (new hash recorded).
Comparators: **Native N** (fresh matched native cell), **M16-D checkpoint D**
(extension from commit `1f14f61` copied to an isolated cache directory),
**M16-E candidate E** (current extension/helper). Frozen matrix: A–E ×
{N,D,E} = 15 comparative runs, rotated order per task, one run per cell, **no
retries**. Preflight smoke probes before the matrix verify actual active tool
inventory and are not comparative cells. Invalid-run rule: non-zero exit,
rejected prompt, missing final, or tool-inventory/config mismatch is reported
as invalid, not retried. Pi Lens/LSP comparator: use only if an installed,
comparable local workflow can be pinned without changing global config;
otherwise record exact blocker. Historical M16-C/M16-D numbers are diagnostic
only, not substituted for this matrix.

Acceptance: Gate A/B/C/D/E/G as frozen in the mission; Gate F retains the
original >=20% total-provider-token reduction target for Task A (E vs N) with
correctness first; per-task native-only overhead D/E must show no fixed
code_outline schema when inactive; all per-task token/interaction deltas and
failures reported without hiding regressions in aggregates. Pi Lens/memory
comparison stays OPEN if comparator unavailable.

Accounting definitions: correctness against pinned source/oracles; interaction
= assistant turns, tool calls, tool-result chars, activation/deactivation
events, tool schema/toolsAdded JSON bytes, useful vs duplicate result bytes;
provider usage = uncached input, cacheRead, cacheWrite, output, reasoning,
totalTokens (no financial-cost inference); resources = process tree/helper
lifetime/startup/cleanup, workspace registration, query latency, RSS/PSS when
measured. Deterministic probes are not comparative model trials.

### Stop / git rules

Stop when frozen goals pass, hard budget/WP limit is reached, or no
meaningful evidence-backed work remains; do not chase stochastic model
variance with repeated trials. At freeze, M16-E implementation was to remain
uncommitted for owner disposition; the owner disposition closeout below
subsequently authorized a verified partial checkpoint commit/push (no M16-E or
M16 completion tag). No force push/history rewrite; no global Pi configuration
changes; preserve preexisting untracked `docs/archive/HANDOFF-20261220.md`.

---

## Results (final candidate)

### 1. M16-D checkpoint and actual trace audit

M16-D closeout checkpoint: commit `1f14f61` (`feat: add adaptive Pi tool
activation (M16-D partial)`), pushed to `origin/main`; no M16-D completion tag;
M16-D remains PARTIAL (H2 token criteria failed). Preexisting untracked
`docs/archive/HANDOFF-20261220.md` was preserved.

Actual M16-D traces and current source confirmed both concrete gaps:

- Task A: model asked for `ApplicationRuntime::open_backend`; old `search`
  indexed only exact bare `name`, returning `0 candidates` (359 chars), so the
  model spent extra turns on grep/read before retrying bare `open_backend`.
- Task B: native grep answered call sites and parallel reads answered calling
  context; the batch declaration lookup added metadata but did not remove
  grep/read. In the final matched Task B cell the model additionally sent
  `symbols` + `include_source=true`, which is an invalid combination (130-char
  error), then issued three individual `code_outline` calls plus reads.

### 2. WP1 — Qualified-name lookup architecture (implemented)

Canonical query is `WorkspaceIndex::lookup_query` in
`src/application/workspace/index/query.rs`; `WorkspaceIndex::lookup` is
unchanged for existing bare-name callers. `QualifiedLookupResult`,
`QualifiedCandidate`, `QualifiedMatchKind` and `QualifiedSyntaxIssue` are
exported through the application workspace API. Helper `search` now uses
`lookup_query` and returns `qualified` summary counts plus per-candidate
`qualified_match`; extension formatting labels exact/suffix/fallback and gates
one-call `include_source=true` to bare queries or a single exact qualified
candidate. The stale check compares the focus declaration's actual name
(`candidate.name`) rather than the qualified query string.

Supported forms (verified by `qualified_lookup_covers_supported_language_separators`
and Rust/Python adversarial tests):

| Language | Form | Result |
|---|---|---|
| Rust, C++ | `Container::name`, `Outer::Inner::name` (`::`) | exact full chain; suffix explicitly marked |
| Python, JavaScript, TypeScript, Java, C# | `Container.name`, `Outer.Inner.name` (`.`) | exact full chain; suffix explicitly marked |
| C, Go, Vue, Svelte | qualified container lookup unsupported | matching bare names only as `bare_fallback` |

Matching uses existing enclosing declaration-chain facts (`parent_scope_index`
walk, bounded by `max_scope_depth`); it does not resolve imports, modules,
namespaces, aliases, overloads, generics, inheritance or types. Wrong
container, duplicate containers, missing scopes, mixed/empty syntax, depth
truncation, stale/revision integrity and mixed-language duplicate names are
covered. Historical fixture lookup returns one exact candidate:
`src/application/runtime.rs`, function `open_backend`, bytes
`[12051,12949)`, lines `335–361`, source 898 bytes in one context operation;
actual Pi lifecycle smoke called
`code_outline(symbol="ApplicationRuntime::open_backend", include_source=true)`
and received one exact candidate with 1,586-char formatted output.

### 3. WP2 — Occurrence/call-site disposition (deferred, justified)

Actual Task B final matched cells (one run each, same prompt/source):

| Config | Turns | Calls | Tool-result chars | Total tokens | Correct |
|---|---:|---:|---:|---:|---|
| Native N | 3 | 7 | 16,062 | 7,773 | yes |
| M16-D checkpoint D | 4 | 10 | 11,988 | 12,151 | yes |
| M16-E candidate E | 5 | 10 | 20,997 | 20,189 | yes |

Native used three parallel grep calls for call sites plus four reads for
signatures/context. The occurrence alternatives were audited: combined
declaration+textual occurrence duplicates grep; syntax-aware usage/call-site
extraction would need language-specific syntax evidence and still leaves
calling-context reads, and cannot claim semantic references without a
resolver; request-driven CoreTree extraction is disproportionate for this
bounded task and risks a workspace reference index. **Decision: defer
occurrence capability; retain native grep guidance.** No second model-facing
tool or occurrence parameter was added. Residual concrete issue: when the
active tool is present, the model may redundantly invoke batch/symbol lookups
after native greps and pay extra turns; this is an interaction/model-choice
issue, not evidence that occurrence retrieval would reduce work. The batch
invalid-combination error is explicit; future work could make batch reject/
guide earlier or separate declaration-only versus source retrieval, but no
change was made after the frozen suite.

Contract boundary: qualified `exact` is a declaration-chain match; `suffix` is
uncertain; `bare_fallback` is not an exact match; none is a resolved semantic
reference. No call graph, dynamic dispatch, macro expansion, overload binding
or semantic-reference claim is made.

### 4. WP3/WP4 — Adaptive lifecycle before/after (implemented)

Before: M16-D activated `code_outline` for structural prompts and kept it
sticky for the entire session (fixed ~284 tokens/request after activation).
After: one-request grace lease. Structural user run activates same run and
sets lease 1; the next user run stays active for keyword-free follow-ups; a
second consecutive native-only user run deactivates before its model request.
Custom/assistant continuation turns do not consume the lease; session
start/switch/shutdown reset it; policy-added tools are removed, explicit
`--tools code_outline` opt-in is not removed. Resume/reload of a transcript
already recording `code_outline` active cannot be distinguished from explicit
opt-in via Pi's public API, so the extension leaves it active (documented
limitation; no private-state workaround). Code Guard hooks remain registered
independently; native read/grep starts no helper.

Actual pinned Pi 1.10.0 lifecycle smoke
(`.cache/m16e-20261223/lifecycle/summary.json`, final extension hash
`1292aac4...`) with fresh frozen workspace:

| Phase | Model calls | Tools added | Tools removed | Active after | Helper child |
|---|---|---|---|---|---|
| native_grep | grep | grep, read | — | grep, read | none |
| structural | code_outline | code_outline | — | grep, read, code_outline | started |
| followup ("quote its first line") | none | — | — | grep, read, code_outline | alive |
| native_after ("Reply OK") | none | — | code_outline | grep, read | alive until shutdown |
| native_again ("Reply READY") | none | — | — | grep, read | alive until shutdown |

Exit 0; helper process exited and disappeared after shutdown. No extra model
turn was added for activation/deactivation; tool deltas appeared on the same
run. Deterministic extension tests cover native grep false-positive
regression, custom-message lease non-consumption, explicit opt-in preservation,
session reset, stale-edit/feedback hooks and qualified rendering (9/9 pass).

Resource probe (direct helper, frozen fixture):
startup/hello 0.931 ms, register_paths 3.165 ms, qualified search 0.890 ms,
context 2.033 ms, shutdown 0.241 ms; VmRSS/VmHWM 4,924 kB, PSS 3,106 kB,
stable after 1 s idle, clean exit. Helper is started lazily only when a tool
or Code Guard operation needs it and lives until session shutdown/switch; no
idle-eviction policy was added because one bounded child per session measured
stable and cleanup is verified.

### 5. Activation-gate correction disclosure

A first 15-cell matrix used extension hash `5076be93...`. The deterministic
lifecycle smoke exposed a real false positive in the structural gate: the
native grep prompt containing a filename (`runtime.rs`), `line number` and
`find` matched the broad span/qualified-symbol regex and activated the tool on
a native request. The gate was corrected (remove "number(s)" span trigger and
exclude lowercase `file.ext` tokens from qualified-symbol detection), a
regression test was added, and the first matrix was archived under
`.cache/m16e-20261223/trials-superseded-gatebug/` as superseded diagnostic
evidence. The matched matrix was then rerun for the final hash `1292aac4...`
with fresh preflight and the same frozen 15-cell order; no cell within a
matrix was retried to obtain a favorable result. Both matrices are preserved;
all final claims below use the final matrix.

### 6. Final matched prospective matrix (final extension hash `1292aac4...`)

Frozen 15 cells (A–E × N/D/E), fresh native N cells, pinned Pi 1.10.0, model
`openai-codex/gpt-6-luna`, `--thinking medium`; helper hash
`a329a72d...` for D/E; D extension checkpoint hash `a5642bc2...` (commit
`1f14f61`); E extension hash `1292aac4...`. Preflight confirmed N/D/E native
inventory `grep,read` (plus `bash,edit` for D task) and structural activation
adds `code_outline` same run. No invalid runs.

| Task | N tokens (turns/calls/result chars) | D tokens | E tokens | E vs N | Correctness |
|---|---:|---:|---:|---:|---|
| A exact implementation | 16,959 (6/5/18,030) | 13,372 | 11,801 (6/5/5,099) | **−30.4%** | PASS: E exact bytes `[12051,12949)`, lines 335–361, mapping/fallback |
| B multi-symbol/calls | 7,773 (3/7/16,062) | 12,151 | 20,189 (5/10/20,997) | **+159.7%** | PASS facts, but duplicate reads/lookups; see WP2 |
| C structural navigation | 19,761 (6/5/20,328) | 3,710 | 3,718 (2/1/3,496) | **−81.2%** | PASS: impl 58–406, 15 declarations exact |
| D bounded edit | 6,433 (4/3/916) | 6,337 | 6,377 (4/3/916) | **−0.9%** | PASS: independent cargo test exit 0, minimal `input.max(0)` |
| E native grep | 2,187 (2/1/763) | 2,179 | 2,238 (2/1/763) | **+2.3%** | PASS: 9 exact matches |

Native-only D/E had no `code_outline` in system tools and identical model
calls/tool output; E's +51-token difference on one request with identical
content is provider usage noise, not schema overhead. Task A E achieved the
original >=20% total-provider-token reduction gate in this matched cell while
correct; B E regressed substantially and is reported, not hidden by the A/C
aggregate. Pi Lens is not installed in the pinned Pi package inventory
(`pi-lens` absent); standalone `rust-analyzer`/`gopls` binaries exist but no
matched pinned Pi LSP workflow/fixture comparator was available, so the
Pi Lens/memory competition target remains OPEN and no LSP memory claim is
made.

### 7. Gate status and disposition

| Gate | Status | Evidence / residual |
|---|---|---|
| A qualified-name capability | **PASS** | 7-language exact tests; Rust/Python adversarial cases; historical exact+source one-call; ACTUAL Pi 1,586-char exact result |
| B retrieval completeness | **PASS (justified defer)** | Task B native 7,773 vs E 20,189; occurrence alternatives audited and deferred; native grep retained; residual optional duplicate tool use |
| C adaptive lifecycle | **PASS (bounded lease)** | Unit matrix + actual Pi smoke covering native->structural->follow-up->native and cleanup; repeated alternation in unit tests; S5 session-switch/reload/compaction not actual-tested (reset hooks inspected, resume opt-in limitation documented) |
| D correctness/trust | **PASS** | exact ranges/ranges UTF-8; stale/candidate integrity; ambiguity/fallback/unsupported explicit; no semantic reference claims; Code Guard tests |
| E information/interaction economy | **PASS with Task B caveat** | compact outputs, one-call exact qualified source, native-only zero schema; Task B model duplication reported |
| F application competition | **PARTIAL / OPEN** | Task A matched −30.4% >=20% PASS; Task B +159.7% regression; Pi Lens/LSP comparator unavailable OPEN; no general-superiority claim |
| G engineering preservation | **PASS** | tools/check.sh exit 0; full serial application,grammar-dev 358 pass/25 ignored; application-serde 204 pass/2 ignored; no-default check; helper 20/20 + clippy/fmt; extension 9/9; Go oracle 1/1; frozen manifests OK; deslop 0 diagnostics; docs links 121/0 broken; defaults/languages unchanged; no hidden scope deviation; M5 Gate C/F2/F3/M14 deviations preserved |

Final verification: `tools/check.sh` exit 0; full serial `cargo test --features application,grammar-dev -- --test-threads=1` 358 passed/0 failed/25 ignored; `application-serde` 204 passed/0 failed/2 ignored; `cargo check --no-default-features` exit 0; helper 20/20 tests + clippy/fmt exit 0; extension tests 9/9 + Node syntax check; actual Pi lifecycle smoke exit 0; Go oracle 1/1; frozen fixture SHA256SUMS OK; deslop default/grammar-dev 0 diagnostics; docs links 121/0 broken; `git diff --check` clean. Receipts and hashes are in `docs/EVIDENCE.md` and `.cache/m16e-20261223/`.

M16-E is accepted only as a **partial, bounded improvement**: qualified
lookup and lease lifecycle work; occurrence intelligence is deliberately
deferred; M16 remains PARTIAL because Gate F's Pi Lens/comparison remains
OPEN and Task B interaction economy regressed in the matched cell
(+159.7%, retained without hiding).

---

## Owner disposition closeout (finite audit; no new model trials)

Owner accepted the verified qualified-name lookup, adaptive lifecycle and
correctness improvements while retaining **M16-E PARTIAL** and **M16 PARTIAL**.
This closeout only audits and reconciles documentation; implementation code is
unchanged from the verified final candidate.

- **Qualified matching / candidate integrity (VERIFIED):** `lookup_query`
  keeps bare `lookup` unchanged; exact requires the complete recorded enclosing
  chain without depth truncation; suffix is explicitly uncertain; bare fallback
  is never exact; mixed/empty syntax reports a syntax issue; source inclusion
  is gated to bare or single exact candidates; stale checks compare actual
  declaration name and range; no semantic/import/overload/type claim. Tests:
  7-language exact fixtures, Rust/Python adversarial cases, helper protocol,
  extension rendering/source gating; historical fixture exact candidate and
  898-byte source; actual Pi qualified one-call result.
- **Adaptive lease / native preservation / Code Guard (VERIFIED):** tool is
  `defaultActive:false`; structural user run activates same run; one-request
  grace lease retains keyword-free follow-up; second native user run removes
  policy-added tool before the request; custom/assistant continuation does not
  consume lease; session start/switch/shutdown reset flags; explicit user
  opt-in is not removed; native read/grep never starts the helper; Code Guard
  hooks stay independent. Actual Pi smoke confirmed tool deltas and helper
  cleanup; unit tests confirmed explicit opt-in, custom-message, reset and
  stale-edit/feedback behavior.
- **Evidence matrices preserved (VERIFIED):** final 15-cell matrix aggregate
  `8211bbd4...` and superseded gate-bug matrix aggregate `e634637b...` remain
  under `.cache/m16e-20261223/`; final extension hash `1292aac4...`, helper
  hash `a329a72d...`, M16-D checkpoint extension hash `a5642bc2...`.
- **Task B regression:** final matched Task B E 20,189 tokens vs N 7,773
  (+159.7%) is preserved in the results table and Gate F; no aggregate hides
  it; occurrence capability remains deferred with native grep guidance.
- **Pi Lens/LSP:** Pi Lens is absent from the pinned Pi package inventory;
  standalone `rust-analyzer`/`gopls` have no matched pinned Pi workflow
  comparator. No memory-reduction claim; Gate F Pi Lens/memory target remains
  OPEN.
- **Verification requirements status:** `tools/check.sh`, full serial
  application,grammar-dev (358/0/25), application-serde (204/0/2), no-default,
  helper fmt/clippy/tests (20/20), extension tests (9/9), Node syntax check,
  actual Pi lifecycle smoke, Go oracle (1/1), frozen fixture SHA256SUMS,
  deslop default/grammar-dev (0 diagnostics), docs links and `git diff --check`
  all passed on the final code tree (docs-only closeout edits after that run).
  **Not run / not applicable:** pinned TypeScript compiler typecheck (`tsc` is
  not a dependency; Node v26 type-stripping execution/tests used); actual Pi
  S5 session-switch/reload/compaction exercise (hook reset behavior inspected
  and unit-tested for start/shutdown; reload opt-in limitation documented);
  Python/Java/Vue/Svelte independent oracles (no frontend/grammar changes;
  existing oracle evidence preserved); occurrence classification tests
  (capability deferred); Pi Lens/LSP comparative memory/resource test
  (comparator unavailable). These gaps do not change the partial status or
  historical gates.
- **Git disposition:** M16-E implementation is committed and pushed as a
  verified **partial checkpoint** after this audit; no M16-E/M16 completion
  tag; no force push; production defaults, 11-language cap, M5 Gate C/F2/F3
  OPEN and all historical scopes/evidence preserved.
