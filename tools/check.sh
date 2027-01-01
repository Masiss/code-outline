#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "$0")" && pwd)"
if [[ "${1:-}" == "--quick" ]]; then
    shift
    exec "$script_dir/check-quick.sh" "$@"
fi
cd "$script_dir/.."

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

echo "== clippy (application) =="
cargo clippy --all-targets --features application -- -D warnings

echo "== clippy (application + analysis) =="
cargo clippy --all-targets --features application,analysis -- -D warnings

echo "== clippy (application + grammar-dev) =="
cargo clippy --all-targets --features application,grammar-dev -- -D warnings

echo "== clippy (application-serde) =="
cargo clippy --all-targets --features application-serde -- -D warnings

echo "== tests (default) =="
cargo test -- --test-threads=1

echo "== tests (analysis) =="
cargo test --features analysis -- --test-threads=1

echo "== tests (application runtime + workspace) =="
cargo test --features application --test application_runtime --test application_workspace -- --test-threads=1

echo "== tests (application + analysis adapter) =="
cargo test --features application,analysis --test application_runtime -- --test-threads=1

echo "== tests (application + mixed language source maps) =="
cargo test --features application,grammar-dev --test application_mixed -- --test-threads=1

echo "== tests (application-serde response bounds) =="
cargo test --features application-serde --test application_workspace -- --test-threads=1

echo "== tests (grammar-dev frontend conformance) =="
cargo test --features grammar-dev \
    --test real_world_frontend_coverage \
    --test generated_frontend_coverage \
    --test m7_frontend_qualification \
    --test m9_frontend_qualification \
    --test m11_frontend_qualification \
    --test go_generated_frontend \
    --test m13b_pressure \
    --test language_grammar_expansion \
    --test generated_declaration_lowering \
    --test package_loader \
    --test wave1_l2_conformance \
    -- --test-threads=1

echo "== tests (application + grammar-dev Core runtime) =="
cargo test --features application,grammar-dev \
    --test application_runtime \
    --test wave1_core_runtime \
    --test wave2_vertical_roles \
    --test application_research_regressions \
    --test review_20261228_regressions \
    --test review_vertical_consistency \
    -- --test-threads=1

echo "== tests (grammar-dev qualification) =="
# CPU-bound qualification suite: use release to cut runtime (compile-cost
# tradeoff and net timing still need measurement).
cargo test --release --features grammar-dev --test core_grammar_qualification -- --test-threads=1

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
