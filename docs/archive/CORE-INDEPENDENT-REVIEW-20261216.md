# CORE-INDEPENDENT-REVIEW-20261216 — Full Independent Reviewer Memos

Reviewer subagent: `reviewer`; model: `openai-codex/gpt-6.3-astra` (thinking high); read-only.
Repository revision reviewed: `b4ce57932f62f00f770159a184792d6149294253`.

This file preserves the complete independent reviewer outputs. Round 1 was produced without access to the main-agent proposal. Round 2 critiqued the main-agent proposal after Round 1.

---

# Phase 12 — Independent Core Engine Foundation Review

**Repository:** `code-outline`  
**Reviewed revision:** `b4ce57932f62f00f770159a184792d6149294253`  
**Method:** Read-only source, documentation, historical receipt and comparative architecture review. No builds, tests, benchmarks, or implementation changes were performed. No main-agent proposal was consulted.

## Summary

**Recommendation: build a shared parsing infrastructure with independently selectable execution and representation layers, not a mandatory common parser runtime or mandatory syntax tree.** Preserve the existing streaming outline implementation as a first-class execution strategy. Develop an opt-in, lossless, incrementally reparsable syntax engine using a hybrid of hand-written grammar procedures, generated syntax metadata, contextual lexical infrastructure, and persistent immutable trees. Establish an explicit path toward sharing grammar decisions across projections, but require evidence before replacing any specialized parser.

The repository has demonstrated substantial indexing advantages and unusually strong JS/TS structural fact extraction on its measured workloads. It has **not** demonstrated a general-purpose parsing engine competitive with Tree-sitter on equivalent syntax, incremental editing, recovery, or grammar-development workloads. The distinction is critical: the earlier architecture answers the indexing problem well; Phase 12 introduces a materially different problem.

The most important architectural risk is not choosing the wrong tree representation. It is creating a framework that nominally supports all modes while permitting each language agent to implement a different source model, lexer state model, recovery algorithm, incremental correctness policy, and interpretation of selective execution.

---

## 1. Evidence-based audit

For brevity, `A/` below means `.cache/code-parser-20261215/`. Historical phase directories are dated `20261216`.

### 1.1 What exists today

The production architecture is roughly:

```text
&str + Language
    │
    ├── parse_outline
    │     ├── language-specific streaming lexer/cursor
    │     ├── language-specific declaration recognition
    │     └── ParseResult: ranges, scopes, docs, diagnostics
    │
    └── analysis::analyze [analysis feature, JS/TS]
          ├── complete buffered token vector
          ├── recursive-descent fact grammar
          ├── direct resolver or buffered event replay
          └── facts, CFG, source identity, diagnostics, stats
```

`unified::analyze` is a **dispatch facade**, not an alternative parsing algorithm. `Profile::Outline` takes the first path; other profiles take the second, currently only for JavaScript and TypeScript (`src/unified.rs:35–63`).

There are three distinct concepts that must remain distinguishable:

1. Rich indexing outline.
2. `analysis::Profile::Outline`, which emits declaration facts through the deep parser.
3. A future syntax-only or partial-syntax parse.

They are not interchangeable.

The current HEAD differs from the `v0.1.0` release only by the handoff document. The release is therefore an appropriate immediate source-level preservation baseline. The downstream integration is a separate experimental worktree, not evidence that every downstream change has been merged upstream (`docs/HANDOFF-20261216.md:82–110`).

### 1.2 Public contracts that constrain Phase 12

| Contract | Present behavior | Implication |
|---|---|---|
| Language dispatch | Eleven public `Language` variants; all handled by `parse_outline` | Preserve the public entry point and no-fallback behavior. |
| Source | UTF-8 `&str`, maximum `u32::MAX` bytes | Do not silently introduce character offsets, normalization, or truncation. |
| Outline ranges | Half-open byte ranges into the original source | Syntax node ranges cannot automatically substitute for declaration or signature ranges. |
| Scope identity | `ScopeId` indexes the declaration vector | Reordering declarations is observable and can change downstream relationships. |
| Documentation | Optional preceding span plus separate owner-bound raw Rust fragments | A generic leading-trivia attachment policy cannot replace this contract. |
| Diagnostics | Outline exposes a single `UnclosedDelimiter` variant | Rich recovery requires a new contract rather than silently changing old diagnostics. |
| Deep analysis | Public facts, event types, capabilities, representations, evidence, validator and statistics | Preserve much more than high-level JSON category counts. |

References: `src/lib.rs:28–90,94–170,186–204`; `src/analysis/mod.rs:1–24`; `src/analysis/types.rs:5–34,388–411`.

The public surface is also larger than it initially appears. `frontends::js_ts::lex` exposes a scanner and token-related APIs publicly, while `analysis` publicly exposes events, sinks, interners and validators. An internal reorganization that changes these module paths can break consumers even if `parse_outline` remains unchanged.

The current `Language` and result enums are exhaustive. Adding new variants should be treated as a source compatibility decision, not merely a registration operation.

### 1.3 Shared infrastructure is real but narrow

- `src/lexer/mod.rs:8–77` provides a small token ABI and a four-slot streaming cursor.
- `src/grammar.rs:11–155` contains primarily JS/TS predicates, not a language-neutral grammar framework.
- `src/scan.rs` contains JS-oriented lexical utilities, including quoted strings, numbers, interpolation and punctuation scanning.
- `src/span.rs:5–31` provides the analysis/lexical `Span`; the outline API has a separate `TextRange` implementation in `src/lib.rs:56–91`.

One noteworthy design hazard: `Cursor::peek` silently clamps requests above three to three (`src/lexer/mod.rs:52–54`). This is acceptable only under an established private calling convention. It is a poor foundation for arbitrary future grammars because a new predicate can silently receive the wrong token.

The source models also have different guarantees:

- `TextRange` has private fields and checked slicing.
- `Span` has public fields and `is_valid` checks only ordering and length, not UTF-8 boundaries.
- Outline tokens use `usize` positions.
- The canonical JS scanner converts offsets to `u32` using saturation (`src/frontends/js_ts/lex/engine.rs:353–358`).
- `analysis::source_identity` computes a deterministic FNV-1a fingerprint and saturates length (`src/analysis/types.rs:398–411`).

These are not interchangeable invariants. A single internal checked coordinate model is warranted; forcibly aliasing the existing public types is not.

### 1.4 The language frontends are meaningfully different

| Frontend | Existing specialized behavior | Foundation requirement |
|---|---|---|
| Rust | Explicit delimiter storage, declaration scopes, owner-bound doc fragments, attributes | Token-tree handling, raw text, nested delimiters, edition/context policy |
| C/C++ | Declarator collection, macro heuristics, template-angle disambiguation, preprocessor-aware behavior | Contextual ambiguity, configurable preprocessing policy, no assumption that braces alone identify parse regions |
| C# | Member and local recognition, language-specific literal handling | Multiple string modes, nested declarations, contextual keywords |
| Java | Records, annotations, field declarators, anonymous class recovery | Declaration-vs-expression and body ownership rules |
| Go | Methods associated with receiver types; grouped declarations | Deferred association, newline/semicolon policy |
| Python | Indentation-based suites and nested item parsing | Stateful layout lexer, indentation checkpoints, logical vs physical newlines |
| JS/TS | Regex/JSX/template state, ASI, destructuring, typed syntax | Parser-directed scanner modes, token reclassification and split/join |
| Vue/Svelte | Extraction and offset remapping of script islands | Embedded-language regions with explicit host/child coordinate mapping |

Representative references: `src/rust.rs:11–15,537–571`; `src/c/declarators.rs:5–83`; `src/cpp/templates.rs:102–132`; `src/csharp/locals.rs`; `src/java/mod.rs:238,454`; `src/go/mod.rs:9–12,384–417`; `src/python/mod.rs:67–91,136–175,291`; `src/component/mod.rs:53–149`.

The component parser is presently a script-block extractor. It searches textual tags, determines a script format into an unused `_ts` variable, then invokes the same JS/TS outline parser. This is not an established full HTML/Vue/Svelte grammar or embedded-language editing model.

A reusable core must accommodate these differences without requiring a hypothetical universal token vocabulary or universal brace-based execution plan.

### 1.5 JS/TS: what the pilot unified and what it did not

The pilot successfully consolidated a significant portion of lexical behavior:

- Shared canonical scanner with comment, literal, regex, JSX, template and operator handling.
- Lazy outline adapter with a small pending-token array.
- Buffered deep adapter that omits comments while preserving line-break information.
- Shared selected grammar predicates.
- Separate rich outline and semantic fact grammars.

References: `src/frontends/js_ts/lex/{engine,adapters}.rs`; `docs/PILOT-UNIFY-JS-20261216.md:14–58`.

It did **not** establish a context-independent, lossless, fully restartable token stream suitable for a syntax engine.

Specific reasons:

1. JSX is currently an opaque lexeme (`engine.rs:180–193`).
2. Templates are scanned as units and deep interpolation analysis re-tokenizes substrings and shifts spans (`deep/parser/expr.rs:906–945`).
3. Regex and JSX eligibility depend on local scanner state; the punctuation heuristic excludes a fixed set of prior tokens (`engine.rs:278–305,379–381`).
4. The outline and deep token adaptations intentionally differ.
5. `skip_balanced` constructs a separate scanner with assumed initial lexical conditions. It is a useful prototype, not an incremental checkpoint protocol or demonstrated replacement for production skipping (`engine.rs:314–350`).
6. The deep grammar has arbitrary indexed lookahead and forward searches for matching tokens (`deep/parser/mod.rs:602–634`). A fixed-size streaming cursor cannot be substituted mechanically.

The distinction between scanner and parser context matters for cases such as:

```javascript
if (ready) /}/.test(value);
const value = numerator / denominator;
```

A preceding `)` is not by itself sufficient to distinguish statement-start regex from division. This example is a proposed adversarial fixture, not a newly executed failure report.

### 1.6 Deep engine and performance pressure points

The deep engine has useful separation of semantic events from fact materialization, but it remains tightly coupled to the TS/JS grammar.

- `Direct` still constructs the whole token vector.
- `EventStream` and `SelectiveIr` construct an intermediate event buffer and then replay semantic events through the resolver.
- The structural events in this representation are not a lossless syntax tree.
- `analysis::Profile::Outline` also constructs the whole lexical vector.

See `src/analysis/mod.rs:40–112`, `src/analysis/sink.rs`, `src/analysis/events.rs:1–88`.

Important hot paths or candidates for profiling:

| Site | Cost or risk |
|---|---|
| `analysis/types.rs:398–411` | Full-source hashing before analysis; inappropriate as a mandatory cost for every incremental edit |
| `lex/adapters.rs:18–105` | Whole-file token allocation, including for deep Outline |
| `deep/parser/expr.rs:906–945` | Re-tokenization and span adjustment for nested template interpolation |
| `deep/parser/mod.rs:602–634` | Repeated forward delimiter matching may multiply work on adversarial shapes |
| `analysis/resolver.rs:47–89` | Reverse lexical-scope lookup; sensitive to depth and unresolved-name frequency |
| `analysis/validate.rs:139–157` | Repeated scans over CFG blocks for each function; potentially quadratic validation |
| `analysis/evidence.rs:59–72` | Normalizes an entire raw snippet before truncating to the preview limit |
| `go/mod.rs:384–417`, `js_ts/outline/members.rs:30–45` | Owned text operations in otherwise span-oriented parsing |

These are source-derived cost hypotheses unless explicitly measured below. A new framework must not optimize them speculatively by imposing more expensive global data structures.

### 1.7 What the benchmarks actually establish

