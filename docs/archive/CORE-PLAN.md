# CORE-PLAN — Phase 12 Core Engine Implementation Plan

Status: proposed plan for owner review (design checkpoint). **No implementation starts before
approval of this checkpoint/plan.** No merge/push/publish in Phase 12 design work.
Read with `CORE-DESIGN.md`, `CORE-CONTRACTS.md`, `CORE-QUALIFICATION.md`, `CORE-REVIEW-20261216.md`.
Decisions lacking evidence are explicitly assigned to prototypes/gates below; passing a
prototype is required before freezing that decision, and failure triggers the stated revision.

## 1. Strategy

- Foundation first, proof before commitment: restore a reproducible baseline (Gate 0), isolate/
  preserve compatibility routes (Gate 1), compare recognition architectures on realistic
  workloads (Gate 2), then build opt-in syntax/incremental/recovery on shared backend-neutral
  contracts. Migrate existing routes/languages only after exact parity/oracle/robustness/memory/
  performance gates.
- Share what must be consistent across independent agents: checked source/revision/edit/range
  model, lexical state/checkpoints/trivia/diagnostics protocol, manifest/schema/projection cut/
  recovery/reparse policies, transactional syntax events/tree/query contracts, parse-session
  budgets/statuses, deterministic local-artifact generation + aggregate registry integration,
  conformance harness. Do not mandate same parser backend, universal lexer, token buffer, CST
  allocation, or whole-source hash for every route.
- Preserve specialized streaming outline as first-class. Generated LR-family is preferred
  initial hypothesis for full syntax subject to genuine Gate 2 comparison; procedural event
  backends remain supported/comparator/fallback where metrics/context demand; backend selection
  reversible. Compiled outline projection is E3 experiment with cut contracts; failure retains
  specialized outline permanently.
- No big-bang migration; feature flags + compatibility adapters + frozen oracles; legacy parsers
  remain oracles until replacement gates pass. No claim of complete syntax/semantics beyond
  qualified scope; explicit partial/unsupported/opaque statuses.

## 2. Milestones (recovery fundamentals before incremental; two-language work begins early)

### P0 — Gate 0: freeze contracts and restore replayable baseline
Tasks:
- Freeze `v0.1.0` (`7001599`) baseline; audit real public feature/package surfaces (`outline=[]`
  currently no-op; `--no-default-features`; analysis features; package include list vs generated
  artifacts; deps). Correct stale docs/claims without behavior changes.
- Reconstruct exact corpus revisions/selections: 13-corpus outline workload + five Phase 9 JS/TS
  selections incl. 1,833-file heldout; selection manifests/content digests/exclusions/toolchain/
  oracle versions; add fresh independent holdout unknown to grammar implementers.
- Commit small in-repo dev harnesses/recipes (no default runtime deps): outline/facts comparison,
  invariant/fuzz runner, host-state capture, benchmark schema; external corpus acquisition with
  verified provenance/no private paths; unconfigured corpus tests report skipped, never pass.
- Freeze expected outline/fact outputs or per-file deterministic digests with replayable
  mismatch diagnostics; expected lexical differences versioned allowlist with rationale/scope.
- Controlled baseline re-measurement (Q7 protocol) for outline/facts; predeclare thresholds/
  decision rules; record host/toolchain/raw receipts. Establish bytes/second canonical units.
- Audit known hazards from review/audit (span/source duplication/guarantees, `Cursor::peek`
  clamp, partial step counter/scanner recursion/quadratic scans, CRLF/U+2028/U+2029/quoted-is-
  closed/token adjacency, `source_identity` full hash default, `SelectiveIr` non-selectivity,
  halted parse status, env-gated test, `skip_balanced` experimental status) -> fix/grandfather/
  test contract.
Exit: clean checkout + documented acquisition reproduces paired baseline; skips reported;
source offset edits don't change behavior; receipts accessible.

