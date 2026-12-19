# CORE-QUALIFICATION — Phase 12 Core Engine Qualification & Verification Plan

Status: design checkpoint. Defines how design/contracts/experiments are qualified before and
during implementation. No capability/performance/compatibility claim is accepted without
reproducible evidence. Related: `CORE-DESIGN.md`, `CORE-CONTRACTS.md`, `CORE-PLAN.md`,
`CORE-REVIEW-20261216.md`, `CORE-INDEPENDENT-REVIEW-20261216.md`.

## 1. Principles and scorecards

- Evidence over assertion; state exact scope/non-claims/skips. Structural syntax oracle agreement
  does not prove binding resolution, CFG correctness, semantic/type correctness, or full language
  coverage.
- Differential + intrinsic laws: compare legacy contracts/oracles and verify lossless, span,
  determinism, progress, budget, status, incremental-equivalence, reclamation laws.
- Separate comparable scorecards (each records workload, input provenance, oracle version,
  expected output, permitted differences, thresholds, resource measurement method, failure
  decision trigger):
  S1 Legacy exact contract compatibility (outline/facts/unified).
  S2 Independent language recognition accuracy (compiler/reference parser/oracle).
  S3 Grammar generation/conflict/table correctness + compile/package footprint.
  S4 Projection-cut and suffix/malformed/rollback equivalence (if projection route used).
  S5 Recognition selectivity vs materialization vs retention (instrumented work counters).
  S6 Recovery usefulness/damage containment/status honesty.
  S7 Incremental freshness equivalence, fallback effectiveness, edit latency/reuse.
  S8 Persistent memory retention/reclamation/live-to-physical after long edit histories.
  S9 Semantic/CFG/binding correctness beyond structural-key parity (qualified scope only).
  S10 Package reproducibility, feature isolation, deterministic registry, two real pilot
      onboarding, parallel-agent workflow.
- Competition with Tree-sitter is defined per workload/scorecard (full syntax, malformed
  recovery, incremental edits, queries, compile/package/agent grammar effort); never one blanket
  metric. External Tree-sitter comparison optional decision-support, not dependency/oracle.
- Reproducible baseline/gates; no private developer paths; unconfigured corpus tests report
  skipped (never passed); independent closed holdout unknown to frontend implementers.
- No flexible success reinterpretation: prototypes have predeclared pass/adapt/reject criteria;
  failure evidence triggers design revision/owner decision.

## 2. Gate 0 — frozen baseline and reproducibility (blocks migration work)

Baseline `v0.1.0` commit `7001599` (reviewed revision `b4ce579`):
- Verified 2026-12-16: default 105 tests; `analysis` 109 lib + 12 analysis + 3 unified; fmt/
  clippy `-D warnings` both configs; `--no-default-features` check passed. `outline=[]` is
  currently a no-op feature; new compile gates must be real.
- Verified dependency trees: default normal deps only `memchr` 2.8.4 + `unicode-ident` 1.0.27;
  analysis adds serde/serde_json + transitive proc-macro deps. Package include currently only
  `src/**`, README/LICENSE/Cargo.toml—generated artifacts must be included if added outside src.
