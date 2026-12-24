# Pi integration

The Pi adapter is opt-in and syntax/outline-only. It provides structural context and declaration lookup from the local `code-outline` application APIs; it is not an LSP, a type checker, or a replacement for the compiler or native `read`/`grep`. Keep native Pi tools available so code-outline augments rather than replaces source inspection.

## Install and enable

From the repository root:

```sh
npm install --prefix integrations/pi --ignore-scripts --no-audit --no-fund
cargo build --manifest-path integrations/pi-helper/Cargo.toml
pi -e ./integrations/pi/extension.ts
```

`-e` explicitly loads the local extension. Omit it to disable this integration; no global Pi configuration is changed. `--no-extensions` disables all extensions and is intended only for isolated runs, not the normal opt-in command. The helper is built in Rust and launched lazily from `target/{debug,release}` or `integrations/pi-helper/target/{debug,release}` under the repository root. Its JSONL stdio protocol uses versioned request IDs; it opens no listener and has no command-execution API. Pi shuts down the session-owned helper on session shutdown or switch.

Once enabled, ordinary native `edit`/`write` feedback is automatic. Code Guard (`tool_call` stale-edit checks and `tool_result` post-edit feedback) is registered independently of model-facing tool activation. The extension exposes **one** model-facing tool, `code_outline`, while native `read`, `grep`, `edit` and other Pi tools keep their normal behavior.

`code_outline` is registered **inactive by default**. A deterministic, transparent `before_agent_start` gate activates it for the current run when the user prompt requests code structure, a declaration/signature, or an exact source span; activation applies to that same run. A one-request grace lease keeps the tool available for the next user run (for short follow-ups such as "read its implementation"), then deactivates it before a second consecutive native-only user request. Assistant/tool-continuation turns and custom messages do not consume the lease; session start/switch/shutdown reset it. Explicit opt-in (`--tools code_outline` or settings) is never removed. Native tools are never removed and remain the fallback when the gate does not fire; native-only read/grep does not start the helper. See [M16-D adaptive activation](M16D-ADAPTIVE-ACTIVATION.md) and [M16-E retrieval completeness](M16E-RETRIEVAL-COMPLETENESS.md) for measured policy, limits, and evidence.

- `code_outline` — intent-oriented structural lookup with four modes selected by parameters:
  - **Exact declaration lookup:** `symbol` (or `symbols` batch of up to 8 exact names). Returns compact candidates (name, kind, path, exact byte range, 1-based inclusive line range, evidence, signature, enclosing scopes) with coverage/ambiguity; metadata/signature only by default. For one unambiguous `symbol`, `include_source=true` returns that declaration's bounded source in the same call. Ambiguous matches return candidates without bodies; add `path` to disambiguate. Batch returns metadata only.
  - **Focused source:** `path` with optional `offset` (selects smallest enclosing declaration from complete declaration facts and returns only that one declaration) or `source_start` (explicit bounded source range), with `max_bytes` default 3,072 / max 4,096. Oversized declarations report `truncated` + `next_offset` for continuation or native-read guidance. It never returns the full file declaration list and never falls back to an unrelated declaration when the offset has no enclosing declaration.
  - **Explicit file outline:** `path` + `outline=true`. Returns declaration items (name, kind, byte range, 1-based line range, signature) up to 32 items with `declarations_truncated` and guidance to native read or symbol lookup for the rest. No source bodies.
  - Returns status/diagnostics/opaque regions, revision, evidence, coverage and uncertainty. Model-facing output is allowlisted compact text (not raw serde DTO JSON), bounded to 6,000 chars for focused/symbol implementation results, 14,000 for explicit outline and 12,000 for symbol/batch lookup. Repeated document metadata, internal indices, null bookkeeping fields, duplicate focus declarations and unrequested index work statistics are omitted.

There is no separate model-facing verify tool: revision safeguards are carried in result headers and enforced automatically by the native edit/write guard. A native Pi `edit`/`write` is checked only when the extension has a source identity for that path. Stale tracked evidence (disk source no longer matches the revision seen by code-outline) is blocked with a refresh instruction. Files without tracked code-outline evidence, unsupported paths, and paths outside the workspace are not blocked by this guard. After a successful native edit, the extension rereads disk and, only when there is an actionable observation (introduced/shifted/resolved/uncertain diagnostic change, structural change, important uncertainty, or a non-complete/non-outline parse status), appends one short syntax/outline feedback note (<= 400 chars); a no-change successful edit adds no model context. A failed edit does not advance the revision.

A successful `bash`/`powershell` result marks workspace state dirty internally without appending a repeated notice to every shell result. At edit time the guard verifies actual disk identity: an unchanged tracked file can proceed after a benign shell command, while a file whose source actually changed (or disappeared) is blocked until `code_outline` refresh. The next workspace lookup invalidates/refreshes the helper index and untracked source files are discovered (including new files in untracked directories). If the helper is missing, code-outline tools report an error; a tracked edit is conservatively blocked when its evidence cannot be verified, while edits without a tracked identity continue normally.

On the first native edit of a file without tracked evidence, the extension now lazily captures pre-edit context so the helper can compare bounded relationship facts and append one compact automatic relationship note when affected usage candidates or a declaration rename/ambiguity are relevant. Unrelated or no-change edits append nothing; native read/grep never starts the helper; helper/capture failure never blocks an untracked edit. The note is lexical-candidate evidence only, not semantic resolution or compiler correctness; no additional model-facing tool or schema is added. See [M17 live relationship intelligence](M17-LIVE-RELATIONSHIP-INTELLIGENCE.md).

