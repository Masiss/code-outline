# Phase 12 — Architecture, Representation & Execution Audit

**Date:** 2026-12-17  
**Scope:** current repository source, canonical roadmap, contracts/design, qualification and performance methodology, Stage 6 reports, selected experiment implementations, and receipts under `.cache/code-parser-20261215/phase12-20261217/`.  
**Decision:** preserve the production procedural frontend and keep generated LR/GLR experimental. No representation is frozen. F2 and F3 remain open. This report reconciles evidence and prioritizes the next work; it does not authorize a parser migration or threshold change.

## 1. Executive verdict

The main architectural fact is that the repository currently has **two parser paths, not one partially switched path**:

```text
Registered production JS/Python:
  frontend registry → production lexer → procedural parser → EventBuffer
  → Green/CoreTree → invariant validation → module/session driver
  → conservative top-item/statement reuse

Experimental generated path (`grammar-dev`):
  test grammar + LR table → GrammarSchemaBinding + bound tokens → LR/GLR
  → generated reduction/event builder → CoreTree/AmbiguityForest
```

The production JS frontend constructs `JsParser` and emits the production tree (`src/engine/frontends/javascript/frontend.rs`; module driver in `src/engine/frontend.rs`). The generated grammar/runtime is feature-gated (`src/engine/mod.rs`, `src/engine/grammar/mod.rs`). `GeneratedJsSubsetFrontend` in `tests/support/coretree_real_js_frontend.rs` feeds **real JS lexer tokens** into a **test grammar and test frontend**; it does not register or replace the production parser. Its source-level, recovery, forest and incremental results are valid bounded feasibility evidence, not production-backend qualification.

Production CoreTree/session work is already substantial: JS and Python pass the specified P1 throughput, P2 memory-scaling and P3 local-edit thresholds, with P4/P5 qualifications and stated caveats (`docs/CORE-QUALIFICATION-20261217.md`, §§3–4). Those results qualify the existing procedural engine on the named workloads; they do not close generated LR F2/F3.

The most defensible current performance findings are:

1. Generic LR still fails the predeclared `>=0.5×` procedural throughput gate. The latest unary-closure run is exploratory and gives `0.319×` JS / `0.248×` Python; it does not clear the gate.
2. Kernel H's narrow timing/cycle gains do not show material instruction-count reduction: the PMU receipt shows nearly unchanged instructions and higher generic cache-miss counts. The result is not a cross-host or large-table qualification.
3. Production tree construction has high allocation **traffic** (12.61/13.57 MiB per 512-unit JS/Python parse, roughly 69–70× source size), while peak live bytes are about 32× source and scale nearly linearly. This is not retained-tree size. The qualification report attributes the remaining allocation pressure largely to per-node `Arc` plus boxed child storage; representation changes must measure both common small nodes and large nodes.
4. Stage 1's superlinear digest result belongs to the experimental `SemanticTree` path. No digest is present on the production CoreTree parse path, so it is not a current CoreTree optimization target.
5. The largest roadmap risk is now **integration/contract coverage**, not a missing global representation decision: grammar-to-production-schema binding, production-equivalent recovery/ambiguity, changed-item generated-state reuse, projection/included-range qualification, and generated-backend performance remain open.

## 2. Source-backed architecture and representation map

