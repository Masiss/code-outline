# Core 0.1 qualification tooling

Contract authority: `docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md`.

- `materialize_holdout.py` materializes deterministic file-level valid
  (120/language, 4 projects, <=30/project, unique, dev-hash excluded),
  malformed (60 distinct files/language, 10 per group, oracle-confirmed
  invalid) and incremental (120 sequences x5 edits) manifests under ignored
  `.cache/wave8/holdout/b/`, then validates them.
- `freeze_holdout.py` locks independent upstream projects/commits/licenses before
  formal measurement (`lock` / `validate`). Raw frozen corpora/manifests live
  under ignored `.cache/wave8/holdout/`.
- `pin_oracles.py` captures external compiler/parser command paths, versions and
  hashes, pinned grammar libraries and repository oracle implementation hashes
  (`ORACLE-PINS.json`).
- `oracles.py` provides independent syntax-oracle adapters; C# requires pinned
  project references and currently returns explicit `abstain`.
- `gate_b_labels.py freeze --manifest-dir <dir> --out <file>` freezes
  deterministic Gate B construct inventory and recovery labels from manifest
  metadata, source bytes and pinned oracle diagnostics only (no DS output);
  `verify` checks a frozen file against recomputation. Intact-declaration labels
  remain explicitly `NOT_MEASURED` until an independent declaration extractor is
  frozen. Run it only on the intended exposed/reserve split directory; reserve
  manifests are never touched by default.
- `HOLDOUT-SOURCES.json` is the frozen acquisition lock: 44 projects, 4 per
  language across 11 languages, pinned commit + root license text hash.
- `ORACLE-PINS.json` is the frozen oracle implementation/tool pin manifest.

No formal PASS is claimed by these files alone; file-level holdout manifests,
labels, locked runs and final Gate G remeasurement remain required.
