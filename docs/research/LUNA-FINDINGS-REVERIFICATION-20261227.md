# Luna independent audit findings — current-branch re-verification (2026-12-27)

**Status:** non-normative research record. Snapshot checked: `dacc3c4` plus the
working changes recorded in checkpoint 25 (`main` not merged; M32 remains OPEN).
**Input:** [LUNA-CODE-OUTLINE-AUDIT-EVIDENCE.md](LUNA-CODE-OUTLINE-AUDIT-EVIDENCE.md)
(consolidated handoff from five historical Luna audits; byte-identical copy in
this directory). Historical probes/logs were not supplied. Minimal probes were
reconstructed locally and removed after recording; no finding is treated as a
new product gate.

| Finding | Class | Current status / evidence |
|---|---|---|
| L1-O1 duplicate parser work | architecture observation | Remains: helper still builds legacy outline facts for structural/relationship/workspace while Core maintains its own session; prior checkpoint 19 removed redundant context/outline declaration work only. |
| L1-O2 selective outputs not execution contract | hypothesis/observation | Remains: one-shot parse/plan projections still materialize lossless token vector and CoreTree before projection; selective execution remains research direction. |
| L1-O3 redundant symbol storage allocation | verified source fact | Fixed in checkpoint 25: `build_symbols` determines Tiny/Compact/Wide fit without allocating/discarding a full `WideDeclaration` vector first; regression via existing workspace adaptive-tier suite. No HWM benchmark claim. |
| L1-O4 GLR/table representation | architecture observation | Unchanged; canonical LR/GLR and generated table layout not altered or re-benchmarked in this recheck. |
| L1-O5 mixed coverage ambiguity | contract ambiguity | Remains explicit: Vue/Svelte style/template opaque region status is region-scoped; top-level Complete is not an all-embedded-languages qualification claim. |
| L1-O6 FNV source identity | contract clarification | Remains a non-cryptographic hint; documented as such. Freshness metadata is likewise a hint; no collision exploit claimed. |
| L1-O7 shared runtime/provider/package | architecture observation | Unchanged (helper-owned per-process runtime/indexes; no daemon/plugin ABI added). |
| L2-F01 incremental/fresh diagnostic divergence | reported defect | Reconstructed three supplied minimal fixtures on current source: TS `function f():n{{}c=)}` no-op [14,14), TS `function f(x{:` no-op [12,12), JS `function f(x{*r1` replace [15,16) with newline → incremental and fresh equal for status (`Recovered`), diagnostics and structural tree in all three. Class not declared globally eliminated (historical fuzz seed/harness absent; conservative recovered-state fallback from checkpoint 12 applies). |
| L2-F02 / L5-F02 unbound pre-parsed source artifacts | contract ambiguity | Existing trusted-caller APIs retain documented source/revision precondition; added `SourceBoundOutline` + bound APIs (`ApplicationRuntime::open_with_bound_outline`, `WorkspaceIndex::upsert_bound_parsed[_incremental]`, `RelationshipWorkspace::upsert_bound_parsed`) that reject stale/mismatched artifacts before mutation; helper open and workspace index paths migrated. Regression covers stale and valid artifacts. |
| L2-O1 mixed/source-map boundary convention | contract ambiguity | Zero-width source-map boundary side convention remains undefined; not a demonstrated bug. |
| L3-F01 capability coverage inconsistency / retry short-circuit | reported coverage concern + inference | Retry short-circuit fixed in checkpoint 25: unchanged workspace source still rehydrates a missing/rejected relationship entry before returning early; helper stats now reports relationship file count and `complete_for_indexed_inputs` separately from workspace coverage. Original 100-file × 25k-name capacity scenario was not rerun; independent-store budgets remain. |
| L3-F02 / L5-F04 batch partial publication | contract ambiguity | Sequential partial publication remains: `sync_paths` can apply earlier valid paths before a later error/rejection. Explicitly documented in DESIGN/ARCHITECTURE as non-atomic bounded batch; no full-workspace rollback added. |
| L4-F01 rejected index revision false Pi block | reported defect (helper reproduced; extension inferred) | Fixed helper-side in checkpoint 25: accepted-only `index_file_revision` (null when path rejected) in context/sync responses; protocol regression added (`rejected_index_sync_does_not_publish_candidate_revision`). Extension treats absent revision as untracked/deleted; TS end-to-end not run (node_modules unavailable). |
| L4-O1 symlink check/use race | source-confirmed risk / hypothesis | Still source-confirmed TOCTOU window in path check then open/canonicalize; race not reproduced; no handle-based open redesign attempted in this checkpoint. |
| L5-F01 trivia tail fast path stale relationship facts | verified defect | Reproduced on current source before fix with Python line-continuation `x = 1 \\\n//old_name\n` → `new_name`: cached relationship snapshot retained `old_name` while fresh extracted `new_name`. Fixed by removing byte-only `trivia_only_tail_change` reuse from workspace, compact index and helper outline refresh; regression covers workspace equality with fresh snapshot and compact-name replacement. Byte-only trivia reuse is no longer trusted without a language lexical certificate. |
| L5-F03 PhysicalSource/VirtualDocument aggregate request budget | verified defect | Reproduced with two 8-token ranges and `max_tokens=8`: physical dispatch consumed 16 tokens and returned ResourceExceeded after overshoot. Fixed by passing remaining additive limits across ranges; regression asserts ResourceExceeded with aggregate tokens ≤ request max and lossless coverage. SelectedRanges/whole-range controls remain bounded. |

## Verification run for this record
- Reconstructed minimal probe (removed): Python trivia stale fact reproduced
  pre-fix, clean post-fix; physical range tokens 16→8 with max=8; all three
  L2-F01 fixtures status/diagnostics/tree equal.
- `application_research_regressions` 13, `application_workspace` 13,
  `application_workspace_intelligence` 5, `application_relationships` 13,
  `core_research_regressions` 10, helper protocol 47 pass. Canonical
  `tools/check.sh` PASS on final source `0594362`; see research log checkpoint 26.
