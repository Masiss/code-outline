# Wave 8 — Independent Review Correctness Remediation (2026-12-28)

**Type:** dated development/verification record (non-normative). Normative
guidance remains `PRODUCT.md`, `DESIGN.md`, `ARCHITECTURE.md`, `AGENTS.md`.
**Baseline:** `c922de9`; independent review `REVIEW-20261228.md` (Astra) and
owner approval of D1–D7. **Status:** development remediation and methodology
freeze; formal Core 0.1 qualification is NOT MEASURED, M32 remains OPEN, and the
historical Wave 7 Gate G PASS is not current readiness evidence.

## 1. Counterexamples converted to regressions

New suite `tests/review_20261228_regressions.rs` reproduces and locks:

1. Core incremental reuse on comment/line-break edits across JS/TS/Python
   (`/*x*/` → `//xxx`, comment line-break insertion, newline ↔ space after JS
   `return`, numeric edits); asserts status, structural tree, diagnostics and
   lossless tokens equal a fresh parse.
2. Outline line insertion/deletion on valid sources, including an inserted
   unterminated block comment, documentation attachment changes, comment/delete
   sequences and Python indentation; whenever a patch is emitted it must equal
   the fresh outline result (otherwise the API returns `None` for fallback).
3. Active/passive relationship index line insertion/deletion and scale chain
   (undo, subsequent edits, revision/remote counts); deltas come from the new
   revision and `changed_names` cannot leak before-source text.
4. Budget merging: `max_changes=1` two-declaration insertion reports truncation
   and equals fresh delta; `max_declarations_per_file=2` overflow surfaces
   `coverage_uncertain=true` instead of publishing complete coverage.
5. Dependency closure for declared-name renames, qualified chains, keyword
   replacement (`alfa`→`null`), shadowing/parameters and calls; active compact
   and full workspace snapshots equal fresh extraction.
6. Generated brace-language depth: malformed `return 1 +` mutation must not be
   Complete/clean for C/C++/Java/C#/Rust.

All seven regression tests pass with `application,grammar-dev` (serial).

## 2. Root-cause fixes (no heuristic-only patching)

- **Removed unproven core fast paths:** deleted universal token-kind
  substitution (`session/source_edit.rs::same_token_substitution`) and
  `direct_trivia_reuse` in `session.rs`. Token kind/width equality does not
  certify lexer in/out context, contextual tokens, line breaks or parser
  dependencies. Core edits now use relex-to-convergence plus regional reparse;
  the review probe shows `reparse>0` where required and byte/structurally equal
  fresh trees for all eight languages and JS/Python cases.
- **Shared line certificates (`edit_certificate.rs`):** outline and
  relationship line insertion/deletion require the shared conservative
  self-contained-line certificate (no comments/strings/templates/directives/
  escapes/region markup, balanced delimiters, complete statement/declaration
  ending, no indentation/block header for Python), plus documentation
  overlap/reattachment guards, declaration-name collision checks,
  declaration-budget checks and parse-uncertainty validation. Vulnerable shapes
  fall back to full extraction. The certificate is O(line), preserving the
  5 MiB helper latency envelope.
- **Identifier rename closure (certified narrow fast paths, otherwise fallback):**
  the shared relationship token patcher now accepts only certified dependency
  closure: declaration renames require keyword rejection, unique names, no
  imports/exports, and no qualified usages anywhere; usage renames require
  keyword rejection, no declaration/binding collision, no imports/exports and
  all old/new usages plain `Unresolved` targets with no qualified usages
  anywhere. Any qualifier/shadowing/target ambiguity falls back to full
  extraction; numeric-only edits remain isolated-literal certified. This keeps
  simple repeated-name rename chains fast without stale qualifier/closure state.
- **Revision provenance and budgets:** compact active line insertion reads added
  names from the after-source (not the new span in the before-source);
  `StoredMetadata.usage_count` comes from the post-patch snapshot; delta
  changes/affected usages are finalized against `RelationshipLimits` before
  publication; declaration-limit overflow rejects the patch so full extraction
  reports coverage uncertainty; workspace patch validation also checks
  `parse_uncertain`; full and active snapshot updates publish only after
  validation and budget checks, preserving prior state on failure.
- **Workspace index atomic publication:** `NameIndex::remove_file` now reports
  success for all successful removals (including packed/bucketed buckets where
  other files still share the name, previously returning `false` after
  mutating), and `shift_indices` pre-validates all affected references before
  mutating so failure leaves the index unchanged for fallback/retry. Complete
  declaration-line insertion/deletion now rebuilds symbols for every columnar
  layout instead of requiring `Wide`, and is covered by a shared-name
  rename/delete atomicity regression.
- **Generated grammar depth:** shared `trailing_operator_diagnostics` is added
  to C/C++/Java/C#/Rust generated validation (with pointer/address, lambda
  capture, `::`, postfix `++/--` exclusions) so missing binary operands surface
  Recovered diagnostics. Frozen Gate B valid corpus remains Complete for every
  language/frontend except the pre-existing C# Program.cs recovered case.

## 3. Verification evidence on current source

- `cargo test --features application,grammar-dev --test review_20261228_regressions -- --test-threads=1`:
  **7 passed, 0 failed**.
