# CORE-REVIEW-20261216 — Independent Architecture Review and Debate Record

Status: design checkpoint record. Reviewer subagent: `reviewer`, model
`openai-codex/gpt-6.3-astra` (thinking high), read-only. Repository revision reviewed:
`b4ce57932f62f00f770159a184792d6149294253` (`v0.1.0` tag `7001599`).
Full reviewer memos (Round 1 and Round 2): `CORE-INDEPENDENT-REVIEW-20261216.md`.
Final design/contracts/plan/qualification: `CORE-DESIGN.md`, `CORE-CONTRACTS.md`,
`CORE-PLAN.md`, `CORE-QUALIFICATION.md`.

## 1. Process

1. **Round 1 — independent review.** Reviewer audited source/docs/historical receipts and
   comparative parsing architectures with read-only tools, **without seeing any main-agent
   proposal**, and produced a full memo (69 KB, 1,020 lines).
2. **Main proposal.** Main agent independently drafted a grammar/projection-driven core proposal
   (checked source/session, lexical checkpoints, canonical grammar/schema, persistent lossless
   CST, execution plans incl. specialized streaming outline, conservative incremental,
   recovery/status/accounting, verification gates), then sent it to the same reviewer.
3. **Round 2 — hard critique.** Reviewer challenged the main proposal in detail (40 KB, 690
   lines): accepted generated LR-family as preferred full-syntax hypothesis only subject to a
   genuine competing prototype; rejected generic projection cuts; rejected unconditional
   "complete lossless tree always"; required full reuse descriptors/widen-or-full fallback;
   required recovery before incremental; required explicit GLR-cap semantics; exposed long-history
   arena retention/reclamation, package registry integration, compatibility-vs-syntax separation,
   embedded-range yield semantics, facts semantic gates, throughput unit correction.
4. **Resolution.** No formal consensus was sought; disagreements were adjudicated against source
   evidence and written into the four final documents and explicit experiments/gates. Round 3 was
   not needed because the reviewer's remaining objections were incorporated as concrete contract
   changes or evidence-gated decisions/prototypes. Unverified choices remain experiments in
   `CORE-PLAN.md`, not assumed facts.

## 2. Round 1 independent reviewer conclusions (summary)

### Audit findings (verified by main agent against source/receipts)
- Strengths: measured streaming outline fast path and exact legacy contracts; deep JS/TS
  structural facts near-perfect on measured reference/member/call/operation keys; empirical
  robustness history; valuable historical benchmark/memory evidence.
- Gaps/hazards:
  * Split source/span models with different guarantees (`TextRange` checked slicing vs `Span`
    length/order only; u32 saturation in scanner; mandatory whole-source FNV hash in analysis;
    no edit/revision/included-range/embedded mapping). Vue/Svelte is script-island extraction.
  * Lexical limits: `Cursor::peek` silently clamps >3; JSX opaque, template rescan/span rebase,
    regex/JSX heuristic state; `skip_balanced` is a prototype/new-scanner helper, not production/
    checkpoint protocol; no complete restartable state/mode stack/external scanner/checkpoint/
    lookahead budget; CRLF/U+2028/U+2029/quoted-is-closed conventions need explicit contracts.
  * Grammar/representation: 10+ bespoke range parsers; no lossless CST/trivia/error/missing
    nodes/queries/stable syntax IDs; `SelectiveIr` is buffered event replay; facts separate/TS-
    only; no explicit partial/opaque/unsupported/resource vocabulary.
  * Execution/resource: deep parser whole-file token vector (even Outline profile); step counter
    does not cover all scans/recursion/allocations; potential repeated forward searches/validator
    scans; pathological table records halted parses; diagnostics cap lacks status differentiation.
  * Incremental/selective: no incremental state; outline body skip is materialization
    selectivity, not proof of recognition-skip CPU savings; no included-range handling.
  * Verification/reproducibility: 124 tests; no in-repo harness/CI/corpus; raw corpora deleted and
    `.cache` locally excluded; `outline=[]` no-op feature; env-gated conformance test silently
    returns/prints diffs; no fresh holdout; structural oracle keys don't verify declaration
    completeness/binding resolution/CFG correctness; stale docs.