| Layer | Current representation/path | Cost and lifecycle observations | Evidence status |
|---|---|---|---|
| Source/edit | UTF-8 `str`, `u32` spans, `Edit::apply` builds a new contiguous `String` by copying prefix + replacement + suffix (`src/engine/source.rs`). Sessions keep the current source in `Arc<str>`; old returned snapshots may keep prior revisions alive. | Each edit copies O(source length) bytes even if only a small interval is reparsed. This copy is not captured by `bytes_lexed`/`bytes_reparsed`. A rope/piece table is a future large-document candidate, not justified by current 191–202 KiB qualification corpus. | Mechanism verified; no large-file edit crossover measured. |
| Lexer/token stream | Production frontends materialize `Vec<LosslessToken>` with kind, flags, byte span/width; incremental lex documents retain checkpoints/state. Token text is recovered from source, not copied into every tree leaf. | Token vector, source, events and tree coexist during parsing. Incremental lex reserves vectors and reuses segments; whole-lex fallback remains. No evidence that AoS token layout itself is the dominant cost. | Production JS/Python and incremental tests/qualification exist; token-layout alternative unmeasured. |
| LR tables | `ParseTable` has a dense row-major `Vec<i32>` action-code matrix, dense goto matrix, production RHS/LHS arrays, and sparse conflict side arrays (`src/engine/grammar/lr/mod.rs`). A 32-bit action code encodes shift/reduce/accept/error/conflict. “Packed” here means packed action values in a dense matrix; it is not a sparse row-compressed runtime. | `CompactTable` stores row defaults/exceptions and interned action cells for serialized/generated data (`src/engine/grammar/codegen.rs`). Checked-in `GeneratedTableData` is used by round-trip/freshness tests, not wired as the registered production parser's executor. Existing model compact sizes are JS 15,856/42,240 B and Python 13,856/39,318 B; these are serialization-size evidence, not runtime-footprint or speed evidence. | Exact table sizes/round-trip measured; compact runtime not qualified. |
| Kernel tables | Optional `u64` predecoded-action sidecar; constant-goto sidecar; cached-top option; sparse unary-reduction closure overlay (`runtime/kernel.rs`, `runtime/kernel/`). | Predecode doubles action bytes (JS 26,100→52,200; Python 24,300→48,600 in A–H fixture). Sidecars buy fewer decode/lookup operations at density/cache cost. Cached-top alone regressed in A–H. Closure stores only 384 B reserved payload per table in the latest fixture; it does not change logical step accounting. | All A–H exactness tests pass; timing and PMU results remain bounded probes. No default/layout freeze. |
| LR state/value stacks and GLR | Deterministic LR uses `Vec` stacks; reductions consult action → production RHS/LHS → popped state → goto. GLR branches clone branch-local state/value and recovery/trivia vectors; completed green subtrees are `Arc`-shared. | This exposes dependent reads and branch-prefix copying. Persistent/chunked stacks or GSS could reduce fork copies, but add ownership/merge/recovery/budget complexity. Existing counters from one GLR fixture count copied stack/trivia slots, not their allocator bytes or broad-workload cost. | Mechanism verified; representative GLR cost distribution unmeasured. |
| Events → Green tree | Production JS parses one top-level item into an `EventBuffer`, then `event_buffer_to_green`; buffers are recycled only within a parse scope (`src/engine/events.rs`, `src/engine/frontends/javascript/frontend.rs`, `src/engine/frontend.rs`). The builder preflights events/capacities and then materializes immutable `Arc<GreenNode>` nodes with boxed child slices. | Pooling removes repeated event-vector growth among items in one parse and clears the pool at scope exit. It does not remove event writes, the preflight/build passes, temporary frame/child vectors, or per-node persistent allocations. Green tokens store kind/flags/width; source text is external. Fields live on node-child edges. | Production allocation/throughput receipts exist; generated per-reduction buffering is a separate experiment. |
| CoreTree | `GreenNode` stores kind, flags, width, token count, children; children are boxed, nodes Arc-owned (`src/engine/tree/mod.rs`). Offsets are derived by accumulating widths in traversal; no digest or per-node absolute span is stored. | Compact offsets avoid per-node source coordinates; queries/walks must reconstruct positions. Per-node Arc/control block plus child-slice allocation is a measured allocation pressure. `retained_bytes`/tree stats are explicit diagnostic traversals, not ordinary parse cost. | Production parse memory measured; generated direct-construction numbers are not production-backend numbers. |
| Reuse/session | Incremental lexing plus old-tree walk, descriptor/candidate queues, conservative item/statement skip and Arc subtree reuse (`src/engine/session.rs`, `src/engine/reuse.rs`). | `Edit::apply` copies source. Candidate collection and boundary/token checks transfer work rather than eliminate it. Changed top-level items are reparsed through the procedural frontend; there is no generated LR entry/exit state reuse inside a changed item. A rare full-lex fallback verification path currently clones the candidate's children into temporary `GreenNode` wrappers before walking leaves (`node_leaf_tokens_match`), a concrete low-risk cleanup candidate if the fallback is frequent enough. | P3/P4 and snapshot reclamation evidence passes for specified traces; arbitrary generated-state reuse is open. |
| Projection/ranges | `ParsePlan` exposes FullSyntax, Surface and Outline; `Engine::parse` accepts included ranges and physical/selected yield contracts (`src/engine/frontend.rs`, `src/engine/mod.rs`). SelectedRanges currently concatenates selected text into a new `String` and records a source map. | **Contract ambiguity/gap:** engine `ParsePlan::Outline` still tokenizes to `Vec<LosslessToken>`, emits events, builds a `CoreTree`, and validates it. The separate legacy `parse_outline` is the specialized streaming route. C4's “outline plan guarantees zero CST/token-vector allocation” must be explicitly scoped: if it applies to `ParsePlan::Outline`, the engine implementation does not meet it; if it means Rich Outline legacy, distinguish the APIs/names. Language-specific cut semantics also need qualification. | Partial; resolve naming/contract scope before claiming Outline selectivity; included-range and projection qualification remains open in C3/C4/C11 and Stage 6. |