| Evidence | Reported result | Scope and caveat |
|---|---|---|
| Phase 7 all-13 extraction | 83,302 files, 1,418.3 MB; 232.63 → 17.70 s, **13.14×**; parser sum 157.57 → 5.33 s | Legacy Tree-sitter-based extraction vs specialized new integration. One sequential baseline/new run per corpus; workloads and outputs differ. |
| Phase 7 peak memory | Linux-C PSS 180.8 → 99.8 MB; VSCode 144.5 → 34.7 MB | Extraction-process measurements, not equivalent lossless syntax implementations. |
| Phase 8 Track B | Compared direct, events, compact AST, selective representations | Five bounded TS fixtures and experimental event-derived arena representation; no persistent lossless CST or edit workload. |
| Phase 9 oracle | 11,464 files, 74,196,250 bytes; extremely high exact structural-key agreement | Selected JS/TS corpora. Does not validate complete syntax, binding targets, CFG fidelity, JSX/TSX, or project semantics. |
| Phase 10 allocator | Streaming outline 224.1 KiB peak/3.83 MiB total; legacy facts Outline 6,160.1 KiB/67.99 MiB; Full 16,693.6 KiB/211.63 MiB | VSCode dev, one pass, counting allocator, excludes source and some memory domains, drops results per file. |
| JS pilot | Outline 350.5 → 348.0 ms; Full 1437.8 → 1205.9 ms; facts Outline 503.8 ms | One paired experiment, best of two passes per mode, contended host. No reliable estimate of the small outline difference. |

Sources: `A/phase7-20261216/performance/ALL13-EXTRACTION-REPORT.md:3–7,25–34`; `A/phase8-20261216/track-b/TRACK-B-REPORT.md:9–49,66–114`; `A/phase9-20261216/REPORT.md:118–149`; `A/phase10-20261216/REPORT.md:76–100,190–196`; `docs/PILOT-UNIFY-JS-20261216.md:90–97`.

I inspected the surviving pilot `final/performance/*.summary.json` files. The numerical timing claims correspond to their `best_ms` fields. The outline difference is approximately **0.7%**, which must not be treated as a statistically demonstrated optimization.

The earlier extraction advantage is important enough to make preservation a release gate. It is **not** a 13× performance target for a lossless full-syntax competitor under equivalent workloads.

### 1.8 Correctness evidence: strong, but narrower than the headline

I independently aggregated the five surviving Phase 9 `qualification/*/compare.json` summaries:

| Category | Engine | Oracle | Exact matches | Extra / missing |
|---|---:|---:|---:|---:|
| References | 1,206,706 | 1,206,705 | 1,206,702 | 4 / 3 |
| Members | 795,108 | 795,112 | 795,108 | 0 / 4 |
| Calls | 636,746 | 636,750 | 636,746 | 0 / 4 |
| Operations | 1,234,716 | 1,234,715 | 1,234,710 | 6 / 5 |

The five summaries report no files missing from either side. These totals agree with the historical report.

Crucially, the comparison keys for references are **name span and access**, not resolved declaration identity. CFG edges are not a category in that independent comparison. The result is strong evidence for hit location and structural classification, not for full semantic accuracy (`A/phase9-20261216/REPORT.md:120–147`).

There are real technical boundaries:

- The pilot's post-unification fact parity covers **9,631** files, not the complete Phase 9 11,464-file qualification set. The 1,833-file VSCode heldout selection is absent from that parity receipt.
- The four pilot fact summaries total 54 token-count-only differences, zero fact differences and zero diagnostic differences.
- The pilot's 18,591-file rich-outline parity is a comparison with the old outline parser, not a completeness oracle.
- The deep Outline representation matches only **21,573 of 39,649 matched names' declaration ranges (54.41%)** in `final/parity/contract-vscode-dev.json`. It lacks the fields needed for 39,822 signatures and 10,863 documented declarations.
- Phase 8's C++ independent qualification covered only some clean-compiling files. CLI11's qualified comparison reported 90.5% recall; fmt raw recall was affected by normalization and macro-spelling issues. Large Linux/Chromium build-database coverage was unavailable.
- Phase 8 explicitly classifies remaining JS misses, including function-body/member declarations, computed names and ambient module behavior.

See `A/phase8-20261216/REPORT.md:42–68`; `A/pilot-unify-js-20261216/final/parity/`; `docs/PILOT-UNIFY-JS-20261216.md:72–115`.

**Do not infer that the existing grammars constitute complete syntax coverage merely because the measured fact categories are accurate.**

### 1.9 Robustness and recovery status

The historical robustness work is valuable:

- Phase 7 reports 1.5 million deterministic mutations and sixteen adversarial workloads, including extremely deep delimiters, Unicode identifiers, large comments and dense declarations.
- It discovered and fixed actual Rust EOF bounds and Go non-progress defects.
- The deep audit documents two previously quadratic scans with dramatic generated-input performance failures (`A/phase7-20261216/audit/DEEP-SOURCE-AUDIT.md:62–75`).
- Phase 9's pathological-input table explicitly records `halted=1` for deep parentheses, blocks and arrays, despite zero validation errors.
- The pilot's surviving mutation summary records 10,000 cases and zero errors.

That is **not** yet a complete resource-safety or recovery argument.

Static review identifies these specific concerns:

1. `MAX_DEPTH=192` and a diagnostic cap exist in the deep parser, but `step()` is charged at statement entry, not at every scan or token operation. Its `16 × source length + 4096` threshold is not a comprehensive work bound (`deep/parser/mod.rs:14–15,59–61,99–125,175–180`; `decl.rs:9–30`).
2. Template scanning is mutually recursive before deep parser depth guards apply (`src/scan.rs:177–218,307–320`). JSX braced expression scanning also has recursive paths (`lex/jsx.rs:12–22,145–228`).
3. Outline frontend recursion is not governed by the deep parser's budget. Examples include Python's nested suite handling and recursive JS module/item parsing.
4. The outline adapter does not automatically convert every canonical lexical diagnostic into an outline diagnostic.
5. `quoted_is_closed` checks the last byte against the opening quote, while scanning can consume an escaped final quote and end at EOF (`src/scan.rs:92–114`). This deserves a targeted malformed-input fixture.
6. JS whitespace recognizes U+2028/U+2029 as line breaks, while `scan_line_comment` and outline `line_break_between` examine CR/LF only (`engine.rs:122–130`; `scan.rs:331–337`; `outline/mod.rs:91–96`).
7. Validation checks many useful structural invariants, but `Span::is_valid` does not demonstrate code-point alignment, correct ownership, or correspondence to the supplied source identity.

These are identified review risks, not claims of newly reproduced crashes.

### 1.10 Reproducibility and verification gaps

The archive is particularly important here. `A/README.md:3–9` and `docs/HANDOFF-20261216.md:65–80` explicitly describe removal of source corpora, temporary probes and build artifacts. The archive is locally excluded from Git; `git ls-files .cache` returned zero.

Therefore, an agent on a fresh clone does not inherit the full qualification system.

The archived summaries are legitimate evidence of historical experiments, but cannot by themselves establish clean-room reproducibility. Moreover:

- `src/frontends/js_ts/lex/mod.rs:124–128` silently succeeds without `PILOT_LEX_CORPUS`.
- Its corpus sweep prints differences rather than enforcing a frozen allowlist (`:194–204`).
- `tests/unified_profiles.rs` mainly compares facade calls with the underlying implementation that the facade dispatches to. This verifies routing but does not supply an independent grammar oracle.
- Pilot lexical receipts show nonzero lexical differences even where final outline parity is exact.
- The raw corpus-selection and oracle/toolchain reconstruction requirements must be treated as a prerequisite to invasive migration.

---

## 2. Strengths

- **[S1] A valuable and measured fast path.** The Phase 7 extraction results, Phase 10 allocation measurements, and pilot rich-outline differential all favor retaining a distinct low-materialization execution route.
- **[S2] Strong existing application contracts.** Exact byte ranges, declaration-index ownership and raw documentation fragments preserve information that a generic symbol list would lose.
- **[S3] A useful separation between semantic emission and fact consumption.** Direct and replay representations already provide an experimental seam for measuring intermediate representation costs.
- **[S4] Concrete evidence for lexical sharing without immediate grammar replacement.** The pilot's four fact parity summaries and two outline parity summaries demonstrate that a major shared implementation change need not alter the measured outputs.
- **[S5] Proven value of adversarial testing.** Historical generated fixtures exposed asymptotic defects invisible on ordinary corpora. This is a strong precedent for a foundation-wide complexity qualification suite.

---

## 3. Weaknesses and critique of inherited decisions

### [W1] FATAL to an unconditional unified-parser migration: contract equivalence is demonstrably false

`docs/PILOT-UNIFY-JS-20261216.md:99–115` and the preserved `contract-vscode-dev.json` show that deep declaration emission cannot presently substitute for rich outline emission.

A single grammar can be a useful future objective. It is not justified as a prerequisite for Phase 12. Replacing specialized execution now would risk breaking useful, precisely measured behavior to satisfy an architectural aesthetic.

### [W2] MAJOR: “No CST / no incremental” was a workload decision, not a general engine principle

The original argument is appropriate for batch indexing (`A/phase7-20261216/architecture/CODE-INTELLIGENCE-ARCHITECTURE.md:97–112`). It becomes inadequate when the product explicitly wants syntax navigation and interactive edits.

Conversely, a syntax tree should not become mandatory simply because Phase 12 introduces it. Representation choice and execution choice must remain independent.

The Phase 8 compact AST experiment did not evaluate a modern persistent green tree, compressed trivia, source-backed leaves, incremental path copying, or repeated edit/query workloads.

### [W3] MAJOR: shared lexical primitives do not establish a canonical grammar

`src/grammar.rs` contains a useful selection of predicates, but much grammar policy still exists separately in the outline and deep implementations. Adding a third syntax grammar will amplify divergence unless coverage, ownership and shared production obligations are explicit.

The correct challenge is not “can we delete one parser immediately?” It is “how do we prevent the next 500 grammar changes from silently diverging across three paths?”

### [W4] MAJOR: current scanner state is insufficient as an incremental contract

The scanner's regex, JSX and pending newline behavior, plus separate template and embedded scanners, require explicit restart and dependency semantics. Restarting at an unchanged delimiter with default assumptions is not sufficient.

A shared lexer must support parser-supplied lexical goals or equivalent context. A universal autonomous token stream is not a safe assumption.

### [W5] MAJOR: an existing step counter is not an engine-wide resource policy

The current guards do not encompass all recursive lexical paths, arbitrary lookahead, heap growth, CFG materialization, or future speculative parsing.

“Zero panics on historical fuzz” does not establish bounded stack, memory, or work for a new frontend written independently by another agent.

### [W6] MAJOR: diagnostics and validation cannot currently distinguish every partial-success state

`src/lib.rs:147–165`, `src/analysis/validate.rs`, and Phase 9's halted pathological results show that structural validity and completeness are different properties.

A parser that returns structurally valid but incomplete results must not be mistaken for a fully recovered parse. In particular, silent recovery must not be a cheap way to improve benchmark success rates.

### [W7] MAJOR: current evidence is insufficient to select a universal grammar backend

No inspected experiment compares equivalent lossless hand-written parsing, generated LR/GLR parsing, and incremental edit reuse under controlled output contracts.

Phase 10 primarily evaluates sharing and dispatch around existing implementations. It does not decide between those architectures.

### [W8] MAJOR: verification is not yet an independently runnable frontend-development platform

The report archive, optional lexical sweep and small facade fixtures are insufficient for distributed language development.

The project needs versioned corpus manifests, reproducible tools, machine-enforced conformance suites, oracle adapters, and independently frozen expected outputs before multiple agents can safely change language frontends.

### [W9] MINOR, but consequential if ignored: feature and API boundaries are misleading

`Cargo.toml:14–23` declares `outline = []`, but the outline modules and API are compiled unconditionally. The feature is not an actual implementation gate. The analysis feature also brings in serialization dependencies even though `serde_json` does not appear in the inspected `src/` implementation.

