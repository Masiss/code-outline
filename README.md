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

The [roadmap](ROADMAP.md) states current development horizons, the
[development plans](docs/plans/README.md) track implementation state, and
[HANDOFF.md](HANDOFF.md) holds the single current resume checkpoint. Historical
records and documentation navigation are indexed in [docs/README.md](docs/README.md).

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

## Optional Pi setup

From the repository root:

```sh
npm install --prefix integrations/pi --ignore-scripts --no-audit --no-fund
cargo build --manifest-path integrations/pi-helper/Cargo.toml
pi -e ./integrations/pi/extension.ts
```