### 2.1 Canonical versus derived, temporary and retained data

- Canonical language input is source + language/schema/grammar versions + explicit lexer state/checkpoints. A token stream is a derived index over source; event buffers are temporary transactions; the Green tree is the persistent syntax representation; session candidate queues are temporary reuse evidence.
- The experimental compact table serialization is not the live canonical executor. The optional predecode is a *derived* runtime sidecar and doubles action-code bytes in the measured grammars. Keep canonical tables and derived execution views separately named and measured.
- SemanticTree digest bytes/calls, its hash equality, and its slope must not be projected onto CoreTree. C15 correctly says digest equality is evidence/hint, not content/structural/reuse proof. Current CoreTree has no digest on the ordinary parse path.
- `CoreTree::retained_bytes` and explicit tree statistics traverse the tree; do not include them as ordinary parser work. Conversely, P1 allocation deltas are total allocator traffic and must not be described as retained memory.

## 3. F2 execution audit

### 3.1 Evidence, with scopes kept separate

- **Logical work:** the 256-unit JS model parse (145 states / 45 terminals / 80 productions) has 145,923 LR actions (55,808 shifts + 90,114 reductions); Python (135 / 45 / 73) has 140,803 (55,552 + 85,250), about 2.61/2.53 actions per syntax token. These are subset grammar/model fixture counts, not production-language grammar counts, all physical machine instructions or all source frontends.
- **A–H matrix:** one powersave/noisy run (`kernel-v0-ab-20261217/matrix.txt`). H is the best combined option in this fixture: 0.598 ms JS / 0.564 ms Python versus A 0.776/0.880 ms. Cached-top alone is slower than A for both. B predecode roughly doubles action bytes. This ranks hypotheses for follow-up; it does not select a general layout.
- **PMU:** a separate 100-parse receipt (`kernel-hw-counters-20261217/`) reports runtime→H: JS 919.6→914.4 M instructions and 331.7→255.4 M cycles; Python 896.4→870.1 M instructions and 322.0→236.4 M cycles. Generic `cache-misses` rose 12,953→20,238 JS and 10,068→15,029 Python. Within that run, time/cycles improved much more than instructions; this does not prove a transferable reduction in physical instructions, and generic cache events are not L1 hit counts.
- **Unary closure:** one matched five-sample run, same process/binary, powersave and unpinned (`f2-unary-closure-matched-20261217/`). Kernel H→closure H p50: 599,079→526,436 ns JS (12.1% faster) and 554,683→537,076 ns Python (3.2% faster). Logical steps/counters and allocation bytes are unchanged. Procedural/closure ratios are 0.319×/0.248×, still below the 0.5× gate. Keep it an opt-in candidate, not a selected representation.
- **Direct codegen:** specialized dispatch beat generic LR on one fast-core workload but not the procedural recognizer; the procedural/direct ratio passed on CPU 6 (0.792 JS/0.574 Python) and failed on CPU 14 (0.449/0.363). Stress source/compile scaling is also poor: >2.1 MB release compile exceeded five minutes and was stopped; a synthetic K120 module was 3.99 MB. This is an upper-bound experiment against generic LR, not evidence to adopt per-state code generation.
- **Historical ratio reconciliation:** old `.318×/.252×` values in `e1-f2-opt-20261217` came from a different host state (a linker saturated CPU in the host snapshot). They are historical. The later closure run happens to yield similar ratios, but raw timings across these receipts are not comparable. F2 remains open; no gate has been waived.

### 3.2 Likely causes versus hypotheses

**Evidence-backed:** (a) generic execution performs about 2.5–2.6 logical actions per token on these grammars; (b) specialized/sidecar options can remove some decode/dependent work but predecode consumes twice the action footprint; (c) current stack/action/goto/production path has serial dependencies in its source; (d) unit/single-symbol reductions are frequent in model grammar counts; (e) branch-prefix state is copied at GLR forks.

