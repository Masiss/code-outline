# Development plans

Plans own mutable implementation state. PRODUCT owns outcomes and gates;
ARCHITECTURE owns technical contracts; plans report what source and evidence
show without changing either. A source feature or passing development probe is
not a qualification PASS.

## Active plans

| Plan | Owns |
|---|---|
| [Core 0.1](core-0.1.md) | Cross-system readiness, blockers, dependencies and current completion evidence |
| [Parser and grammar](parser-and-grammar.md) | L1 parser coverage, recovery, structural syntax, language routing and incremental correctness |
| [Intelligence](intelligence.md) | L2–L4 facts, relationships, consumer consistency and L5a boundary |
| [Performance and resources](performance-and-resources.md) | Comparative latency, query, memory, scaling and resource reclamation |
| [Consolidation and extensibility](consolidation-and-extensibility.md) | Shared ownership, duplicate paths, package loader and integration consolidation |

## Status vocabulary

- **Implemented** means source exists; it does not mean a gate passed.
- **Partial** means the capability or evidence covers only part of its contract.
- **Open** means required work or evidence remains.
- **NOT MEASURED** means no contract-valid measurement establishes a result.
- **Historical** means a verdict applies only to its recorded source and scope.

Each work item has one owning plan. Plans link to other plans only for real
dependencies. Add a specific plan in this directory when a bounded task needs
multiple dependent steps, cross-module coordination, migration or risk tracking;
fold its result back into the owning plan when complete.