`src/lib.rs:3–5` retains stale experimental-frontend documentation; `src/analysis/mod.rs:22–24` still describes the engine as independent of the crate that contains it.

Avoid building Phase 12's compatibility matrix on these names without auditing actual compiled surfaces.

---

## 4. Comparative architecture assessment

### 4.1 Tree-sitter-style declarative grammar and LR/GLR runtime

**Model:** Grammar DSL → generated parser tables and lexical transitions → runtime stack(s), contextual lexing, error recovery and reusable syntax subtrees.

Tree-sitter's grammar guidance explicitly favors LR(1)-friendly grammars while allowing GLR ambiguity handling. Its external scanner specification requires complete scanner state serialization for editing and ambiguity. Its runtime tracks parse state, lexical/lookahead dependencies, errors, fragility and changed regions.

**Advantages**

- Shared grammar format and generation tooling provide consistency across independently developed languages.
- Generator-time conflict detection exposes classes of grammar mistakes.
- Incremental subtree reuse is integrated into parse-state validation, not merely text matching.
- Strong precedent for editor-oriented recovery, embedded ranges and generalized ambiguity.
- Declarative grammar changes can generate node metadata and machine-readable language descriptions.

**Costs and risks**

- Implementing and maintaining a production-quality LR/GLR generator, scanner generator, runtime stack management, conflict resolution, error scoring, incremental reuse and debugging tools is a substantial project in itself.
- Contextual external scanners and ambiguity policy remain language-specific.
- GLR branching and recovery paths require strict budgets and instrumentation.
- Arbitrary direct semantic actions cannot be committed eagerly on ambiguous parser branches.
- Body skipping and partial parsing require explicit grammar/runtime support. Discarding the resulting tree is not selective parsing.
- Tree-sitter's structure carries token lengths/padding and relies on source text for many operations. A repository-specific byte-for-byte lossless trivia API must be specified separately.

**Assessment:** An important competitor and a credible optional generated backend. Too risky as the only Phase 12 implementation commitment without a generator/runtime prototype.

### 4.2 Hand-written recursive descent/Pratt plus syntax events and green/red trees

**Model:** Language-specific parser consumes a contextual token source; emits structural events; a tree builder creates immutable, position-independent syntax nodes; a cursor provides positions and parent navigation; optional generated typed accessors expose language-specific syntax.

rust-analyzer provides a particularly relevant precedent: its parser event API is deliberately separated from tree construction, and its reparser uses guarded token replacement or enclosing-block reparsing. Roslyn provides an alternative precedent for immutable full-fidelity syntax, missing tokens and skipped text.

**Advantages**

- Closest migration path from existing Rust code.
- Good fit for contextual keywords, ASI, C++ heuristics, Python suites, Pratt expression parsing and explicit grammar fast paths.
- Grammar control is available for genuine selective execution.
- Recovery can be production-aware and preserve later high-value declarations.
- Persistent trees can be optional; direct outline and semantic sinks need not build them.
- No requirement for a large production runtime or dependency chain.

**Costs and risks**

- Hand-written grammars tend to drift without generated metadata, conformance checks and independent oracles.
- General left recursion and ambiguity require deliberate handling.
- Recursion and repeated speculative scans are easy to implement incorrectly.
- Marker/event rollback is subtle, especially with semantic side effects.
- Local reparsing requires language-specific correctness proofs about boundary state. A brace heuristic borrowed from Rust is unsafe for many other languages.

**Assessment:** Best primary implementation strategy for this repository, provided the framework enforces consistency and allows another backend later.

### 4.3 PEG / packrat

**Model:** Ordered choices with optional memoization of parse results by rule and position.

**Advantages**

- Readable, composable grammar rules.
- Useful for bounded recognition, embedded DSLs and difficult lookahead predicates.
- Packrat offers attractive asymptotic behavior under its memoization assumptions.

**Costs and risks**

- Ordered choice can make grammatical behavior depend subtly on rule ordering.
- Full packrat memoization can consume substantial memory.
- Context-sensitive parsing complicates cache keys and can invalidate simple complexity arguments.
- Incremental edits require dependency-aware invalidation of memoized results, including unsuccessful lookahead.
- Recovery and immediate semantic actions require additional policy.
- A universal memo table conflicts with the established outline memory model.

**Assessment:** Useful technique for bounded, measured subgrammars. Not the default execution engine.

### 4.4 Hybrid projection architecture — recommended

| Dimension | Recommended design |
|---|---|
| Source model | Borrowed contiguous text for batch; optional immutable snapshot/chunk interface for editing |
| Grammar | Hand-written procedural productions with generated language metadata and typed syntax accessors |
| Lexing | Language-owned restartable state machine, parser-directed goals, explicit trivia and token transformations |
| Outline | Existing specialized streaming path; shared productions only where parity is demonstrated |
| Full syntax | Opt-in lossless immutable tree, generated typed views |
| Facts | Direct semantic sink or separately measured syntax lowering; never assume a tree is necessary |
| Incremental | Validated reparse boundaries, persistent path replacement, conservative fallback |
| Recovery | Shared progress and budget machinery; language-specific synchronization and repair policy |
| Parallel frontend work | Versioned capability contract, language-owned modules and generated registries |
| Future generated parser | Pluggable at the recognition/output boundary, not a mandated replacement |

The key architectural distinction is:

> **Share source, state, invariants, grammar metadata and output protocols. Do not require every parser to perform identical work.**

---

## 5. Concrete proposed Phase 12 architecture

### 5.1 Boundaries

```text
Public compatibility APIs             New versioned engine API
           │                                      │
           └────────────── planning / capabilities ┘
                                  │
                     validated source snapshot
                                  │
                     frontend-owned recognition
                       /          │           \
             streaming        structural      semantic
              outline           events          events
                 │                 │               │
          rich ParseResult    tree builder       resolver
                                   │               │
                          immutable syntax    facts / CFG
                                   │
                        red cursor / typed views
                                   │
                      edit validation / reparse
```

Proposed logical modules, initially within one crate unless evidence warrants separate packages:

- `core::source` — validated coordinates, source identity, revisions, edits.
- `core::lex` — scanner and cursor protocols, checkpoints, lexical goals.
- `core::execution` — planning, capabilities, cancellation, work accounting.
- `core::recovery` — progress and bounded repair primitives.
- `syntax` — node representation, builder, cursors, typed views.
- `incremental` — edit mapping, restart/reparse selection, reuse validation.
- `frontends::<language>` — language policies, grammar, lexer, metadata, projections.
- `analysis` — semantic contracts, resolver, evidence and CFG.
- External development tooling — schema validation, generation, differential qualification.

Do not make the existing `parse_outline` call through a general-purpose heap-allocated planner.

### 5.2 Source and coordinate contract

Define one checked internal representation for byte offsets and ranges.

Requirements:

1. Validate length before producing any narrowed offsets.
2. Check ordering, bounds and UTF-8 boundaries at external interfaces.
3. Preserve original bytes, including BOM, CRLF and trivia.
4. Keep revision identity separate from a source fingerprint.
5. Distinguish byte offsets, physical line/byte columns and optional UTF-16 editor coordinates.
6. Make line indexing lazy and separate from outline execution.
7. Define embedded region mappings and range rebasing explicitly.
8. Preserve existing `TextRange` and `Span` through compatibility adapters.

Provide two implementation paths:

- **Batch:** borrowed `&str`, contiguous scanning with no snapshot copy or mandatory hash.
- **Editing:** immutable revision snapshot backed initially by a simple implementation, with an interface permitting structurally shared pieces/chunks.

A flat copied snapshot is useful for the first correctness prototype. It is not by itself evidence of efficient incremental editing: the benchmark must include snapshot construction and changed-text application.

Do not introduce rope dispatch into every byte read on the indexing hot path. Generic specialization or separate implementations should preserve contiguous fast scanning.

### 5.3 Lexical infrastructure

The central reusable contract should define operations, not a universal lexer.

Conceptually:

```text
input: source revision + byte position + lexical state + parser goal
output: token/trivia span + next state + diagnostics + examined extent
```

A frontend must specify:

- Complete restartable lexical state.
- Supported parser-supplied lexical goals.
- Trivia and line-break handling.
- Token split/join or reclassification behavior.
- Safe checkpoint rules.
- Maximum speculative lookahead or fallback policy.
- Conditions under which scanning can safely skip a region.
- Handling of malformed input and EOF.

A checkpoint needs more than a byte position. Depending on the language it may require indentation stacks, template or string modes, parser lexical goal, preprocessor or embedding state, pending newline information and contextual flags.

Where state becomes too large or its completeness cannot be established, mark the region non-restartable and widen the reparse. Do not silently reconstruct guessed state.

Use distinct cursor implementations where appropriate:

- Small bounded streaming lookahead.
- Lazy paged tokens with pinned marks and bounded rollback.
- Fully buffered tokens where measured to be justified.

Unbounded lookahead should be explicit and charged to a budget. No silent clamping or token loss.

### 5.4 Grammar ownership and generation

Do not confuse these artifacts:

1. **Language recognition grammar:** what input is accepted and how ambiguity is resolved.
2. **Syntax schema:** the node kinds, fields, token categories and valid child relationships.
3. **Projection semantics:** what to emit for outline, facts and CFG.
4. **Execution policy:** what is recognized, skipped, deferred or materialized.

For each frontend, require a small declarative schema covering:

- Stable language-local kind identifiers.
- Token spellings, contextual classifications and operator metadata where applicable.
- Named syntax nodes, fields and cardinalities.
- Entry points and supported dialects.
- Recovery synchronization metadata.
- Safe reparse entry points and state requirements.
- Projection coverage and explicitly opaque constructs.
- Grammar/schema version.

Generate deterministic Rust metadata, typed syntax accessors, validation tables and test templates from this schema. Use checked-in generated outputs or another reproducible development-only generation scheme; avoid requiring a generator dependency in the default published library.

**Important limitation:** a syntax schema is not a canonical recognition grammar. It cannot prove two hand-written parsers recognize the same input. Shared procedural productions and differential tests must address that separately.

For future languages, the default should be one grammar ownership boundary with explicit selective production paths. Existing specialized grammars are grandfathered until migration evidence exists.

### 5.5 Execution and selective parsing

Model the request as orthogonal dimensions rather than a growing enum of holistic profiles:

```text
Language / dialect
Entry point
Requested outputs
Recognition depth or selected regions
Representation / retention policy
Recovery policy
Resource limits
Optional previous snapshot and edits
```

The planner validates support and expands dependencies.

Examples:

| Request | Necessary behavior |
|---|---|
| Rich Outline | Invoke the established streaming route. No tree, resolver, whole-file token buffer or source hash. |
| Syntax Full | Recognize every supported production and retain all source bytes in the syntax representation. |
| Syntax Surface | Recognize headers and represent deferred bodies explicitly as opaque regions. |
| Selected Body | Parse a verified region under its contextual entry state; report missing external context rather than inventing it. |
| References | Recognize required declarations/scopes and reference-producing expressions even if some facts are not exposed. |
| Operations | Maintain needed resolution state even where the output omits binding rows. |
| Control Flow | Recognize control constructs and necessary expression boundaries; avoid unrelated fact tables. |
| Syntax + Facts | Attempt shared recognition only where equivalence and resource costs are measured. |

Three distinct optimizations must be reported independently:

1. **Recognition selectivity:** grammar rules not executed.
2. **Materialization selectivity:** facts/events/tree nodes not allocated.
3. **Retention selectivity:** results built transiently but not retained.

The existing deep engine demonstrates materialization selectivity. It does not establish proportional CPU savings among every non-outline profile; Phase 9 explicitly reports this uncertainty (`A/phase9-20261216/REPORT.md:49–65,200–215`).

Partial syntax must never masquerade as full syntax. An opaque region needs an explicit flag, byte range, reason and, where valid, a deferred entry-point descriptor.