**Plausible but not established as the dominant/general cause:** dependent memory latency, action-kind decode, branch dispatch, table working-set misses, RHS stack access, or token representation. The PMU, A–H and direct-codegen samples do not isolate one transferable root cause. The current 0.5× gap cannot be assigned solely to table layout: removing grammar layers may reduce actions but risks changing syntax/event shape; direct codegen helps generic LR but still loses to procedural parsing and scales poorly.

### 3.3 Representation options worth retaining

1. **Execute a compact/shared-row table directly** rather than first serializing compact and then expanding to dense. Measure row occupancy, default/action frequency, random dependent reads, table bytes and lookup cycles on small and stress grammars. Risk: extra indirection/binary search; old compact binary-search probe was slower, so test a direct representation, not only a serialization-size claim.
2. **Hybrid hot/cold or shared-row encoding** only after access-frequency evidence: hot rows/cells may be dense/predecoded; cold rows/conflict/recovery metadata compact. This tests the cache tradeoff exposed by H without doubling every action. Keep the canonical logical table and reference executor unchanged.
3. **Grammar-level reduction factoring/macro metadata** as a separate axis from table encoding. Unit/single-symbol reductions account for a large share of model steps; the documented 29%/26% unit-elimination estimate is a projection, not an implemented win. Preserve observable nodes/fields/trivia through explicit macro-production metadata and prove limits/diagnostics/handoff equivalence.
4. **Specialize hot action classes, not every state** if PMU/code-size evidence supports it. Retain a generic slow path for conflicts, malformed tables, recovery and uncommon actions. Generated code must clear the slower-core gate and code-size/build budget.
5. **GLR persistent stack/GSS** only if representative ambiguous workloads show branch-clone cost matters. Compare copied bytes/slots and live memory, not just number of forks.

No requirement exists that the current candidate first be dominated before a distinct hypothesis is tested. Every candidate must instead have a different, falsifiable cost hypothesis and preserve the same logical action/accounting contract. Keep the already-verified optimized→reference handoff at the current logical state; do not build a new deoptimization framework absent an actual use case.

## 4. F3 / Stage 6 audit

### 4.1 What production does today

The production `parse_lexed_module` scopes an EventBuffer pool, walks the prepared real token vector, tries validated top-item reuse, calls `Frontend::parse_top_item_with_reuse` for fresh items, appends node children, creates a module root and runs one combined `validate_parse_invariants` traversal to check lossless widths/spans, schema IDs, and opaque-region data (`src/engine/frontend.rs`, `src/engine/events.rs`, `src/engine/tree/validate.rs`). Prior work removed duplicate walks and repeated per-item width scans; do not reintroduce them.

The JS frontend's actual fresh-item path is `JsParser → EventBuffer → event_buffer_to_green` (`src/engine/frontends/javascript/frontend.rs`). The generated `coretree_parser` and `coretree_reduce` remain under `grammar-dev`; the real-token adapter uses test schema/grammar (`tests/support/coretree_real_js_frontend.rs`). Generated GLR, configured missing-token insertion and forest resolution are valuable primitive evidence, but are not yet production JS recovery or parser behavior.

### 4.2 Construction, memory and digest facts

- Production P1 receipt: at 512 units, JS 191,120 source bytes allocates 12.61 MiB/parse with 92,699 allocations and 48,180 reallocations; Python 202,384 bytes allocates 13.57 MiB with 104,475 allocations and 51,764 reallocations. Peak live above baseline is about 6.06/6.51 MB, about 32× source; P2 scaling exponent is approximately 1.0 across 64–512 units. Allocation traffic, peak live bytes, RSS and retained tree bytes are distinct metrics.
- The current report attributes remaining allocation pressure largely to per-node `Arc` plus boxed-children allocations. This is the strongest production-representation lead. Test child-count distribution and inline-first `Empty/One/Many` or small-child storage against the existing representation; an inline payload can enlarge every node and regress broad nodes, so require allocation count, bytes, latency, Arc sharing, reclamation and long-history evidence.
- Direct CoreTree builder feasibility receipt is 257 nodes / 20,480 B retained estimate / 151,182 B allocated / 60,606 B peak extra at 128 operands. This used real JS tokens and a generated subset test grammar; a single timing sample is not qualification. The 94-byte JS profile (45 reductions/nodes, 44 event-buffer reuses, 181 events, 10,048 B cumulative capacity, 256 B peak capacity) and GLR clone counters are generated-path attribution, not production path metrics.
- Stage 1's SemanticTree scaling showed digest-byte slopes 1.84 JS / 1.64 Python on selected left-recursive shapes. C15 defers algorithm choice. The generated CoreTree reducer currently has no equivalent content digest; no production CoreTree data-processing amplification claim follows from the SemanticTree result.
- One concrete incremental cleanup candidate is `node_leaf_tokens_match`: its full-lex fallback constructs wrapper GreenNodes and clones `node.children` just to obtain a `Walk`. Replace only if fallback frequency/allocations justify a direct root-node walk. This is not the normal fast segment reuse path.