- Historical evidence (record with units/caveats; bytes/second canonical):
  * Phase 7 all-13 extraction 232.63s -> 17.70s wall (13.14×), parser sum 157.57s -> 5.33s
    (29.6×), ~181 MB/s aggregate/all-13 parser, selected 209–333 MB/s; 1.5M fuzz 0 panics; 16
    adversarial cases incl. 62.4MB minified C -> 238MB PSS (~3.8×); quadratic Rust UTF-8/C++
    doc bugs fixed.
  * Phase 10 VSCode dev (27,667,806 B; single sequential runs; host load ~1.8–3.0, unpinned):
    outline A 136.1ms (~203.3 decimal MB/s/~193.9 MiB/s), B 130.4ms, C 128.6ms exact output
    parity; legacy facts Outline 270.1ms; deep full 465–496ms; outline memory/allocations lower
    than legacy pipeline (report peak allocation comparison properly).
  * Pilot (contended, single paired): outline canonical 348.0ms (record bytes/s; report labels
    inconsistent MB/s vs MiB/s across reports), RSS 30,252KB vs baseline 350.5ms; facts Full
    canonical 1205.9ms/22.9MB/s RSS 49,532KB vs baseline 1437.8ms/19.2MB/s; facts Outline
    profile 503.8ms/54.9MB/s RSS 34,604KB. These are not directly comparable to Phase 10 due to
    harness/host/units; do not infer regression.
  * Outline parity pilot: VSCode TS/TSX 15,326 files 0 diffs, Kibana 3,265 files 0 diffs vs
    baseline `d84225a`; deep facts parity 9,631 files (54 files only `stats.tokens` change).
  * Deep oracle Phase 9 (5 corpora, 11,464 files, 74,196,250 B, TS Compiler 5.9.3): references
    P/R .999997/.999998, members 1.0/.999995, calls 1.0/.999994, operations .999995/.999996;
    validation errors 0, halted 0, diagnostics 0; evidence hydration 0 mismatches. These keys
    do NOT verify declaration completeness, resolved binding targets, or CFG correctness.
  * Robustness: Phase 9 10k mutation 0 panics/validation-invalid; pilot 10k mutation 0 errors;
    pathological table records halted parses; explicit partial/resource status required.
    Coverage limits: JS opaque bodies, Vue/Svelte templates not parsed, JSX deep facts
    unqualified, C/C++ macros/templates, Rust syn residual, Go conventions, etc.
- Gate 0 tasks (P0) before recognition changes:
  1. Freeze v0.1.0; reconstruct exact corpus revisions/selections (13-corpus outline workload +
     5 Phase 9 JS/TS selections incl. 1,833-file heldout) with provenance/digests/exclusions/
     toolchain/oracle versions + fresh independent holdout unknown to grammar implementers.
  2. Store frozen expected outline/fact outputs or deterministic per-file digests with replayable
     mismatch diagnostics; expected lexical differences versioned allowlist with reasons/scope.
  3. Commit small harnesses/recipes; external corpora acquisition documented/reproducible with
     verified provenance; no private paths; unconfigured corpus tests report skipped.
  4. Audit actual feature/package/public API surfaces (no-op outline feature, stale docs,
     analysis independence claim, Cursor::peek clamp, CRLF/U+2028/U+2029/quoted-is-closed,
     span/TextRange guarantees, source hash default cost, SelectiveIr non-selectivity, halted
     status, env-gated test, skip_balanced experimental status) and classify fix/grandfather/test.
  5. Re-measure controlled baseline for outline/facts under §4 protocol; define thresholds and
     decision rules before migration gates; audit dependency/package contents.
Pass: clean checkout + documented acquisition reproduces paired baseline comparison; skips
reported; source offset edits don't change behavior; receipts accessible.

## 3. Qualification suites / scorecards

### S1/Q1–Q2 Language spec, grammar/schema, generated artifacts, compatibility
- Manifest validation: required fields/capabilities/dialects/entry points/projection cuts/
  recovery/reparse/scanner state/oracle adapter/versions/limitations; missing/malformed fails.
- Generated backend: grammar validation (undefined refs, reachable/exercised rules, nullable
  loops/cycles, unresolved/ambiguous lexical overlaps vs intentional precedence-ordered keyword/
  identifier/contextual/longest-match overlap, declared/obsolete conflicts, token/scanner
  coverage, projection cut closure/dependencies); negative tests fail cleanly; deterministic
  generation; table/schema freshness/provenance; table decode/invariants; compressed vs
  uncompressed action/goto/error/expected-token exhaustive equivalence; pathological LR(1)-not-
  LALR grammars, delayed/reduction conflicts across large constructs, nullable rules, contextual
  keywords, error-action interactions.
