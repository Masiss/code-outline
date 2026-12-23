# Pi integration

The Pi adapter is opt-in and syntax/outline-only. It provides structural context and declaration lookup from the local `code-outline` application APIs; it is not an LSP, type checker, or replacement for the compiler or native `read`/`grep`. Keep native Pi tools available so code-outline augments rather than replaces source inspection.

## Install and enable

From the repository root:

```sh
npm install --prefix integrations/pi --ignore-scripts --no-audit --no-fund
cargo build --manifest-path integrations/pi-helper/Cargo.toml
pi -e ./integrations/pi/extension.ts
```

`-e` explicitly loads the local extension. Omit it to disable this integration; no global Pi configuration is changed. `--no-extensions` disables all extensions and is intended only for isolated runs, not the normal opt-in command. The helper is built in Rust and launched lazily from `target/{debug,release}` or `integrations/pi-helper/target/{debug,release}` under the repository root. Its JSONL stdio protocol uses versioned request IDs; it opens no listener and has no command-execution API. Pi shuts down the session-owned helper on session shutdown or switch.

Once enabled, ordinary native `edit`/`write` feedback is automatic; users do not need to run a separate extension command after each successful edit. The extension registers four tools:

- `code_outline_context`: focused context for one source path. With `offset`, selects the smallest enclosing declaration from the complete declaration facts and returns that one declaration (name, kind, byte range, 1-based inclusive line range, signature, evidence), parser status/diagnostics/opaque regions, revision, and a bounded source window. Default source window is 3,072 UTF-8 bytes, maximum 4,096; `source_start`/`source_end` request an explicit bounded range, and `max_bytes` sets the bound. Oversized declarations report `truncated` and `next_offset` for continuation or native-read guidance. It never returns the full file declaration list and never falls back to an unrelated declaration when the offset has no enclosing declaration.
- `code_outline_outline`: explicit file outline only when requested. Returns declaration items (name, kind, byte range, 1-based line range, signature) up to 32 items with `declarations_truncated` and guidance to native read or symbol search for the rest. It returns no source bodies.
- `code_outline_symbol_search`: exact declaration-name search in the registered workspace index. Returns compact candidates (name, kind, path, byte/line range, evidence, signature, enclosing scopes) with coverage, truncation and ambiguity fields. Candidates are unresolved declarations, not resolved symbols; use native `grep` for text or partial-name search.
- `code_outline_verify`: verify a previously returned document/index revision against disk; stale revisions are errors, not updated evidence. `code_outline_context` and `code_outline_outline` record the revision in the session, and verification defaults to the last seen revision.

Model-facing results are compact text renderings over an allowlisted subset of helper fields, not raw serde DTO JSON. Repeated document metadata, internal indices, null bookkeeping fields, duplicate focus declarations and unrequested index work statistics are omitted. Status, diagnostics, evidence/ambiguity, coverage, revision and uncertainty are preserved and rendered before optional lists. Structured helper results are bounded by items/fields rather than sliced JSON strings; model-facing text also enforces explicit per-tool budgets.

A native Pi `edit`/`write` is checked only when this extension has a source identity for that path. Stale tracked evidence is blocked with a refresh instruction. Files without tracked code-outline evidence, unsupported paths, and paths outside the workspace are not blocked by this guard. After a successful native edit, the extension rereads disk and, only when there is an actionable observation (introduced/shifted/resolved/uncertain diagnostic change, structural change, important uncertainty, or a non-complete/non-outline parse status), appends one short syntax/outline feedback note; a no-change successful edit adds no model context. A failed edit does not advance the revision. A successful `bash`/`powershell` result invalidates known evidence internally so the next tracked edit is blocked until refresh, but it no longer appends a repeated notice to every shell result. Refresh structural context before editing from that prior evidence. If the helper is missing, the code-outline tools report an error; a tracked edit is conservatively blocked when its evidence cannot be verified, while edits without a tracked identity continue normally.

## Bounds, coverage, and capability matrix

The adapter keeps M14 application limits: 256 indexed files, 1 MiB per source, 16 MiB logical index, 32 returned declaration/candidate items, 256-byte signature excerpts, and 32-level scope chains. Registration and refresh accept at most 1,024 paths per request and 16 MiB of changed source per batch. The helper allows at most 8 live documents and 4 MiB of live document source. JSONL requests are capped at 512 KiB and responses at 1 MiB. Focused source retrieval is bounded to 3,072 bytes by default and 4,096 maximum per request; model-visible text budgets are 6,000 chars for focused context, 14,000 for an explicit outline, and 12,000 for symbol search. Coverage and truncation are explicit; an incomplete index is not a complete workspace claim.

| Language | Default helper | `grammar-dev` helper |
|---|---|---|
| JavaScript, TypeScript, Python | Incremental Core | Incremental Core |
| Rust | Legacy outline (`outline_only`) | Generated Rust Core (opt-in) |
| C, C++, C#, Go, Java, Vue, Svelte | Legacy outline (`outline_only`) | Existing fallback; no new route |

`grammar-dev` is an opt-in development build, not the default helper. `outline_only`, recovered, partial, opaque, and uncertain results are presented as such; none proves type/name/borrow/macro correctness. For semantic checks, use a bounded compiler/LSP invocation only when needed. Ordinary successful Pi edits do not trigger a workspace-wide build.

Workspace discovery uses Git-tracked and non-ignored untracked paths with supported source extensions. The helper inherits the current user's filesystem permissions and rejects traversal, paths outside the canonical root, symlinks, non-regular files, build/cache/dependency trees, and secret-like paths. The extension invokes Git only for root and change metadata; it exposes no arbitrary shell or source-execution hook. It reconciles Git-visible edits before workspace lookup, and tracked-file disk identity is also checked immediately before a native edit. Git-ignored or otherwise undiscovered paths are not indexed.

## Tool-selection guidance

- Use `code_outline_symbol_search` when you know an exact declaration name and want candidate locations across the workspace. Use native `grep` for text search, partial names, comments, strings, or non-declaration content.
- Use `code_outline_outline` only when you explicitly need the declaration structure of a file; it returns no bodies.
- Use `code_outline_context` for the exact byte/line range and bounded source of one declaration or a requested source range. Use native `read` for whole files or large bodies, continuing with `source_start` only when a declaration exceeds the bounded window.
- Use `code_outline_verify` (or the automatic edit guard) when relying on earlier context before editing.
- Use a compiler, tests, or an LSP for semantic, type, name-resolution, borrow, macro, or build correctness. Code-outline evidence is syntax/outline-only and candidates are not confirmed symbols.

## Troubleshooting

- **`helper_start_failed` / tools unavailable:** build the helper from the repository root and confirm its executable is under one of the paths above. The extension does not install or download binaries.
- **`workspace_unavailable`:** start Pi from inside a Git worktree; the adapter uses its canonical Git root.
- **`source_limit`, `workspace_refresh_incomplete`, or truncated coverage:** narrow the workspace, path set, or lookup. Do not treat a partial index as exhaustive.
- **`stale_revision` / `stale_candidate`:** request fresh context/search and deliberately retry only after reviewing the current source.
- **An edit is blocked after a shell tool:** the shell mutation's affected paths are unknown, so refresh context for the intended file. This is conservative invalidation; no repeated shell notice is emitted.
- **Need semantic certainty:** use `rustc`, `cargo`, an LSP, or another compiler tool on demand. Code-outline feedback is not semantic validation.

The frozen implementation and qualification status are recorded in [M15–M16 scope](M15-M16-SCOPE.md) and [M16-B interface correction](M16B-INTERFACE-CORRECTION.md). Passing a component test does not by itself qualify a milestone.
