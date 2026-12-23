# Pi integration

The Pi adapter is opt-in and syntax/outline-only. It provides structural context and declaration lookup from the local `code-outline` application APIs; it is not an LSP, type checker, or replacement for the compiler.

## Install and enable

From the repository root:

```sh
npm install --prefix integrations/pi --ignore-scripts --no-audit --no-fund
cargo build --manifest-path integrations/pi-helper/Cargo.toml
pi -e ./integrations/pi/extension.ts
```

`-e` explicitly loads the local extension. Omit it to disable this integration; no global Pi configuration is changed. `--no-extensions` disables all extensions and is intended only for isolated runs, not the normal opt-in command. The helper is built in Rust and launched lazily from `target/{debug,release}` or `integrations/pi-helper/target/{debug,release}` under the repository root. Its JSONL stdio protocol uses versioned request IDs; it opens no listener and has no command-execution API. Pi shuts down the session-owned helper on session shutdown or switch.

Once enabled, ordinary native `edit`/`write` feedback is automatic; users do not need to run a separate extension command after each successful edit. The extension registers three tools:

- `code_outline_context`: parse one supported source path and return status, bounded declaration evidence, a focused source excerpt (at most 256 UTF-8 bytes), range/revision, backend, and uncertainty.
- `code_outline_symbol_search`: search registered declarations and return path/range/revision candidates. Candidates are revalidated against current source before they are returned as current evidence.
- `code_outline_verify_document`: verify a previously returned document revision against disk; stale revisions are errors, not updated evidence.

A native Pi `edit`/`write` is checked only when this extension has a source identity for that path. Stale tracked evidence is blocked with a refresh instruction. Files without tracked code-outline evidence, unsupported paths, and paths outside the workspace are not blocked by this guard. After a successful native edit, the extension rereads disk and appends one compact syntax/outline feedback note; a failed edit does not advance the revision. A successful `bash`/`powershell` result invalidates known evidence because the affected paths are unknown. Refresh structural context before editing from that prior evidence. If the helper is missing, the code-outline tools report an error; a tracked edit is conservatively blocked when its evidence cannot be verified, while edits without a tracked identity continue normally.

## Bounds, coverage, and capability matrix

The adapter keeps M14 limits: 256 indexed files, 1 MiB per source, 16 MiB logical index, 32 returned items, and 256 bytes of focused context. Registration and refresh accept at most 1,024 paths per request and 16 MiB of changed source per batch. The helper allows at most 8 live documents and 4 MiB of live document source. JSONL requests are capped at 512 KiB and responses at 1 MiB. Coverage and truncation are explicit; an incomplete index is not a complete workspace claim.

| Language | Default helper | `grammar-dev` helper |
|---|---|---|
| JavaScript, TypeScript, Python | Incremental Core | Incremental Core |
| Rust | Legacy outline (`outline_only`) | Generated Rust Core (opt-in) |
| C, C++, C#, Go, Java, Vue, Svelte | Legacy outline (`outline_only`) | Existing fallback; no new route |

`grammar-dev` is an opt-in development build, not the default helper. `outline_only`, recovered, partial, opaque, and uncertain results are presented as such; none proves type/name/borrow/macro correctness. For semantic checks, ask for a bounded compiler/LSP invocation only when needed. Ordinary successful Pi edits do not trigger a workspace-wide build.

Workspace discovery uses Git-tracked and non-ignored untracked paths with supported source extensions. The helper inherits the current user's filesystem permissions and rejects traversal, paths outside the canonical root, symlinks, non-regular files, build/cache/dependency trees, and secret-like paths. The extension invokes Git only for root and change metadata; it exposes no arbitrary shell or source-execution hook. It reconciles Git-visible edits before workspace lookup, and tracked-file disk identity is also checked immediately before a native edit. Git-ignored or otherwise undiscovered paths are not indexed.

## Troubleshooting

- **`helper_start_failed` / tools unavailable:** build the helper from the repository root and confirm its executable is under one of the paths above. The extension does not install or download binaries.
- **`workspace_unavailable`:** start Pi from inside a Git worktree; the adapter uses its canonical Git root.
- **`source_limit`, `workspace_refresh_incomplete`, or truncated coverage:** narrow the workspace, path set, or lookup. Do not treat a partial index as exhaustive.
- **`stale_revision` / `stale_candidate`:** request fresh context/search and deliberately retry only after reviewing the current source.
- **An edit is blocked after a shell tool:** the shell mutation's affected paths are unknown, so refresh context for the intended file. This is conservative invalidation, not a claim that every file changed.
- **Need semantic certainty:** use `rustc`, `cargo`, an LSP, or another compiler tool on demand. Code-outline feedback is not semantic validation.

The frozen implementation and qualification status are recorded in [M15–M16 scope](M15-M16-SCOPE.md). Passing a component test does not by itself qualify a milestone.
