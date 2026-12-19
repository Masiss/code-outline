# Archived direct-codegen F2 experiment (rejected, 2026-12-18)

This directory preserves the generated Rust direct-codegen prototype, probes,
and generated JS/Python tables from the 2026-12-17 F2 investigation. The
direct-codegen candidate was not selected: it required per-grammar generated
Rust code (8683 + 8517 generated lines for the two qualification grammars),
whereas the compact fused 64-bit runtime reaches the same recognition behavior
without per-grammar code generation.

These files are no longer Cargo examples and are kept only for historical
reproduction; see the `.cache/code-parser-20261215/phase12-20261217/receipts/`
qualification evidence for the recorded measurements.