M18 extends this same automatic note to cross-file candidates: the helper owns a bounded `RelationshipWorkspace` refreshed by indexing, external `sync_paths`/`search changed` refresh, edits and deletion, and reports only unresolved/ambiguous usages in other cached files (same-document candidate targets stay local). Unrelated edits and files without cross-file candidates remain silent. See [M18 cross-file live intelligence](M18-CROSS-FILE-LIVE-INTELLIGENCE.md).

## Bounds, coverage, and capability matrix

The adapter keeps M14 application limits: 256 indexed files, 1 MiB per source, 16 MiB logical index, 32 returned declaration/candidate items, 256-byte signature excerpts, and 32-level scope chains. Registration and refresh accept at most 1,024 paths per request and 16 MiB of changed source per batch. The helper allows at most 8 live documents and 4 MiB of live document source. JSONL requests are capped at 512 KiB and responses at 1 MiB. Focused source retrieval is bounded to 3,072 bytes by default and 4,096 maximum per request; model-visible text budgets are 6,000 chars for focused/symbol implementation, 14,000 for explicit outline, and 12,000 for symbol/batch lookup. Coverage and truncation are explicit; an incomplete index is not a complete workspace claim.

| Language | Default helper | `grammar-dev` helper |
|---|---|---|
| JavaScript, TypeScript, Python | Incremental Core | Incremental Core |
| Rust | Legacy outline (`outline_only`) | Generated Rust Core (opt-in) |
| C, C++, C#, Go, Java, Vue, Svelte | Legacy outline (`outline_only`) | Existing fallback; no new route |

`grammar-dev` is an opt-in development build, not the default helper. `outline_only`, recovered, partial, opaque, and uncertain results are presented as such; none proves type/name/borrow/macro correctness. For semantic checks, use a bounded compiler/LSP invocation only when needed. Ordinary successful Pi edits do not trigger a workspace-wide build.

Workspace discovery uses Git-tracked and non-ignored untracked paths with supported source extensions (`git ls-files` plus porcelain status with untracked files listed individually). The helper inherits the current user's filesystem permissions and rejects traversal, paths outside the canonical root, symlinks, non-regular files, build/cache/dependency trees, and secret-like paths. The extension invokes Git only for root and change metadata; it exposes no arbitrary shell or source-execution hook. It reconciles Git-visible edits before workspace lookup, and tracked-file disk identity is also checked immediately before a native edit. Git-ignored or otherwise undiscovered paths are not indexed.

## Tool-selection guidance

- Use `code_outline` with `symbol`/`symbols` for exact declaration names and locations; add `include_source=true` for one unambiguous implementation's complete bounded source in the same call. Qualified declaration names are supported using recording container chains: Rust/C++ `Container::name` or `Outer::Inner::name`; Python/JavaScript/TypeScript/Java/C# `Container.name` or `Outer.Inner.name`. Results are explicitly labelled `qualified=exact`, `qualified=suffix_candidate` (outer scope omitted/truncated) or `qualified=bare_fallback` (qualifier not matched or language unsupported); qualified lookup is still declaration-candidate evidence, not semantic/import/overload resolution. If a qualified match is ambiguous or only a suffix/fallback, include `path` or use the bare name before requesting source.
- Use native `grep` for text search, partial names, comments, strings, or non-declaration content.
- Use `code_outline` with `path` + `offset`/`source_start` for bounded source of one declaration or range; use native `read` for whole files or large bodies.
- Use `code_outline` with `path` + `outline=true` only when you explicitly need a file's declaration list.
- Use a compiler, tests, or an LSP for semantic, type, name-resolution, borrow, macro, or build correctness. Code-outline evidence is syntax/outline-only and candidates are not confirmed symbols.

## Troubleshooting

- **`helper_start_failed` / tools unavailable:** build the helper from the repository root and confirm its executable is under one of the paths above. The extension does not install or download binaries.
- **`workspace_unavailable`:** start Pi from inside a Git worktree; the adapter uses its canonical Git root.
- **`source_limit`, `workspace_refresh_incomplete`, or truncated coverage:** narrow the workspace, path set, or lookup. Do not treat a partial index as exhaustive.
- **`stale_revision` / `stale_candidate`:** request fresh `code_outline` for the path/symbol and deliberately retry only after reviewing the current source.
- **An edit is blocked after a shell tool:** the tracked file's disk source changed (or the helper could not verify it); refresh `code_outline` for the intended file. A benign shell command does not force a refresh when disk identity is unchanged; no repeated shell notice is emitted.
- **Need semantic certainty:** use `rustc`, `cargo`, an LSP, or another compiler tool on demand. Code-outline feedback is not semantic validation.

The frozen implementation and qualification status are recorded in [M15–M16 scope](M15-M16-SCOPE.md), [M16-B interface correction](M16B-INTERFACE-CORRECTION.md), [M16-C interaction architecture](M16C-INTERACTION-ARCHITECTURE.md), [M16-D adaptive activation](M16D-ADAPTIVE-ACTIVATION.md), [M16-E retrieval completeness](M16E-RETRIEVAL-COMPLETENESS.md), [M17 live relationship intelligence](M17-LIVE-RELATIONSHIP-INTELLIGENCE.md), and [M18 cross-file live intelligence](M18-CROSS-FILE-LIVE-INTELLIGENCE.md). Passing a component test does not by itself qualify a milestone.


M21 keeps automatic feedback compact while improving precision: cross-file
display de-duplicates by path so up to two distinct affected files are visible
within the 400-character note; local `let`/`const`/`var` shadow usages and
qualified member usages no longer appear as cross-file candidates. See
[M21 scope and results](M21-SCOPE.md).
