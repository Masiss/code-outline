# M16-B interface notes — independent audit evidence

This note records the source-level audit that motivated M16-B. It does not
modify historical M16 evidence or claims.

## Verified model-visible payload (historical source at audit time)

- `integrations/pi/extension.ts`: `contentText()` (`JSON.stringify(value, null,
  2)`, 24,000-char default / 20,000-char search slice) serialized full helper
  results; three registered tools (context, symbol search, verify — docs named
  the third `code_outline_verify_document`); hooks appended a fixed bash notice
  and a long post-edit boundary note.
- `integrations/pi-helper/src/service.rs`: `context` serialized up to 32 full
  `DeclarationView` items, then derived `focus` from the truncated list;
  `protocol.rs` emitted a 256-byte `bounded_source_excerpt`; `compact_snapshot`
  kept `document_id`, `work`, opaque-region bookkeeping.
- Historical Task 1 trace: standard tools `grep`/`read`; code-outline condition
  had only `code_outline_symbol_search`/`code_outline_context` (replacement);
  extension hash/revision was not pinned and the trace predates the committed
  extension.

## Historical numbers (from `.cache/m15-m16-20261223/m16-pair/`)

- Standard: 6 assistant turns, 7 tool calls, 21,190 tool-result chars,
  15,966 assistant-total tokens (input 6,686; cache-read 8,576; output 704,
  including 288 reasoning), elapsed 32.956 s.
- Code-outline: 5 assistant turns, 4 tool calls, 46,374 tool-result chars,
  31,467 assistant-total tokens (input 14,693; cache-read 16,311; output 463,
  including 184 reasoning), elapsed 24.646 s.
- Each code-outline context result: 15,001 chars; `declarations` 12,515 chars
  (25 items, ~52% internal metadata keys by filtered serialization),
  `focus` 518 chars duplicate, source excerpt 256 bytes; three calls repeated
  identical declarations and overlapping source windows (727 unique source
  bytes), 727 / 45,003 chars ~1.6% useful source.
- Task success failed: code-outline answer claimed a nonexistent
  "core-languages" feature, Rust→Rust mapping, and Tree-sitter backend; source
  evidence available to the model ended at byte 12778, before the `else`
  fallback and without `types.rs` `core_language_id`. Engine-returned facts
  (range `[12051,12949)`, `outline_only`, candidate evidence) were correct.
