# CORE_CHANGE_REQUESTS — Independent Sprig frontend experiment

No core files were modified by this experiment. The Sprig frontend works through existing
public contracts, but the following core defects and public-contract gaps were discovered.
Line references are from the core tree at validation time (2026-12-17 ~02:57 UTC; core was
being refactored concurrently, so function names are the authoritative anchors). Evidence is
reproducible with `cargo run --offline --quiet --example contract_probes` and
`cargo test --offline` inside `experiments/independent_frontend`.

## CR-1 — `TokenCursor::emit_diagnostic` double-charges the diagnostic slot (defect)

- Severity: **medium**.
- Missing/incorrect behavior: `src/engine/parser_support.rs:313-325` (`emit_diagnostic`)
  calls `budget.diagnostic_slot()` and pushes to `EventBuffer`. The module driver then
  charges `budget.diagnostic_slot()` again for every returned `ItemParse.diagnostics` entry
  (`src/engine/frontend.rs:503-516`, plus width-mismatch branch). Any external frontend that
  uses the provided cursor helper loses diagnostics when the cap is tight and double-counts
  `diagnostics_suppressed`.
- Evidence: `examples/contract_probes.rs` uses `TokenCursor::consume_error_token` with
  `max_diagnostics: 1` on source `"return"` and prints:

  ```text
  cursor: Recovered, returned=0, stored=1, suppressed=1
  Sprig: Recovered, returned=1, stored=1, suppressed=0
  ```

  Sprig works around it by calling `EventBuffer::diagnostic` directly and only checking
  `budget.recovery_attempt()`/`budget.step()` in `src/parser.rs` (`recover`), leaving slot
  charging to the driver.
- Minimal proposal: pick one charging owner. Preferred: remove `budget.diagnostic_slot()` from
  `TokenCursor::emit_diagnostic` (driver owns slot allocation for returned diagnostics), and
  update its doc comment accordingly. Alternative: driver stops re-charging returned
  diagnostics and contracts explicitly require frontends to charge every diagnostic; that
  would break frontends that emit diagnostics without the cursor helper.
- Why it matters: public helper advertised as "respecting the parse-session diagnostic slot
  cap" silently drops the first returned diagnostic at `max_diagnostics = 1`.

## CR-2 — One-shot/session entry points lex before plan/source-size validation (defect)

- Severity: **medium-low**.
- Missing/incorrect behavior: `parse_module` (`src/engine/frontend.rs:649-665`) and
  `IncrementalSession::open` (`src/engine/session.rs:81-101`) call
  `frontend.tokenize`/`tokenize_document` and `validate_lossless_tokens` before
  `parse_lexed_module` checks `supports_plan` (`frontend.rs:339-342`) and
  `max_source_bytes`/4 GiB (`frontend.rs:343-345`). `Frontend::tokenize` is infallible.
- Evidence: `contract_probes` output:

  ```text
  one-shot: SourceTooLarge, lexer calls=1
  session: SourceTooLarge, lexer calls=1
  unsupported plan: UnsupportedPlan("surface_syntax"), lexer calls=1
  ```

  For a source larger than `u32::MAX` (not allocated in tests; code inspection), Sprig's
  tokenizer must return an empty `LexedSource` because token spans cannot be represented;
  `parse_module` then fails `validate_lossless_tokens` with `InvalidTokenStream` before the
  size check can return `SourceTooLarge`.
- Minimal proposal: at the start of `parse_module` and `IncrementalSession::open`, check
  `!frontend.supports_plan(plan)` → `UnsupportedPlan`, and `source.len() > u32::MAX as usize
  || source.len() as u64 > limits.max_source_bytes` → `SourceTooLarge` before invoking any
  frontend tokenizer. Consider documenting/handling infallible tokenizer behavior for
  over-limit sources.
- Why it matters: avoids input-proportional lexing work before rejecting over-limit or
  unsupported-plan requests and fixes the >4 GiB error classification.

## CR-3 — `ReuseCandidates::take` is `pub(crate)`; external frontends cannot consume statement reuse (contract gap)

- Severity: **medium** for the full incremental contract; low for the toy onboarding run
  (top-level reuse works and incremental == fresh).
- Missing/incorrect behavior: `Frontend::parse_top_item_with_reuse` passes
  `&mut ReuseCandidates` (`src/engine/frontend.rs:145-156`) and
  `reuse_statement_parent_kinds` exists (`frontend.rs:161-164`), but `ReuseCandidates`
  publicly exposes only `new`, `insert`, `is_empty`, `len` (`src/engine/reuse.rs:71-98`);
  `take` is `pub(crate)` (`reuse.rs:99-121`). The driver consumes only `TopItem` candidates
  (`frontend.rs:392`). Statement candidates inserted by `IncrementalSession` can therefore
  never be consumed by an external frontend. An external frontend claiming
  `reuse_statement_parent_kinds` cannot splice reused statement subtrees from the passed
  `ReuseCandidates`.
- Evidence: `src/engine/reuse.rs` public surface; built-in frontends call
  `reuse.take(...)` from inside the crate (`src/engine/frontends/python/core.rs`,
  `src/engine/frontends/javascript/core.rs`). Sprig implements only the top-level boundary
  hook and does not declare statement parents.
- Minimal proposal: make the monotonic consume API public, e.g.
  `pub fn take(&mut self, unit: ReuseUnitKind, new_token_start: usize) -> Option<ReuseCandidate>`
  (or a public `take_statement`/`pop_at` equivalent preserving discard-older-candidates
  semantics).