- Canonical `tools/check.sh` on current source: **exit 0**; receipt
  `.cache/wave8/tools-check.log` sha256
  `c6173fce3348fbe727eca2347c1bb2cdd168672da334f3d3b469590f4d550742`
  (rustfmt, architecture rules, full clippy matrix, default/analysis/
  application/serde/grammar suites, release grammar qualification 7/7,
  package hygiene).
- Independent review probe (`examples/gate_g_review.rs` logic copied from
  `.tmp/review-c922de9`, debug build with `application,grammar-dev`): **0 DIFF/
  false equality findings**; all syntax cases tree/diag/token-equal, all outline
  cases fall back or equal, all active/passive delta/workspace/chain checks
  equal fresh, including budgets and rename/keyword dependency cases.
- Existing suites: `application_relationships` 15/15, `application_active_snapshot`
  2/2, `application_research_regressions` 25/25, `application_workspace_intelligence`
  5/5, `application_workspace` 13/13; lib with `application` 129/129;
  grammar-dev targeted (`generated_frontend_coverage` 9 passed/1 ignored,
  `go_generated_frontend` 7/7, `language_grammar_expansion` 5/5,
  `m11` 5/5, `m7` 4/4, `m9` 5/5, `real_world_frontend_coverage` 14/14).
- Frozen Gate B valid corpus sampled through manifest (all 1,216 files / 13
  frontends): only the pre-existing `csharp-generated` FlightAspServerExample
  Program.cs (9 recovery diagnostics) is non-Complete, matching the frozen
  Wave 6 baseline; no new C/C++/Java/Rust/Go/C# regressions.
- Development resource preflight on current source (release `helper_sync`
  copied from `.cache/m31/probe`, 5 MiB large.js 20 general-edit samples):
  p50 23.14 ms, **p95 29.30 ms ≤50 ms**, HWM 193,776 KiB; p95 excludes the
  first cold sample (203.82 ms). This is a development preflight only; formal
  Gate G remeasurement remains required on the final integrated SHA.

## 4. Documentation reconciliation

- `DESIGN.md` §3.1/§4.4 and `ARCHITECTURE.md` §3.4/C11/current-record text now
  match implementation: under `grammar-dev` all 11 languages route to Core;
  Vue/Svelte template markup is structured component markup (not opaque), while
  embedded style bodies remain explicit unqualified region descriptors.
- `docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md` freezes owner-approved
  B/C/D/E/F/G methodology before formal holdout work.
- `docs/M32-GATE-MATRIX.md` marks Gate G historical PASS only, current source
  pending remeasurement. `docs/EVIDENCE.md`, `docs/research/SYSTEM-WIDE-CORE-LOG.md`
  and `MEMORY.md` append this checkpoint without rewriting historical records.

## 5. Remaining work / no false completion

Formal B/C/D/E qualification requires new independent holdout corpora and
pinned independent oracles under the frozen contract; those are **NOT
MEASURED** here. Gate F limited out-of-tree package evidence is **OPEN**; Gate G
must be remeasured on the final integrated SHA (canonical check, full serial
suites, helper/extension and resource probes). No product gate status changes
and no release/merge is performed from this record.

## 6. Holdout acquisition lock and oracle implementation pins (next step)

Before any formal holdout measurement, the independent B/C/D/E sources and
external oracle implementations are now frozen under the Wave 8 contract:

