# Core 0.1 qualification tooling

Contract authority: `docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md`.

- `freeze_holdout.py` locks independent upstream projects/commits/licenses before
  formal measurement (`lock` / `validate`). Raw frozen corpora/manifests live
  under ignored `.cache/wave8/holdout/`.
- `pin_oracles.py` captures external compiler/parser command paths, versions and
  hashes, pinned grammar libraries and repository oracle implementation hashes
  (`ORACLE-PINS.json`).
- `oracles.py` provides independent syntax-oracle adapters; C# requires pinned
  project references and currently returns explicit `abstain`.
- `HOLDOUT-SOURCES.json` is the frozen acquisition lock: 44 projects, 4 per
  language across 11 languages, pinned commit + root license text hash.
- `ORACLE-PINS.json` is the frozen oracle implementation/tool pin manifest.

No formal PASS is claimed by these files alone; file-level holdout manifests,
labels, locked runs and final Gate G remeasurement remain required.