- Why it matters: statement-level reuse is part of the documented incremental core contract
  but unreachable by independently developed frontends without editing core.

## CR-4 — `query::find_field_nodes` stops at the first token (defect)

- Severity: **medium**.
- Missing/incorrect behavior: `src/engine/query.rs:342-356` uses
  `while let Some(WalkItem::Node { .. }) = walk.next()`. `Walk` also yields `Token` items, so
  iteration stops at the first token encountered — typically the first leaf of the root's
  first node. The function returns no spans for ordinary trees even when matching field
  nodes exist.
- Evidence: `contract_probes` prints `find_field_nodes(DECLARED_NAME)=0` for `let x = 1;`,
  while `query`/`walk`/`Cursor` in `tests/conformance.rs` find the declared-name nodes
  `x` and `f`. The initial run of the cursor conformance test failed on this helper:
  `assertion left == right failed: left: [], right: ["x", "f"]`.
- Minimal proposal:

  ```rust
  for item in tree.walk() {
      if let WalkItem::Node { field: item_field, span, .. } = item
          && item_field == field
      {
          spans.push(span);
      }
  }
  ```

- Why it matters: public query helper silently returns wrong results; external conformance
  suites will trip on it. Sprig's conformance test uses `query`/`walk`/`find_nodes` instead.

## CR-5 — `ItemParse.status` is not reflected in item node flags by the driver (onboarding footgun)

- Severity: **low-medium**.
- Missing/behavior: `parse_lexed_module` combines `ItemParse.status` into module status and
  marks the top item (`frontend.rs:392-530`), but does not stamp `NodeFlags::RECOVERED` /
  `PARTIAL` / `ERROR` onto the item node based on that status. Incremental reuse collection
  rejects only items whose own node flags intersect `ERROR | RECOVERED | OPAQUE | PARTIAL |
  CONTEXT_SENSITIVE` (`src/engine/session.rs:380-390`). External frontends must manually
  stamp flags on the item root (Sprig does in `src/parser.rs` `item`; built-ins do in
  `python/parser/mod.rs:104-108` and `javascript/frontend.rs:106-112`), otherwise a recovered
  item without flags could be treated as a clean reuse candidate.
- Evidence: code inspection of `parse_lexed_module`, `session.rs` reuse filter, and the
  manual flag handling in Sprig and built-in frontends. Sprig's incremental test
  `sequential_edits_reuse_unaffected_items_and_recover_without_fallback` exercises
  recovery + reuse with flags correctly set.
- Minimal proposal: have `parse_lexed_module` normalize the item root's flags from
  `parsed.status` (e.g., mark `RECOVERED` for `Recovered`, `PARTIAL` for partial/cancelled/
  resource errors) after `hoist_node`/`mark_top_item`, or expose a public helper
  `finish_item_node(events, status)` that frontends return.
- Why it matters: prevents a silent incremental-reuse correctness footgun for new
  frontends; no new product behavior beyond enforcing the existing contract.

## Non-request notes (maturity, not blocking this dry run)

- `grammar-dev` is dev-only and there is no generated binding between grammar terminal names
  and `LanguageSpec` token IDs; keeping `sprig.gr` and `src/spec.rs` synchronized is manual,
  checked by fixture coverage tests.
- `LanguageSpec`/`validate_schema` validate IDs/kinds but do not express per-node allowed
  fields or required-field cardinalities (E6 normalized CST schema validation gap).
- No public extension point for `Engine`'s global facade exists (intentional per
  CORE-CONTRACTS no-plugin-ABI policy); direct `parse`, `IncrementalSession`, and owned
  `FrontendRegistry` work for external frontends.

## Resolution status (core working tree, 2026-12-17 later)

All five requests were fixed in the core after the initial experiment; the
standalone crate continues to compile and pass unchanged (`cargo test --offline`:
13 passed, 0 failed) and `contract_probes` now reports:

```text
one-shot: SourceTooLarge, lexer calls=0
session: SourceTooLarge, lexer calls=0
unsupported plan: UnsupportedPlan("surface_syntax"), lexer calls=0
find_field_nodes(DECLARED_NAME)=1
cursor: Recovered, returned=1, stored=1, suppressed=0
Sprig: Recovered, returned=1, stored=1, suppressed=0
```

- **CR-1 fixed:** `TokenCursor::emit_diagnostic` only queues into the event
  buffer; the module driver owns diagnostic-slot charging once.
- **CR-2 fixed:** `parse_module` and `IncrementalSession::open` pre-validate
  `supports_plan` and source-size/limit bounds before invoking a tokenizer.
- **CR-3 fixed:** `ReuseCandidates::take` is now public with monotonic
  candidate semantics documented, enabling external statement reuse.
- **CR-4 fixed:** `query::find_field_nodes` iterates all `WalkItem`s instead of
  stopping at the first token.
- **CR-5 fixed:** `parse_lexed_module` normalizes `ItemParse.status` into item
  node flags (`RECOVERED`/`PARTIAL`), so reuse candidate filtering cannot accept
  a recovered item without flags.
- **Residual gaps** remain non-code gaps: grammar-to-`LanguageSpec` metadata is
  still manual, normalized field-schema/per-node field-cardinality
  validation is not represented in `LanguageSpec`, and no plugin ABI exists by
  design. These are documented for subsequent developer-readiness work.