### P1 — Gate 1 compatibility isolation + backend-neutral core contracts
- Keep legacy `parse_outline`/`analysis`/`unified` operational independent of new runtime;
  audit actual feature compilation/public exports/deps/package contents (default deps unchanged;
  serde only analysis; new features real gates); no mandatory tree/token vector/hash in outline;
  exact legacy outputs/deps.
- Define new versioned APIs separately: statuses (`Complete/Recovered/Partial(reason)/Cancelled/
  Unsupported/ResourceExceeded`), capabilities/limitations, opaque descriptors, revision-relative
  IDs, budgets; compatibility adapters preserve legacy types/results; no lossy retrofit.
- Prototype shared checked source/session/budget contracts behind experimental features/tests:
  borrowed batch `&str` vs immutable editing snapshot interface (no rope/hash hot path); checked
  coordinate conversions/wrappers; validated edits/mapping/included-range explicit yield contract
  (physical source vs concatenated ranges vs virtual doc gaps)/embedded mapping; parse-session
  resource accounting covering all loops/scanners/allocs/zero-width guards; complete restartable
  lexical state/parser goals/checkpoint protocol/examined extent/external scanner prototype.
- Begin second-language adapter feasibility/declaration now (e.g. Python layout state or Rust
  block/token-tree/attributes) to stress source/lexical/session contracts before API freeze.
Exit: Gate 1 legacy exactness/feature/deps audit; shared source/session/scanner/budget contracts
compile/tests pass; no default behavior/dependency change.

### P2 — E1 recognition backend comparison (Gate 2) + second-language design
- Pick nontrivial real-language subset with declarations, precedence expressions, malformed input,
  contextual tokenization; include JS/TS ambiguity and second deliberately different language
  (Python indentation or Rust token-tree/attributes). Begin second-language schema/adapter during
  spike.
- Compare: (a) procedural event/recursive-descent/Pratt with shared syntax events; (b) canonical
  declarative grammar + generated LR-family tables + bounded GLR, validated for undeclared/
  obsolete conflicts, nullable/left recursion, lexical overlap resolution, reachability/
  exercised productions, token/scanner coverage, projection cut dependencies; table algorithm
  options (LR(1) vs compression/IELR/LALR trade-offs without weakening conflict detection; test
  pathological LR(1)-not-LALR grammars, delayed conflicts, nullable rules, contextual keywords,
  error actions/recovery); (c) at least two tree storage strategies (straightforward immutable
  green nodes vs packed/chunked arena) incl. traversal/destruction/edit retention/deep nesting;
  (d) direct fact emission vs syntax lowering; (e) token delivery bounded streaming vs lazy
  paged with marks/rollback vs buffered; (f) lexical decision comparison at shared boundaries
  between Full/projected plans; (g) projection cut contract feasibility (Recognize/Summarize/
  DescendSelective/SkipCertified/Defer/Unsupported) for observed counterexamples (JS doc ownership
  via comments, initializer classification, Rust/C# nested body items, Go receiver linking,
  component rebase), with per-cut summary/context/boundary/exit/failure metadata.
- Measure CPU/memory/alloc/node density/edit retention, grammar effort/conflict burden/generated
  table+compile size/startup, error/recovery quality, selective recognition work/instrumentation,
  incremental complexity, drift/maintenance risk; include speculatively closed events/IDs and
  deferred semantic outputs, unresolved GLR branch lifetime/retained bytes/graph stack.
- Gate 2 decision record: choose preferred recognition backend/hypothesis per context, confirm
  tree/token strategy direction and projection cut feasibility; record failures that would
  reject generated/procedural/projection; identify new unresolved choices. If generated fails
  bounds/quality gates, procedural remains supported; if generic projection fails, cuts need
  refinement or specialized outline remains.
Exit: evidence-backed Gate 2 decision; no broad syntax implementation before this.

### P3 — E2 lossless syntax/tree/cursor/query + bounded recovery fundamentals
- Implement selected backend shared contracts: transactional syntax events (rollback/commit;
  no speculative leaks to declarations/bindings/scopes/CFG/IDs/diagnostics), persistent source-
  backed green tree + red cursors/generated typed accessors/query view, lossless/included-range
  yield contract, explicit opaque descriptors, status/metadata vocabulary.
