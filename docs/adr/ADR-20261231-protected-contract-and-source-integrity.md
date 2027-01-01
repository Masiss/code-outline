# ADR-20261231 — Protected architecture boundary and source-integrity blocking

**Status:** Accepted by owner on 2026-12-31.

## Context

The documentation stabilization review found implementation descriptions in
protected architecture and a Pi blocking path that treated some revision-only
signals as source conflicts. The architecture must protect approved technical
obligations without freezing implementation choices that can evolve safely.

## Decisions

### D1 — Architecture protection boundary

Protected architecture covers technical obligations, ownership, dependency
boundaries, invariants and explicitly owner-approved technical commitments.
Representations, algorithms, caches, execution strategies and implementation
organization may evolve within those constraints.

### D2 — Source-integrity blocking

Revision mismatch alone is insufficient evidence of a conflicting source edit.
Revalidate source identity where possible. A confirmed source change or
deletion that invalidates edit evidence may justify blocking the edit. Stale
analysis, stale candidates, cache eviction and helper unavailability do not
independently justify blocking. Observe + Advise remains in force for semantic
intelligence.

## Consequences

- Architecture text describes stable obligations and explicitly approved
  boundaries; mutable implementation state belongs in source, plans or dated
  records.
- Runtime revision checks, source-identity checks and caller-supplied parse
  correspondence are documented as distinct contracts.
- The current helper/extension behavior that blocks on some revision-only
  signals is recorded as implementation work in the consolidation plan. This
  ADR does not authorize a production change.
- Owner approval of document content does not establish hard-lock enforcement;
  independent permissions and repository review rules remain an owner action.

## References

- [ARCHITECTURE.md](../../ARCHITECTURE.md) §§0, 4, C1, C18
- [DESIGN.md](../../DESIGN.md) §§1.1, 4.3
- [Core 0.1 consolidation plan](../plans/consolidation-and-extensibility.md)
