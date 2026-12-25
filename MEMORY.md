# Project Memory — code-outline

This is only a concise durable pointer for coding agents, not a source of truth.

- Product goals/scope/gates: `PRODUCT.md`
- Behavior/interfaces/UX: `DESIGN.md`
- Architecture/modules/contracts: `ARCHITECTURE.md`
- Execution rules/commands/qualification: `AGENTS.md`
- Current PRODUCT 0.1 audit: `docs/PRODUCT-0.1-GAP-MATRIX.md`
- Historical qualification ledger: `docs/QUALIFICATION.md`
- Evidence register: `docs/EVIDENCE.md`
- Decisions/experiments/backlog: `docs/DECISIONS.md`, `docs/EXPERIMENTS.md`, `docs/ROADMAP.md`
- Frozen historical reports: `docs/archive/README.md`

Durable invariants:

1. Preserve immutable-tree, schema, request/plan, budget/accounting,
   lossless/source-map, projection, fallback and revision contracts.
2. Canonical scalar LR/GLR/CoreTree path is correctness truth; compact/fused
   tables are fallback-guarded accelerations; `grammar::research` and
   `SemanticTree` spike are not production surfaces.
3. Feature defaults do not change without explicit owner scope/evidence;
   default `outline` stays Serde-free and no `unsafe` in library source.
4. Performance/resource claims require matched host-captured evidence with
   stated metric/process boundary; ignored/manual tests and noisy probes are not
   qualification.
5. Historical records/archives are preserved; new evidence is appended and
   linked, never rewritten to match current source.