### 4.3 Contract and roadmap maturity

| Contract/area | Current state | Audit verdict |
|---|---|---|
| C1–C2 source/coordinates and lexical protocol | Strong shared APIs, checked spans/token streams and real incremental lexer tests exist. | Implemented core slice; language scanner/checkpoint parity still language-specific. |
| C3 schema/grammar/projection | `LanguageSpec`, parse plans and binding prototype exist. Production JS node schema is not bound to generated grammar. | Partial; generated test grammar is not a production language grammar. |
| C4 events/ambiguity/budgets | Production events/status/budgets exist; generated slice has bounded GLR/forest/resolver primitives. | Partial; generated semantics are not registered in production. Also resolve C4's zero-allocation Outline wording against `Engine::ParsePlan::Outline`, which currently builds a tree/token vector, versus legacy streaming `parse_outline`. |
| C5 persistent lossless tree | Arc Green/CoreTree, width-based spans, event materializer and validator are active in production. | Strong substrate; allocation traffic and API/shape coverage remain. |
| C6 incremental | Production incremental lexer/session, conservative validated top-item/statement reuse, P3/P4 evidence. | Partial; not arbitrary generated state continuation or changed-item LR checkpoint reuse. |
| C7 recovery | Production procedural recovery plus selected generated missing-token/sync primitive. | No broad cross-backend recovery parity yet. |
| C8/C12 limits and qualification | Budgets and architecture/test suites are extensive; P1–P5 pass only the named production workloads; E1 F2/F3 remain open. | Do not turn local passes into overall Tree-sitter-class readiness. |
| C11 selective requests/ranges | FullSyntax/Surface/Outline and included-range/yield APIs exist. | Semantics/coverage/cost need language qualification; distinguish query filtering, materialization selection and recognition skipping. Explicitly reconcile the engine Outline representation with the legacy zero-CST outline contract. |
| C13–C15 kernel handoff, binding, identity | Exact state-handoff tests, versioned binding checks, explicit identity/reuse distinctions. | Preserve; no new hash/deopt framework warranted. |

`docs/CORE-DESIGN.md` correctly keeps backend selection reversible and per qualified plan; it treats generated LR-family parsing as an initial hypothesis and retains procedural/event backends and the specialized outline path. PEG/packrat is not recommended as a default, but no broad backend bake-off has established a winner. The generated-LR preference is not yet a runtime decision. `tests/architecture_rules.rs` enforces dependency/unsafe/file-size boundaries, but architecture checks do not prove grammar equivalence, projection semantics or parser performance.

## 5. Cross-critique: corrections to keep in all future reports

- Say **“generated CoreTree test-adapter/feasibility slice using real JS tokens,”** not “production generated JS parser.” Production JS remains procedural.
- Distinguish dense 32-bit action-code matrices from the optional 64-bit predecode sidecar; do not report the compact serializer as the executed runtime table.
- Name the comparator and core class for every codegen win. A win over generic LR is not a win over the procedural parser; CPU 6 pass does not erase CPU 14 fail.
- Keep A–H and closure timing as exploratory. H reduced cycles in one PMU run but barely changed instructions and increased generic cache-miss counts; there is no proven general “fewer physical steps” result.
- Keep SemanticTree digest slopes separate from CoreTree. Keep total allocated bytes separate from retained/peak memory.
- The generated GLR/recovery/incremental fixtures validate their bounded test contracts only. They do not qualify production recovery, arbitrary ambiguity semantics or generated-state reuse.
- Do not combine P1 production FullSyntax throughput with the E1 generated-LR-vs-procedural ratio; they answer different gates.

## 6. Decisions and next work packages

### Decisions to preserve

