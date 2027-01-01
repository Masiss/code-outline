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
  (`ORACLE-PINS.json`). Running it without `--write` now checks that every
  pinned executable, external file and grammar library is available with the
  recorded hash; metadata validity alone is not a runtime pin preflight.
  Command bytes are checked through their resolved target, while invocation
  uses the verified candidate path so symlink wrappers such as rustup retain
  the requested tool name.
- `oracles.py` provides independent syntax-oracle adapters; C# requires pinned
  project references and currently returns explicit `abstain`.
- `gate_b_labels.py freeze --manifest-dir <dir> --out <file>` freezes
  deterministic Gate B construct inventory and recovery labels from manifest
  metadata, source bytes, pinned oracle diagnostics and independent pinned
  Tree-sitter declaration ASTs (no DS output); `verify` checks a frozen file
  against recomputation. `tree_sitter_declarations.py` loads pinned grammar
  libraries (default `.cache/wave3/tslibs`, override `--tslib-dir`) and verifies
  their SHA-256 against `ORACLE-PINS.json`; intact-declaration labels are
  extracted independently and owner acceptance of the matching rule remains
  part of formal qualification. Run only on the intended exposed/reserve split
  directory; reserve manifests are never touched by default.
- `gate_c_labels.py seed-l2 <manifest-dir> --out <file>` derives deterministic
  unreviewed L2 declaration positive/negative seed cases from the pinned
  Tree-sitter AST extractor (up to 150 per polarity per language, no DS output);
  `validate <labels-file>` checks schema/counts/unique ids and requires
  `formal_status = NOT_MEASURED`. L3/L4 tiers remain explicitly NOT_MEASURED.
- `gate_c_evaluate.py --manifest-dir <dir> --labels <seed> --probe <receipt>
  --out <file>` joins Gate C L2 seed labels with
  `examples/gate_preflight_probe.rs` declarations and aggregates Gate D clean
  single-file check preflight from the same exposed/development receipt; it
  rejects manifest-hash mismatch and always reports
  `formal_status = NOT_MEASURED` (truncated positive seed labels cannot
  establish precision; L3/L4 and formal Gate D labels remain unmeasured).
- `HOLDOUT-SOURCES.json` is the frozen acquisition lock: 44 projects, 4 per
  language across 11 languages, pinned commit + root license text hash.
- `ORACLE-PINS.json` is the frozen oracle implementation/tool pin manifest.

- `gate_d_preflight.py --probe <gate_preflight_probe receipt> [--labels
  <frozen-label file>] --out <file> [--candidates-out <file>]` validates Gate D
  frozen-label schema/manifest hashes, reports observed certain/uncertain finding
  inventories and check-ON versus check-OFF timing (parse-only + snapshot versus
  parse + snapshot + check only) from the same probe; parser-observed
  candidates are explicitly marked non-independent and formal Gate D remains
  NOT_MEASURED.
- `examples/gate_e_core_probe.rs` plus `gate_e_compare.py --valid-manifest
  <valid> --incremental-manifest <incremental> --core-probe <receipt> --out
  <file>` measure Core full-parse, incremental-edit and all-node structural
  query latency on the same files and edit sequences as the pinned Tree-sitter
  baseline and report per-language ratios. The same receipt also records
  `(identifier) @id` capture digests for exact per-file identifier-query
  equivalence preflight. Optional `--malformed-manifest` /
  `--malformed-core-probe` add Core-vs-Tree-sitter malformed detection
  ratios (detection only; localization/reachability recovery quality, peak
  memory and grammar coverage remain explicit NOT_MEASURED preflight
  dimensions).
- `gate_e_memory.py --valid-manifest <valid> --core-probe-bin
  <target/release/examples/gate_e_memory_probe> --out <file>` compiles the
  tracked `tree_sitter_memory_harness.c` against the pinned runtime/grammar
  libraries and runs isolated Core/Tree-sitter per-language workloads that
  retain all parsed trees and report process VmHWM delta ratios (preflight
  only; allocator/process boundary/formal workload freeze remain open).
- `gate_e_recovery.py --manifest-dir <dir> --labels <gate-b-labels>
  --malformed-core-probe <holdout_probe malformed receipt> --out <file>` compares
  Core malformed localization and intact-declaration recall/precision against
  pinned Tree-sitter error ranges/declaration extraction using frozen Gate B
  exposed labels and the same localization-window/matching rules; it records
  label-file hash evidence and remains preflight-only (`NOT_MEASURED`).
- **Gate D independent review workflow:** `gate_d_preflight.py
  --candidates-out <packet>` produces parser-observed candidate findings that
  must never be treated as labels. An independent reviewer classifies findings
  and clean-file samples against source plus an independent oracle (without
  using code-outline output as truth) and freezes a `label_scope = "complete"`
  label file with `review: {reviewer, reviewed_on, independent: true,
  protocol_version: 1, parser_output_used_as_oracle: false}` and
  per-finding `review_status` (`confirmed`/`rejected`/`uncertain`). The loader
  rejects complete labels missing that metadata; seed labels remain preflight
  only and never a formal PASS.
- `validate_manifest.py --manifest-dir <dir> --out <file>` revalidates
  `valid-manifest.json` contract/file hashes, byte lengths, unique content and
  the C/C++ compiler-abstain Tree-sitter no-syntax-error rule without running
  code-outline. It exits nonzero on violations (for example the exposed `b`
  manifest's C/C++ files) so a fresh formal split can be validated before
  formal reserve consumption.
- `gate_b_evaluate.py` joins frozen labels with valid/malformed/incremental
  probe receipts and reports per-language coverage, detection/localization,
  intact-declaration recovery (1-1 normalized-name/span matching with explicit
  denominators) and incremental invariants; it never runs the parser or edits
  frozen data. Declaration labels exclude declarations nested inside callable
  bodies to match document/member declaration-fact scope.
- `selftest.py` runs deterministic tooling checks for CRLF/UTF-8 byte-offset
  preservation, label diffing and basic oracle valid/invalid separation before
  a reserve split is materialized or consumed.

No formal PASS is claimed by these files alone; file-level holdout manifests,
labels, locked runs and final Gate G remeasurement remain required.
