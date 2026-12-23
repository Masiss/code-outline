# Bonus ROI — background indexing parsed-outline reuse (E4)

## Frozen hypothesis and acceptance (written before implementation)

After M18–M20, audit identified one remaining duplicate work path in the live
helper: background indexing (`sync_index_path`, `verify_index` refresh and
`search changed` refresh) already loads source but calls `index_source`
without a parsed outline, so `WorkspaceIndex::upsert` and
`RelationshipWorkspace::index_snapshot` each parse the same source.

- **E4:** parse once in those refresh paths and pass the parsed outline to
  both consumers. Acceptance: >=20% faster release paired-median frozen
  148-file corpus registration (`register_paths`) with identical processed/
  indexed/source-bytes/declaration counts and all existing tests; no material
  regression on W1–W3; otherwise reject and revert.


## Result — REJECTED (below frozen acceptance, reverted)

Release paired probe `.cache/m18-m20-20261223/receipts/m19/e4-paired.json`
(8 paired runs, host load ~3.4): frozen 148-file corpus registration median
135.74 ms -> 121.77 ms (10.3% faster, criterion required >=20%); W3 two-file
register 0.477 -> 0.420 ms (11.9%); W1/W3 other workloads within ~1-3% noise;
processed 148 / indexed 148 / 2,374,855 bytes / 5,629 declarations / RSS
14,204 -> 14,250 KiB identical or neutral. Since measured benefit is below
the frozen 20% threshold, the change was reverted and is not part of the
accepted source. E4 remains a possible future optimization only if indexing
profiles show parse duplication as dominant cost.