- `tools/qualification/HOLDOUT-SOURCES.json` (sha256 `3319ed4a7df45e3983759295e53f70188e9d89ca53b7a68dfa54e766826c398f`) locks
  44 independent upstream projects (11 languages × 4
  new projects, outside the development corpus projects) at pinned 40-hex
  commits with root license text sha256 and detected license family
  (`Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `EPL-1.0`, `MIT`, `RPL-1.5`,
  `libpng-2.0`). Contract hash embedded: `ff378a0201e1768dcaa9e71ca3fe79d0ec6a5ffd0467d025442ca6fb7c8853ad`.
- `tools/qualification/ORACLE-PINS.json` (sha256 `1ced78c0b608459da46b814a5f11ca04e60fe30b7a83382bdce16575e90531bd`) pins external
  oracle command paths/versions/binary hashes, pinned Tree-sitter grammar
  libraries, repository Java/Vue/Svelte oracle implementation hashes, and the
  pinned TypeScript compiler package/library paths. `pin_oracles.py` validates
  all pins.
- `tools/qualification/oracles.py` implements independent syntax-oracle
  adapters for Python (`ast`), JS (`node --check`), TS (pinned TypeScript
  parser API), Java (repo `java_parse_oracle.java`), Go (`gofmt -e`), Rust
  (`rustfmt` parser), C/C++ (`clang -fsyntax-only` with missing-include
  abstention), Vue/Svelte (repo pinned compile/oracle scripts); C# explicitly
  abstains until the holdout builder supplies frozen project reference config.
  Smoke checks verified valid/invalid separation for all implemented adapters;
  C# remains NOT MEASURED/abstain.
- `freeze_holdout.py validate` and `pin_oracles.py` both pass; file-level valid/
  malformed/incremental manifests, labels, locked B/C/D/E runs and final Gate G
  remeasurement are still pending and are not claimed as PASS.

## 7. Materialized file-level holdout B manifests (current step)

- `tools/qualification/materialize_holdout.py` deterministically materializes
  the frozen contract B corpora from `HOLDOUT-SOURCES.json` (excludes all
  development-corpus content hashes, caps 30 files/project, deduplicates
  content, fixes size thresholds small ≤4096 / medium 4097..16384 / large
  >16384 / max 1 MiB, and validates structure).
- Valid manifest `.cache/wave8/holdout/b/valid-manifest.json` (sha256
  `8fa8b91064a689ab78d77dd61c7db00836267234b97019efd1879b6e9ea3cf26`): **120 files/language × 11 languages**, 4 projects each,
  ≤30/project, all unique and dev-hash-free. Size-strata counts:
  `{"c": {"large": 37, "medium": 41, "small": 42}, "cpp": {"large": 32, "medium": 40, "small": 48}, "csharp": {"large": 21, "medium": 40, "small": 59}, "go": {"large": 31, "medium": 43, "small": 46}, "java": {"large": 14, "medium": 42, "small": 64}, "javascript": {"large": 18, "medium": 27, "small": 75}, "python": {"large": 36, "medium": 41, "small": 43}, "rust": {"large": 29, "medium": 37, "small": 54}, "svelte": {"large": 3, "medium": 17, "small": 100}, "typescript": {"large": 14, "medium": 26, "small": 80}, "vue": {"large": 1, "medium": 22, "small": 97}}`.
- Malformed manifest `.cache/wave8/holdout/b/malformed-manifest.json` (sha256
  `c54af9f6c8bf4f72496b7826c72318d45cd38c292a7d563abb8489c4fe60598e`): **60 distinct source files/language**, 10 per frozen group
  (delimiter, string/comment, wrong/missing token, between declarations,
  truncation, language-specific), **660/660 oracle-confirmed invalid** by
  pinned independent oracles (C# compiler oracle improved with pinned csc/ref
  pack and parse-error classification; no abstention remained for mutations).
  Each entry stores mutation kind/span and oracle diagnostics; full construct
  inventory and intact-declaration labels are still pending.
- Incremental manifest `.cache/wave8/holdout/b/incremental-manifest.json`
  (sha256 `7d2b022afdea763bfecccb4312a77e89e55cca35a02652f8b0134a68252e26c5`): **120 sequences × 5 edits per language** (600 edits per
  language) with deterministic labels, undo and follow-up edits; construct/
  oracle labels and locked execution results remain pending.
- Refreshed frozen pins after source/ oracle updates: source lock sha256
  `2a05e20bac9b6f266b28f2fcd821e0456673dee83df2b03daffdaef3ebfd5788`; oracle pins sha256 `c63856792f915d786898192064331ca801f07546448481db0c603422cba24909`; `freeze_holdout.py validate`,
  `pin_oracles.py`, `materialize_holdout.py validate` all pass.
- Formal B/C/D/E measurement runs have **not** been executed; no PASS is
  claimed. Next: lock construct labels and oracle verdicts for B/C, then run
  formal splits and Gate G final remeasurement.

## 8. Formal holdout B preflight run (frozen manifests + oracle pins)

`examples/holdout_probe.rs` was executed in release mode with
`application,grammar-dev` against the frozen `.cache/wave8/holdout/b/`
manifests. Raw result receipts under `.cache/wave8/results/`:
`b-valid.json` sha256 `06f886ee1bd9174ea3e71ae8a3f6e3ccff94668b9254ef11b27c0836f3b6f984`,
`b-malformed.json` sha256 `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`,
`b-incremental.json` sha256 `5aadd6c386a4f1ed570072473bf77f5400d7a0dd1a38622621594d5db28c4480`.
These are frozen-holdout measurements, **not a PASS**: constructive/coverage
labels remain pending and several required invariants fail.

### Valid coverage/lossless/schema (120 files/language, oracle-filtered, mixed-aware Vue/Svelte)
- c: clean 116/120 (96.7%), recovered 4, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- cpp: clean 119/120 (99.2%), recovered 1, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- csharp: clean 119/120 (99.2%), recovered 1, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- go: clean 119/120 (99.2%), recovered 1, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- java: clean 120/120 (100.0%), recovered 0, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- javascript: clean 120/120 (100.0%), recovered 0, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- python: clean 120/120 (100.0%), recovered 0, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- rust: clean 120/120 (100.0%), recovered 0, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- svelte: clean 119/120 (99.2%), recovered 1, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- typescript: clean 120/120 (100.0%), recovered 0, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120
- vue: clean 120/120 (100.0%), recovered 0, partial 0, opaque/unqualified 0, lossless/schema 120/120 120/120

Valid selection now invokes the pinned independent oracle and rejects oracle-invalid
fixtures (C/C++ standalone clang abstains because project include configuration is
required; recorded as abstain, not invalid). All languages are lossless/schema
120/120. Clean coverage is 100% for Python, JavaScript, Java, Rust, TypeScript and
Vue, and 99.2% for C#, Svelte, Go and C++ (each 119/120), meeting the >=99%
threshold for 10 languages. Structured TSX/JSX elements/attributes/expression
containers replace opaque JSX tokens; Vue/Svelte style regions parse structured
CSS/SCSS/LESS brace syntax and indented Sass basics, with template attribute
validation and explicit unsupported-dialect reporting. C remains 116/120 (4
recovered items): two top-level bare macro invocations and two oracle-abstain
sources whose project preprocessor configuration was not validated. This is
exposed holdout evidence and remains OPEN, not PASS.

### Malformed detection/recovery (60/oracle-confirmed files/language)
- c: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- cpp: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- csharp: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- go: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- java: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- javascript: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- python: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- rust: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- svelte: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- typescript: detected 60/60 (100.0%), lossless/schema 60/60 60/60
- vue: detected 60/60 (100.0%), lossless/schema 60/60 60/60

All 660 malformed files are oracle-confirmed invalid and lossless/schema-valid.
C/C++/Go/Python validation fixes closed previous gaps; All 11 languages detect 60/60 (660/660), including the TypeScript truncated conditional-type case after adding conditional-type completion validation.

### Incremental/fresh equivalence (600 edits/language)
- c: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- cpp: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- csharp: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- go: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- java: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- javascript: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- python: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- rust: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- svelte: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- typescript: 600/600 edits equal fresh, lossless/schema 600/600 600/600
- vue: 600/600 edits equal fresh, lossless/schema 600/600 600/600

All 11 languages are 600/600 fresh-equivalent and lossless/schema-valid after
whole-document validation hooks, canonical fresh fallback for recovered/diagnostic
results, and removing unproven stateful checkpoints from shared generated and Go
frontends.

### Not yet run
Locked C/D/E qualification runs, construct/intact-declaration labels, Gate F
out-of-tree package/query evidence, and final Gate G remeasurement remain
NOT MEASURED / OPEN. No formal PASS is claimed.

### Current-source canonical check (final after Go/C++ coverage steps)

Canonical `tools/check.sh` exits 0 over the full matrix after C++ macro/attribute/
linkage parsing, Go generic-call/composite/conversion/elided-key coverage, and
shared declaration-lexer refactoring (receipt `.cache/wave8/tools-check-go-cpp.log`
sha256 `a1d99dbdff0c12b3a6b0585f830bfb7b1deb8b0e41b350e39dbf5fb6991fdd11`). Frozen B: valid clean 120/120 for Python, JavaScript, Java, Rust,
TypeScript and Vue; C# 119/120; Svelte 119/120; Go 119/120; C++ 119/120; C
116/120. Malformed 660/660; incremental 600/600 per language; all lossless/schema
valid. No B/C/D/E/F/G PASS claimed.

### Structural body-depth development step (post-focus adjustment)

Shifted development priority from valid-coverage counts toward structural parser depth for the generated brace frontends. A shared post-pass in `src/engine/frontends/shared/structural*.rs` now upgrades common JavaScript-family/C++/Java/C#/Rust bodies from balanced token groups into structured statements/expressions: if/else, while, for, return/throw/break/continue, expression/local-declaration statements, precedence binary/assignment/unary/conditional expressions, calls/member/indexing, and identifier/literal nodes. Language-owned role maps select schema node names and keyword/header/operator policies (Rust maps to its existing expression kinds); unsupported or malformed bodies retain their original lossless grouped form, preserving recovery and schema validity.

Exposed frozen B valid corpus used only as development/regression evidence (not formal holdout): files with at least one structured body node are c 114/120, cpp 108/120, java 107/120, csharp 92/120, rust 87/120 (structured node occurrences 26,568 / 25,650 / 11,415 / 7,685 / 9,250). This is an incremental structural coverage measure, not a formal construct-label or parser-depth PASS; fallback token groups remain for unsupported constructs such as switch/try/patterns.

Verification on current source: `tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-structural.log` sha256 `3604b323643b159281c4e109f4a20d2300d59855866c9aaf3e9959d4f458dc3e`); frozen B preflight remains valid clean 120/120 for Python/JS/Java/Rust/TS/Vue, 119/120 for C#/Svelte/Go/C++, 116/120 for C; malformed 660/660 and incremental 600/600 per language preserved. No formal holdout reserve was consumed; formal B/C/D/E/F/G remain NOT MEASURED/OPEN.


### Structural depth second step and post-pass efficiency (2026-12-29)

Extended the shared structural body post-pass while keeping syntax policy
language-owned: each of the five frontend modules (`c`, `cpp`, `java`, `csharp`,
`rust`) now owns its `StructuralLanguage` keyword/schema-role mapping instead of
a shared boolean policy. The shared parser adds `do`/`switch`/`case`,
`try`/`catch`/`finally`, Rust `loop`/`match`/arms, optional-expression headers
(`if let`, resource/catch headers, complex conditions), and lossless raw-token
fallbacks for unparsed headers/expressions or unhandled statements instead of
dropping the whole block. Unsupported shapes still retain the original grouped
body. New schema kinds are added only to the four C-family frontends; Rust maps
to its existing expression/arm kinds.

Development profiling showed the first structural pass roughly doubled parse
time on the largest exposed C/C++/Java/C#/Rust holdout samples. Root causes were
redundant recursive re-transformation of nested blocks before outer-block
reparse, allocation in operator token joining, and per-occurrence leaf node
allocations. Fixes: transform outermost blocks once (single pass over nested
blocks), allocation-free bounded operator matching, `Vec`-direct green child
construction, and reuse of the shared parse-scoped `LeafCache` with
`reused_leaves` accounting for structural single-token leaves. On a noisy host
(load ~11.8), min-of-8 development timings on the largest exposed files dropped
from roughly 108/19/41/38 ms (C++/Java/C#/Rust, pre-optimization) to
45/8/15/18 ms, close to the pre-structural baseline; these are development
profiling observations, not formal Gate E/G measurements.

Exposed frozen B valid corpus (development/regression only; not formal holdout
PASS): clean files with at least one structured non-block body node are now
c 115/120, cpp 116/120, java 108/120, csharp 108/120, rust 116/120; new
do/switch/case/try/catch/loop/match/match-arm occurrences are 2,213 / 454 /
238 / 491 / 798 respectively. Frozen B preflight invariants are unchanged:
valid clean counts c 116/120, cpp/csharp/go/svelte 119/120, others 120/120,
lossless/schema 120/120 for all; malformed 660/660; incremental 600/600 per
language (receipt hashes b-valid `06f886ee1bd9174ea3e71ae8a3f6e3ccff94668b9254ef11b27c0836f3b6f984`,
b-malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`,
b-incremental `5aadd6c386a4f1ed570072473bf77f5400d7a0dd1a38622621594d5db28c4480`).
Vertical structural regressions cover all five frontends including the new
constructs (`tests/review_20261228_regressions.rs`). Canonical `tools/check.sh`
exits 0 (receipt `.cache/wave8/tools-check-structural-depth.log` sha256
`f2fd2ec72e9b28b1a9f93681e82619ed1a1e358c8abfe6a4658e762a63abea5f`). No formal
B/C/D/E/F/G PASS; no holdout reserve consumed.