- Procedural backend: shared production ownership/differential fixtures/conformance/oracle;
  schema drift validation (reachability/field cardinalities/token/scanner coverage/obsolete
  conflicts/unexercised productions/unmet cut dependencies/handwritten hook coverage/normalized
  CST schema); schema alone never proves recognition equivalence.
- Legacy compatibility target: exact equality all rich outline fields/order/docs/fragments/
  diagnostics vs frozen baseline before default switch; exact facts/diagnostics/profile/
  representation/source stats vs frozen engine; intentional changes separately reviewed with
  before/after fixtures; never silently weaken legacy output to match new syntax correctness.
- Third-party/reference oracle for language syntax independently of legacy indexing contract;
  separate compatibility and language-correctness results.

### S4/Q1–Q3 Projection cuts and suffix/malformed equivalence (if used)
- Per-cut contract checks: entry lexical/parser context, nested-output possibility, required
  classification/summary values (JS initializer Function/Value, docs via comments), terminal
  boundary/exit state, following-token dependencies, failure behavior, examined-input ledger.
- Per-cut differential: substitute projected cut with full production and verify declared
  summary/continuation; suffix equivalence append varied declarations after skipped region and
  verify later tokenization/ownership/diagnostics/declarations; malformed differential truncating
  at every boundary/mutating strings/comments/delimiters/JSX/templates/ASI trivia; speculation
  rollback no leaked declarations/docs/IDs/scopes/diagnostics; allocation attribution (returned
  output vs scratch/branch/rollback/temporary) and bounded lookahead live tokens/extent/
  checkpoints/unresolved output; scaling fixed-output + larger irrelevant bodies (aux memory not
  proportional to skipped body unless justified); build footprint/deps/table bytes; lexical
  decisions/tokens at shared Full/projected boundaries.
- Failure of a projection route retains specialized outline permanently; not a foundation kill.

### S2/Q1–Q3 Recognition accuracy and lossless syntax tree laws
- Full syntax independent comparison to compiler/reference parser/oracle on normalized syntax
  structure/declarations/expressions/errors where available; explicit supported/opaque/
  unsupported/dialect declarations; no opaque constructs in claimed full-coverage categories.
- Lossless yield: full physical source vs selected ranges vs virtual doc gap contract explicit
  and byte-for-byte round-trip; tokens/trivia/error/missing/gaps cover each byte once; missing
  width 0; siblings ordered/non-overlapping; parent width=sum children; spans in-bounds/UTF-8
  boundaries; kinds/fields valid; cursor/traversal/query consistent; opaque regions flagged with
  span/reason/deferred descriptor; full parse no unexplained opaque regions.
- Tree snapshot binding to source revision; no snippets retained; revision-relative IDs not
  occurrence identity; old snapshot immutable; serialization round-trip if offered; invalid
  edited-tree intermediate kept private/not exposed as valid.
- Property/fuzz over generated/real fixtures; no panics/hangs/invariant failures.

### S6/Q5 Error recovery, diagnostics, statuses, resource limits
- Completion contract: Complete/Recovered lossless coverage; Partial explicitly incomplete with
  honest coverage/status; Cancelled/ResourceExceeded no complete-tree guarantee; reserve
  emergency capacity where practical; legacy vs new limits precedence explicit.
- Bounded deterministic recovery: progress/zero-width insertion guard; attempts/lookahead/
  branches/recovery nodes; explicit stack plus heap/nesting/traversal/destruction/scanner-
  recursion limits; every retry consumes progress/budget; diagnostics cap/count; no panic/hang/
  stack overflow; GLR caps resolution/ambiguity status—never silent success from surviving branch.
- Recovery quality metrics (median+tail): unaffected declaration recall after fault, clean-
  subtree preservation outside damage, skipped bytes/tokens per fault, error-location distance
  from injected fault, time/tokens until correct synchronization, additional spurious diagnostics,
  incorrect missing-token insertions, Complete/Recovered/Partial rates, recovery work/peak
  memory. Controlled fault injection on independently validated clean fixtures; curated expected-
  recovery fixtures + optional Tree-sitter/reference comparison; legacy outline malformed parity.
  Whole-file ERROR node fails quality gate despite byte round-trip.