- Implement deterministic bounded language-aware recovery and parse-session accounting/caps:
  missing/error/opaque representation; progress/zero-width guard; recovery sets/sync metadata;
  insertion/deletion/sync policy; explicit recursion/scanner/heap/traversal/destruction limits;
  complete/recovered/partial/cancelled/resource-exceeded behavior (no unconditional complete tree
  under arbitrary limits); GLR cap resolution/ambiguity status/deferred output bounds.
- Qualify Q1/Q3/Q5/Q6/Q8: grammar/schema validation+freshness; lossless yield/width/field/
  traversal/query laws; independent reference/compiler syntax comparison where possible with
  unsupported/opaque declarations; recovery quality metrics (unaffected declaration recall,
  clean-subtree preservation, skipped bytes/tokens, error distance, sync time/tokens, spurious
  diagnostics, incorrect missing insertions, status honesty, recovery work/peak memory);
  adversarial complexity/fuzz/budgets; package provenance/artifact include.
- Test tree storage E2 alternatives incl. long-history retention/reclamation/compaction/live-to-
  physical ratio and invalid edited-tree intermediate privacy.
Exit: Q1/Q3/Q5/Q6/Q8 gates on prototype fixtures/oracles; recovery metrics useful/legacy outline
parity when applicable; memory/layout direction evidence; no partial syntax labeled Complete.

### P4 — E3 compiled outline projection/cut experiment (critical migration gate, not foundation kill switch)
- On JS/TS subset/fixtures, design projection cuts for declaration-level outline against legacy
  contract: per-cut entry lexical/parser context, nested-output possibilities, classification/
  summary values (e.g. JS initializer Function vs Value), doc/trivia ownership effects (comments),
  expected boundary, exit state, dependencies on following tokens, failure modes, ledger/budget.
  No generic body/initializer skipping; nested declarations in bodies (if legacy outline emits
  them) require DescendSelective/recognizer, not opaque skip.
- Compare projected outline vs legacy streaming route: exact legacy `ParseResult` parity all
  fields/docs/scopes/ranges/diagnostics; per-cut differential (replace cut with full production
  and verify declared summary/continuation); suffix equivalence (following declarations after
  skipped regions); malformed differential at boundaries (truncate/mutate strings/comments/
  delimiters/JSX/templates/ASI trivia); speculation rollback (no leaked declarations/docs/IDs/
  scopes/diagnostics); allocation attribution (returned output vs scratch/branch/rollback);
  bounded lookahead live tokens/extent/checkpoints; scaling fixed-output inputs with larger
  irrelevant bodies (aux memory not proportional to skipped body unless justified); build
  footprint/deps/table bytes; lexical decision parity at shared boundaries; legacy-oracle vs
  syntax-oracle separation.
- Failure: revise cut mechanism; if cannot meet exact parity + controlled throughput/RSS +
  zero-CST/token-vector gate, retain specialized outline permanently as supported strategy and
  record evidence. Do not silently weaken legacy contract or block rest of syntax foundation.
Exit: explicit E3 decision; either qualified cut projection or permanent specialized outline.

### P5 — E4 incremental validated regional reparsing
- After lossless tree/recovery/scanner checkpoints stable: implement edit mapping/lexical damage
  interval expansion (adjacency, line-break/ASI, previous-token continuation, scanner/regex/JSX/
  template/indentation/preprocessor/embedded boundary; edits outside included ranges invalidate
  embedded parse), trusted complete checkpoints, relex-to-convergence, language-approved/certified
  smallest reparse units, path-copy reuse only with full reuse descriptor (grammar/dialect/
  policy version; old/new intervals; full entry parser continuation not top state; lexer mode+
  scanner state; included-range/embedding context; examined input/lookahead/lookbehind deps;
  exit state/accepted nonterminal; boundary fragility; error/ambiguity/recovery flags),
  widen-or-full fallback (smaller range only if independently certified), diagnostic/derived
  invalidation, old tree immutable/single-writer/no hidden caches.
