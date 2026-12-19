#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== rustfmt =="
cargo fmt --check

echo "== architecture rules =="
cargo test --test architecture_rules -- --test-threads=1

echo "== clippy (default) =="
cargo clippy --all-targets -- -D warnings

echo "== clippy (analysis) =="
cargo clippy --all-targets --features analysis -- -D warnings

echo "== clippy (grammar-dev) =="
cargo clippy --all-targets --features grammar-dev -- -D warnings

echo "== tests (default) =="
cargo test -- --test-threads=1

echo "== tests (analysis) =="
cargo test --features analysis -- --test-threads=1

echo "== tests (grammar-dev qualification) =="
cargo test --features grammar-dev --test core_grammar_qualification -- --test-threads=1

echo "== package list hygiene =="
cargo package --list --allow-dirty > /tmp/code-outline-package-list.txt
if grep -q '\.cache/' /tmp/code-outline-package-list.txt; then
    echo "package includes .cache files" >&2
    exit 1
fi
if grep -q '^frontends/' /tmp/code-outline-package-list.txt; then
    echo "package includes stale frontends/** pattern" >&2
    exit 1
fi
echo "OK"
