# M5 Qualification Report (2026-12-20)

Status: **M5 IMPLEMENTATION READY — implementation and bounded-scope
qualification are complete; Gate C competitive performance qualification
remains OPEN because a qualified stable measurement host is unavailable and
F2/F3 formal qualification is not closed.** M5 COMPLETE is NOT claimed, Gate C
is NOT claimed PASS, and no new milestone tag/push/commit was created.

Frozen scope and budget: `docs/archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md`.

## 1. Final capability matrix (baseline -> M5)

Status vocabulary matches the audit (S/P/M/D/N/G/U). Scope is bounded to the
frozen representative subsets; full-language parity is explicitly not claimed.

| Capability | Baseline | Final | M5 evidence / boundary |
| --- | --- | --- | --- |
| Grammar/package validation + codegen | S | S | `.gr`/`.pkg` validation and regenerated tables remain fresh; coverage corpus now exercises every JS/Python reachable production/token. |
| Lexical/contextual streams | P | P | Added terminal mappings for JS `?.`/`??`/`??=`, Python `:=`/`match`/`case`; still no general external scanner protocol. |
| LR/GLR/ambiguity | P | P | No unresolved conflicts added (JS 1 existing bounded conflict, Python 0, Go 1 existing bounded conflict); bounded-GLR contract unchanged. |
| Recovery/incomplete source | P | P | Expanded frontends remain lossless and explicit; malformed recovery tests and known-gap fixtures PASS. |
| Incremental parsing/edit reuse | S | S | Fixed generated-JS selective item boundary split for destructuring patterns (`const {name} = value;`); fresh/incremental structural parity verified on all three frontends. |
| Tree/schema/navigation/projection | S | S | Full/Surface/Outline lossless+schema checks pass for frozen conformance, real-world corpus, and complex fixtures. |
| Structural query/capture | P | S (bounded) | Added compiled textual S-expression query: named node/token patterns, field prefixes, wildcards, captures, string token matches, alternation, quantifiers, predicates, range filter, deterministic step/capture limits, diagnostics. Cross-language JS/Python/Go queries tested. |
| Representative JS depth | P | P/S | Generated+default: optional chaining (member/call/subscript), nullish coalescing/assignment, object/array destructuring (nested/default/rest), pattern/default parameters. Remaining gap: tagged templates, JSX/TypeScript, full ASI; default parser still marks interpolated templates opaque/unsupported. |
| Representative Python depth | P | P/S | Generated+default: `match`/`case` with sequence/mapping/OR/literal/wildcard patterns and walrus in valid contexts; default rejects invalid standalone `total := ...` statement. Remaining gaps: full pattern grammar/class patterns, triple-quoted/full f-string grammar, full Python. |
| Representative Go depth | P | P/S | Generated: multiple/named result lists, variadic parameters, type assertions, `.(type)` switches. Remaining gaps: function literals/function types (deferred after checkpoint regression), generics, channels/select, labels/goto, full Go. |
| Real-world qualification harness | P | S (frozen corpus) | Frozen 36-snippet conformance suite + 8-file licensed real-world corpus + malformed/edit/projection/query workloads PASS. Broader stdlib acceptance is NOT claimed. |
| Resource management | S | S | Query limits and existing parse/GLR/recovery budgets/stress/accounting tests PASS. |
| Public integration | S | S | Added `DocumentSnapshot::query_text` / `IncrementalSession::query_text`; existing Engine/Frontend/registry/session APIs preserved. |
| Competitive performance | P/unknown | P/blocked | No qualified stable-host Tree-sitter comparison performed; F2/F3 OPEN; Gate C not evaluated. |

No capability is counted complete unless implementation, verification and
documentation are present. P2 items (JSX/TS, full stdlib grammars, plugin ABI,
interactive grammar visualizer, further languages) remain non-blocking.

## 2. Shared capabilities implemented

### 2.1 Textual structural query language

New module `src/engine/query_text/` (compiler, matcher, predicate evaluator):

- Compiles query text against `LanguageSpec` to schema-resolved IDs.
- Supports named node/token patterns, `_` any-node/wildcard, string literal
  token matches, `field: pattern` prefixes, captures `@name`, alternation
  `[ ... ]`, quantifiers `? * +` on child patterns, and predicates
  `#eq?`, `#not-eq?`, `#starts-with?`, `#ends-with?`, `#contains?`,
  `#not-contains?`, `#any-of?`.
- Matches ordered child subsequences with bounded backtracking and deterministic
  step/capture limits (`QueryLimits`); range filter requires captures/roots in
  range.