- Qualify Q4/Q6/Q7: differential incremental-vs-fresh after every edit across full edit matrix
  (incl. token merge/split, boundary/checkpoint edits, malformed/valid, embedded ranges),
  0 unexplained mismatches; forced non-comparable state disables reuse; long-history memory
  traces (7 trace classes incl. 10k undo/redo, deleting most doc retaining one old subtree,
  releasing old snapshots/handles; live/physical/dead bytes convergence toward bound; reclamation/
  compaction). Performance separate: bytes relexed/reparsed, genuine reuse, allocations,
  fallback causes/rates, end-to-end edit latency incl. snapshot creation; whole-file reparse
  cannot pass performance gate. First promise syntax equivalence only; semantic/CFG/binding
  incremental correctness deferred; whole-file semantic recomputation initially.
Exit: Q4 equivalence/long-history/bounds + controlled incremental performance decision.

### P6 — E5 facts selectivity + E6 frontend platform/two real pilots
Facts/selective (E5):
- Distinguish included ranges, recognition selectivity, materialization selectivity, query
  selection; instrument counters/paired scaling to prove recognition work skipped, not just
  allocations; keep existing Direct facts default until exact parity/oracle/perf/memory gates;
  tree-free direct event extraction or measured lowering; no profile claims without CPU evidence.
- Facts semantic gates beyond structural keys: all profiles (not only Full), representation/
  ordering/IDs/spans/source identity/diagnostics, cross-profile identity joins, independent
  binding-resolution oracle on qualified subset, CFG reachability/edges vs normalized expected
  graphs incl. exceptions, declaration hoisting/shadowing/closures/destructuring/type-value
  namespaces/forward refs, speculation leak checks (no advanced IDs/events), source revision/
  stale handles, semantic invalidation when reused syntax follows surrounding binding changes.
- Decision to switch facts route only after S1/S5/S9 (qualification Q2/Q7/Q13) gates and declared
  non-claims updated.
Frontend platform/onboarding (E6):
- Manifest+schema+cut+recovery/reparse+scanner-state+provenance declaration; language-local
  stable IDs; deterministic local generated artifacts with provenance digests; integration step
  generates aggregate registry; CI verifies local/aggregate freshness; schema evolution versioned
  migrations; package include/deps/feature audit incl. no-default-features.
- Authoring guide/template/toy onboarding + two real independent frontend pilots (JS/TS +
  Python or Rust) implement contracts without editing core/each other; verify capability/
  unsupported/opaque declarations, schema vs recognition drift tests (shared production ownership/
  differential fixtures or generated recognition), scanner state/reparse policy/oracle adapter,
  feature combinations, parallel package edit/merge workflow.
- Validate reachability/field cardinalities/token/scanner coverage/obsolete conflicts/unexercised
  productions/unmet cut dependencies/handwritten hook coverage/normalized CST schema.
Exit: S10 two real pilots+toy+parallel package edits zero core behavior edits; S1/S5/S9
facts decision; no public plugin ABI before internal provider interface versioning.

### P7 — Limited opt-in foundation release/core integration
- Integrate Gate-1/2/3/4-validated contracts/modules behind real features; preserve default
  outline/facts behavior/deps/package; add in-repo S1–S10/Q11 harness commands; CI-equivalent offline
  fmt/clippy/feature matrix/package/deps checks; rollback flags.
- Expose opt-in syntax/query/recovery/incremental for one qualified pilot language + one
  contrasting language adapter; document capabilities/unsupported/opaque/partial statuses;
  existing public APIs unchanged; no release/tag/publish without explicit owner authorization.
Exit: all applicable Q gates, no default behavior/deps change, explicit limitations/non-claims.