- Fuzz determinism/seeds; adversarial complexity/deep nesting/huge comments/strings/templates/
  minified garbage; 4GiB boundary/CRLF/BOM/NUL/Unicode/emoji.

### S7/S8 Q4 Incremental correctness, performance, long-history memory
- Differential equivalence after each edit vs fresh full parse: kinds/fields/tokenization/
  extents/trivia/missing/error/diagnostics/requested syntax projections (documented normalization
  only). Edit matrix: single/multi, insert/delete/replace/paste, undo/redo sequences, Unicode,
  CRLF, line-break/ASI, token merge/split, regex/JSX/template/indentation/scanner boundaries,
  delimiter/dialect/embedded range changes, edits on checkpoint boundaries, malformed<->valid,
  edits outside included ranges affecting embedded parse.
- Reuse validation tests: full reuse descriptor (grammar/dialect/policy version, intervals, full
  parser continuation not top state, lexer mode+scanner state, included-range/embedding context,
  examined input/lookahead/lookbehind, exit state/accepted nonterminal, boundary fragility,
  error/ambiguity/recovery flags); forced non-comparable state disables reuse; unchanged bytes/
  hash/top LR state/FOLLOW sets alone never proof; widen-or-full fallback (smaller only certified).
  Diagnostics/derived invalidation; old snapshot valid with old source; single-writer/no hidden
  cache.
- Zero unexplained mismatches mandatory; whole-file fallback passes correctness but fails
  performance gate. Report bytes relexed/reparsed, genuine nodes/bytes reused, allocations,
  fallback frequency/causes, end-to-end edit latency including snapshot creation, worst-case
  after long edit histories. 7 trace classes: in-place token replacement; alternating near-
  beginning/end edits; chunk-boundary insert/delete; delete most document while retaining one old
  subtree; thousands undo/redo revisions; retain every Nth snapshot then release; retain one old
  cursor/handle then release. Measure reachable logical syntax bytes, physical arena/chunk bytes,
  source-piece/checkpoint storage, dead bytes retained by chunks, allocation traffic/high-water,
  old revisions retained directly/transitively; after release memory converges toward declared
  bound relative to current live document; reclamation/compaction strategy verified.
- First incremental promise syntax only; semantic/CFG/binding incremental correctness separate
  gate (whole-file semantic recomputation valid initial policy); syntax reuse is not semantic
  reuse.

### S5/Q7 Selectivity, resource accounting, facts semantic gates
- Instrumented counters across requests: lexed bytes/tokens, skipped bytes/regions, production
  entries, LR shifts/reductions/conflict branches/speculation, expression/statement recognitions,
  lookahead/rescans, resolver ops, nodes/events/fact rows, allocated/retained bytes. Report
  recognition selectivity, materialization selectivity, retention selectivity independently;
  paired scaling inputs fixed output + larger irrelevant bodies must show skipped grammar work
  not scaling while output identical (lexical scan may remain linear); query selection from a
  built CST is not selective parsing.
- Existing Direct facts default until exact parity/oracle/controlled throughput/memory gate.
- Facts semantic gates beyond structural keys: all profiles (not only Full), representation/
  ordering/IDs/spans/source identity/diagnostics, cross-profile identity joins, independent
  binding-resolution oracle on qualified subset, CFG reachability/edges vs normalized expected
  graphs incl. exception control flow, declaration hoisting/shadowing/closures/destructuring/
  type-value namespaces/forward refs, speculation rollback (no leaked events/advanced IDs),
  source revision/stale-handle rejection, semantic invalidation when reused syntax follows
  surrounding binding edits. No semantic/CFG claim without these measurements.