- Reports compile errors with byte offsets; rejects top-level quantifiers,
  unknown kinds/fields, unsupported predicates, and malformed syntax.
- Existing typed `query::Pattern`/`SyntaxQuery` API is unchanged.
- No regex dependency; predicates are dependency-free and documented by tests.

### 2.2 Representative frontend expansion

**JavaScript generated grammar** (`grammars/js_subset.gr|pkg`, regenerated
tables):

- Tokens `QUESTION_DOT`, `NULLISH`, `NULLISH_ASSIGN` mapped to `?.`, `??`,
  `??=`.
- Optional member/call/subscript in postfix chains.
- Nullish expression precedence and `??=` assignment.
- Object/array destructuring binding patterns with nested patterns, defaults,
  rest/spread, trailing commas, empty patterns, and pattern/default function
  parameters.
- Generated internal list wrappers registered with package flattened kinds.

**JavaScript default procedural parser:** added optional-call `fn?.(...)`
handling; existing destructuring/optional/nullish support verified against the
shared conformance slices. Interpolated template literals remain an explicit
default-parser opaque/unsupported gap (generated parser supports nested
templates).

**Python generated grammar** (`grammars/python_subset.gr|pkg`, regenerated
tables):

- Tokens `MATCH`, `CASE`, `COLON_EQUAL` mapped to `match`, `case`, `:=`.
- `match` statement body/case clauses with structural pattern subset: capture,
  wildcard, literals, sequences with `*rest`, mappings with `**rest`, OR
  patterns, parenthesized patterns, string/number/identifier keys.
- Walrus `named_expr` restricted to valid nested contexts (parenthesized primary,
  call arguments, list elements) so a bare invalid statement stays non-Complete.
- Default procedural parser now rejects a standalone invalid `IDENT := ...`
  expression statement with diagnostics (previously over-accepted `Complete`).

**Go generated grammar** (`grammars/go_subset.gr|pkg`, regenerated tables):

- `result_type`/result lists supporting multiple and named results.
- Variadic parameter (`IDENT ...type`).
- Type assertions `expr.(type_expr)` and type-switch marker `expr.(type)`.
- New extra nodes registered for result lists/type assertions.
- Rejected experiment: function-type/function-literal support created a
  bounded-GLR ambiguity between method receivers and function parameter lists;
  enabling GLR for it disabled existing Go session checkpoint recording on
  method items. The experiment was removed; existing checkpoint tests pass and
  the gap is recorded for future targeted work (see `docs/EXPERIMENTS.md`).

### 2.3 Boundary and correctness fix

Generated-JS selective item boundary scanning (`generated/boundary.rs`) now
continues through a destructuring-pattern `}` followed by `=`/`,` instead of
terminating the simple-statement item at the pattern close, while still ending
a simple statement at a closed object/class/arrow body as before. This fixes
incremental Outline parsing of destructuring declarations split at the pattern
`}` (fresh parse was complete, incremental parse recovered) and preserves the
existing exported-class/arrow/body boundary contracts. Regression is covered by
both M5 qualification and existing real-world incremental suites.

## 3. Qualification results

### 3.1 Frozen grammar conformance suite

`tests/m5_qualification.rs::m5_frozen_grammar_conformance_suite_meets_acceptance_threshold`

- 36 frozen snippets (12 JavaScript, 12 Python, 12 Go): **100% Complete**,
  zero diagnostics, lossless yield, schema-valid, and FullSyntax/Surface/Outline
  success on generated frontends.
- Shared JS default subset (11/12 excluding the known interpolated-template
  default gap) and Python default subset (12/12): **100% Complete**.
- Threshold (>=99%): PASS for the frozen suite.

### 3.2 Frozen real-world corpus

`tests/m5_qualification.rs::m5_frozen_real_world_corpus_meets_acceptance_threshold`

Corpus under `tests/fixtures/m5/real_world/` with source/license manifest and
receipt hashes:

- JavaScript (3): `@bcoe/v8-coverage` clone/compare/normalize.
- Python (4): CPython 3.14 `colorsys.py`, `contextvars.py`, `__hello__.py`,
  `keyword.py`.
- Go (1): Go 1.27 stdlib `cmd/asm/internal/arch/s390x.go`.
- All 8 files: **100% Complete** with zero diagnostics, lossless, schema-valid
  under FullSyntax and Outline on generated frontends; all 7 JS/Python files
  also pass default frontends.
