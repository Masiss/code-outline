# code-outline

A Rust 2024 library for lossless source parsing, structural/relationship code
intelligence and coding-agent support. It is local-first and incremental,
provides a legacy range-outline API plus a core lossless engine, and ships an
opt-in Pi extension/helper. Product direction and gates are defined in
[PRODUCT.md](PRODUCT.md).

## Canonical documentation

| Document | Owns |
|---|---|
| [PRODUCT.md](PRODUCT.md) | Product goals, scope, capabilities and product gates |
| [DESIGN.md](DESIGN.md) | Behavior, input/output, interfaces, interaction and UX |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Actual architecture, owner-approved technical directions/vision, modules, ownership, data flow, dependency boundaries and technical contracts/invariants |
| [AGENTS.md](AGENTS.md) | Execution rules, research process, build/test commands, qualification process and navigation |

Everything else under `docs/` is a record/evidence ledger or entry map; see
[docs/README.md](docs/README.md). The current PRODUCT 0.1 audit is in
[docs/PRODUCT-0.1-GAP-MATRIX.md](docs/PRODUCT-0.1-GAP-MATRIX.md).

## Quick orientation

- Rust library, default feature `outline`; core engine under `src/engine/`;
  optional `analysis`, `application`, `application-serde`, `grammar-dev`.
- Default engine full-syntax frontends: JavaScript, TypeScript, Python; the
  other 8 languages have legacy outline support and bounded opt-in generated
  frontends under `grammar-dev`.
- Current implementation is pre-0.1 and has documented gaps against PRODUCT
  gates; historical milestone results and non-claims are in
  [docs/QUALIFICATION.md](docs/QUALIFICATION.md) and
  [docs/EVIDENCE.md](docs/EVIDENCE.md).

## Build and verify

Run from the repository root (full matrix in [AGENTS.md](AGENTS.md)):

```sh
cargo build
cargo test
cargo test --features analysis
cargo test --features grammar-dev -- --test-threads=1
tools/check.sh
```

Pi integration (opt-in) is documented in [DESIGN.md](DESIGN.md) and lives under
`integrations/pi` and `integrations/pi-helper`.