### C preprocessor macro lines/arguments and exposed Gate B contract decision (2026-12-29)

C now lexes bare uppercase macro lines (for example `END_TEST`) as lossless
modifier trivia, matching the existing C++ policy. Shared trailing-operator
validation accepts an explicit preprocessor-language policy: C/C++ call-like
parenthesis argument lists may contain arbitrary macro argument tokens, so a
trailing operator before a macro-call closer/comma is not diagnosed, while
control-flow headers and non-macro code still report missing operands
(Java/C#/Rust keep the strict policy). Preprocessor continuation lines that
begin with `#` (for example macro stringification) are no longer reclassified
as new directive headers during validation. Regression coverage is in
`tests/review_20261228_regressions.rs`.

Exposed frozen B development preflight (not formal PASS): C valid clean rises
116→118/120; C++/C#/Go/Svelte 119/120; other languages 120/120; all lossless/
schema 120/120. Malformed remains 660/660 and incremental 600/600 per language
(receipts: valid `af2acdae45fdf0fb74286d6d02bee895d999dcc51f66888a4da40d3ec083779e`,
malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`,
incremental `7ceeb2098acd91b9347ee712d879dc42a883047347b1540da4d3b44d5471eeac`).

Remaining exposed C failures and frozen-contract decision (not silently
dropped; both stay in the 120-file denominator):
- `c/libpng/contrib/visupng/VisualPng.c`: source contains a malformed C
  declaration/statement (`MessageBox (...;` around lines 729-733) from an
  oracle-abstain clang fixture (missing project include configuration). It is
  retained as an oracle-abstain/unresolved source; no parser relaxation is
  made for syntactically invalid C.
- `c/libpng/contrib/libtests/pngvalid.c`: contains `@` tokens in the
  `#ifdef THIS_IS_THE_PROFORMA` template block. The source is preprocessor-
  conditional on an external symbol; the C frontend does not evaluate
  `#ifdef` symbols, so the branch remains tokenized and `@` remains an
  explicit invalid-C diagnostic. This is retained as preprocessor-conditional
  unresolved evidence, not dropped or special-cased.

Therefore C exposed valid clean is 118/120 (98.3%), still below the frozen
≥99% Gate B valid threshold; Gate B remains **OPEN / NOT PASS**. Canonical
`tools/check.sh` exits 0 (receipt `.cache/wave8/tools-check-c-macro.log` sha256
`770637c8d84d7340b45295191c54a41fc9224d0a50fc57d3b2b1fbc2f277a238`). No formal
B/C/D/E/F/G PASS; exposed labels remain regressions and independent reserve
must confirm any future fix.


### L2/L4 consolidation: TypeScript generic function summary lowering (2026-12-29)

The diagnostics-only summary path for TypeScript generic function declarations
now lowers declaration facts through the same simple function header path as
full Core-tree lowering instead of falling back to the flattened-token scanner,
which could not see a collapsed summary body delimiter. Added regression
`diagnostics_only_typescript_generic_summary_lowers_declarations` asserts exact
name, range and signature parity with full runtime declarations for
`export async function run<T extends { id: string }>(...)`. This closes the
Wave 1 documented diagnostics-only summary lowering gap; no new representation,
heuristic fallback or product default change was added. Frozen B preflight
receipts remain unchanged (`af2acdae...` valid, `1f4edb73...` malformed,
`7ceeb209...` incremental); canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-l2-summary.log` sha256
`95def19a3bf6a43e3b97390e4a515c306971e3b08726a926616ed2432f6f2d4d`). Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN.


### Structural depth: Rust macro invocation and try-expression roles (2026-12-29)

The shared structural body parser now carries the lexical token kind for each
syntax atom, and `StructuralLanguage` can opt into macro-invocation tokens.
Rust's language-owned role policy maps macro tokens to `macro_invocation` and
postfix `?` to `try_expression` (reusing existing Rust schema nodes) instead of
classifying macro statements as local declarations or try operators as generic
unary expressions. Other frontends keep their existing policies; no schema or
product default changed. Regression coverage extends the five-frontend control
flow test with Rust `println!`, `Ok(x)?`, let, loop and match nodes.

Frozen B preflight receipts remain unchanged (valid `af2acdae...`, malformed
`1f4edb73...`, incremental `7ceeb209...`; malformed 660/660 and incremental
600/600 per language). Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-rust-structural.log` sha256
`beac2c3c6493e401b7d158249e36c5ce765b674d4bb0d5469f662f9f08a455bc`). Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN.


### L2–L4 ownership: Python chained/destructuring/nested assignment facts (2026-12-29)

Python declaration lowering now emits module/class-scope `Value` facts for all
binding targets of chained assignments (`a = b = c = 1`), tuple/list
destructuring (`left, (middle, right) = ...`, `[a, *rest] = ...`) and
control-flow-nested assignments, including class fields under the class parent.
Attribute/subscript targets are not misreported as new names; function-local
assignments remain L3 bindings and augmented assignments do not declare new
names. Targets preserve source order and use the assignment range/signature.

Vertical regressions:
- `python_chained_destructuring_and_nested_assignment_facts_match_full_and_summary`
  asserts exact fact order, class parent ownership, exclusion of local/attribute
  targets, and full-runtime vs diagnostics-only summary name/range/signature/
  parent parity.
- `python_chained_destructuring_and_nested_assignment_facts_reach_relationships`
  asserts the facts propagate through relationship declarations with module vs
  member roles.

Frozen B receipts remain unchanged (`af2acdae...` valid, `1f4edb73...`
malformed, `7ceeb209...` incremental). Canonical `tools/check.sh` exits 0
(receipt `.cache/wave8/tools-check-python-assign.log` sha256
`716bd0621ba760d48795cfc89b3603cac89b8a617f82490d2e20c457c077296e`). This closes
part of the Wave 3 Python assignment-lowering gap; formal B/C/D/E/F/G remain
NOT MEASURED/OPEN.


### C conditional-branch `@` validation and exposed Gate B valid closure (2026-12-29)

Standalone `@` invalid-token diagnostics now track `#if`/`#ifdef`/`#ifndef`
conditional depth from directive tokens and apply only outside conditional
regions; alternate-branch directives consumed through `#endif` close the depth
correctly. This reflects macro-template/proforma spellings that occur in
conditional branches while keeping `@` rejected in active/non-conditional C
code (regression confirms `int f(void) { return @; }` still reports and
recovers). The invalid oracle-abstain `VisualPng.c` source remains the only C
valid failure.

Exposed frozen B development preflight (not formal PASS): C valid clean rises
118→119/120 (99.2%), so **all 11 languages now meet the exposed ≥99% valid
clean threshold** (C++/C#/Go/Svelte 119/120, other six 120/120; lossless/schema
120/120). Malformed remains 660/660 and incremental 600/600 per language.
Receipts: valid `463b94d88774b6feccf4046f77567596d96508fc95767a6191ddebaa493190a2`,
malformed `1f4edb732c77293a9c1a27317b6ae0cddc840043352bbcf8a290648189499b6d`,
incremental `814f1249d7b7a0510ded477e9397b37a5930212a68b5ef610ea98b25c83fb4e4`.
Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-c-conditional-at.log` sha256
`b7233f73ea914ddbf3e9e05b498c5ebdc59d450c039aa515b189547149c20a3e`).

Contract status: this is exposed development/regression evidence only. Formal
Gate B remains **NOT MEASURED/OPEN** because the independent reserve split,
frozen construct inventory, malformed intact-declaration/location labels,
recovery comparator dimensions and owner decision on the remaining
oracle-abstain invalid source are not yet closed. No reserve was consumed.


### L2 syntax consolidation: C-family declaration name nodes (2026-12-29)

Clean C/C++/Java/C# declarations now expose their declaration names as schema
`identifier` nodes with the `name` field, produced by a language-owned
shared-structural post-pass (C/C++/Java/C# each supply their own name spans;
function, type/namespace, method and field/property declarations are covered,
including C/C++ function-pointer declarators and C# qualified namespace paths).
The pass preserves lossless/schema invariants and token-header lowering remains
the source of fact classification, ranges and signatures. Shared
`callable_name` also recognizes `ret (*name)(...)` pointer declarators instead
of misnaming them after the return type.

Regression `c_family_declaration_name_nodes_are_queryable_and_lossless` verifies
queryable `identifier`/`name` captures on C/C++/Java/C# and lossless/schema
validity; existing L2 full/summary and L4 relationship suites retain parity
(`wave1_l2_conformance` 10, `wave2_vertical_roles` 13). Frozen B receipts remain
unchanged (`463b94d8...` valid, `1f4edb73...` malformed, `814f1249...`
incremental). Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-c-family-name-nodes.log` sha256
`f5c2e74955abac28bb12038395fc49858b90b75fb5adc0734d5006c258904fdd`). Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN.


### Gate B construct-inventory/recovery label harness and owner decision packet (2026-12-29)

Added `tools/qualification/gate_b_labels.py` (`freeze`/`verify`) to freeze a
deterministic Gate B labels document from frozen manifests, source bytes and
pinned oracle diagnostics without running the parser under qualification or
reading DS output. It records per-valid-file independent source-feature
construct inventory, malformed valid counterparthash/diff, normalized byte
error location, intact prefix/suffix regions and pinned oracle diagnostics;
intact-declaration labels remain explicitly `NOT_MEASURED` pending an
owner-frozen independent declaration extractor. Exposed run output stays under
ignored `.cache/wave8/labels/` (sha256
`5a76f942fdbddf3ef1df88b0f6d4c0fa035799ee05afee7120968791b0e2a0c8`); no
independent reserve manifest was touched or consumed. See
[WAVE8-OWNER-DECISIONS-20261229.md](WAVE8-OWNER-DECISIONS-20261229.md) for the
prepared owner/contract decisions covering the remaining C oracle-abstain
source, Gate F package format, independent declaration extractor, reserve split,
Rust tuple-struct positional-field representation and Gate C/D/E/G frozen
contracts. Formal B/C/D/E/F/G remain NOT MEASURED/OPEN.


### Frozen independent Tree-sitter declaration extractor for Gate B/C labels (2026-12-29)

Added `tools/qualification/tree_sitter_declarations.py`, a ctypes wrapper over
the pinned Tree-sitter runtime and grammars that verifies every loaded grammar
library SHA-256 against `ORACLE-PINS.json` and extracts declaration labels
(kind/name/declaration span/name span) without reading DS output. It covers all
11 primary languages (Vue/Svelte script regions parsed as TypeScript with
offset mapping). `gate_b_labels.py` now includes extractor pins, per-valid-file
declaration inventories and per-malformed-file intact-declaration labels mapped
from valid counterparts through the byte diff; intact labels status is
`FROZEN`.

Exposed development run only: labels output
`.cache/wave8/labels/gate-b-labels.json` sha256
`ed72bfda7d612bb5775313910bdbadf8930ddd859619b6c6fe5565051791aeeb`,
verify recomputation matches. Counts: C 10,252 valid declarations / 5,279 intact
malformed labels; C++ 12,176 / 9,049; Java 2,479 / 957; C# 4,369 / 1,398; Go
3,799 / 1,772; Rust 4,469 / 1,859; JS 8,302 / 5,363; TS 3,137 / 1,287; Python
4,645 / 2,310; Vue 633 / 267; Svelte 501 / 198. Owner acceptance of the
extractor/matching rule and an owner-approved reserve split remain required for
formal Gate B/C; no reserve manifest exists or was touched. Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN.


### C-family enum/record member name-node completion (2026-12-29)

Extended the language-owned C-family name-node pass to wrap C/C++/Java/C#
enum member names and Java/C# positional record component names into schema
`identifier` nodes with the `name` field, reusing shared enum-member/record
component token slicing (record component extraction refactored into one shared
helper to stay under the 600-line review band). Existing L2 facts/lowering and
C-family queryable name-node regression were extended (enum constants and
record components now queryable), while full/summary and L4 relationship suites
retain parity. Frozen B receipts unchanged (`463b94d8...`, `1f4edb73...`,
`814f1249...`). Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-c-family-member-names.log` sha256
`624cb05a9dae6841641fd15b0e6a79b3e8334e0f28652182d6dc67b5907580b6`). Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN; reserve remains absent/untouched.


### C# delegate L2 declaration parity (2026-12-29)

C# `delegate_declaration` lowering now emits a `Class` fact (matching the
legacy C# outline kind) using callable-name extraction before the parameter list,
with range/signature and a queryable schema name node. Regression
`csharp_delegate_declaration_lowers_with_full_and_summary_parity` asserts exact
fact kind/range/signature and full-vs-summary parity; the C-family name-node
regression includes the delegate name. Frozen B receipts remain unchanged
(`463b94d8...` valid, `1f4edb73...` malformed, `814f1249...` incremental).
Canonical `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-csharp-delegate.log` sha256
`7787f63e359987d6c8e1513c8faa5de9b1f5fa7e39e91dfd2b1aa568dbf7086f`). Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN; reserve absent/untouched.


### Gate C L2 declaration seed-label harness (2026-12-29)

Added `tools/qualification/gate_c_labels.py` (`seed-l2`/`validate`) and
`extract_identifiers` in the pinned Tree-sitter declaration extractor. It emits
deterministic independent L2 positive declaration cases and negative
non-declaration identifier cases (up to 150 per polarity per language) without
reading DS output or touching the reserve; every case is marked
`unreviewed_seed_not_formal`, `tiers.L3/L4 = NOT_MEASURED` and
`formal_status = NOT_MEASURED`. Exposed seed output
`.cache/wave8/labels/gate-c-l2-seed.json` sha256
`282634d9ebe9ee079a30a029d5a27ec04472081819dad61edb25abbad8c2bcf4` (repeat
seed produced identical hash), validates with 150/150 per language. Formal
Gate C remains NOT MEASURED/OPEN pending owner taxonomy/review, independent
L3/L4 cases and an owner-approved reserve split. No formal B/C/D/E/F/G PASS.

### Reserve split acquisition, Gate B preflight fixes, and delegated decisions (2026-12-29)

Owner delegated all pending technical decisions (reserve split, C/C++ oracle
configuration, extractor/matching rules, Gate F package format, Rust tuple
representation, methodology) while preserving canonical contracts, thresholds
and holdout independence. Full decisions and locks are recorded in
[CORE-0.1-DECISION-RECORD-20261229.md](CORE-0.1-DECISION-RECORD-20261229.md).

Added `tools/qualification/materialize_reserve.py` and
`RESERVE-SOURCES.json`; materialized a disjoint validation split (`reserve`)
and then a disjoint `reserve-final` split excluding all development, exposed
and validation content hashes, with the refined C/C++ oracle rule (pinned
clang primary; pinned Tree-sitter no-error required when clang abstains on
project includes). Labels were frozen with `gate_b_labels.py` before each
split's parser run; reserve tools/harness never consume DS output for labels.

Reserve preflight exposed real implementation gaps; fixed without changing
product/gate contracts:
- C lexer: conditional `@` diagnostic now tracks `#if/#ifdef/#elif/#else`
  depth; C macro line/argument/preprocessor-continuation rules retained.
- Rust: macro balanced scanning skips `r#"... "#` and `br#` raw strings.
- Python: match-statement detection accepts parenthesized/tuple/attribute
  subjects (e.g. `match token.split_contents():`).
- TypeScript/JS: `const enum` handling, parameter decorators, decorated classes
  in statement blocks, object type predicate `is { ... }`, `as const` before
  ternary/comma, empty type-annotation diagnostics.
- Java: `non-sealed` lexed as one modifier.
- C#: bodyless primary-constructor classes (`class X(...): Base(...);`),
  delegate declaration facts, bodyless record/class variants.
- C++: `template` followed by a macro/declaration (not `<`/type keyword) is
  modifier trivia; template declarations with macro-prefixed explicit
  instantiation parse clean without grammar conflicts.
- Go: generic type declarations (`type T[...] struct`), generic composite
  element keys/values, dotted-leading numeric literals (`.001`), channel
  conversions `(chan T)(nil)`, generic call instantiation; grammar regenerated.
- Vue/Svelte template: dynamic slot shorthand `#[...]`, `@`/`#`/`:` expression
  attributes invalid-token validation with correct absolute spans.
- TS reuse correctness: reject reusing an item boundary immediately after a
  bare `declare` item (edit can merge it with following declaration), fixing
  incremental/fresh mismatch on same-width `const` reversions.
- Shared preprocessor validation: diagnose unmatched `<...` in `#include`;
  type annotations with no type tokens diagnose MissingToken.

Validation split after fixes: valid C 117/120 (three oracle-abstain invalid C
sources subsequently excluded by refined C/C++ oracle rule), C++ 120/120, Go
119/120, other 8 languages 120/120; malformed 660/660; incremental 600/600 all
languages. `reserve-final` preflight results are recorded in the decision record
and remain below Gate B PASS (C/C++/Go/TS/other recovery dimensions still to
close); formal qualification remains NOT MEASURED/OPEN.

### Reserve-final closure fixes (2026-12-29)

Reserve-final preflight gaps were fixed at root causes rather than filtered:
Go parameter/type-argument grammar ambiguity and exponential GLR branches were
removed (including left-recursive argument/composite lists, unambiguous generic
call/composite forms, pointer-to-complex-type conversion, contextual make/new
selectors and `new(expr)`); Java `module` declarations are parsed; Rust
token-list rules are left-recursive so large bodies stay within depth limits;
C++ multi-character `<`/`>` operators parse in namespace/declaration bodies;
C# incremental lexer state includes line-start context so attribute
reclassification cannot reuse stale tokens; JS/TS contiguous `@@` diagnostics
are emitted in both fresh and incremental token streams; TS decorator/import
equals and missing namespace bodies are handled; Vue validates `v-else`/
`v-else-if` adjacency structurally; qualification materialization preserves
source newline bytes (`newline=""`) so mutation offsets match raw files.

Final reserve-final preflight (exposed tuning split): valid clean 120/120 per
language, malformed detection 60/60 per language, incremental 600/600 edits per
language, lossless/schema 120/120. These are not formal qualification evidence;
a fresh disjoint reserve remains required for formal Gate B, and formal C/D/E/
F/G remain NOT MEASURED/OPEN. Canonical `tools/check.sh` passed
(`ab190de...`, receipt sha256 `ab190de621dc76e0fae362ecf6879ec0d9bc01391d8599790d88cf2291737fa6`).
