# Experiments (frozen reference assets)

These directories preserve experimental artifacts for historical reproduction;
they are not production dependencies and are not active workstreams.

- `e1_direct_codegen/`: rejected per-grammar direct-codegen F2 prototype.
  See its `README.md` and [docs/EXPERIMENTS.md](../docs/EXPERIMENTS.md) E-01.
- `independent_frontend/`: standalone frontend/conformance experiment used as an
  independent reference while validating core contracts. `REPORT.md` is a
  historical dated report; `CORE_CHANGE_REQUESTS.md` records resolved requests.
  Current integration requirements are in [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md)
  and [docs/CORE-CONTRACTS.md](../docs/CORE-CONTRACTS.md).

Do not promote code here to production surfaces without a new approved scope,
qualification/evidence, and living-document updates. Raw experiment receipts are
kept in the ignored cache and indexed in [docs/EVIDENCE.md](../docs/EVIDENCE.md).
