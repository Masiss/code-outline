# Roadmap

This roadmap states the product-aligned development horizons and points to the
plans that own current implementation state. Product goals and release gates
remain owned by [PRODUCT.md](PRODUCT.md). Roadmap status does not qualify a
capability or change a gate.

## Current horizon

| Horizon | Outcome | State | Plan |
|---|---|---|---|
| Core 0.1 | A consolidated, competitive and resource-efficient core meeting the mandatory 11-language L1–L4 and reliability gates | In progress; no overall Core 0.1 qualification | [Core 0.1](docs/plans/core-0.1.md) |

Core 0.1 work is tracked by these concerns:

- [Parser and grammar](docs/plans/parser-and-grammar.md)
- [Intelligence](docs/plans/intelligence.md)
- [Performance and resources](docs/plans/performance-and-resources.md)
- [Consolidation and extensibility](docs/plans/consolidation-and-extensibility.md)

## Next horizon

| Horizon | Outcome | State | Plan |
|---|---|---|---|
| Pi 0.2 | A Pi integration that meets its independent product gate and preserves the Core contracts | Implementation exists; product gate not established | [Consolidation and extensibility](docs/plans/consolidation-and-extensibility.md) |

## Later horizons

| Horizon | Direction | State |
|---|---|---|
| Subsequent 0.x | Selective language, ecosystem, integration and stability work as evidence and maturity warrant | Direction only; no additional scope is opened here |
| Neovim | Consider after Pi, under a separately approved integration scope | Future; no implementation plan is active |
| 1.0 | Meet the product commitments and release gates in PRODUCT §8.3 | Long-term target |

## Maintenance

Update this file when an owner-approved horizon, dependency or direction
changes. Update detailed work and evidence in the owning plan. Keep milestone
history and old backlog material in the historical [docs/ROADMAP.md](docs/ROADMAP.md)
record; it is not the current roadmap.
