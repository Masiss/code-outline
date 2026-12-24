# M29 — System-wide Intelligence & Production Evolution Report

Status: **COMPLETED** at implementation checkpoint `9f22257` (pushed to
`origin/main`; baseline `e5d8d14` preserved).
Scope, hypotheses and budget live in [M29-SCOPE.md](M29-SCOPE.md). Raw receipts
are under `.cache/m29/` (ignored, not committed).

## Research findings

1. **The analyzer had rich syntax but almost no semantic facts.** M28 checks
   relied on literal values at declarations/returns and local imported names.
   Missing statement flow, assignment state, heritage/overload metadata and
   return-expression propagation accounted for 13/13 documented limits-probe
   gaps. A sparse semantic side table over existing lossless tokens was the
   smallest shared mechanism that could close most gaps without a compiler or
   full type inference.
2. **The same token-level facts serve 11 languages.** Statement flow,
   assignments, parameter/return classification, container element categories,
   heritage headers and nullable annotations are detectable from existing
   lexical/outline structures. Compact/scale snapshots omit semantics, so the
   50k helper memory envelope is unchanged in logical retained bytes.
3. **Most remaining noise risk is resolution, not syntax.** Real corpus checks
   showed zero new findings after each iteration by requiring unique/complete
   targets, precise heritage metadata, concrete primitive categories and
   conservative guards before emitting semantic diagnostics.
4. **Repair usability was incomplete.** Checks had locations and messages but no
   machine-actionable fix. Adding a bounded `fix {range, replacement}` on
   unambiguous typos makes Pi post-edit feedback directly repairable while
   preserving the compact text format (`=>replacement`).
5. **Frontend gap documentation was stale and some modern syntax was already
   supported.** Generated Python already parsed `match`/`case`, walrus named
   expressions, triple-quoted strings and nested f-string format specs;
   generated JS already parsed optional chaining, nullish coalescing and
   destructuring/defaults. The gap fixture conflated supported match/walrus
   syntax with an invalid standalone walrus statement. True current gaps are
   `except*`/async comprehensions (Python) and tagged templates/labels/JSX/TS
   (JS). Object property alias defaults and rest parameters were genuine JS
   grammar gaps and are now closed through `grammar_codegen`.

## Implemented evolution

### Semantic facts and checks

- Bounded statement-level flow (`MissingReturn`, `UnreachableCode`) for brace
  languages and Python logical lines; conservative handling of loops, breaks,
  switch/match, try/catch and preprocessor directives.
- Assignment facts and `WrongAssignmentType`; flow-sensitive identifier
  argument/literal classification invalidated on unknown reassignment.
- Return-expression facts (identifier/call) with same-file and cross-file
  primitive return propagation and `WrongReturnType` / `MissingReturn` checks.
