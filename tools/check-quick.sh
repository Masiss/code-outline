#!/usr/bin/env bash
# Fast research-iteration gate: fmt, architecture rules, affected clippy, and
# focused tests via cargo-nextest. Not a substitute for tools/check.sh.
#
# Usage: tools/check-quick.sh [--features <features>] [--test <target>]...
# Features default to "application"; pass --features default for the default
# feature set. Without --test, runs --lib plus existing application-focused
# integration targets.
set -euo pipefail

usage() {
    echo "usage: tools/check-quick.sh [--features <features>] [--test <target>]..." >&2
    exit 2
}

cd "$(dirname "$0")/.."

features="application"
features_set=0
tests=()
declare -A seen_tests=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --features)
            if [[ $# -lt 2 || -z "$2" ]]; then
                echo "missing value for --features" >&2
                usage
            fi
            if [[ "$features_set" -eq 1 ]]; then
                echo "duplicate --features" >&2
                usage
            fi
            features="$2"
            features_set=1
            shift 2
            ;;
        --test)
            if [[ $# -lt 2 || -z "$2" ]]; then
                echo "missing value for --test" >&2
                usage
            fi
            if [[ -z "${seen_tests[$2]:-}" ]]; then
                tests+=("$2")
                seen_tests["$2"]=1
            fi
            shift 2
            ;;
        *)
            usage
            ;;
    esac
done

echo "== rustfmt =="
cargo fmt --check

echo "== architecture rules =="
cargo test --test architecture_rules -- --test-threads=1

echo "== clippy (default) =="
cargo clippy --all-targets -- -D warnings

if [[ "$features" != "default" ]]; then
    echo "== clippy ($features) =="
    cargo clippy --features "$features" --all-targets -- -D warnings
fi

echo "== focused tests ($features) =="
nextest_args=(--no-fail-fast)
if [[ "$features" != "default" ]]; then
    nextest_args+=(--features "$features")
fi
if [[ ${#tests[@]} -gt 0 ]]; then
    for target in "${tests[@]}"; do
        nextest_args+=(--test "$target")
    done
else
    nextest_args+=(--lib)
    for target in \
        application_workspace \
        application_workspace_lazy \
        application_relationships \
        application_relationship_scenarios \
        application_research_regressions \
        application_runtime \
        application_active_snapshot; do
        if [[ -f "tests/${target}.rs" ]]; then
            nextest_args+=(--test "$target")
        fi
    done
fi
cargo nextest run "${nextest_args[@]}"

echo "OK (quick)"