- Threshold (>=99%): PASS for the frozen bounded corpus.
- Honest scope note: broader stdlib files (e.g. Python `bisect.py`,
  `codeop.py`; Go `bytes/iter.go`, `archive/zip/register.go`) still parse
  Recovered because full language constructs are intentionally outside the
  frozen subset. Those failures are not hidden by the corpus denominator; they
  are tracked as remaining limitations.

### 3.3 Complex, projection, incremental and recovery workloads

- `m5_representative_frontends_project_recover_and_incrementally_parity`:
  complex fixtures (`javascript_patterns.js`, `python_match.py`,
  `go_expanded.go`) pass Complete/lossless/schema and Full/Surface/Outline;
  edit + fresh structural parity PASS for all three frontends; Go declaration
  inventory confirms expanded constructs.
- `m5_representative_recovery_and_known_gaps_remain_explicit`: malformed
  JS/Python/Go inputs and the remaining JSX/TypeScript gap fixture remain
  lossless and explicit (non-Complete/diagnostic), never silently Complete.
- Existing frontend suites (real-world coverage, generated coverage, Python/Go
  generated sessions, grammar qualification coverage, package validation)
  continue PASS after regenerated artifacts and corpus updates.

### 3.4 Shared cross-language query

`m5_shared_text_query_works_across_javascript_python_and_go` verifies the same
compiled query path over generated JS/Python/Go trees from `IncrementalSession`
snapshots, including node captures for function declarations/definitions and
declaration text anchors.

### 3.5 Independent language oracles / resource invariants

- Existing Python `ast` and Go `go/parser` oracle tests remain available; see
  `docs/QUALIFICATION.md` for manual command status.
- Query budget tests assert `QueryError::LimitExceeded` for tiny `max_steps`
  and compile diagnostics for invalid patterns.
- Existing budget/GLR/recovery/stress/accounting contract suites run in
  `tools/check.sh` and full `grammar-dev` suite.

### 3.6 Qualification scope limits (closeout clarification)

- **36 conformance snippets:** 12 hand-authored targeted snippets per language
  exercise the frozen M5 syntax surface and the existing expanded corpus
  contracts. They are not exhaustive grammar conformance tests, fuzzing, or a
  proof of full-language support; the 100% result applies only to this frozen
  denominator and does not extend to arbitrary JavaScript/Python/Go source.
- **8-file real-world corpus:** 3 JavaScript files from one
  `@bcoe/v8-coverage` package, 4 small CPython 3.14 stdlib modules, and 1 Go
  1.27 stdlib file. This is a small, licensed, bounded-subset sample, not a
  random or comprehensive ecosystem corpus. The 100% result is only for these
  8 files; broader stdlib probes already observed Recovered files (e.g. Python
  `bisect.py`/`codeop.py`, Go `bytes/iter.go`/`archive/zip/register.go`) and
  must not be inferred as passing. No full-language or comprehensive
  Tree-sitter parity claim is made.
- **Independent oracle scope:** the Python oracle validates the default
  procedural Python frontend's declaration extraction against Python `ast` on
  5796 stdlib files / 147564 declarations (Complete, lossless, schema, names
  and byte offsets) plus the stdlib declaration oracle; the Go oracle validates
  declaration names/byte offsets on `go_supported.go` against `go/parser`.
  These oracles do not validate every M5 generated-grammar construct, generated
  CST node shape, JavaScript JSX/TypeScript, error-recovery quality, or
  Tree-sitter structural/performance equivalence. No independent JavaScript AST
  oracle was added in M5.
- **Tree-sitter reference:** the pinned clone and grammar crates are a
  capability reference only. M5 implements a bounded capability subset and
  does not claim tree-shape/ABI/query-language parity or competitive
  performance.

## 4. Competitive performance (Gate C)

- **Host check at measurement attempt:** load average ~2.16 with desktop
  browser processes consuming CPU and memory; this is a shared unstable host,
  not a qualified stable-host window.
- **F2/F3 status:** formal stable-host qualification remains OPEN per
  `docs/ROADMAP.md`/`docs/PERFORMANCE-METHODOLOGY.md`.
- **Decision:** do not run an unbounded/invalid Tree-sitter comparison or claim
  Gate C. No latency/peak-memory/tail-latency or 20% advantage claim is made.
- **Implementation distinction:** accounting/budget work was not claimed as
  physical speedup. The M5 changes are capability/correctness work plus one
  boundary fix; no optimization hypothesis was experimentally re-run. Gate C
  is an external qualification blocker, not a PASS.

## 5. Accepted / rejected / deferred experiments and budget consumption