### P8 — Production migrations, language waves, cleanup (separate evidence decisions)
- Separate migration decisions for syntax, outline, facts routes and each language; exact legacy
  parity + oracles + scorecards; legacy parser retained as oracle; switch only after gates;
  JS/TS first if elected, then parallel language packages (oracle/context order decided).
- Removal of legacy duplicates only after frozen oracle replacement/parity gates and no
  references; update README/PILOT/HANDOFF/architecture docs with verified claims/non-claims;
  final S1–S10/Q11 qualification with host state/caveats/receipts; no blanket Tree-sitter claim
  without per-workload comparison receipts or explicit unverified label.
- Merge/push/publish/tag require explicit authorization outside this design phase.

## 3. Experiments/decisions table

| ID | Decision lacking evidence | Prototype / evidence | Pass/adapt/reject rule |
| --- | --- | --- | --- |
| P0/Q7 | Reproducible baseline/thresholds/units | Reconstructed selections/digests + controlled paired measurement (bytes/s canonical) | Clean-checkout reproduction; skips reported; thresholds approved |
| G1 | Real feature/package/API boundaries | Audit feature matrix/deps/package include/provenance | Default deps unchanged; features real; legacy outputs exact; package includes generated artifacts |
| E1/G2 | Recognition backend procedural vs generated LR-family; schema/file format; table algorithm/compression/GLR | Realistic nontrivial JS/TS subset + second language; pathological LR(1)/delayed conflicts/nullable/contextual/error actions; CPU/memory/grammar effort/conflict/table+compile/recovery/selective/incremental complexity; unresolved branch/deferred output lifetime | Backend chosen on failures as well as throughput; generated must meet table/compile/recovery/quality gates; procedural remains supported/fallback; backend reversible |
| E2/G2 | Tree storage immutable vs packed chunks; token delivery streaming/paged/buffered; cursor/reclamation | Same workload; traversal/destruction/edit retention/deep nesting; 7 long-history traces; physical-to-live ratio; invalid edited-tree privacy | Missing laws/worse measured bound rejected; layout not frozen before evidence; reclamation required |
| E3 | Compiled outline projection cuts | JS/TS cut contracts; per-cut/suffix/malformed/speculation-rollback/allocation-attribution/bounded-lookahead/scaling/build-footprint/lexical-boundary tests; exact legacy ParseResult + controlled throughput/RSS/CST-absence | Pass exact + perf/zero-CST gate or retain specialized outline permanently; no generic body/initializer cuts |
| E4 | Incremental checkpoints/damage interval/units/reuse descriptor | Differential fuzz/long traces/non-comparable state tests/edit scorecards incl. snapshot creation/fallback/retained generations | 0 unexplained mismatches; measurable localized speedup; widen-or-full fallback; syntax-only first |
| E5 | Recovery costs/recovery sets/quality | Expected-recovery fixtures + metrics set + fuzz + budgets/statuses | Lossless coverage for Complete/Recovered; honest Partial/Cancelled/ResourceExceeded; recovery quality/legacy parity |
| E6 | Manifest/schema/generation/registry/two pilots/package | Two real language pilots + toy + parallel package edits + schema drift validations + feature/deps/package audit | Zero core edits; local provenance/freshness; deterministic aggregate integration; clean matrix |
| E7/F | Facts selectivity/semantic gates | Counter instrumentation/paired scaling; all profiles/joins/binding/CFG/oracles/speculation/revision staleness/semantic invalidation | Existing Direct default until Q2/Q7/Q13 + semantic gates; no false CPU-skipping claim |
| P7 | Module/workspace crate/feature names | Compile/package/binary/deps/API evidence | Preserve crate identity + lean default; chosen documented |

Additional unsettled decisions not frozen prematurely: exact grammar schema/file format;
LR(1)/IELR/LALR/table compression choice; exact persistent tree/field encoding; incremental
details beyond contracts; recovery cost weights/sync metadata syntax; query pattern surface;
new API names/feature layout; tree serialization in V1; language wave order; Tree-sitter
comparison scope; number/format of parallel generated table backends. Each requires referenced
prototype/measurement before final decision.

