# M16-D — Adaptive Tool Activation & Transparent Intelligence

## Scope freeze (written before candidate trials)

Repository: `Masiss/code-outline`. This work package investigates adaptive
activation of structural lookup so native workflows pay no fixed schema or
prompt overhead when structural lookup is not useful, while structural tasks
receive exact evidence without an extra discovery turn. Code Guard hooks stay
always active behind native edit/write workflows. No new engine operations,
no tools beyond the M16-C unified `code_outline`, no new milestone.

### Baseline and frozen comparison

- Native baseline (`A`): the valid M16-C cells in
  `.cache/m16c-20261223/trials/<task>/A/` (same pinned Pi 1.10.0, model
  `openai-codex/gpt-6-luna`, `--thinking medium`, prompts, workspaces, and
  one trial per cell). No fresh native baseline runs and no retries.
- Candidate (`C`): the same five tasks, prompts, workspaces, and model, with
  the adaptive extension in `integrations/pi/extension.ts` and the M16-C
  helper. Frozen candidate order: A, B, C, D, E. Candidate tool selection is
  supplied as modifiers (`+grep,+read,-codemode`, plus `+bash,+edit` for D) so
  Pi registers `code_outline` as inactive but dynamically activatable; native
  active tools are exactly `grep,read` (plus `bash,edit` for D).
- One candidate run per task (5 runs). A failed or unfavorable run is
  reported, not retried. Deterministic probes are diagnostics, not comparative
  cells.

### Architecture under test

1. `code_outline` is registered with `defaultActive: false`.
2. An extension `before_agent_start` handler evaluates a transparent,
   deterministic structural-intent gate on the current user prompt:
   - structural nouns (declaration/symbol/signature/outline/AST/enclosing
     scope/scope path), or
   - a span request (byte/line/source range, span, offset, numbers, start/end
     line/byte) combined with a location verb, code entity, or qualified
     symbol, or
   - a qualified symbol plus navigation verb and structural term, or
   - a location/navigation verb plus code entity and structural term.
3. On a match, the handler appends `code_outline` to the active tools for that
   same run; activation is sticky within the session for follow-up turns and
   resets on session start/switch/shutdown. Native tools are never removed.
   On no match the active tool set is unchanged; native read/grep/compiler
   workflows remain the fallback and `code_outline` adds zero schema/prompt
   overhead.
4. Explicit `--tools code_outline` / settings opt-in still activates the tool
   from the start; Code Guard (`tool_call` and `tool_result` hooks) is
   registered independently of tool activation and remains active.

### Hypotheses and pass conditions

- H1: on native-appropriate tasks (D, E), the candidate active tool set and
  model-visible results match native baseline; tool/schema overhead is zero
  and correctness is preserved (D independent `cargo test` passes; E exact
  matches).
- H2: on structural tasks (A, B, C), the gate activates `code_outline` in the
  same run without an extra discovery turn; Task A retains the M16-C
  correctness and token reduction (>=20% total provider tokens vs native A),
  and B/C do not regress in correctness or total provider tokens by more than
  the noise of one cell. Tool adoption in B remains a model choice.
- H3: Code Guard stale-edit blocking and actionable post-edit feedback remain
  active when `code_outline` is inactive (covered by deterministic tests and a
  real Pi smoke probe).
- H4: no hard-coded task prompts or benchmark-only keywords are used; the
  gate is generic, documented, and unit-tested on positive and negative
  out-of-suite prompts.

### Known limits

Single cell per task; no statistical claim. Baseline A cells were collected
in the preceding valid M16-C run rather than interleaved; environment and model
provenance are recorded from both runs. A false negative in the gate leaves
native tools available (correctness fallback, missed optimization). A false
positive spends the same fixed ~284 tokens/request as M16-C for that session.

---

## Results (frozen 5-cell adaptive candidate suite; no retries)

Candidate hash: `integrations/pi/extension.ts` sha256
`a5642bc2a6e9454b9ae67fb3fc3631cc41b026112684b9ba4f25024e7f542bbd`;
helper binary sha256 `4cc4df2d...` (unchanged M16-B/C source). Pi 1.10.0,
model `openai-codex/gpt-6-luna`, `--thinking medium`. Raw receipts:
`.cache/m16d-20261223/trials/`; frozen hashes:
`.cache/m16d-20261223/frozen-hashes.txt`. Baseline native cells remain
`.cache/m16c-20261223/trials/<task>/A/` (same pinned prompts/workspaces).

