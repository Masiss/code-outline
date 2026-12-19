# Stages 4–5 — JavaScript CoreTree ownership and incremental splice

**Outcome:** bounded experiments passed on production JavaScript `CoreTree`
nodes. No change to `GreenNode`, `CoreTree`, `ReuseDescriptor`, or production
session code was justified. The evidence supports a GLR-style ownership
scaffold and confirms the existing JS incremental-session splice shares clean
top-level nodes. It does **not** implement or qualify a GLR executor or a
generated-parser incremental engine; Stage 6 and representation freeze remain
out of scope.

## Stage 4 — ownership and branch-local buffers

The probe parsed 32 JS function declarations with the registered production
frontend, schema-validated and lossless-validated the tree, then used its 32
clean top-item `Arc<GreenNode>` values as complete GLR-style branch stack
values. Forking a branch cloned the value stack and the `WorkCounters` value,
but only incremented subtree Arc references. The pending trivia/child buffer
was an `Arc<Vec<GreenChild>>`; `Arc::make_mut` isolated it on first write.

| Operation | Allocations | Allocated bytes | Result |
|---|---:|---:|---|
| Fork: 32 completed Arc values + shared pending buffer | 1 | 256 B | One stack-vector allocation; subtree pointers remained identical |
| Eager clone of 4 pending trivia children | 1 | 64 B | Copies at every fork, including forks that do not mutate |
| `Arc<Vec<_>>` pending COW, on first mutation | 2 | 104 B | Arc + copied vector; fork itself did not copy pending children |
| Clone 32 `GreenNode` values and direct child boxes | 33 | 4,096 B | Comparator only; descendant Arcs remain shared, not a recursive deep clone |

After changing the discarded branch, the base buffer and base counters were
unchanged. All 32 completed subtree pointers stayed identical; strong counts
returned to their pre-fork values. Dropping the branch freed its scratch
allocations, and process-local live bytes returned exactly to the pre-fork
baseline. This covers branch-local value ownership and buffer isolation, not
parser branch semantics or GLR conflict resolution.

**Pareto observation:** Arc/COW is attractive when branches often discard or do
not mutate pending children; eager `Vec` clone is cheaper in this small
single-writer case (one 64 B allocation versus two allocations/104 B on COW).
Neither dominates across branch mutation patterns. Keep both as candidates;
do not freeze a pending-buffer representation. The one-run fork/COW/discard
timings varied substantially and are not used to choose a candidate.

## Stage 5 — production JS incremental splice and reclamation

Used `IncrementalSession` with 32 top-level functions and eight edits to
separate function literals. Every edit was checked against a fresh full parse
using `structural_dump`, schema validation, and lossless validation. Each edit
had zero incremental fallback. Of the 32 top-level nodes, the edited item was
rebuilt and the other 31 were `Arc::ptr_eq` to the previous snapshot; across
eight edits this yielded 248 clean item shares and work counters of 248 reused
nodes, 8,300 reused bytes, and 4,712 reused tokens.

This exercises the existing external descriptor collection/guard/splice path
in `src/engine/session.rs`: candidate nodes must be clean, nonempty, outside
the edit interval, preserve mapped source width and token boundaries, match the
new token segment (or pass fallback leaf-token verification), and pass the
frontend following-token/lookahead boundary hook. The resulting descriptor
carries language/plan/schema versions, old/new spans and token cursors, entry
context, exit state, flags, and boundary evidence. This run exercised the normal
reused-token-segment path; the rare fallback leaf-sequence validator was not
forced. Descriptor internals are not exposed for per-candidate inspection, so
validation cost is included in `apply_edit` timing rather than isolated.

Eight pre-edit snapshots were retained with a two-snapshot history cap. Each
evicted snapshot's old root and source weak references expired; all eight were
reclaimed over the edit sequence. Clean top-item subtrees remained alive where
the new snapshot shared them. At completion, dropping the current session also
expired its root/source weak references. The process allocator showed a
58,780 B live-byte reduction on session drop (allocator totals include more
than tree payloads).

One release run observed median `apply_edit` 30,486 ns versus 86,698 ns for a
fresh parse of the same edited source; this is descriptive only, not a
performance conclusion. The two modes ran pinned to CPU 19 (`powersave`); its
reported frequency changed from about 3.19 GHz before the GLR-style run to
0.60 GHz before the incremental run. Full host/process snapshots are in the
receipt.

## Decision and remaining limits

- **Keep the existing immutable `Arc<GreenNode>` shape.** Actual production
  session edits already reuse unchanged item Arcs while rebuilding the edited
  root path; no ownership/update feature is missing from CoreTree for this
  bounded case.
- **Retain branch stack and pending-buffer strategy as candidates only.**
  Arc/COW and eager pending copies trade fork cost against mutation cost.
- **No full GLR parsing, ambiguous JS grammar, grammar-branch counters, or
  recovery/GLR interaction was tested.** Stage 4 is an ownership scaffold, not a
  GLR implementation.
- **No generated-grammar `ReuseDescriptor` bridge was added.** Stage 5 validates
  the existing production JS session protocol, not the Stage 3 direct grammar
  adapter. A generated frontend still needs to supply its continuation,
  lexical-state, accepted-kind, exit-state, and boundary evidence.
- **No CoreTree or production code changed.** Do not proceed to Stage 6 or freeze
  a layout based only on these bounded, single-host experiments.

## Reproduction and artifacts

Example: `examples/e1_coretree_js_stage45.rs` (requires `grammar-dev`).

```sh
cargo build --release --features grammar-dev --example e1_coretree_js_stage45
taskset -c 19 ./target/release/examples/e1_coretree_js_stage45 glr
taskset -c 19 ./target/release/examples/e1_coretree_js_stage45 incremental
```

Receipt:
`.cache/code-parser-20261215/phase12-20261217/receipts/coretree-js-stage45-20261217/`.
It includes preserved exploratory attempts, final outputs, per-process samples,
host-before/after snapshots, command metadata, and SHA-256 sums.