## 4. Ownership/collaboration

- **Core owners**: source/lexer protocol/event/planner/tree/query/reclamation/incremental/
  recovery/budgets/conformance/registry integration generator; full core gates/receipts.
- **Language owners (parallel independent agents)**: own `languages/<id>/` package (manifest+
  provenance, scanner, recognition grammar/module, schema/accessors/projection cuts, recovery/
  reparse policy, fixtures/oracles, limitations, generated artifacts). No core/sibling edits;
  raise core needs with evidence; shared merge conflicts only via generated aggregate integrated
  deterministically.
- **Integration coordinator**: verifies per-cut/parity/oracle receipts, feature/package/deps
  audit, schema/recognition drift, deterministic registry freshness, merge order; no push/merge/
  publish without authorization.
- Documentation/authoring guides: schema/grammar/procedural productions/cut contracts, scanner
  state/checkpoints, recovery/reparse rules, fixtures/oracles/benchmarks, status/capability
  vocabulary.

## 5. First core milestone scope (explicit)

Included (after design approval):
- P0 Gate 0 reproducible baseline/harness/corpus selections/digests/independent holdout;
  Gate 1 compatibility isolation/real feature/package/deps audit.
- Backend-neutral core contracts: checked source/revision/edit/included-range yield/embedding;
  versioned status/capability/diagnostic/resource/session/cursor/scanner-state/checkpoint
  contracts; deterministic generation/conformance/registry infrastructure.
- E1 Gate 2 recognition spike (procedural vs generated LR-family on realistic JS/TS subset +
  second language; tree/token/facts comparison; projection cut feasibility and contract
  refinement) with predeclared reject/adapt criteria.
- E2 opt-in lossless syntax tree/cursor/query + bounded recovery/progress/status prototype for
  one realistic language subset passing Q1/Q3/Q5/Q6/Q8; E3 outline cut experiment (critical
  migration decision, not foundation kill switch); E4 incremental validated regional reparse
  prototype passing Q4 equivalence/bounds + measured performance direction.
- Two-language adapter design/feasibility (starts E1) and path to two real pilots; package
  provenance/local generation workflow prototype.

Excluded/deferred until evidence/approval:
- Replacing production `parse_outline`/facts routes or all 11 dispatch/languages; removing legacy
  parsers; complete TS/TSX/C++ coverage claims; general query language beyond minimal traversal/
  fields; incremental binding/CFG/cross-file semantic analysis; universal automatic fact
  semantics generation; public plugin ABI; simultaneous optimization of multiple generators/table
  formats; release/tag/publish/merge; blanket competitive claims without per-workload receipts.

## 6. Dependency order/exit

```
P0 Gate0 baseline/harness/audit + second-language feasibility begins
  -> P1 Gate1 compatibility + backend-neutral source/session/scanner/budget contracts
  -> P2 E1/G2 recognition backend spike (procedural vs generated; second-language adapter)
  -> P3 E2 lossless tree/cursors/query + bounded recovery/status/accounting
  -> P4 E3 outline projection cut experiment (critical migration gate)
  -> P5 E4 incremental validated regional reparse (after E2/recovery)
  -> P6 E5 facts selectivity/semantic gates + E6 platform/two real pilots/onboarding
  -> P7 limited opt-in foundation/core integration behind features
  -> P8 production migrations/language waves/cleanup (separate evidence decisions)
```
E1/E2 share contracts; E3 may run once E2 stable; E4 depends on E2/recovery/checkpoints; E5/E6
may overlap after E1/E2. Gate failures trigger explicit design review/owner decision, not
reinterpretation. Program exit criteria: scorecards S1–S10 and Q11 criteria implemented with receipts; qualified language
migrations exact parity/oracle/perf/memory; two-pilot onboarding; default outline/facts/deps
unchanged; limitations/non-claims recorded; owner authorization for merge/push/publish outside
this phase.