| Item | Decision | Evidence |
| --- | --- | --- |
| Textual query compiler/matcher | Accepted | `tests/query_language.rs`, M5 cross-language tests |
| JS destructuring/optional/nullish in generated grammar | Accepted | Frozen conformance + real-world corpus + complex fixture tests |
| JS default optional-call `fn?.()` | Accepted | Shared conformance + M5 fixture |
| JS boundary scan regression fix | Accepted | Incremental fresh parity regression on patterns fixture |
| Python match/case + walrus generated grammar; restrict invalid standalone walrus | Accepted | Conformance/real-world tests + default parser rejection test |
| Go result lists/variadics/type assertions/type-switch marker | Accepted | Conformance + complex fixture + existing Go session tests |
| Go function-type/function-literal grammar via GLR | Rejected | Introduced method-receiver/parameter conflict; GLR path prevented checkpoint recording on method items; removed to preserve existing session contracts |
| Competitive performance benchmark campaign | Deferred/blocked | Unstable shared host + F2/F3 OPEN; no Gate C claim |

Budget consumption (frozen 8 work packages): 7 consumed (audit/freeze, query,
JS depth, Python depth, Go depth, qualification corpus/tests, verification &
evidence/docs). 1 reserved/blocked (performance qualification). Optimization
hypotheses: 0/2 experiments used; no new optimization campaign opened.

## 6. Remaining limitations / deferred work

- Generated frontends remain bounded subsets, not full language grammars;
  broad Python/Go stdlib acceptance is not claimed.
- Go function literals/function types deferred due the checkpoint/GLR
  interaction; generics, channels/select, labels/goto remain gaps.
- JSX/TypeScript, tagged templates, full ASI, and default JS interpolated
  template support remain gaps.
- Python full structural pattern grammar, triple-quoted/full f-string grammar,
  and other full-language features remain gaps.
- Tree fields on token children are not materialized in the current tree
  representation; token-level field queries rely on typed token matching or
  predicates. Structural descriptor reuse/chunked snapshot representation and
  nested adapter unification remain the existing M4 deferred directions.
- External plugin ABI/sandboxing remains an intentional non-goal under the
  trusted in-tree development model.
- Gate C competitive qualification remains OPEN; M5 cannot be marked COMPLETE
  until a qualified stable host/measurement window runs the predeclared
  Tree-sitter comparison and Gate C passes.

## 7. Final acceptance gate status

- **Gate A — Capability completeness:** PASS for frozen scope (100% P0, 9/10
  grouped P1 = 90%, P2 non-blocking; no known critical correctness bug or
  unresolved regression after final verification).
- **Gate B — Representative frontend qualification:** PASS for the frozen
  36-snippet conformance suite and frozen 8-file real-world corpus (100% each,
  exceeding 99%), with 100% fresh/incremental equivalence, lossless/schema
  invariants, recovery and resource checks on required workloads.
- **Gate C — Competitive performance:** OPEN / NOT PASS — external stable-host
  qualification + formal F2/F3 blocker; no invalid shared-host claim.
- **Gate D — Engineering quality:** PASS after final verification (see §8);
  generated tables fresh, architecture/size/lint/style checks clean, docs and
  evidence reconciled, no duplicated execution machinery added.

**Final status: M5 IMPLEMENTATION READY** (only external performance
qualification blocker remains open; Gate C not assumed PASS). Do not start M6
without a new explicit scope/budget.

## 8. Final verification receipts

Canonical command record is in `docs/QUALIFICATION.md`; raw receipts are in
`.cache/m5-20261220/receipts/` (ignored by Git).

- `tools/check.sh`: **PASS** (exit 0); default 183 passed/2 ignored, analysis
  202 passed/2 ignored, grammar qualification 7/7, rustfmt/architecture/Clippy
  default-analysis-grammar-dev `-D warnings`/package hygiene all PASS; combined
  result lines 392 passed / 0 failed / 4 ignored.
- `cargo test --features grammar-dev -- --test-threads=1`: **PASS** — 310
  passed / 0 failed / 25 ignored (49 result groups).
- `cargo check --no-default-features`: **PASS** (exit 0).
- Reference oracles (ignored tests run manually): Python oracle **PASS** (2
  tests; 5796 files / 147564 declarations + stdlib declaration oracle); Go
  oracle **PASS** (1 test).
- Deslop default and grammar-dev: **PASS** (`ok: true`, 0 diagnostics).
- Local documentation link check: **PASS** (0 missing links).
- Final status: **M5 IMPLEMENTATION READY**; Gate A/B/D PASS for the frozen
  bounded scope, Gate C OPEN/NOT PASS (external stable-host/F2-F3 blocker).
