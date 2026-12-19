# Project Memory — code-outline

This file is only a concise durable pointer for coding agents. It is **not** a
source of truth and must not accumulate per-iteration status or measurements.

- Current architecture and module ownership: `docs/ARCHITECTURE.md`
- Normative contracts and status of extensions: `docs/CORE-CONTRACTS.md`
- Development workflows and constraints: `docs/DEVELOPER-GUIDE.md`
- Verification commands, ignored probes, and current gate state:
  `docs/QUALIFICATION.md`
- Measurement rules: `docs/PERFORMANCE-METHODOLOGY.md`
- Remaining backlog and reconsideration conditions: `docs/ROADMAP.md`
- Milestone history: `docs/CHANGELOG.md`
- Rationale for persistent choices: `docs/DECISIONS.md`
- Negative/uncertain experiment outcomes: `docs/EXPERIMENTS.md`
- Reports, receipts, checkpoints, and Git/tag identities: `docs/EVIDENCE.md`
- Historical reports (not living state): `docs/archive/README.md`

Durable invariants to keep in mind:

1. `GreenNode`/`CoreTree`, schema IDs, request/plan contracts, budgets,
   lossless/source-map guarantees, and immutable-artifact validation remain the
   core baseline; no structural core rewrite is authorized by the research
   history.
2. The canonical scalar LR/GLR semantic path is the correctness truth. Fused
   compact tables are derived accelerations and must fall back on table
   identity mismatch; the archived `engine::grammar::research` APIs are not
   production interfaces.
3. Generated JS/Python frontends remain opt-in behind `grammar-dev`; changing
   production defaults or promoting experimental execution requires explicit
   scope and full evidence per the contracts.
4. Performance statements require matched, host-captured evidence. Unmatched
   windows, noisy shared-host runs, exploratory probes, and ignored manual
   tests are not definitive speedup or correctness claims.
5. Documentation consists of living canonical documents plus frozen
   `docs/archive/` reports. Raw receipts stay ignored in `.cache/`; do not
   commit build outputs or receipts.