| Task | Candidate tools added | C turns / calls / result chars / total tokens | Native A turns / calls / result chars / total tokens | Token delta | Correctness |
|---|---|---:|---:|---:|---|
| A exact implementation | grep, read, code_outline | 7 / 6 / 9,618 / 16,256 | 6 / 5 / 18,102 / 17,219 | **-5.6%** | PASS: `[12051,12949)`, lines 335–361, mapping/fallback correct |
| B multi-symbol | grep, read, code_outline | 4 / 6 / 15,702 / 13,093 | 3 / 7 / 14,953 / 7,463 | **+75.4%** | PASS: definitions/calls reported; tool used once for batch metadata |
| C structural navigation | grep, read, code_outline | 2 / 1 / 3,496 / 3,716 | 5 / 4 / 16,699 / 15,419 | **-75.9%** | PASS: 15 declarations and impl 58–406 exact |
| D bounded edit | grep, read, bash, edit (no code_outline) | 4 / 3 / 916 / 6,344 | 4 / 3 / 916 / 6,344 | **0.0%** | PASS: independent `cargo test` exit 0, minimal `input.max(0)` |
| E native grep | grep, read (no code_outline) | 2 / 1 / 763 / 2,197 | 2 / 1 / 763 / 2,187 | **+0.5%** | PASS: 9 exact matches |

### Findings by hypothesis

- **H1 PASS (zero unnecessary schema overhead on native tasks).** In D and E
  the first system message contains no `code_outline` tool, model calls and
  tool results are identical to native, and D's total is exactly equal; E's
  +10 tokens (0.5%) is provider usage noise on a single request with identical
  input/tool-result content. The ~284 tokens/request M16-C fixed schema cost
  is absent.
- **H2 FAIL on the predeclared token conditions, despite correct answers.**
  The gate activated `code_outline` in the same run for A/B/C (system events
  show one system message with `grep,read[,code_outline]`; no discovery turn).
  C retained strong economy (-75.9%). A produced the correct exact answer but
  only -5.6% total tokens (predeclared >=20% not met): the model first passed
  `ApplicationRuntime::open_backend`, which returned `0 candidate(s)` (359
  chars) because lookup is exact-name-only; it then spent two extra turns on
  grep/read/context before retrying the bare name `open_backend`. M16-C's
  -30.3% A cell took the bare-name path directly. B used the active batch
  lookup once (839 chars) but also needed grep/reads for call sites, and its
  model orchestration serialized the first two turns; total tokens rose 75.4%
  in this cell even with fewer calls. This confirms tool availability/adoption
  does not by itself guarantee lower cumulative prompt cost.
- **H3 PASS.** Deterministic extension tests cover stale-edit blocking and
  actionable feedback; existing hook tests and the M16-C real Pi smoke remain
  valid because Code Guard registration is independent of tool activation.
  The probe also verified same-run dynamic activation via Pi
  `before_agent_start` (`toolsAdded=[grep,read,code_outline]`).
- **H4 PASS for the gate's deterministic unit matrix** (5 structural positive
  prompts, 5 native negative prompts; no task prompt/name hardcoding beyond
  generic structural vocabulary). This is not a broad intent-classifier
  validation.

### Disposition

M16-D is **PARTIAL**; M16 remains **PARTIAL**. H1 (zero overhead when inactive)
and same-run activation are demonstrated; H2's token gates were not met in the
single frozen cells. Two verified interface/orchestration gaps remain for a
future bounded work package (not implemented or retried here): exact-name
`symbol` lookup rejects qualified names such as `Type::method` without a
bare-name fallback hint, and a used batch lookup can still add a turn/context
layer when call-site grep/read remains necessary. Final verification: `tools/check.sh` exit 0 (log sha256 `2a8eb3b2d3b1f8a9936517f8ebc4e7bcc9ba568a7fd02c43b8e44d97e6a27095`), extension tests 8/8, helper tests 19/19, documentation links 118/0 broken. No commit, tag, or milestone
completion is claimed. M16-D was subsequently committed and pushed as the
verified partial checkpoint `1f14f61`; no M16-D completion tag was created.