- Alternative assessment: hand-written event+green tree (rust-analyzer/Roslyn style) vs generated
  LR/GLR+CST (Tree-sitter style) vs PEG/packrat vs hybrid projection. Round 1 recommended
  backend-neutral shared infrastructure: preserve streaming outline as first-class, use
  procedural event parser as comparator/initial, generated parser pluggable; no mandatory single
  parser/CST/lexer; scope discipline and Gate 0/1/2/3/4/5/6.

### Round 1 questions Q1–Q15 answered in final docs
- Q1 workload/competition definition: separate scorecards, no blanket claim (`CORE-DESIGN` §1,
  `CORE-QUALIFICATION` §1/§3).
- Q2 proof full syntax recognizes more: independent full-recognition backend + compiler/reference
  syntax/oracle + coverage/opaque declarations, not wrapping fact events (`CORE-DESIGN` §4.3–4.4,
  `CORE-QUALIFICATION` S2/S3).
- Q3 outline parity/perf prototype: legacy streaming first-class; E3 projection cuts gated by
  exact ParseResult/per-cut/suffix/malformed/rollback/allocation/lookahead/scaling/build/RSS/
  zero-CST; failure retains specialized outline (`CORE-PLAN` P4/E3).
- Q4 ownership/contextual lexing/state survival: language-owned complete restartable state,
  parser goals, external scanners, checkpoints/non-restartable regions (`CORE-CONTRACTS` C2/C6,
  `CORE-DESIGN` §4.2/§4.6).
- Q5 reuse safety: full reuse descriptor/full parser continuation/scanner state/examined deps/
  error-ambiguity flags/verified exit; widen-or-full fallback; no bytes/hash/top-state proof
  (`CORE-CONTRACTS` C6).
- Q6 lookahead/scan work charged to parse-session budget incl. examined-not-consumed input;
  no silent clamp (`CORE-CONTRACTS` C2/C4/C8).
- Q7 recognition selectivity vs materialization/retention/query; instrument counters/paired
  scaling; allocation reductions alone insufficient (`CORE-DESIGN` §4.5, `CORE-QUALIFICATION` S5).
- Q8 status vocabulary Complete/Recovered/Partial/Cancelled/Unsupported/ResourceExceeded +
  capability/opaque descriptors; legacy ParseResult unchanged (`CORE-CONTRACTS` C0/C7/C11).
- Q9 compatibility routes independent of new runtime; exact legacy adapters; no general planner
  in legacy call; feature/package audit (`CORE-CONTRACTS` C8/C9, `CORE-PLAN` P0/P1/P7).
- Q10 independent frontend without core/shared edits: package dir + manifest + local generated
  artifacts + deterministic aggregate registry integration; language-local stable IDs; two real
  pilots + parallel edit proof (`CORE-CONTRACTS` C3/C10, `CORE-QUALIFICATION` S10).
- Q11 schema vs hand-written grammar drift: schema not recognition proof; procedural needs shared
  production ownership/differential fixtures; generated derives from canonical grammar
  (`CORE-DESIGN` §4.3, `CORE-CONTRACTS` C3/C10).
- Q12 reproducibility after corpus deletion: Gate 0 reconstructive selections/digests/provenance/
  acquisition/skips/fresh holdout (`CORE-QUALIFICATION` Gate 0).
- Q13 binding/CFG accuracy: structural keys insufficient; separate semantic/CFG/binding oracles
  and explicit non-claims (`CORE-QUALIFICATION` S5/S9, non-claims).
- Q14 retained revisions/generations after 10k edits: no hidden history; snapshots explicit;
  7 long-history traces; live-to-physical bound/reclamation/compaction (`CORE-CONTRACTS` C6/C8,
  `CORE-QUALIFICATION` S8).
- Q15 rejection evidence: explicit Q11 reject/adapt criteria and Gate 2 decisions (`CORE-QUALIFICATION`
  Q11, `CORE-PLAN` §3).

## 3. Round 2 reviewer critique (summary) and main-agent resolution