1. Keep procedural JS/Python frontends and the production CoreTree/session as the default.
2. Keep generated LR/GLR behind `grammar-dev`; no migration or contract freeze until F2/F3 gates pass.
3. Keep the logical-state handoff and exactness harness; do not add another deoptimization layer.
4. Keep production tree/source/lexer/recovery/incremental contracts authoritative. Hashes, compact serialization, branch counts and benchmark proxies are not substitutes for exact content/tree/eligibility checks.
5. Keep the F2 gate unchanged at `>=0.5×` on matched procedural comparison; do not interpret any current one-run candidate as passing.

### Parallel work packages (Stages 1–5 stay closed)

**F2 — representation/execution (parallel with F3).** Reuse the existing matched harness and predeclared protocol. First run the best closure/H candidate against procedural on identical corpus/table hashes across a fast and slower core class with enough repetitions and host snapshots. If it fails, do not keep instrumenting the same variant; select one distinct hypothesis: direct execution of compact/shared rows or hot/cold hybrid, or grammar-level reduction factoring. For the chosen candidate report wall time, instructions/cycles/cache events, table/code size, build cost, actions/token, and exactness—including invalid transitions, recovery, GLR and mid-parse optimized→reference handoff. **Acceptance:** repeatable `>=0.5×` procedural ratio on both core classes with no hidden compile/code-size regression; otherwise leave F2 open and retain procedural default. The logical-state handoff is already verified; do not add a second deoptimization framework.

**F3 P0 — establish production-schema vertical slice.** Bind a declared real production schema/grammar subset through the actual frontend boundary, initially opt-in, with the procedural parser retained as oracle. Keep the scope bounded; full ECMAScript is not a prerequisite. Distinguish real lexer input from using a test grammar. **Acceptance:** actual source → production lexer → generated parser → CoreTree, source-yield/tree-schema parity for the declared subset, and fail-closed behavior outside it.

**F3 P0 — recovery, ambiguity and limits.** Differentially compare valid/malformed/conflicting inputs against production semantics where those semantics are defined. Verify statuses, diagnostics, exact spans, missing/error nodes, synchronization to the next valid item, all accepted forest alternatives, resolver validity, and branch/recovery/work budgets. Do not treat one matching recovery status as general parity.

**F3 P0 — generated incremental execution.** Reparse changed regions with real generated parser entry/exit-state evidence; do not count Arc-sharing of unchanged siblings as parser-state reuse. Compare each revision with a fresh full parse, including lexer mode/checkpoints, lookahead/context, recovery/ambiguity state and boundary guards. Retain/release snapshots and measure reclaimed versus live bytes.

**F3 P1 — projection and included-ranges.** Recommended resolution: reserve the zero-CST/token-vector promise for legacy `parse_outline` Rich Outline, as `CORE-DESIGN.md` §4.5 already describes; document or rename `Engine::ParsePlan::Outline` as a CoreTree-producing projection unless/until a streaming sink is implemented. Do not silently weaken the legacy contract. Then qualify Surface/Outline cuts and PhysicalSource/VirtualDocument/SelectedRanges semantics with per-language cut contracts, source maps, gaps, UTF-8 boundaries and context-sensitive declaration/doc behavior. The API exists; language-specific correctness and cost remain the work.

**F3 P1 — scaling and representation.** Reuse current production allocation evidence first; test one small-node storage or event-materialization candidate at a time. Measure flat/deep/left-recursive, malformed, ambiguous, recovery and incremental histories; separate allocator traffic, retained bytes, peak live/RSS, tree walk/query work and source-copy cost. Acceptance requires linear/declared scaling, correctness, Arc sharing and reclamation with no regression in large-child cases.

**F3 P1 — backend comparison.** Compare production procedural, generated candidate and Tree-sitter on the same source corpus, language coverage, output contract and included work (lexing, recovery, tree construction, incremental edits). Do not compare recognizer-only time to end-to-end parse or claim a general replacement win from the generated test grammar.

F2 and F3 can progress independently. A passing P1 production threshold does not waive E1 F2/F3; likewise an F2 optimization does not close generated-backend correctness or projection gaps.

## 7. Audit limits and reproducibility

This was a read-only source and receipt audit using multiple independent specialist lanes, cross-critique and a synthesizer. No benchmark, cargo test, allocator run, or production implementation change was performed for this report. Historical receipts have different host conditions; per-receipt values are cited only within their stated scope. Several receipts and source files are local workspace artifacts; rerun only the exact follow-up selected in §6 under `docs/CORE-PERF-METHODOLOGY-20261217.md`. This report does not declare the framework production-ready or close F2/F3.