- Container element categories (`Array<T>`, `T[]`, list/tuple/set wrappers,
  `Vec<T>`, `[]T`, Java/C# boxed primitives) so mismatched array literals are
  detected without claiming generic inference.
- Heritage extraction (`extends`/`implements`, C#/C++ colon, Python bases) and
  overload candidate sets; inherited-member lookup, `WrongArity`,
  `WrongArgumentType`, `MissingInterfaceMember`, `IncompatibleOverride` and
  conservative `MissingMember`.
- Conservative nullable member-access facts (`PossibleNullAccess`) for explicit
  TS/Vue/Svelte union-null and Python `Optional` annotations, skipped under
  guards, optional chaining, concrete initializers or prior assignment.
- Bounded `CheckFix` metadata in application checks, helper protocol, and Pi
  post-edit/context formatting (`=>replacement`) for unambiguous typo repairs.
- Hot-path optimizations: binary-search token/function/return lookups and skip
  return-expression resolution when expected return type is unknown.

### 11-frontend coverage and generated frontends

- Added positive/negative flow, assignment, argument, return, container,
  heritage, overload, nullability and repair tests across all 11 languages
  (JavaScript, TypeScript, Python, Rust, Go, Java, C#, C, C++, Vue, Svelte).
- Generated frontends: added `python_match.py`, `python_modern2.py`,
  `javascript_patterns.js`, `javascript_modern2.js` to lossless full/projection
  and incremental-parity qualification; replaced stale `python_gap.py` content
  with real gaps (`except*`, async comprehension).
- Extended `grammars/js_subset.gr` with object-pattern property alias defaults
  and rest parameters; regenerated `src/engine/grammar/generated_tables.rs`
  with `grammar_codegen` (JS states 503, conflicts 1 unchanged).
- Updated `README.md` capability table to match verified support and gaps.

### Lifecycle / Pi integration

- Application API `CheckFinding.fix`; helper protocol compact output keeps
  `suggestion`/`fix` and exposes fix data for consumers.
- Pi extension renders `=>replacement` in check summaries and tests verify the
  fix can be applied end-to-end to clear a typo.
- Helper tests now cover new flow/heritage/nullability findings in default and
  scale profiles, plus lifecycle repair application.

## Qualification evidence

- `tests/application_semantic_depth.rs`: 10 passed (return propagation across
  typed languages, cross-file contracts, overloads, inheritance/interface/
  overrides/missing member, containers, nullability, conservative clean cases).
- `tests/application_flow_analysis.rs`: 5 passed.
- `tests/application_m29_qualification.rs`: 3 passed — repeated 11-language
  bad→repair→recheck workflows (3 cycles each), 14 independent semantic tasks
  including both cross-file update orders, and the 148-file real-world corpus
  precision gate (zero certain findings; uncertain `MissingModule` <= 76).
- Limits probe: **11/13** M28 gaps now produce findings (remaining: unbound
  identifier and Go interface satisfaction; see limitations).
- Corpus: zero non-`MissingModule` findings; 76 uncertain `MissingModule`
  unchanged across check probe/qualification.
- Generated frontend coverage: 14 passed (`real_world_frontend_coverage`),
  including new Python/JS modern fixtures, projections and incremental edits.
- Helper: 41 protocol + 3 process tests passed; extension: 17 passed.
- Canonical gate: `tools/check.sh` exit 0 (`.cache/m29/qualification/check.log`):
  rustfmt, architecture rules 5, all Clippy feature matrices `-D warnings`,
  default/analysis/application/mixed/serde tests, grammar-dev qualification
  7 passed in 280.70 s, package hygiene. Full grammar-dev suite (`cargo test --features grammar-dev --
  --test-threads=1`) exit 0: 347 passed, 0 failed, 25 ignored
  (`.cache/m29/qualification/grammar-dev-full.log`); no-default check exit 0.

## Performance and memory

Host state: before measurements load average 4.20/4.40/4.12 with two `cc1plus`
at ~100% CPU; after load 8.42/5.57/4.55 with two `cc1plus` ~100% and shared
`zg` ~106%; measurements are single paired runs and noisy.

- 148-file corpus checks (two paired old/new runs): 111.874→116.090 ms (+3.8%)
  and 116.353→126.345 ms (+8.6%); synthetic 37,615-byte file checks
  0.725→0.743 ms (+2.5%) and 0.774→0.807 ms (+4.3%). Full-snapshot HWM roughly
  18.9→20.1 MiB (+~6%) due to added semantic facts; flag likely within host
  noise, small bounded regression, not a demonstrated speedup.
- Helper scale memory ceilings preserved: 10k HWM 31,436→31,716 KiB (+0.9%),
  50k HWM 141,404→141,624 KiB (+0.16%, 138.3 MiB <= 160 MiB); retained logical
  bytes unchanged (10k 31,799,968; 50k 164,875,148; zero rejected).
- Scale helper elapsed time was measured once under higher host load
  (5.99 s/10k, 44.9 s/50k vs M28 5.38 s/25.6 s); no throughput claim is made.

## Known limitations / next frontier

- **Unbound identifier** remains intentionally unchecked: conservative
  correctness requires builtin/global/module/star-import knowledge; a local
  typo check already exists and a naive rule would create false positives.
- **Go interface satisfaction** remains open for implicit satisfaction: the
  limits fixture has no value assigned/passed to an interface, so flagging
  struct/interface pairs without a usage site would be unsound. Future work
  should check explicit interface assignments/parameters only.
- No general CFG path-sensitive narrowing, full generics/type inference,
  variance/override type-system, macro preprocessing or cross-module symbol
  resolution; facts remain conservative bounded observations.
- Check-time corpus latency is bounded but ~4–9% slower in noisy paired runs
  with full snapshots; compact helper memory is essentially unchanged.
- Generated frontend gaps remain: tagged templates/labels/JSX/TS (JS),
  `except*`/async comprehensions/PEP 695 type parameters (Python), and full
  Go expression/type/generic grammar.

## Closure record

Implementation objectives 1–6 are met within the documented conservative
boundaries. Historical M5/M16/M17–M22/M27/M28 unresolved gates and limits are
unchanged. This report and [M29-SCOPE.md](M29-SCOPE.md) close M29 at the
verified checkpoint once committed and pushed.