| Topic | Reviewer Round 2 position | Main-agent decision (final docs) |
| --- | --- | --- |
| Generated vs procedural recognition | Accepts generated LR-family as preferred architecture hypothesis for full syntax subject to genuine competitive prototype; not established universal backend; procedural remains supported/fallback; tests must include pathological LR(1)-not-LALR/delayed conflicts/nullable/contextual/error-action interactions; compressed tables exhaustive equivalence; GLR cap correctness semantics/deferred output bounds | Accepted. `CORE-DESIGN` §3.1/§4.3 now treats generated LR-family as preferred initial hypothesis gated by E1/Gate 2, reversible per qualified execution plan; procedural stays supported/comparator/fallback. Added tests/gates in `CORE-PLAN` P2/P3 and `CORE-QUALIFICATION` S3. |
| Projection cuts / canonical grammar | Disagrees that compiling multiple plans from one grammar solves drift automatically; projection compiler correctness is first-class; generic body/initializer/opaque skipping cannot preserve legacy contract; counterexamples JS docs ownership (comments), JS initializer Function/Value, Rust/C# nested body declarations, Go receiver linking, component rebasing; lexical recognition/tokenization can change under projection at shared boundaries; E3 failure kills that strategy not syntax foundation | Accepted. Added explicit projection cut contract classes (`Recognize|Summarize|DescendSelective|SkipCertified|Defer|Unsupported`) with entry/exit/summary/trivia/boundary/dependency/failure fields; generic cuts forbidden; E3 gates per-cut/suffix/malformed/rollback/allocation/lookahead/scaling/build/lexical-boundary; failure retains specialized outline permanently. `CORE-DESIGN` §4.3/§4.5, `CORE-CONTRACTS` C3/C6/C11, `CORE-PLAN` P2/P4/E3, `CORE-QUALIFICATION` S4. |
| Completion lossless tree always | Disagrees unconditionally: arbitrary limits/cancellation conflict; define Complete/Recovered lossless, Partial incomplete, Cancelled/ResourceExceeded no complete-tree guarantee; reserve emergency capacity where practical; explicit stack still needs heap/nesting/traversal/destruction/scanner limits | Accepted. `CORE-CONTRACTS` C0/C4/C7/C8 and `CORE-DESIGN` §4.7/§4.6 reframed completion vocabulary and limits; no unconditional complete tree. |
| GLR branch caps | Branch cap not correctness; require semantic resolution rule or qualified alternative recognition strategy or explicit ambiguity/resource status; never silent success because one branch remained; measure unresolved branch lifetime/retained bytes/graph stack/deferred semantic output | Accepted. `CORE-CONTRACTS` C4, `CORE-PLAN` P2/P3, `CORE-QUALIFICATION` S3/S5/S6. |
| Reuse safety | Current state-matching description insufficient; need full reuse descriptor incl. grammar/dialect/policy version, intervals, full parser continuation (not top state), scanner mode/state, included/embedding context, examined/lookahead deps, exit state/nonterminal, fragility/contextual dependence, error/ambiguity/recovery flags; FOLLOW sets filters not proofs; widen-or-full fallback, not smaller range unless certified; edited tree with stale children invalid intermediate private | Accepted. `CORE-CONTRACTS` C6 and `CORE-DESIGN` §4.6 updated with descriptor/fallback/intermediate rules. |
| Reparse convergence | Short token sequence not proof; conservative certified regional reparsing initially; widen/full fallback | Accepted in `CORE-CONTRACTS` C6 / `CORE-DESIGN` §4.6. |
| Persistent memory / chunks | Layout/retention/reclamation must be specified before commit; measure dead chunks/old generations/live-to-physical, 7 long edit traces, release convergence, compaction; avoid arena ownership chains retaining all generations; don't freeze chunk/repr | Accepted. `CORE-CONTRACTS` C5/C6/C8, `CORE-DESIGN` §4.4/§4.8, `CORE-QUALIFICATION` S7/S8. |
| Recovery ordering/metrics | Recovery fundamentals before incremental certification; distinguish honest statuses; recovery metrics beyond termination (unaffected declaration recall, clean-subtree preservation, skipped bytes/tokens, error distance, sync time/tokens, spurious diagnostics, incorrect missing insertions, status rates, work/memory median+tail); whole-file ERROR fails quality | Accepted. Reordered `CORE-PLAN` P3 (E2 recovery) before P5 (E4 incremental); `CORE-QUALIFICATION` S6. |
| Selective parsing model | Conflates included ranges/recognition/materialization/query; separate four operations; included range entry context/yield contract; prove recognition selection with counters/paired scaling; query filtering built CST not selective; facts gates beyond structural keys incl. all profiles/joins/binding/CFG oracles/speculation/revision/semantic invalidation; facts are category vectors not field-level SoA | Accepted. `CORE-CONTRACTS` C1/C11, `CORE-DESIGN` §4.5, `CORE-QUALIFICATION` S5/S9; corrected facts representation wording. |
| Throughput units / historical claims | Phase 10/pilot MB/s vs MiB/s inconsistent; cannot infer regression from 193.8 vs 79.5; record bytes/second canonical | Accepted. `CORE-QUALIFICATION` Gate 0 and `CORE-DESIGN` §2.1 note canonical units/caveats. |
| Outline feature/skip_balanced | `outline=[]` no-op; package include must include generated artifacts; `skip_balanced` experimental/test-only not production | Accepted. P0 audit, C8/C9, DESIGN §2.2; skip_balanced explicitly experimental. |
| Frontend workflow/provenance/registry | Local generated artifacts with provenance digests; integration regenerates aggregate sorted by stable ID; CI freshness; schema evolution migrations; validate reachability/cardinalities/token/scanner coverage/obsolete conflicts/unexercised productions/cut deps/hooks/normalized CST schema | Accepted. `CORE-CONTRACTS` C3/C10, `CORE-PLAN` P1/P6, `CORE-QUALIFICATION` S1/S10. |
| Compatibility vs language correctness | Separate frozen legacy compatibility target from independently qualified language syntax; don't contaminate full syntax with legacy indexing errors or silently change legacy; versioned adapters/migrations | Accepted. `CORE-DESIGN` §1, `CORE-CONTRACTS` C9, `CORE-QUALIFICATION` S1/S2. |
| Embedded ranges/full syntax yield | Explicit yield semantics: full physical source vs concatenated selected ranges vs virtual doc with gaps; included range lacks entry context; edits outside included ranges can invalidate embedded parse | Accepted. `CORE-CONTRACTS` C1/C6/C11, `CORE-DESIGN` §4.1/§4.5. |
| First core milestone scope | Narrower: source/revision/edit + status/budget/scanner/recovery contracts + deterministic gen/conformance/registry + one realistic JS/TS subset + one contrasting language + lossless syntax/bounded recovery/validated regional incremental + projection cut feasibility; exclude production replacement/11-language claims/general query language/semantic incremental/plugin ABI/legacy cleanup | Accepted. `CORE-PLAN` §5 explicit include/exclude; recovery before incremental; second-language adapter starts during E1. |
| E3 failure outcome | Failure kills that projection strategy, not syntax foundation; preserve specialized outline | Accepted. `CORE-DESIGN` §4.5, `CORE-PLAN` P4, `CORE-QUALIFICATION` Q11. |
| Review of main proposal wording / W1–W9 | Specific contract corrections (trivia effects, projection cut eligibility, lexical overlaps not blanket rejection, LR state not enough, fallback direction, status limits, explicit stack limits, backend selection gated, package editor workflow) | All incorporated in final docs; see above rows. |