- Private session budget counters verified across all loops/scanners/allocs/zero-width guards:
  input/examined bytes incl. scanner lookaround not consumed, tokens, parser steps/speculative
  work, nesting, pending marks, ambiguity branches/graph stack/deferred output, nodes/event
  bytes/fact rows/retained pieces, diagnostics stored/suppressed, cancellation, incremental
  retries/fallback. Budget overflow deterministic explicit status; lossless APIs error-span where
  permitted; no silent truncation/OOM.

### Q6/Q8 Memory, resource, concurrency, adversarial
- Budget overflow tests per status contract (Complete/Recovered/Partial/Cancelled/ResourceExceeded);
  zero-width guard; explicit stack heap/nesting limits; GLR cap resolution tests; no panic/hang/
  UB; Miri/sanitizer if any unsafe exception approved.
- Outline: no token vector/CST/resolver/mandatory whole-source hash/input-proportional scratch
  allocation; measure RSS/PSS/allocations/retained bytes.
- Tree: bytes/source byte, bytes/node/token, alloc/destruction/traversal/deep nesting, chunk dead
  bytes/live-to-physical, generation retention/release (S8 traces); compare storage strategies.
- Facts: retained bytes/JSON/lazy evidence/no snippets unchanged or improved (facts are category
  vectors of structs, not field-level SoA; preserve/improve measured properties).
- Determinism/concurrency: read-only tree/query sharing Send/Sync where promised; single-writer
  session; no global mutable state; cancellation returns explicit status/valid snapshots.

### Q9/Q10 Performance protocol, compile/package, scalability
- Protocol mandatory: record host/process state before/after each measurement (loadavg, memory/
  swap, PSI/memory pressure, CPU affinity/governor, top processes; per-process CPU user/sys, RSS/
  PSS/swap where available); matched input order, pinned toolchain, warmups, repeat borderline/
  noisy cases, report variance/single-run caveat; never use best pass; raw receipts/commands.
- Separate comparable scorecards: legacy outline; legacy JS/TS facts; full syntax vs pinned
  Tree-sitter/reference implementations on same corpora/flags; incremental edit workloads vs
  fresh parse/incremental reference; repeated syntax queries (cold parse + traversal + retained
  memory); downstream indexing extraction; compile/table/package/startup cost. Record bytes/s
  canonical units and avoid cross-report MB/s vs MiB/s confusion.
- Provisional preservation thresholds pending controlled P0 baseline: outline aggregate no
  unexplained regression >5% under paired measurement; investigate per-language >10%; no
  input-proportional scratch on declaration-sparse outline; deep facts within predeclared non-
  inferiority margin; new syntax/incremental thresholds set from E1–E4 prototypes and predeclared.
- Benchmark incremental including snapshot creation/edit application; report fallback/reuse
  separately; check memory after dropping old snapshots/handles. Compile/package: default feature
  compiles only needed tables, deps/package include audit, generated sizes/compile times bounded.

### Q11 Recovery/backend/gate completion criteria (answer Q15)
Reject/adapt a proposal if predeclared gate fails:
- Generated backend: conflicts cannot be declared/resolved predictably; table/compile/binary cost
  exceeds agreed bound; unsupported external/scanner contexts; fails recognition/recovery/
  projection/quality/selectivity gates vs procedural/reference on JS/TS + second language;
  conflict/GLR branch cap semantics not bounded/validated; agent grammar effort not improved.
- Procedural backend: cannot maintain consistent validated grammar/recognition ownership/
  equivalence across agents; schema/grammar drift/duplication unacceptable; lacks coverage/
  scaling; fails stated language syntax gates.
- Outline projection: fails exact legacy parity or E3 cut/suffix/malformed/rollback/allocation/
  lookahead/scaling/build/lexical-boundary/perf/RSS/zero-CST gate -> retain specialized outline
  permanently and document; do not weaken legacy contract.
- Incremental: unexplained equivalence mismatch or unbounded reuse risk -> restrict reuse/widen/
  fallback or defer; correctness-only whole-file fallback fails performance gate.
