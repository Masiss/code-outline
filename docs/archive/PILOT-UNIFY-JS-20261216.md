# JS/TS Unified Frontend Pilot (2026-12-16)

Status: pilot complete; full single-grammar parser unification intentionally
deferred pending follow-up work (evidence below).

## Scope

The pilot tested whether the rich streaming outline contract and the deep
fact-analysis contract for JavaScript/TypeScript can share one language
frontend layout and one lexical engine without regressing Phase 1–10
correctness, performance, robustness, or the streaming fast path. It did not
publish or change `zg` integration.

## Implemented

- One package layout with feature gates:
  - default `outline`: standalone rich outline parser and optional profile facade
    support only where enabled;
  - `analysis`: deep fact engine and unified profile facade. `serde` and
    `serde_json` are optional and only enabled by `analysis`; normal outline
    builds keep only `memchr` and `unicode-ident`.
- One canonical JS/TS lexer in `src/frontends/js_ts/lex/`:
  - lexical state machine owns comments/docs, strings, numbers, templates,
    regex-vs-division context, max-munch operators, private names and opaque
    JSX scanning;
  - `OutlineTokenSource` streams the canonical scanner lazily into the rich
    outline token ABI without materializing a token vector;
  - `tokenize_deep` buffers the same canonical lexeme stream for the deep fact
    parser, dropping comments while preserving line-break state;
  - legacy outline/deep tokenizers are test-only conformance oracles;
  - lexical-aware `Scanner::skip_balanced` prototype handles strings, comments,
    templates, regex and JSX (not raw delimiter counting).
- Frontend-centered grammar placement:
  - `src/frontends/js_ts/outline/`: rich streaming outline parser;
  - `src/frontends/js_ts/deep/parser/`: deep fact grammar;
  - shared grammar predicates in `src/grammar.rs` (`is_member_modifier`,
    `is_outline_statement_starter`, parameter-property/ASI helpers) used by both
    modes;
  - `src/analysis/` keeps the event/fact contracts, resolver, CFG and evidence
    layering consumed by the deep frontend.
- Unified profile facade in `src/unified.rs`: Outline dispatches to the
  streaming outline parser; References/Operations/ControlFlow/Full dispatch to
  the deep engine without entering it for Outline.

## Deliberate lexical semantics decisions

The canonical engine fixes or unifies behavior that differed between the two
legacy lexers:

- Private identifiers (`#name`) are one identifier lexeme (legacy deep lexer
  emitted `#` + identifier; legacy outline lexer already used one identifier).
- Regex-vs-division context includes grouped operators: `/` after `++`, `--`,
  `?.` is not treated as a regex start; `/` after `=>` is.
- CRLF line-comment spans exclude `\r` (legacy outline included it in the
  comment token span).
- `<`/`>` punctuation starts an expression/JSX context; this changed token
  boundaries in a few TSX files where the legacy outline heuristic did not.
- JSX elements are opaque lexical tokens in both adapters.

## Verification summary

All verification was run in `~/src/code-outline` on branch
`spike/unify-js`; raw receipts are under
`~/.cache/zvec-grep/code-parser-20261215/pilot-unify-js-20261216/final/`.

- Tests:
  - `cargo test --offline`: 105 passed.
  - `cargo test --offline --features analysis`: 109 lib + 12 analysis + 3
    unified passed.
- Lints/architecture: `cargo fmt --check`, Clippy `-D warnings` for both
  feature configurations, and `deslop-please code-outline` pass.
- Outline contract parity against baseline commit `d84225a`:
  - VSCode TS/TSX selection: 15,326 files, 0 differing files.
  - Kibana TS/TSX selection: 3,265 files, 0 differing files.
  - Compared full declarations, ranges, signatures, scopes, documentation,
    documentation fragments, and diagnostics.
- Deep facts parity against the Phase 9/10 baseline engine:
  - VSCode dev 1,495, Kibana 3,091, Svelte 4,064, Element 981 files (9,631
    total): facts and diagnostics are identical on every file.
  - 54 files differ only in `stats.tokens` because a private identifier is now
    one token instead of two (`facts` and `diagnostics` JSON equal).
- Lexical conformance against legacy lexers across VSCode, Kibana, Svelte and
  Element JS/TS corpora: differences are limited to the deliberate changes
  above (private identifiers, CRLF comment span, TSX JSX context, and
  JSX-containing TSX files for the legacy deep lexer). Outline output remains
  exact on all 18,591 files.
- Robustness: deterministic 10,000-case malformed/edge mutation sweep across
  outline parsing and deep Outline/Full profiles (plus EventStream sampling):
  0 panics, 0 hangs, 0 validation errors.
- Performance (single paired run, VSCode dev, 27,667,806 bytes, 1,495 files;
  pinned CPU 0; host had concurrent `rustc` at ~99% CPU and load avg ~2.65, so
  absolute throughput is noisy and single-run uncertainty applies):
  - outline baseline: 350.5 ms (78.9 MB/s), best RSS 30,188 KB;
  - outline canonical streaming: 348.0 ms (79.5 MB/s), best RSS 30,252 KB;
  - facts Full baseline: 1437.8 ms (19.2 MB/s), RSS 48,996 KB;
  - facts Full canonical: 1205.9 ms (22.9 MB/s), RSS 49,532 KB;
  - facts Outline profile: 503.8 ms (54.9 MB/s), RSS 34,604 KB.

## Full grammar-unification feasibility finding

The deep fact grammar in `--outline` mode already skips bodies and produces
declarations, but it does not expose the rich outline contract. On VSCode dev
against the baseline outline parser:

- 39,786 vs 39,822 declarations (18 files with count delta);
- name recall 99.57% (173 outline declarations absent);
- kind match 99.80% of matched names (36 files with mismatch);
- parent scope exact on 100% of 30,983 comparable matched declarations;
- declaration range exact on only 54.41% (990 files with range mismatches);
- signatures: 39,822 non-trivial outline signatures have no deep-fact field;
- documentation: 10,863 documented declarations have no deep-fact field.

In addition, the deep parser currently lexes the whole file into a token
vector. Preserving the streaming fast path would require replacing that with a
lazy token view and lexical-aware body skipping inside the deep grammar.

## Architecture decision (D)

Adopt the shared-frontend, specialized-grammar architecture for now:

- one canonical JS/TS lexer and shared grammar primitives;
- outline execution owns the streaming rich contract;
- deep execution owns the fact/CFG/evidence grammar;
- both live under the JS/TS frontend with explicit feature/mode boundaries.

Do not rewrite the deep grammar to emit the rich outline contract in this
pilot: the measured contract/streaming gap is substantial, requires a large
rewrite, and no technical evidence currently shows a correctness or performance
benefit that justifies it. If single-grammar unification is pursued later, the
incremental path is: (1) add rich contract events to the frontend sink and
adapt the deep outline branches against the block-diff baseline; (2) replace
the deep parser's token vector with the lazy streaming token view; (3) flip
only after exact parity, robustness, memory, and throughput gates pass.