### 5.6 Syntax representation

Prototype a source-backed persistent green tree:

- Immutable nodes keyed by language-local kind.
- Relative text lengths, not absolute source positions.
- Ordered children.
- Explicit trivia, tokens, missing tokens, skipped text and error nodes.
- Aggregate flags such as `contains_error`, `contains_opaque`, `context_sensitive`.
- Optional restart/reparse information stored only at selected boundaries.
- Checked aggregate sizes and child counts.

An owner snapshot binds the green root to the exact source revision. For source-backed leaves, a green token can store kind and width without owning a copied string, but the tree then **must not be interpreted independently of its snapshot**.

A red cursor supplies absolute offsets, parent context, siblings and traversal. Generated language-specific typed views wrap that cursor.

Required invariants:

- Concatenating non-missing leaves reproduces the original input exactly.
- Every source byte belongs to one leaf or explicitly represented skipped region.
- Sibling extents are ordered and non-overlapping.
- Parent lengths equal the sum of child lengths.
- Missing tokens are zero-width and distinguished from real tokens.
- A full successful supported-language parse has no unexplained opaque regions.
- Node identity is revision-relative; equal green structure is not occurrence identity.

Do not commit to `Arc` per token/node, a particular arena format, or a global interner yet. Compare at least a straightforward immutable-node implementation with a packed/chunked alternative. Measure both traversal and destruction, including deeply nested trees.

A flat arena may be excellent for one-shot parsing but a poor persistent representation if every edit requires copying the entire arena or retaining every previous generation.

### 5.7 Parsing events and semantic sinks

Use a dedicated syntax event protocol, separate from the current semantic `Event` ABI.

Needed capabilities include:

- Start/finish node.
- Consume raw token or accepted composite token.
- Record missing token.
- Record skipped/error region.
- Establish a forward parent or equivalent mechanism for Pratt/left-associated expressions.
- Checkpoint, rollback and commit for speculative alternatives.
- Attach diagnostics through a side channel.

The important rule is that speculative parsing must not commit declarations, bindings, scope changes, CFG edges or IDs to an irrevocable downstream sink.

Possible implementations include transactional local event segments, deferred semantic actions, or a separate semantic lowering pass. Benchmark these against the current direct resolver before choosing a default.

A syntax/event implementation optimized for every lexical token should not reuse a relatively large general-purpose semantic record merely for convenience.

### 5.8 Incremental algorithm

Start with **conservative validated regional reparsing**, not generalized arbitrary subtree reuse.

For an edit against revision `R`:

1. **Validate the edit.** Confirm the source revision, byte boundaries, ordering, replacement encoding and resulting maximum length. Specify whether multi-edits are in original or sequential coordinates.
2. **Construct revision `R+1`.** Preserve unchanged source pieces and derive a checked old-to-new mapping.
3. **Determine the lexical damage interval.** Expand around affected tokens, including adjacency, line-break-sensitive boundaries, previous-token continuation and scanner dependencies.
4. **Find a trusted restart checkpoint.** Restore complete scanner and parser entry context, not merely an enclosing brace.
5. **Relex until safe convergence.** Require matching tokenization and equivalent lexical context at a mapped unchanged boundary, with necessary lookahead dependencies accounted for. A fixed number of matching tokens is not proof.
6. **Choose the smallest approved reparse unit.** Examples might be an expression, parameter list, block, item list or script island. The frontend must declare whether the entry point is safe for the current change.
7. **Reparse and verify exit conditions.** Check expected token consumption, boundary validity, lexical/parser state, delimiter conditions, structural context and recovery status.
8. **Replace the subtree by path copying.** Reuse only unchanged, compatible subtrees. Rebase lazily through relative widths.
9. **Update diagnostics and derived tables.** Recompute diagnostics whose causal or recovery regions overlap the change; remap only proven-unaffected entries.
10. **Widen or fall back.** On uncertain state, declaration boundary changes, surviving syntax ambiguity, recovery contamination or budget exhaustion, retry a larger permitted ancestor or perform a complete parse.

Never treat unchanged byte text or matching FNV hashes as sufficient proof of syntactic reuse.

Critical dependencies include:

- Trivia and ASI in JavaScript.
- `/` classification and JSX/generic ambiguity.
- Indentation changes affecting following Python suites.
- C/C++ preprocessing and template interpretation.
- Host-language delimiters changing embedded script boundaries.
- Contextual keywords and edition/dialect changes.
- A preceding edit changing whether an unchanged token is part of a larger token.

The first incremental implementation should promise only **syntax equivalence to fresh full parsing**. Do not promise incremental resolver or CFG correctness from syntax reuse alone.

An unchanged function body can acquire different binding semantics when a declaration is introduced or removed outside the body. Whole-file semantic recomputation is a defensible first policy. Later introduce scope/dependency-based semantic invalidation under a separate equivalence gate.

### 5.9 Recovery and resource accounting

Introduce a private parse session with explicit counters and checked limits:

- Input bytes, tokens, inspected bytes.
- Parser steps and speculative work.
- Scanner and parser nesting.
- Pending marks and ambiguity branches.
- Syntax nodes, event bytes, fact rows and retained source pieces.
- Diagnostics stored and suppressed.
- Cancellation polling.
- Incremental retries and fallback work.

Every frontend loop must either advance a real input position, reduce bounded pending work, or consume a repair budget. Zero-width insertions require an explicit guard against repeating the same repair at the same parser state.

Recovery should be language-aware:

1. Insert an expected missing token when safe.
2. Delete or skip a bounded unexpected sequence.
3. Synchronize at a language-approved boundary.
4. Preserve subsequent declarations whenever possible.
5. Represent unconsumed material explicitly.
6. Terminate with an identifiable partial status when limits are reached.

A new result should distinguish at least:

```text
Complete
Recovered
Partial(reason)
Cancelled
Unsupported(request)
```

Do not retrofit those statuses into the existing `ParseResult` in a way that changes established behavior. Legacy compatibility adapters must retain their historical outputs; new APIs can expose richer status.

### 5.10 Multi-agent frontend development

The framework should make independent development operational, not merely organizational.

Each language owns a directory with:

```text
frontend manifest
lexical state and scanner
recognition grammar
syntax schema and generated accessors
outline projection
optional fact projection
recovery and incremental-boundary policy
language-specific fixtures and oracle adapter
capability declaration and limitations
```

Shared core ownership should include source validation, cursor protocols, session budgets, syntax building, edit mapping, conformance tooling and registry generation.

Rules:

- No language-specific keyword arrays in the generic core.
- No direct dependencies on sibling frontends except through a defined embedding contract.
- No independently invented span, edit or diagnostic types.
- Stable language-local syntax IDs; no central enum requiring concurrent edits for every production.
- Unsupported capabilities must return an explicit unsupported result.
- New language registration should require one isolated manifest change or a deterministic generated registry.
- Generated artifacts must be reproducible and diff-reviewable.
- Frontend changes must include a coverage declaration and differential fixtures.
- New feature combinations must not alter existing outline semantics.

A provider interface should be versioned internally before being published as a permanent plugin ABI. Rust dynamic plugin loading is not needed to achieve parallel development.

---

## 6. Experiments and acceptance gates

These are proposed gates, not results already achieved.

### 6.1 Gate 0 — Restore an executable baseline

Before substantial migration:

- Freeze `v0.1.0` as the immediate compatibility baseline.
- Reconstruct exact corpus revisions, deterministic selection manifests, content digests, exclusions and toolchain versions.
- Preserve the 13-corpus outline workload and all five Phase 9 JS/TS selections, including the 1,833-file heldout selection.
- Add a fresh independent holdout unknown to grammar implementation agents.
- Commit the small harnesses and reproducibility recipes; store large corpora externally with verified provenance.
- Freeze complete expected outline and fact outputs or deterministic per-file digests with replayable mismatch diagnostics.
- Ensure unconfigured corpus tests are **reported as skipped**, not presented as successful qualification.
- Make expected lexical differences a versioned allowlist with reasons and bounded scope.

**Pass:** a clean checkout can acquire the designated inputs and reproduce the comparison without relying on a particular developer's private directory.

### 6.2 Gate 1 — Compatibility and lean default build

For every implementation change:

- Exact equality of all rich outline fields, ordering, documentation fragments and diagnostics against the frozen baseline.
- Exact equality of JS/TS facts and diagnostics for existing profiles and representations, subject only to separately reviewed intentional changes.
- Compare source identities and externally meaningful statistics; do not silently discard differences as incidental.
- Preserve consumer source compatibility and package contents.
- Exercise default, no-default-features, analysis-only, and proposed syntax/incremental feature combinations.
- Retain only the existing two normal default dependencies unless a separately justified decision changes that.
- Do not introduce mandatory tree, full-token-buffer or whole-source hashing allocations into outline parsing.
- Re-run downstream extraction/integration qualification when authorized.

A defect discovered in legacy behavior is not a reason to silently weaken exact parity. Fix it as a separately approved behavior change with an explicit before/after fixture.

### 6.3 Gate 2 — Competing architecture spikes

Use one nontrivial real-language subset containing declarations, expression precedence, malformed input and contextual tokenization. Compare:

1. Hand-written recursive descent/Pratt with syntax events.
2. A generated LR/GLR or credible existing generated baseline producing comparable syntax.
3. At least two tree storage strategies.
4. Direct fact emission against syntax lowering.
5. Streaming versus lazy paged versus buffered token delivery.

Include JS/TS ambiguity and a second deliberately different language, preferably Python for layout state or Rust for robust block/token-tree boundaries.

Passing a JSON-like toy grammar is insufficient.

Measure machine cost, human grammar effort, conflict resolution burden, generated size, error quality, selective execution and incremental complexity.

**Decision:** select the initial backend based on failures as well as throughput. Preserve the shared source, session and output boundaries regardless of which backend wins.

### 6.4 Gate 3 — Full syntax and recovery

For each advertised syntax-capable frontend:

- Byte-for-byte round trip on valid and invalid input.
- Complete invariants on widths, ordering, traversal, UTF-8 boundaries and missing/skipped tokens.
- Independent comparison of normalized syntax structure against an appropriate language compiler or reference parser.
- Explicit unsupported production and dialect lists.
- No opaque constructs in a claimed full-coverage category unless that opacity is a stated language policy.
- Malformed fixtures with expected recovery points and expected later declarations.
- No panics, hangs, stack overflows or silent truncation under generated adversarial workloads.

Measure recovery quality, not merely termination:

- Valid declarations recovered after the fault.
- Bytes skipped before useful synchronization.
- Error cascade size.
- Whether the reported error region contains the injected defect.
- Whether the parser reports partial results honestly.

### 6.5 Gate 4 — Incremental correctness

For every edit sequence, compare incremental output after **each edit** with a clean full parse of the resulting text:

- Syntax kinds, fields, tokenization and exact source extents.
- Trivia, missing and skipped tokens.
- Diagnostics, recovery states and completeness.
- Typed syntax traversal.
- Requested projections, where supported.

Exercise insertions, deletions, replacements, paste operations, multi-edits, undo/redo, Unicode, CRLF boundaries, malformed-to-valid transitions, delimiter changes, layout changes, token merging and split points, embedded-language boundary changes, and edits exactly on checkpoint boundaries.

Measure:

- Bytes relexed/reparsed.
- Nodes and bytes genuinely reused.
- New allocations and retained generations.
- Fallback frequency and causes.
- End-to-end edit latency including snapshot creation.
- Worst-case behavior after long edit histories.

**Non-negotiable:** zero unexplained incremental-vs-full mismatches. A correct fallback is preferable to an incorrect reuse.

A system that reparses the entire file on every edit can pass an equivalence test. It cannot pass the incremental performance gate.

### 6.6 Gate 5 — Performance and memory

Use separate equivalent-workload scorecards:

| Workload | Relevant comparator |
|---|---|
| Existing rich outline | Frozen `v0.1.0` |
| Existing JS/TS facts | Frozen analysis implementation |
| Full syntax | Pinned Tree-sitter grammar/runtime and appropriate other syntax implementations |
| Incremental editing | Fresh parse of the same candidate and incremental reference implementation |
| Indexing extraction | Frozen downstream integration workload |
| Repeated syntax queries | Cold parse plus traversal and retained-memory cost |

Initial preservation budgets worth adopting as **provisional engineering thresholds**, not established facts:

- No unexplained aggregate outline regression above 5% under controlled paired measurement.
- Investigate individual language regressions above 10%, even when aggregate performance is unchanged.
- No new input-proportional scratch allocation on declaration-sparse outline workloads.
- Keep deep analysis throughput and peak memory within a predeclared non-inferiority margin before migration.
- Demonstrate meaningful incremental speedup on eligible localized edits in sufficiently large files; separately report fallback-heavy traces rather than excluding them.
- Check retained memory after many edits and after dropping old snapshots.

Collect allocation count, total allocation traffic, retained bytes, PSS/RSS, CPU time, wall time, bytes per input byte/token/node, edit latency distributions and fallback rates. Measure scaling with declared concurrency separately from single-thread performance.

Preserve host/process state before and after measurement, use matched input ordering and pinned toolchains, and predeclare the decision rule. Repeat borderline or noisy comparisons as required; do not use the best pass alone to establish non-regression.

### 6.7 Gate 6 — Distributed frontend readiness

Have two independently developed frontend pilots implement the same framework contract without editing each other's source or changing core internals for routine grammar additions.

A good pilot combination would be JS/TS plus Python or Rust. The second frontend is necessary evidence that the core is not merely a TS/JS parser disguised as an engine.

**Pass:** both can independently declare capabilities, generate syntax metadata, produce executable fixtures, use core limits, and qualify full and incremental outputs through the common harness.

---

## 7. Unresolved decisions and failure modes

| Decision | Principal uncertainty | Evidence required |
|---|---|---|
| Generated LR/GLR runtime versus procedural grammar | Grammar consistency and multilingual scalability versus runtime complexity | Equivalent-language controlled prototype |
| Syntax event tape versus direct green construction | Peak allocation and ability to support rollback/forward parents | Allocation profiles on dense syntax and malformed cases |
| Packed green chunks versus individually shared nodes | Edit retention, traversal locality, allocator pressure | Long edit traces and snapshot-release measurements |
| Source-backed versus text-owning leaves | Memory advantages versus lifetime and revision complexity | Snapshot retention and correctness experiments |
| Lazy token cursor | Whether deep lookahead pins most of a file anyway | Maximum and distribution of live marks/lookahead distances |
| Grammar consolidation | Whether one recognition path can retain rich outline behavior and speed | Exact per-field contract differential and memory/CPU gates |
| Incremental checkpoint density | Restart latency versus memory overhead | Language-specific edits and checkpoint-size distributions |
| Incremental semantics | Scope/binding/CFG dependency invalidation | Separate semantic differential after syntax incremental correctness |
| Recovery ranking | Whether local repairs preserve intended structure | Fault-injection benchmarks with independent expected recovery |
| Full C/C++ syntax definition | Preprocessing, macros, dialects, unavailable build context | Explicit language policy plus qualified compiler databases |

A further unresolved question is the intended meaning of “competitive with Tree-sitter.” A reusable engine API, a production-quality syntax frontend, an incremental algorithm, and an ecosystem capable of sustaining many independent grammars are distinct achievements. Phase 12 should not declare all four complete after a successful infrastructure prototype.

---

## Questions for Authors

- **[Q1]** What exact workload defines competition with Tree-sitter? Outline extraction, complete syntax, malformed editor input, incremental edits, or all of them under separate measurements?
- **[Q2]** What is the independent proof that a newly introduced full-syntax parser recognizes more than the previous fact grammar, rather than simply wrapping its recognized events in a tree?
- **[Q3]** If one grammar is mandatory, where is the prototype preserving 100% of declaration ranges, signatures, owner-bound docs, IDs and diagnostics without allocating a complete token stream?
- **[Q4]** Which component owns regex-versus-division, JSX-versus-generics, ASI, indentation and token adjacency? How does its exact state survive an edit or rollback?
- **[Q5]** What formally prevents reuse of an unchanged subtree whose interpretation changed because of an earlier edit?
- **[Q6]** Can a frontend implement arbitrary lookahead or recursive scanning without charging the engine's work budget? What happens when it does?
- **[Q7]** How will the framework demonstrate that selective parsing skips recognition work rather than merely suppressing output allocation?
- **[Q8]** How does the system distinguish a syntax error, intentional opacity, unsupported grammar, resource exhaustion and a complete valid parse?
- **[Q9]** Which public module paths, representations, optional dependencies and serialized fields are part of the Phase 12 compatibility promise?
- **[Q10]** Can two language agents build independent frontends without editing a shared registry, introducing shared grammar exceptions or modifying each other's files?
- **[Q11]** What prevents the typed syntax schema and actual hand-written recognition grammar from diverging?
- **[Q12]** How can another machine reproduce the qualification workload given that the raw corpora were deleted and the archive is locally excluded?
- **[Q13]** Where are the independent binding-resolution and CFG accuracy measurements? Structural reference-key agreement is not sufficient.
- **[Q14]** How many prior source revisions and arena generations can a single surviving node keep alive after 10,000 edits?
- **[Q15]** What evidence would cause the team to reject the preferred architecture rather than reinterpret a failed experiment as success?

---

## Verdict

**Proceed with Phase 12 as a staged foundation project. Do not authorize a wholesale parser replacement or make a mandatory lossless CST part of the indexing path.**

The evidence is sufficient to justify:

- Preserving the existing indexing execution strategy.
- Consolidating checked source coordinates and execution invariants.
- Building opt-in syntax and incremental APIs.
- Developing a grammar metadata and conformance platform.
- Testing a procedural event-driven persistent syntax backend against a generated alternative.

The evidence is not sufficient to justify:

- Compulsory single-grammar execution across all modes.
- A universal standalone lexer.
- A custom general-purpose GLR generator as a prerequisite.
- Claims of full semantic correctness or universal language completeness.
- Claims that present extraction performance predicts competitive complete-syntax or incremental performance.

**Confidence:** 0.93 in the preservation and verification conclusions; 0.78 in the recommended primary implementation strategy. The latter remains conditional on equivalent-workload prototypes.

---

## Revision Plan

1. **P0 — Freeze contracts and restore replayable evidence.** Address W1, W7 and W8 before modifying recognition behavior.
2. **P0 — Define the engine's correctness vocabulary.** Document source invariants, completeness statuses, capability semantics, recovery obligations, resource limits and verified edit boundaries. Address W4–W6.
3. **P1 — Isolate compatibility routes.** Keep production outline and deep APIs operational without depending on the new syntax runtime. Audit actual feature compilation and public exports. Address W1 and W9.
4. **P1 — Build independent source/session and schema prototypes.** Require two distinct language adapters before stabilizing the shared interfaces. Address W3–W5.
5. **P1 — Compare architecture alternatives.** Implement a bounded but realistic syntax slice in procedural/event and generated/reference forms. Measure recognition, recovery, representation and maintenance costs. Address W2 and W7.
6. **P2 — Qualify opt-in lossless syntax and conservative incremental reparsing.** Require exact fresh-parse equivalence, independently validated structure, and bounded retained memory.
7. **P2 — Migrate shared productions selectively.** Replace an existing specialized route only after exact compatibility, robustness, memory and throughput gates pass.
8. **P3 — Consider broader grammar unification or incremental semantic analysis.** These are subsequent evidence-driven decisions, not prerequisites for the foundation.

---

## Inline Annotations

> “The first experimental frontend is Rust; other languages fail explicitly until their own lexer and grammar frontend are implemented.”

**[W9] MINOR — `src/lib.rs:3–5`.** Obsolete documentation. Current dispatch supports all eleven listed language variants. A foundation specification should state actual capability coverage rather than inherited historical descriptions.

> “Index of the declaration that introduces an enclosing scope.”

**[W1] FATAL to a lossy migration — `src/lib.rs:94`.** This is a positional declaration identity, not a generic syntax-node or semantic-scope identity. Incremental node reuse must not silently redefine public scope relationships.

> “A recoverable parser diagnostic.”

**[W6] MAJOR — `src/lib.rs:147`.** The corresponding public diagnostic kind has only `UnclosedDelimiter`. This is not sufficient to describe partial parsing, skipped text, missing tokens, ambiguity exhaustion or resource limits. Introduce a richer separate contract.

> “let target = index.min(3);”

**[W4] MAJOR — `src/lexer/mod.rs:53`.** The shared cursor silently changes a request for deeper lookahead. A future frontend protocol must make lookahead limits explicit and enforceable.

> “The engine is independent of `code-outline`.”

**[W9] MINOR — `src/analysis/mod.rs:23`.** This originated in the separate-engine experiment. The current module directly uses `crate::frontends::js_ts`; do not infer an existing clean package boundary.

> “fn optional_lex_conformance_sweep()”

**[W8] MAJOR — `src/frontends/js_ts/lex/mod.rs:125`.** This test returns successfully if no corpus environment variable is present, and its corpus branch prints differences. It is investigative tooling, not a self-enforcing release gate.

> “JSX elements are opaque lexical tokens in both adapters.”

**[W4] MAJOR — `docs/PILOT-UNIFY-JS-20261216.md:58`.** This is a legitimate indexing optimization, but incompatible with claiming complete JSX syntax or reliable incremental edits inside JSX expressions without further recognition.

> “The deep fact grammar in `--outline` mode already skips bodies and produces declarations, but it does not expose the rich outline contract.”

**[W1] FATAL to direct substitution — `docs/PILOT-UNIFY-JS-20261216.md:101–102`.** The archived contract comparison quantifies the gap. Skipping bodies is not enough: the actual ranges, signature boundaries and documentation ownership must be recovered.

> “This confirms selective execution avoids unrequested work”

**[W7] MAJOR — `A/phase10-20261216/REPORT.md:100`.** The supporting table measures allocation differences. That establishes materially reduced allocation, not necessarily reduced lexical work, grammar traversal or CPU time across all profiles. Report those dimensions separately.

> “No systematic declaration/reference gap remains on these corpora; diagnostics are zero, and recovery on malformed input is bounded.”

**[W6][Q13] MAJOR — `A/phase9-20261216/REPORT.md:149`.** The listed independent comparison keys do not include declaration completeness, resolved binding targets or CFG correctness. The pathological-input table also records halted parses. Narrow this conclusion to the exact measured categories and bounds.

> “Intra-file incremental parsing is only justified for interactive/editor use where edit latency matters.”

**[W2] MAJOR — `A/phase7-20261216/architecture/CODE-INTELLIGENCE-ARCHITECTURE.md:103–104`.** Reasonable as an indexing prioritization decision; not an architectural prohibition. Phase 12 introduces a new product objective that explicitly requires intra-file incremental behavior.

> “Raw corpora are no longer retained locally; archived reports and selection/summary receipts remain.”

**[W8][Q12] MAJOR — `docs/HANDOFF-20261216.md:79–80`.** Historical reports remain useful evidence, but a distributed frontend program needs executable reacquisition and verification procedures. Establish these before relying on exact differential gates as a migration safeguard.

---

## Sources

### Repository and preserved evidence