- Recovery: loses material/cascades/unacceptable recovery metrics/misreports Complete ->
  revise metadata/policy or honest partial/fallback; whole-file ERROR fails quality gate.
- Tree/memory: lossless laws fail, invalid intermediate exposed, dead-generation/live ratio
  unbounded/no reclamation -> revise representation/reclamation before incremental.
- Facts: profile/join/binding/CFG/speculation/revision/semantic gates fail -> keep existing Direct
  route/declared scope; no unsupported semantic claims.
- Verification: baseline not reproducible from clean checkout, skips counted as pass, private path
  dependency -> block migration gates.

## 4. Gate/milestone matrix

| Milestone | Required scorecards/gates |
| --- | --- |
| P0 Gate0 | Reproducible frozen selections/digests/oracle versions/fresh holdout; clean-checkout paired baseline; skip semantics; feature/package/public-surface audit; controlled thresholds; Q9 protocol; S1/S10 baseline |
| P1 Gate1 + contracts | Legacy exact outputs/deps/features/package; checked source/revision/edit/range/embedding; status/budget/scanner/checkpoint contracts prototype; second-language feasibility |
| P2 E1/G2 | Procedural vs generated LR-family + table/conflict/pathological tests; tree storage/token delivery/facts lowering; projection cuts feasibility; second-language adapter; S2/S3/S4/S5/S10 prototypes; decision record |
| P3 E2 | S2 lossless tree/query; S6 recovery quality/status/limits; S7/S8 pre-incremental storage/reclamation; adversarial Q8; manifest/schema validation |
| P4 E3 | S4 projection cut/suffix/malformed/rollback/allocation/lookahead/scaling/build/lexical; S1 exact outline parity; outline throughput/RSS/zero-CST; failure retains specialized outline |
| P5 E4 | S7 incremental equivalence/fallback/edit latency incl. snapshot; S8 long-history traces/reclamation/live-to-physical; non-comparable state; syntax-only scope |
| P6 E5/E6 | S5 recognition selectivity/facts semantic gates/S9 binding/CFG/oracles; S10 two real pilots/toy/parallel packages/registry/deps/package; manifest drift validation |
| P7 limited foundation | All applicable S1–S10 on opt-in foundation; existing default behavior/deps unchanged; feature/package/CI audit; rollback; no public plugin ABI |
| P8 migrations/cleanup | Per-route/language S1 exact parity + S2–S9; legacy oracle frozen; downstream extraction when authorized; legacy removal gate; final Q1–Q11 report/caveats/non-claims |

## 5. Evidence/reporting schema

Each report records: commit/tree state, features/toolchain, corpus/fixture IDs+hashes/provenance,
oracle versions, host/process state before/after, warmups/repeats/variance, pass/fail counts/
invariant failures/mismatch samples, fuzz seeds/counts/bytes/wall, budget/status behavior, raw
receipt paths and reproduction commands, known non-claims/skipped tests, permitted differences.
No gate met by unrecorded ad-hoc run; performance without host state/receipts rejected.

## 6. Explicit non-claims / out of scope

- No type-directed/cross-file resolution, type checking, project symbol graph, or compiler-grade
  diagnostics/guarantees in core; existing file-local syntax/resolution boundary stays. Structural
  oracle key agreement does not verify binding targets/CFG/semantic correctness.
- No universal full-syntax/completeness claim for 11 languages before each passes migration/
  oracle gates with explicit unsupported/dialect/opaque declarations; Vue/Svelte templates, C/C++
  preprocessing/macros, Rust macro expansion, deep JSX facts remain qualified only if separately
  tested.
- No mandatory lossless CST/tree allocation, whole-source hash, token vector, or mandated parser
  backend in default outline/batch path; no global AST cache; no dynamic plugin ABI promise.
- No blanket “competitive with Tree-sitter” claim; only per-workload measured receipts/labels.