## 4. Round 2 reviewer questions Q1–Q10 and answers

- **Q1 observable summaries allowing an initializer to be skipped when initializer determines
  declaration kind:** `Summarize`/`Recognize` cut cannot simply skip; it must declare required
  classification/summary values (e.g. Function vs Value) and produce them via a recognizer/
  summarizer or descend selectively. A cut lacking required summary proof fails validation
  (`CORE-CONTRACTS` C3; `CORE-PLAN` P2/P4).
- **Q2 generator proof that removing states does not alter scanner terminal eligibility at shared
  boundaries:** generator must prove cut closure/terminal boundary/lexical context preservation
  and E3 must compare Full vs projected lexical decisions/tokens at every shared boundary;
  otherwise reject cut (`CORE-CONTRACTS` C2/C3; `CORE-QUALIFICATION` S4).
- **Q3 maximum deferred semantic output when a GLR conflict remains unresolved across a large
  function:** bounded by explicit session budgets; unresolved branch lifetime/retained bytes/graph
  stack/deferred output measured; cap triggers semantic resolution rule/alternative compiler or
  `Partial`/`ResourceExceeded`, never silent success (`CORE-CONTRACTS` C4; `CORE-QUALIFICATION`
  S3/S6).
- **Q4 discarded GLR branch / false success:** transactional events/deferred semantic actions;
  no declarations/bindings/scopes/CFG/IDs/diagnostics committed before branch resolution;
  discarded branch cannot leak; tests verify rollback (`CORE-CONTRACTS` C4/C7; S6/S9).