- [Reviewed repository revision](https://github.com/Masiss/code-outline/tree/b4ce57932f62f00f770159a184792d6149294253)
- [README](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/README.md)
- [Integration handoff](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/docs/HANDOFF-20261216.md)
- [JS/TS unification pilot](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/docs/PILOT-UNIFY-JS-20261216.md)
- [Public API implementation](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/src/lib.rs)
- [Analysis implementation](https://github.com/Masiss/code-outline/tree/b4ce57932f62f00f770159a184792d6149294253/src/analysis)
- [JS/TS frontend implementation](https://github.com/Masiss/code-outline/tree/b4ce57932f62f00f770159a184792d6149294253/src/frontends/js_ts)
- Local historical reports and JSON receipts identified by exact paths throughout this memo. These are excluded from version control; no public receipt URL was established.

### Comparative architecture references

- [Tree-sitter — Writing the Grammar](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/docs/src/creating-parsers/3-writing-the-grammar.md)
- [Tree-sitter — External Scanners](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/docs/src/creating-parsers/4-external-scanners.md)
- [Tree-sitter — Advanced Parsing and Editing](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/docs/src/using-parsers/3-advanced-parsing.md)
- [Tree-sitter — Parser runtime and subtree reuse](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/lib/src/parser.c)
- [Tree-sitter — Subtree representation](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/lib/src/subtree.h)
- [rust-analyzer — Syntax architecture](https://raw.githubusercontent.com/rust-lang/rust-analyzer/master/docs/book/src/contributing/syntax.md)
- [rust-analyzer — Parser event protocol](https://raw.githubusercontent.com/rust-lang/rust-analyzer/master/crates/parser/src/event.rs)
- [rust-analyzer — Incremental reparser implementation](https://raw.githubusercontent.com/rust-lang/rust-analyzer/master/crates/syntax/src/parsing/reparsing.rs)
- [Microsoft Roslyn — Working with syntax and full-fidelity recovery](https://learn.microsoft.com/en-us/dotnet/csharp/roslyn-sdk/work-with-syntax)
- [Bryan Ford — Packrat Parsing: Simple, Powerful, Lazy, Linear Time](https://bford.info/pub/lang/packrat-icfp02/)
---

# Phase 12 — Round 2 Independent Architecture Critique

**Reviewed proposal:** `/tmp/phase12-main-proposal.md`, lines 1–40  
**Repository revision:** `b4ce57932f62f00f770159a184792d6149294253`  
**Method:** Read-only follow-up review, incorporating the original audit and additional source-level verification. No implementation, builds, or tests.

## Summary

The revised proposal is substantially more defensible than a mandatory general-purpose parser rewrite. I accept **generated LR-family parsing as the preferred architecture hypothesis for full syntax**, subject to a genuine competitive prototype. I do not accept it as an already established universal backend.

My principal remaining disagreement concerns the relationship between canonical grammar and execution projections. The proposal assumes that compiling multiple execution plans from one grammar will solve grammar drift. It addresses an important part of that problem, but introduces another: the correctness of the **projection compiler itself**. A projected grammar can recognize different token sequences, change conflict resolution, skip observable information, or recover differently even when both plans originate from the same grammar.

There is also direct repository evidence that generic body/initializer skipping cannot preserve every existing outline contract.

**Verdict: approve the architectural research direction, but only conditionally approve the architecture specification.** Resolve the projection, incremental safety, and resource-limit contradictions before treating the proposed design as the foundation contract.

---

## Strengths

- **[S1]** The proposal preserves the experimentally justified distinction between streaming outline and retained syntax. Phase 10's 224.1 KiB versus 6,160.1 KiB peak allocation comparison makes that distinction consequential.
- **[S2]** A canonical declarative grammar with generated metadata is a stronger multi-agent coordination mechanism than manually synchronized syntax schemas alone.
- **[S3]** Explicit scanner-state equivalence, opt-in incremental sessions, frozen compatibility baselines and independent qualification are appropriate responses to the original review.
- **[S4]** Deferring replacement of the existing fact engine limits the exposure of a particularly valuable and independently measured subsystem.

## Weaknesses

- **[W1] FATAL if interpreted literally:** Generic opaque body/initializer cuts and discarded trivia contradict existing observable outline behavior. Proposal lines 15 and 19.
- **[W2] FATAL as an unconditional guarantee:** Complete lossless output, arbitrary resource exhaustion and exact legacy behavior cannot all be guaranteed simultaneously. Proposal lines 24–25.
- **[W3] MAJOR:** A bounded GLR branch count does not establish correct ambiguity resolution, bounded deferred semantic storage or safe streaming effects. Proposal lines 16 and 19–21.
- **[W4] MAJOR:** Incremental state matching omits necessary dependency, continuation and recovery conditions. Proposal line 23.
- **[W5] MAJOR:** Chunked persistence is specified before its long-history retention and source-ownership behavior has been demonstrated. Proposal lines 17 and 25.
- **[W6] MAJOR:** Incremental qualification precedes a sufficiently mature recovery model in the proposed schedule. Proposal line 30.
- **[W7] MAJOR:** The proposal's selection model conflates included ranges, selective recognition and filtering already-built syntax. Proposal line 21.
- **[W8] MINOR but important:** Historical throughput units, measured scope, and the production status of `skip_balanced` need correction. Proposal lines 7–11.

---

# A. Generated LR/GLR versus procedural recognition

**Position: CONDITIONAL AGREEMENT — I would now allow generated LR-family parsing to be the preferred candidate, not the predetermined winner.**

The argument for declaration-driven grammar ownership is strong. Tree-sitter demonstrates that declarative grammar development can sustain a substantial multilingual ecosystem. A procedural implementation plus schema does not itself prevent recognition drift.

However, a declarative grammar also cannot establish equivalence if language behavior escapes into external scanners, handwritten projection hooks, conflict predicates or recovery callbacks.

### What E1 must demonstrate

| Requirement | Failure criterion |
|---|---|
| Grammar scalability | State/table explosion or unacceptable generation time on representative language slices, not merely toy grammars |
| Recognition correctness | Unexplained acceptance, precedence or tree-shape differences against the independent oracle |
| Ambiguity semantics | Valid supported inputs require silently abandoning the correct branch |
| Scanner integration | Essential lexical decisions depend on untracked or non-restorable external state |
| Projection effects | Speculative branches commit irreversible semantic or outline outputs |
| Performance | Generated dispatch and tables miss agreed resource targets after a bounded optimization attempt |
| Maintainability | Adding representative productions requires repeated generator/runtime exceptions or substantial shadow procedural grammars |

Test at least:

- JS/TS expression precedence, generic calls, arrows, JSX ambiguity and ASI.
- A structurally different grammar with layout or token-tree requirements.
- A deliberately LR(1)-but-not-LALR(1) grammar.
- Declared conflicts whose correct decision is delayed across a large construct.
- Nullable rules, contextual keywords and recovery interactions.

### Table construction

Use canonical LR(1) as a **reference for bounded test grammars**, not necessarily the production format. Compare IELR and LALR reductions against that reference.

Bison's documentation explicitly distinguishes LALR behavior with unrestricted GLR exploration from behavior when conflicts are statically resolved. Precedence and selective conflict declarations make that distinction relevant here.

Compression must preserve table semantics, including error actions and expected-token behavior. Compare compressed and uncompressed action/goto behavior exhaustively for generated states and terminals.

### Bounded GLR needs an explicit correctness contract

A branch limit is a resource policy, not evidence that the retained branch is correct.

When the cap is reached, the engine must either:

1. Apply a documented resolution rule that is part of language semantics;
2. Enter a qualified alternative recognition strategy; or
3. Return an explicit ambiguity/resource-limit status.

It must not silently return a successful tree simply because one branch remained.

Likewise, GLR semantic actions cannot be treated as irrevocable streaming callbacks. Deferred actions and their limitations are well-established in GLR implementations. Measure unresolved branch lifetime, retained bytes, graph-stack growth, and deferred output, not merely the maximum simultaneous branch count.

### What would justify retaining procedural parsing?

I would not mandate a permanent procedural backend based on one failed generator experiment. I would retain it as a supported backend if representative qualification demonstrates that the generated alternative requires:

- Unsafe or incorrect conflict pruning;
- Excessive table or branch memory;
- A second undocumented recognizer hidden in scanner/projection callbacks;
- Unacceptable performance despite equivalent output; or
- A grammar workflow that makes independent language maintenance harder rather than easier.

**Change the decision from “procedural rejected” to “generated preferred; backend selected per qualified execution plan.”**

---

# B. Compiled outline projection

**Position: DISAGREE with the proposed general transformation; AGREE with evidence-gated projection compilation.**

There is no fundamental reason a generated outline plan cannot match the existing implementation. There is, however, a fundamental reason that simply replacing selected grammar subtrees with balanced-skip edges does not generally preserve its output.

## B1. Concrete counterexamples in the current repository

| Existing behavior | Evidence | Consequence |
|---|---|---|
| JS comments establish or clear documentation ownership | `src/frontends/js_ts/outline/mod.rs:67–81` | Trivia may be omitted from storage, not discarded before observing its effects. |
| JS initializer syntax determines `Function` versus `Value` | `src/frontends/js_ts/outline/members.rs:259–320` | An initializer cannot always be opaque. |
| Rust discovers nested items and docs inside function bodies | `src/rust.rs:447–490` | Skipping the entire function body loses declarations. |
| C# emits local functions from nested blocks | `src/csharp/locals.rs:16–57`; `src/csharp/tests.rs:182–231` | A declaration projection must descend into relevant statement bodies. |
| Go associates methods with receivers after the initial scan | `src/go/mod.rs:28–51` | A streaming projection can require deferred linking and mutation of earlier output rows. |
| Component parsing rebases declarations and scope IDs | `src/component/mod.rs:86–149` | Embedded-region projections need explicit coordinate and identity transformations. |

For example:

```typescript
const first = () => 1;
const second = obtainValue();
```

A projection that skips both initializers without inspecting their syntax cannot preserve the existing distinction between function and value declarations.

Similarly:

```rust
fn outer() {
    fn nested() {}
}
```

A generic skip from the first opening brace to its matching closing brace loses an observable declaration.

These are not hypothetical limitations of exotic future languages. They follow from current production code.

## B2. Replace generic cuts with projection contracts

Every projected production needs one of these strategies:

| Strategy | Meaning |
|---|---|
| `Recognize` | Execute the underlying production. |
| `Summarize` | Execute a specialized recognizer that produces required boundary and classification information. |
| `DescendSelective` | Traverse a body looking for relevant nested declarations while omitting irrelevant expression details. |
| `SkipCertified` | Skip a region only when all necessary observables and exit state can be preserved. |
| `Defer` | Record a pending relationship or region for later completion. |
| `Unsupported` | Reject the projection or route through an independently qualified implementation. |

A **projection cut contract** must declare:

- Required entry lexical/parser context.
- Whether nested outputs may occur.
- Required classification and summary values.
- Documentation/trivia effects.
- Expected terminal boundary.
- Exit scanner and parser context.
- Recovery and malformed-input behavior.
- Dependencies on following tokens.
- Fallback if the preconditions fail.

The generator should reject a cut lacking required information. It must not assume that a syntactically balanced region is observationally irrelevant.

### Important additional issue: lexical recognition changes under projection

If the lexer receives a valid-terminal set from the parser, a reduced outline grammar can supply a different terminal set from FullSyntax.

That can change the tokenization itself, before any body is skipped.

E3 must compare lexical decisions at shared boundaries under both plans. Grammar provenance alone is insufficient.

## B3. E3 gates beyond parity, throughput and RSS

Require all of the following:

1. **Per-cut differential:** substituting the projected implementation for a full production preserves its declared summary and continuation behavior.
2. **Suffix equivalence:** append varied following declarations to skipped regions and verify subsequent tokenization, ownership, diagnostics and declarations.
3. **Malformed differential:** truncate at every boundary in selected fixtures; mutate strings, comments, delimiters, JSX, templates and ASI-sensitive trivia.
4. **Speculation rollback:** rejected branches must not leak declarations, documentation, IDs, scopes or diagnostics.
5. **Allocation attribution:** distinguish returned output memory from parser scratch, branch storage, rollback buffers and temporary allocations.
6. **Bounded lookahead:** report maximum live tokens, pinned input extent, checkpoint count and unresolved output bytes.
7. **Scaling:** test fixed-output inputs with increasingly large irrelevant bodies. Auxiliary memory must not grow proportionally to body length unless explicitly justified.
8. **Build footprint:** default dependency graph, release binary size, generated table bytes and compile-time impact.
9. **Legacy-oracle versus syntax-oracle separation:** matching historical indexing behavior and recognizing correct language syntax are different acceptance conditions.

**E3 failure should kill that projection strategy, not the entire syntax foundation.** Preserve the specialized outline if its replacement cannot qualify.

---

# C. Persistent green trees and incremental reuse

**Position: AGREE on representation direction; DISAGREE that the current state-matching description is a sufficient safety contract.**

## C1. Necessary reuse conditions

Reuse must be justified by a deterministic parser transition, not merely node text, node kind or an LR top-state number.

A candidate subtree should have a reuse descriptor containing, where required:

```text
language / grammar / dialect / execution-policy version
old source interval and mapped new interval
entry parser continuation
entry lexical mode and external scanner state
included-range and embedding context
examined input dependencies, including lookahead
exit state and accepted nonterminal
boundary fragility / contextual dependence
error, ambiguity and recovery flags
```

A conservative initial implementation should reuse only when:

- The relevant source interval and examined dependencies are proven unchanged.
- Entry state is equivalent.
- The subtree is valid in the new parser continuation.
- Lexical context and token adjacency remain compatible.
- Its reduction/exit behavior is valid in the new context.
- No unsupported recovery or unresolved ambiguity influences its interpretation.

The complete LR stack provides a conservative sufficient comparison component when combined with lexical and other state. Top-state equality alone is not a general guarantee: future reductions can inspect deeper stack context.

Later optimizations can establish smaller sufficient continuation summaries for specific reusable productions. Do not assume such summaries before proving them.

**FOLLOW sets are useful filters, not reuse proofs.**

Tree-sitter's own representation includes `lookahead_bytes`, parse state, fragility, external scanner changes and column dependency. Its runtime checks lexical modes and external scanner state when considering reuse. This is more nuanced than matching changed text.

## C2. Reparse convergence is not token coincidence

Matching a short sequence of tokens does not prove that:

- An earlier branch has resolved identically;
- A pending indentation change has converged;
- A previous error repair has stopped influencing later parsing;
- A token could not merge with adjacent input;
- A preceding context has not altered grammar interpretation.

For the initial prototype, prefer certified regional reparsing with state-validated boundaries over arbitrary LR suffix reuse. Fall back to a larger enclosing region or the whole file whenever compatibility cannot be established.

The proposal's “full/smaller-range reparse on mismatch” should become **widen-or-full fallback**. A smaller region is generally not a safer response to an invalid boundary assumption.

## C3. Do not expose a stale edited tree as valid syntax

Separate:

```text
Old immutable tree
    + validated source edits
    → invalidation/reuse plan
    → candidate reparse
    → new validated tree
```

An edited green tree with adjusted widths but stale children is not a valid syntax tree. Keep any such intermediate structure private and explicitly invalid.

## C4. Long-history memory qualification

A chunked arena can retain pathological amounts of dead memory if a handful of surviving nodes keep old chunks alive. Persistent parser stacks can produce a similar problem.

Measure:

- Reachable logical syntax bytes.
- Physically retained arena/chunk bytes.
- Source-piece memory.
- Parser/checkpoint storage.
- Dead bytes retained by shared chunks.
- Temporary allocation traffic and high-water marks.
- Old revisions retained directly and transitively.

Required edit traces:

1. Repeatedly replace one token in place.
2. Alternate edits near the beginning and end.
3. Insert/delete regions crossing chunk boundaries.
4. Delete most of a large document while retaining one old subtree.
5. Undo/redo across thousands of revisions.
6. Retain every Nth snapshot, then release them.
7. Retain one red cursor or public node handle from an old revision, then release it.

After releasing old roots and handles, memory must converge toward a declared bound relative to the **current live document**, not cumulative historical edit volume.

Require a reclamation or compaction strategy when retained-to-live memory crosses a threshold. Avoid arena ownership chains that necessarily retain all prior generations.

---

# D. Error recovery

**Position: CONDITIONAL AGREEMENT — share recovery guarantees and measurements, not necessarily the repair algorithm.**

An LR backend can use state-aware repair search. A procedural backend can use contextual expected-token sets, production-specific synchronization and bounded repair alternatives.

Both should implement a common behavioral contract:

- Preserve all consumed source material.
- Represent missing tokens and skipped material explicitly.
- Guarantee deterministic output for identical input/configuration.
- Charge speculative repair, lookahead and scanner work.
- Guarantee progress through input advancement or decreasing bounded repair state.
- Prevent repeated zero-width repair cycles.
- Preserve subsequent useful structure where possible.
- Distinguish recovered syntax from resource-limited output.

### Recovery metrics that cannot be gamed by swallowing input

Use controlled fault injection against independently validated clean fixtures.

| Metric | What it detects |
|---|---|
| Unaffected declaration recall after the fault | Recovery that consumes the rest of the file |
| Clean-subtree preservation outside the damage region | Excessive restructuring |
| Skipped bytes and tokens per fault | Cheap but destructive recovery |
| Error-location distance from injected fault | Mislocalized diagnostics |
| Time/tokens until correct synchronization | Persistent parser confusion |
| Additional spurious diagnostics | Cascading recovery |
| Incorrect missing-token insertions | Overactive repair |
| Complete/recovered/partial rates | Misreported success |
| Recovery work and peak memory | Pathological repair search |

Report median and tail behavior, not just averages.

A parser that wraps an entire malformed file in one `ERROR` node satisfies byte-round-trip invariants and termination. It does not demonstrate useful recovery.

### Resource-limit contradiction [W2]

“Complete lossless tree always” is impossible under arbitrary node/memory limits. A limit of zero available nodes alone disproves the unconditional formulation.

Specify instead:

- `Complete` or `Recovered`: lossless structural result satisfying all required invariants.
- `Partial`: explicitly identified incomplete recognition; may cover the remainder using an opaque/error span when reserved capacity permits.
- `Cancelled` or `ResourceExceeded`: no guarantee that a complete tree is returned.

Reserve emergency result capacity where practical. Do not claim recoverable allocation behavior for failures the runtime cannot safely recover from.

Explicit parser stacks also still require depth/resource limits, because heap exhaustion, traversal, destruction, scanner recursion and pathological nesting remain possible.

---

# E. Package, code generation and independent-agent workflow

**Position: AGREE, with additional integration constraints.**

A generated registry is an improvement over hand-edited shared registration, but it remains a shared merge-conflict point if every agent independently commits the same generated aggregate.

### Recommended workflow

1. Each agent owns its language package, manifest, generated language-local artifacts and fixtures.
2. Token, node, field and production identifiers are language-local and stable across unrelated language additions.
3. Registry aggregation is deterministic and sorted by explicit stable identity, not discovered filesystem order.
4. A designated integration step regenerates the aggregate registry from merged manifests.
5. CI verifies that the aggregate and local artifacts match their declared inputs.
6. Grammar schema evolution requires versioned migration rules, not silent reinterpretation.

Each generated package should embed provenance for:

- Generator version.
- Grammar and schema digest.
- Scanner contract version.
- Projection specification version.
- Generated table-format version.
- Supported capabilities and dialects.

### Prevent schema/recognition drift

Validate:

- Reachability of declared syntax nodes.
- Actual field cardinalities.
- Token and external-scanner coverage.
- Conflict declarations that no longer apply.
- Productions never exercised by qualification fixtures.
- Projection cuts with unmet dependencies.
- Handwritten semantic hook coverage.
- Whether normalized CST output conforms to the generated schema.

A syntax node appearing in the schema is not proof that the recognizer can produce it.

### Packaging concern

The current `Cargo.toml` package include list contains only `src/**`, README, license and manifest. Any new generated artifacts required at compilation must be included in the published package.

Also note that the existing `outline = []` feature does not gate the outline implementation (`src/lib.rs:7–24`). Define the intended behavior of `--no-default-features` before changing compilation boundaries.

Gate 6 must require **two real independently developed language adapters**, not merely the toy onboarding dry run still mentioned in proposal line 27.

---

# F. Selective execution, facts and immutable snapshots

**Position: AGREE on preserving the fact engine; DISAGREE with treating range restriction or queries as sufficient selectivity.**

## F1. Separate four operations

| Operation | Meaning |
|---|---|
| Included ranges | Define which source regions constitute the parsed document or embedded language. |
| Recognition selection | Avoid executing unnecessary grammar productions. |
| Materialization selection | Avoid constructing unnecessary syntax/fact/event rows. |
| Query selection | Filter or traverse an already-created representation. |

A query returning three functions from an already-built complete CST is not selective parsing.

An included range beginning inside a function without its required context is not automatically a valid standalone parse entry point.

## F2. Proving actual recognition selectivity

Require instrumented qualification counters for:

- Lexed bytes and tokens.
- Skipped bytes and skipped-region count.
- Grammar production entries.
- LR shifts, reductions, branch creation and speculative work.
- Expression and statement recognitions.
- Token lookahead and rescans.
- Resolver operations.
- Syntax nodes/events created.
- Allocated and retained bytes.

The existing analysis statistics do not establish recognition work. `src/analysis/mod.rs:128–145` reports tokens and emitted events, but those are not equivalent to executed or avoided productions.

Use paired scaling inputs with nearly constant requested output and progressively larger irrelevant bodies. For a genuine outline projection:

- Lexical scanning may remain linear in bytes.
- Expression grammar work should not scale with the skipped expression count.
- Full syntax/event allocations should not appear.
- Returned outline should remain identical.

This is considerably stronger evidence than throughput alone.

## F3. Additional gates before switching facts

Beyond the independent structural-key oracle:

1. Preserve all existing profiles, not merely Full.
2. Preserve relevant representation behavior, ordering, IDs, spans, source identities and diagnostics.
3. Verify cross-profile identity joins. Operations deliberately requests identity state without emitting binding rows (`src/analysis/events.rs:127–140`).
4. Verify resolution destinations against an independent binding oracle on a separately qualified subset.
5. Compare CFG reachability and edges against semantically normalized expected graphs, including exceptional control flow.
6. Differential-test declaration hoisting, shadowing, closures, destructuring, type/value namespaces and forward references.
7. Demonstrate that failed speculation cannot leak events or advance IDs.
8. Verify facts against the correct immutable source revision, including stale-handle rejection.
9. Compare analysis on unchanged reused syntax after edits that alter surrounding bindings.

For example, adding a new declaration outside a previously reused function can change resolution inside it. Syntax reuse is not semantic reuse.

Initially, full semantic recomputation after syntax edits is acceptable. Incremental semantic invalidation should be a separately qualified capability.

Also correct the proposal's wording “facts SoA unchanged”: `src/analysis/types.rs:317–330` currently stores **vectors of fact structs partitioned by category**, not a field-level structure-of-arrays representation.

---

# G. Scope and phasing

**Position: DISAGREE with the exact order and breadth; recommend a narrower first milestone.**

The proposed steps are sensible individually, but the sequence allows a substantial generator investment before testing the most important cross-cutting risks.

## Recommended order

| Stage | Deliverable | Decision |
|---|---|---|
| P0 | Executable baseline, frozen contracts, corpus reconstruction, independent holdout | Block production migration until reproducible |
| P1 | Source/edit/session, capabilities, scanner checkpoint and recovery contracts | Freeze minimal backend-neutral interfaces |
| E1 | Procedural versus generated recognition on realistic subsets, including a pathological conflict | Select provisional recognition backend |
| E2 | Lossless representation, cursor, reclamation and bounded malformed recovery | Select provisional storage and recovery model |
| E3 | Compiled outline projection with explicit cut contracts | Adopt, revise, or retain specialized outline |
| E4 | Incremental reparsing incorporating recovery and contextual scanner tests | Require exact fresh-parse equivalence |
| E5 | Direct versus syntax-derived facts and recognition-selectivity experiments | Establish whether migration is justified |
| E6 | Independent second-language onboarding and integration | Approve or revise framework boundaries |
| P7 | Limited opt-in foundation release | No automatic legacy replacement |
| Later | Individual production migrations and language waves | Independently qualify each route |

Begin the second language's design and adapter feasibility work during E1, not after the JS/TS architecture has hardened.

### First core milestone: include

- Checked coordinates, revisions, immutable source ownership and edit mapping.
- Backend-neutral request, status, diagnostic and resource contracts.
- Restartable contextual scanner protocol.
- Deterministic generation and qualification infrastructure.
- One realistic syntax-capable JS/TS subset and one contrasting language adapter.
- Lossless syntax, bounded recovery and validated regional incremental reparsing.
- A critical outline projection feasibility experiment.
- Explicit preservation of the production indexing and analysis paths.

### First core milestone: exclude

- Replacing all eleven production dispatches.
- Complete TS/TSX, C++ or other language coverage claims without qualification.
- General-purpose query-language implementation beyond minimal traversal/field access needed by the experiments.
- Incremental binding resolution, incremental CFG and project-wide semantics.
- A permanent public third-party plugin ABI.
- Universal automatic generation of fact semantics.
- Simultaneous optimization of multiple parser generators and table formats after a viable one has been selected.
- Removal of legacy implementations merely because the new engine exists.

**E3 is a critical migration gate, not necessarily a foundation-wide kill switch.** A working full-syntax/incremental engine remains valuable if specialized indexing recognition proves superior.

---

# Additional issues requiring explicit resolution

## 1. Compatibility bugs versus language correctness

The pilot demonstrates exact legacy outline parity despite intentional lexical differences. A new full grammar may correctly recognize a construct that the legacy outline intentionally or accidentally excludes.

Define two independent targets:

```text
Compatibility projection → frozen indexing/fact behavior
Language syntax          → independently qualified intended grammar
```

Do not deliberately contaminate FullSyntax to replicate legacy indexing mistakes. Conversely, do not silently change legacy results because a new grammar is more accurate. A versioned compatibility adapter or separately approved behavior migration may be necessary.

## 2. Full syntax versus embedded ranges

Specify whether lossless yield equals:

- The entire physical source;
- The concatenation of selected ranges; or
- A virtual document containing explicit excluded gaps.

These are different contracts. Edits outside included ranges can change host-language boundaries and therefore invalidate the embedded parse even when all previously included bytes remain unchanged.

## 3. Historical throughput units

Proposal line 10 quotes 193.8 MB/s from Phase 10 and 79.5 MB/s from the pilot.

The Phase 10 report gives 27,667,806 bytes and 136.1 ms, which yields approximately **203.3 decimal MB/s or 193.9 MiB/s**. The pilot's `outline-new.summary.json` uses approximately 79.51 decimal MB/s.

Therefore, at least part of the apparent difference is inconsistent throughput notation; the remaining difference cannot be reliably attributed without matched harnesses, builds and host conditions.

Use bytes/second as the canonical recorded quantity. Do not infer a measured regression from these two historical numbers.

## 4. Balanced skipping is not an established production engine primitive

The canonical `Scanner::skip_balanced` currently appears in test calls, not production outline call sites. It creates a new scanner using fixed initial flags and an allocated delimiter stack (`src/frontends/js_ts/lex/engine.rs:316–349`).

It is useful experimental code. E3 must qualify its production use rather than treating it as an already proven implementation component.

---

# Precise changes to the four proposed documents

## CORE-DESIGN

1. Replace the categorical backend decision with:

   > Generated LR-family recognition is the preferred initial hypothesis for full syntax. Execution backends are qualified independently against shared contracts. Specialized procedural recognition remains supported where generated recognition or projection fails its gates.

2. Include a diagram separating recognition grammar, syntax schema, projection semantics, execution policy and representation.
3. Add projection cut classes and required observational summaries.
4. Describe transactional semantic emission and bounded GLR resolution.
5. Specify source ownership, chunk reclamation, checkpoint storage and old-generation retention.
6. Distinguish a universal full-syntax representation from a universally required execution representation.
7. Correct historical throughput units and the status of the balanced-skip prototype.

## CORE-CONTRACTS

Add normative requirements for:

- Source revision identity, checked byte edits and included-range semantics.
- Complete scanner checkpoint state and examined-input dependencies.
- Projection preconditions, summary effects and continuation equivalence.
- Transactional rollback of scopes, declarations, semantic IDs and diagnostics.
- Supported ambiguity resolution and explicit branch-limit failures.
- Complete, recovered, partial, cancelled and resource-exceeded results.
- Full-syntax losslessness versus intentional partial opacity.
- Reuse eligibility and invalidation, including grammar/dialect version changes.
- Maximum native recursion, explicit stack/heap limits and work accounting across all phases.
- Public compatibility matrix and intentionally non-stable instrumentation fields.
- Separation between recognition, materialization, retention and query selection.

## CORE-PLAN

1. Start the executable baseline and second-language feasibility work immediately.
2. Schedule bounded recovery fundamentals before incremental certification.
3. Make E1 a genuine generated-versus-procedural comparison.
4. Make E3's failure response explicit: revise the cut mechanism or retain the specialized execution path.
5. Define independent syntax, outline and facts migration decisions.
6. Require two real frontend packages before stabilizing the core API.
7. Defer nonessential query tooling, broad implementation waves and removal of legacy paths.

## CORE-QUALIFICATION

Add dedicated scorecards for:

1. Legacy exact contract compatibility.
2. Independent language recognition accuracy.
3. Grammar generation, conflict and table correctness.
4. Projection-cut and suffix equivalence.
5. Recognition selectivity with instrumented work counters.
6. Recovery usefulness and damage containment.
7. Incremental freshness equivalence and fallback effectiveness.
8. Persistent memory retention after long edit histories.
9. Semantic and CFG correctness beyond structural-key parity.
10. Package reproducibility, feature isolation and independent onboarding.

Each scorecard should specify input provenance, oracle version, expected output, permitted differences, failure thresholds, resource measurement method and the decision triggered by failure.

---

## Questions for Authors

- **[Q1]** What exact observable summaries allow an initializer to be skipped when the initializer determines declaration kind?
- **[Q2]** Can the generator prove that removing recognition states does not alter scanner terminal eligibility at shared boundaries?
- **[Q3]** What is the maximum deferred semantic output when a GLR conflict remains unresolved across a large function?
- **[Q4]** If a valid parse requires a discarded GLR branch, what prevents a false successful result?
- **[Q5]** What comparison justifies reusing a subtree when the LR top state matches but the continuation beneath it differs?
- **[Q6]** How does the engine account for input examined but not consumed by an external scanner?
- **[Q7]** What is the permitted physical-to-live memory ratio after repeated edits and deletion of most of the document?
- **[Q8]** Which contract wins when preserving legacy malformed output conflicts with a configured resource limit?
- **[Q9]** Which generated-backend failure would actually cause procedural recognition to remain supported?
- **[Q10]** Can a language agent introduce a new component without editing the shared core, changing existing IDs or manually resolving generated registry conflicts?

---

## Inline Annotations

> “trivia preserved for full tree, skipped in outline projection”

**[W1] FATAL if literal — proposal line 15.** JS documentation ownership is determined while consuming trivia. Replace “skipped” with “not retained as syntax, but processed for all required observable effects.”

> “body/initializer/opaque regions compiled to lexically-aware balanced-skip edges”

**[W1] FATAL if general — proposal line 19.** JS initializers determine symbol classification; Rust and C# bodies emit nested declarations. Require explicit projection cut eligibility and summary recognizers.

> “grammar validator rejects undeclared conflicts, nullable loops, lexical overlaps”

**[W3] MAJOR — proposal line 16.** Reject unresolved or ambiguous overlaps, not all lexical overlaps. Keyword/identifier overlap, contextual keywords and longest-match operators are normal language features.

> “reuse old subtrees outside edit where context/state matches; stop on resync”

**[W4] MAJOR — proposal line 23.** Specify which state, continuation, lexical dependencies, examined range and ambiguity/recovery metadata are required. A coincidentally matching token suffix or top LR state is insufficient.

> “fallback to full/smaller-range reparse on mismatch/error/ambiguous/non-comparable scanner states”

**[W4] MAJOR — proposal line 23.** An invalid boundary generally requires a larger certified region or full reparse. A smaller range is acceptable only if independently established as safe.

> “complete lossless tree always”

**[W2] FATAL as unconditional — proposal line 24.** This conflicts with arbitrary memory/node limits and cancellation. Define which completion states guarantee a tree.

> “max depth not needed for explicit stack but still node depth queries”

**[W2] MAJOR — proposal line 25.** Explicit stacks relocate depth pressure to the heap; they do not remove it. Construction, traversal, destruction, snapshot retention and scanner state still require bounds.

> “Hand-written per-language recursive descent is rejected as default for multi-agent extensibility/consistency”

**[W3] MAJOR — proposal line 36.** Reasonable as a preferred research direction, but stronger than the comparative evidence. Preserve an explicit backend-selection decision after E1.

---

## Verdict

The proposal is **ready to become an experiment-driven architecture plan after the specified contract revisions**, not yet ready to become an unconditional implementation mandate.

I have changed my position on one substantive point: a generated LR-family backend is sufficiently justified as the preferred candidate for multilingual full syntax, provided the procedural comparator remains genuine and backend selection is reversible.

I have not changed my position on preserving specialized execution. The repository contains direct counterexamples to generic outline cuts, and no experiment has yet demonstrated that a compiled replacement preserves their behavior and performance.

**Highest-priority revision:** treat projection correctness as a first-class technical problem, with its own contracts, proofs, benchmarks and failure outcomes.

**Confidence:** 0.94 in the identified compatibility and architectural contract issues; 0.80 in the generated-first experimental recommendation, pending implementation evidence.

## Sources

Repository evidence and preserved historical receipts use the same revision and local archive paths as Round 1.

- [Reviewed repository revision](https://github.com/Masiss/code-outline/tree/b4ce57932f62f00f770159a184792d6149294253)
- [JS/TS outline member classification](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/src/frontends/js_ts/outline/members.rs)
- [Rust nested item recognition](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/src/rust.rs)
- [C# local function recognition](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/src/csharp/locals.rs)
- [Go receiver linking](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/src/go/mod.rs)
- [Original JS/TS pilot and compatibility findings](https://github.com/Masiss/code-outline/blob/b4ce57932f62f00f770159a184792d6149294253/docs/PILOT-UNIFY-JS-20261216.md)
- [Tree-sitter parser runtime, including reuse checks](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/lib/src/parser.c)
- [Tree-sitter subtree state and dependency metadata](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/lib/src/subtree.h)
- [Tree-sitter external scanner contract](https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/docs/src/creating-parsers/4-external-scanners.md)
- [GNU Bison — GLR semantic actions](https://www.gnu.org/software/bison/manual/html_node/GLR-Semantic-Actions.html)
- [GNU Bison — LR table construction and IELR/LALR trade-offs](https://www.gnu.org/software/bison/manual/html_node/LR-Table-Construction.html)
- [GNU Bison — Mysterious conflicts](https://www.gnu.org/software/bison/manual/html_node/Mysterious-Conflicts.html)
- Main proposal: `/tmp/phase12-main-proposal.md` (local, reviewed read-only).
- Phase 10 timing evidence: `.cache/code-parser-20261215/phase10-20261216/REPORT.md:118–146`.
- Pilot timing evidence: `.cache/code-parser-20261215/pilot-unify-js-20261216/final/performance/outline-new.summary.json`.