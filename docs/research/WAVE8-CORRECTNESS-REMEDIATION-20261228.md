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