- **Q5 reuse when top LR state matches but deeper stack differs:** rejected as insufficient; reuse
  descriptor requires full entry parser continuation/stack context plus lexer/scanner state,
  dependencies, exit/fragility/error flags; otherwise widen/full fallback (`CORE-CONTRACTS` C6).
- **Q6 examined-not-consumed external scanner input:** scanner reports examined extent; included in
  work budget and examined-input dependencies for reuse/damage intervals (`CORE-CONTRACTS`
  C2/C4/C6).
- **Q7 permitted physical-to-live memory ratio after repeated edits/deletion:** ratio bound
  predeclared after E2 long-history measurements; must converge toward declared bound relative to
  current live document after releasing old roots/handles; reclamation/compaction required if
  threshold exceeded; measured under 7 traces (`CORE-CONTRACTS` C5/C6/C8; S8).
- **Q8 legacy malformed output vs configured resource limit precedence:** explicit contract:
  legacy route preserves historical behavior within its compatibility/status contract; new API
  returns explicit `Partial`/`ResourceExceeded` and never claims complete lossless result; conflict
  resolved by API/route contract and versioned migration, documented/tested (`CORE-CONTRACTS`
  C0/C7/C9; `CORE-PLAN` P0/P1).
- **Q9 generated-backend failure causing procedural to remain supported:** any predeclared Q11
  generated failure (unresolved/obsolete conflicts, table/compile/quality/recovery/projection/
  selective/competitive gate failure, unbounded GLR semantics, grammar/agent burden) preserves
  procedural backend as supported/comparator/fallback; decision reversible (`CORE-QUALIFICATION`
  Q11; `CORE-PLAN` P2).
- **Q10 agent adds component without core/shared edits/ID changes/manual registry conflicts:**
  package directory + manifest; stable language-local IDs (no central ID changes); local
  generated artifacts with provenance; deterministic aggregate registry generated by integration
  step sorted by explicit stable ID; tests verify parallel agents add components without editing
  core or each other; registry conflicts resolved by regeneration (`CORE-CONTRACTS` C3/C10;
  S10; `CORE-PLAN` P6).

## 5. Final resolution status / unverified decisions

Accepted with evidence gates (no claim of achievement yet): backend-neutral source/lexical/
session/tree/incremental/recovery/status contracts; generated LR-family as preferred full-syntax
hypothesis subject to E1/Gate 2; procedural backend supported/fallback; projection cuts with
explicit contracts and E3 migration gate; specialized outline preserved until/unless E3 passes;
conservative validated incremental with full reuse descriptor and long-history reclamation;
explicit completion/resource statuses and budgets; separate compatibility vs language syntax
targets; four-way selective operations; reproducible Gate 0 + two real frontend pilots.

Remaining unverified decisions (must be resolved by prototypes in `CORE-PLAN` §3, not assumed):
exact grammar schema/file format; LR(1)/IELR/LALR/table compression/table format; exact persistent
tree/field/arena/reclamation layout; incremental checkpoint/damage-interval/certified-reparse-unit
details; recovery cost/recovery-set syntax and quality thresholds; query pattern API surface;
new feature/crate/module layout and public names; generated table serialization/size/compile
budget; facts semantic/incremental switch evidence; per-language migration wave order; external
Tree-sitter comparison scope. Reviewer and main agent do not claim formal consensus; these are
decided by the predeclared experiments/gates above.
