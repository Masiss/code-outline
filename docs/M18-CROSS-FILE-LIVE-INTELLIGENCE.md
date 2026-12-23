# M18 — Cross-file Live Intelligence

## Frozen scope (written before substantive implementation)

Baseline: `29624c6` (M17 closeout, tag `m17-live-relationship-intelligence`
pushed). Preserve preexisting untracked `docs/archive/HANDOFF-20261220.md`.
M18 stays standalone: no zg, LSP, compiler, or new model-facing tool/schema.
Core is allowed to evolve; existing feature defaults and correctness
contracts are preserved.

### Goals

1. Wire `RelationshipWorkspace` into the actual Pi helper document/index
   lifecycle so cross-file impact is produced by ordinary edit/sync flow
   without extra model tool calls.
2. Keep cached relationship snapshots coherent across file indexing, external
   mutation refreshes (`sync_paths`/`search changed`), deletion, rename and
   workspace invalidation.
3. Reduce cross-file false positives: a changed declaration in one file only
   affects usages in another cached file that have no same-document candidate
   target (`target == None`). Local lexical candidates remain local evidence.
4. Report new-file declaration impact (added declarations compared against an
   empty prior snapshot) only for unresolved/ambiguous usages in other files.
5. Compact automatic feedback includes bounded `cross_file_affected` and
   `cross_file_truncated` evidence; unrelated edits stay silent.

### Non-goals

- No semantic binding, module resolution, type checking, or compiler claims.
- No new retrieval tool; automatic post-edit feedback remains sufficient.
- No parser/grammar changes and no new runtime dependencies.
- No fine-grained incremental extraction yet (M19 research subject).

### Gates

- Cross-file impact works through helper `context`/edit/`sync` lifecycle
  (unit + integration tests) with fresh-equivalence for snapshots.
- Stale correctness: passive index refresh updates snapshots; deletion removes
  snapshots; external mutation changes are detected by content identity.
- Explicit coverage/truncation remains reported; bounded limits hold.
- Unrelated edits produce no relationship delta and no cross-file warnings.
- Extension feedback renders cross-file candidates compactly and stays bounded.

### Work packages

1. Relationship workspace API: passive `index_snapshot`, active `upsert`
   (with parsed reuse), empty-prior added-file delta, cross-file target filter.
2. Helper lifecycle wiring and compaction of cross-file feedback.
3. Extension feedback rendering + grouped tests.
4. Documentation/evidence updates and full verification.


## Results — M18 COMPLETE within frozen scope (2026-12-23)

- Implemented `RelationshipWorkspace::index_snapshot` passive refresh,
  `upsert_parsed` parsed reuse, added-file cross-file impact, local-target
  filtering, deletion/invalidation cleanup, helper lifecycle wiring and
  compact `cross_file_affected`/`cross_file_truncated` automatic feedback.
- The Pi extension now performs bounded workspace registration before the
  first lazy pre-edit context capture so cross-file candidates are available
  on ordinary native edits while `code_outline` remains inactive.
- Existing M17 same-document freshness contract is preserved: a brand-new
  file still has an empty local delta; added declarations only contribute
  bounded cross-file candidates for unresolved/ambiguous remote usages.
- Verification: `tools/check.sh` exit 0 (default/analysis/grammar-dev/
  application feature clippy and tests, grammar qualification 7 passed,
  package hygiene OK); helper tests 23 passed; extension tests 12 passed;
  library relationship tests 7 passed. Receipts:
  `.cache/m18-m20-20261223/receipts/m18-tools-check.log`,
  `m18-helper-tests.log`, `m18-extension-tests.log`.
- Budget: 4 substantive work packages; 0 optimization experiments. No
  parser/grammar/default change. Completion tag:
  `m18-cross-file-live-intelligence`.
