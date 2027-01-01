#!/usr/bin/env python3
"""Deterministic self-tests for qualification tooling reliability.

These tests protect byte/character offset invariants (including CRLF and UTF-8),
independent label diffing, and basic oracle separation before a reserve split or
formal run consumes tooling output. They intentionally use tiny temporary files
and never read parser-under-test output.
"""
from __future__ import annotations

import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gate_b_evaluate as evaluate  # noqa: E402
import gate_b_labels as labels  # noqa: E402
import gate_c_evaluate as gate_c  # noqa: E402
import gate_d_preflight as gate_d  # noqa: E402
import gate_e_compare as gate_e  # noqa: E402
import oracles  # noqa: E402
from tree_sitter_declarations import TreeSitterDeclarations  # noqa: E402


def test_crlf_offsets_preserve_bytes() -> None:
    valid = "int x;\r\nint y;\r\n"
    malformed = "int x;\r\nint @;\r\n"
    prefix, mutation_end, suffix = labels.source_diff(valid, malformed)
    assert prefix == len(b"int x;\r\nint ")
    assert malformed.encode("utf-8")[prefix:mutation_end] == b"@"
    assert suffix == len(b";\r\n")
    assert labels.char_to_byte(valid, len("int x;\r\nint y;\r\n")) == len(valid.encode("utf-8"))
    # A character offset must never include normalized newline bytes.
    assert labels.char_to_byte("a\r\nb", 2) == 2
    assert labels.char_to_byte("é\r\nb", 1) == len("é".encode("utf-8"))
    assert labels.mutation_error_range(
        {"start": 2, "end": 3}, "aébc", "ab"
    ) == {"start": 3, "end": 4, "kind": "delete"}


def test_gate_b_evaluation_matching_and_localization() -> None:
    indexed = evaluate.index_receipt_cases_by_path(
        [{"path": "a.js"}, {"path": "b.js"}], ["a.js", "b.js"], "selftest"
    )
    assert sorted(indexed) == ["a.js", "b.js"]
    for cases, paths in (
        (None, ["a.js"]),
        ([None], ["a.js"]),
        ([], [None]),
        ([{"path": "a.js"}, {"path": "a.js"}], ["a.js"]),
        ([{"path": "a.js"}], ["a.js", "b.js"]),
        ([{"path": "a.js"}, {"path": "b.js"}], ["a.js"]),
    ):
        try:
            evaluate.index_receipt_cases_by_path(cases, paths, "selftest")
        except RuntimeError:
            pass
        else:
            raise AssertionError("receipt path mismatches must fail closed")

    data = b"int a;\r\nint @;\r\nint b;\r\n"
    window = evaluate.line_window(data, 12, 13)
    assert window == (8, 16)
    assert evaluate.diagnostic_hits_window([{"start": 12, "end": 13}], window)
    assert not evaluate.diagnostic_hits_window([{"start": 0, "end": 3}], window)
    expected = [
        {
            "kind": "function_definition",
            "name": "f",
            "malformed_start": 0,
            "malformed_end": 10,
            "side": "prefix",
        }
    ]
    actual = [
        {"role": "function", "name": "f", "start": 0, "end": 10},
        {"role": "function", "name": "g", "start": 20, "end": 30},
    ]
    match = evaluate.match_declarations(expected, actual, 10, 10)
    assert match["matched"] == 1
    assert match["expected"] == 1
    assert match["precision"] == 0.5
    assert match["actual_intact"] == 2
    kind_mismatch = evaluate.match_declarations(
        [{**expected[0], "name": "same", "kind": "function_definition"}],
        [{"role": "field", "name": "same", "start": 0, "end": 10}],
        10,
        10,
    )
    assert kind_mismatch["matched"] == 0

    method = {
        "kind": "method_definition",
        "name": "open",
        "start": 10,
        "end": 15,
        "malformed_start": 10,
        "malformed_end": 15,
        "side": "prefix",
    }
    expected_context = [
        {"kind": "class_declaration", "name": "Box", "start": 0, "end": 20},
        method,
    ]
    wrong_owner = evaluate.match_declarations(
        [method],
        [
            {"role": "class", "name": "Other", "start": 0, "end": 20},
            {"role": "method", "name": "open", "start": 10, "end": 15},
        ],
        20,
        20,
        expected_context,
    )
    assert wrong_owner["matched"] == 0

    intact_expected = [{
        "kind": "function_definition",
        "name": "f",
        "start": 1,
        "end": 5,
        "malformed_start": 1,
        "malformed_end": 5,
        "side": "prefix",
    }]
    precision = evaluate.match_declarations(
        intact_expected,
        [
            {"role": "function", "name": "f", "start": 1, "end": 5},
            {"role": "value", "name": "broken", "start": 12, "end": 16},
        ],
        10,
        20,
    )
    assert precision["actual"] == 2
    assert precision["actual_intact"] == 1
    assert precision["matched_actual_intact"] == 1
    assert precision["precision"] == 1.0
    assert evaluate.declaration_precision(1, 1) == 1.0
    crossing = evaluate.match_declarations(
        [{
            "kind": "function_definition",
            "name": "f",
            "malformed_start": 0,
            "malformed_end": 10,
            "side": "prefix",
        }],
        [{"role": "function", "name": "f", "start": 0, "end": 20}],
        10,
        20,
    )
    assert crossing["matched"] == 1
    assert crossing["matched_actual_intact"] == 0
    assert crossing["precision"] is None
    qualified = [{"role": "module", "name": "A.B", "start": 0, "end": 5}]
    expected_qualified = [
        {
            "kind": "namespace_declaration",
            "name": "B",
            "malformed_start": 0,
            "malformed_end": 5,
            "side": "prefix",
        }
    ]
    assert evaluate.match_declarations(expected_qualified, qualified, 5, 5)["matched"] == 1
    assert evaluate.names_match("Catch::testRunStarting", "testRunStarting")
    tolerant = [{"role": "function", "name": "f", "start": 3, "end": 20}]
    expected_tolerant = [
        {
            "kind": "function_definition",
            "name": "f",
            "malformed_start": 0,
            "malformed_end": 19,
            "side": "prefix",
        }
    ]
    assert evaluate.match_declarations(expected_tolerant, tolerant, 20, 20)["matched"] == 1
    contained = [{"role": "value", "name": "x", "start": 5, "end": 25}]
    expected_contained = [
        {
            "kind": "field_declaration",
            "name": "x",
            "malformed_start": 5,
            "malformed_end": 12,
            "side": "prefix",
        }
    ]
    assert evaluate.match_declarations(expected_contained, contained, 25, 25)["matched"] == 1


def test_gate_b_evaluate_uses_owner_and_intact_precision_denominator(
    tmp_path: pathlib.Path,
) -> None:
    language = "javascript"
    malformed_path = "malformed/sample.js"
    valid_path = "valid/sample.js"
    malformed_data = b"class Box { method open; @ broken; }" + b" " * 20
    (tmp_path / malformed_path).parent.mkdir(parents=True)
    (tmp_path / malformed_path).write_bytes(malformed_data)
    expected_method = {
        "kind": "method_definition",
        "name": "open",
        "start": 12,
        "end": 24,
        "malformed_start": 12,
        "malformed_end": 24,
        "side": "prefix",
    }
    labels = {
        "valid_construct_inventory": {
            language: {
                "files": [
                    {
                        "path": valid_path,
                        "constructs": {},
                        "declarations": [
                            {
                                "kind": "class_declaration",
                                "name": "Box",
                                "start": 0,
                                "end": 40,
                            },
                            expected_method,
                        ],
                    }
                ]
            }
        },
        "recovery_labels": {
            language: [
                {
                    "path": malformed_path,
                    "valid_counterpart": {"path": valid_path},
                    "group": "syntax",
                    "mutation": "insert_invalid_token",
                    "error_location_bytes": {"start": 30, "end": 31},
                    "mutation_diff": {
                        "common_prefix_bytes": 30,
                        "common_suffix_bytes": 20,
                    },
                    "intact_declaration_labels": {
                        "declarations": [expected_method]
                    },
                }
            ]
        },
    }
    actual_declarations = [
        {"role": "class", "name": "Box", "start": 0, "end": 40},
        {"role": "method", "name": "open", "start": 12, "end": 24},
        {"role": "value", "name": "broken", "start": 31, "end": 36},
    ]
    valid = {
        "languages": {
            language: {
                "clean_paths": [],
                "total": 1,
                "complete_clean": 0,
                "coverage_ratio": 0.0,
                "lossless": 0,
                "schema": 0,
            }
        }
    }
    malformed = {
        "languages": {
            language: {
                "total": 1,
                "detected": 1,
                "detection_ratio": 1.0,
                "lossless": 1,
                "schema": 1,
                "cases": [
                    {
                        "path": malformed_path,
                        "diagnostics": [{"start": 30, "end": 31}],
                        "declarations": actual_declarations,
                    }
                ],
            }
        }
    }
    incremental = {
        "languages": {
            language: {
                "sequences": 0,
                "edits": 0,
                "matched": 0,
                "fallbacks": 0,
                "lossless_ok": 0,
                "schema_ok": 0,
                "token_inventory_ok": 0,
                "changed_ranges_ok": 0,
                "failure_count": 0,
            }
        }
    }
    paths = []
    for name, document in (
        ("labels.json", labels),
        ("valid.json", valid),
        ("malformed.json", malformed),
        ("incremental.json", incremental),
    ):
        path = tmp_path / name
        path.write_text(json.dumps(document), encoding="utf-8")
        paths.append(path)

    result = evaluate.evaluate(tmp_path, paths[0], paths[1], paths[2], paths[3])
    declarations = result["languages"][language]["malformed"]["intact_declarations"]
    assert declarations["matched"] == 1
    assert declarations["actual"] == 3
    assert declarations["actual_intact"] == 1
    assert declarations["matched_actual_intact"] == 1
    assert declarations["precision"] == 1.0


def test_independent_declaration_extractor_scopes() -> None:
    extractor = TreeSitterDeclarations()
    js = extractor.extract_declarations(
        "javascript",
        b"const { toString, iterator: it } = Object.prototype;\n"
        b"class A { field = 1; method() { const local = 2; } }\n",
    )
    assert {(item["kind"], item["name"]) for item in js} == {
        ("variable_declarator", "toString"),
        ("variable_declarator", "it"),
        ("class_declaration", "A"),
        ("field_definition", "field"),
        ("method_definition", "method"),
    }
    cs = extractor.extract_declarations(
        "csharp", b"class C { private int _cache; void M() { var local = 1; } }\n"
    )
    assert ("field_declaration", "_cache") in {
        (item["kind"], item["name"]) for item in cs
    }
    python = extractor.extract_declarations(
        "python", b"__all__ = [1]\ndef f():\n    local = 2\n"
    )
    assert ("assignment", "__all__") in {
        (item["kind"], item["name"]) for item in python
    }
    assert all(item["name"] != "local" for item in python)


def test_gate_c_l2_seed_matching_counts_recall_and_negative_overlap() -> None:
    labels_entry = {
        "cases": [
            {
                "file": "a.js",
                "polarity": "positive",
                "name": "handler",
                "kind": "function_declaration",
                "range": {"start": 9, "end": 20},
            },
            {
                "file": "a.js",
                "polarity": "positive",
                "name": "missing",
                "kind": "variable_declarator",
                "range": {"start": 30, "end": 37},
            },
            {
                "file": "a.js",
                "polarity": "negative",
                "name": "call",
                "range": {"start": 45, "end": 49},
            },
        ]
    }
    actual = [
        {
            "name": "handler",
            "kind": "function",
            "range": {"start": 9, "end": 20},
            "name_range": {"start": 9, "end": 16},
        },
        {
            "name": "call",
            "kind": "value",
            "range": {"start": 45, "end": 50},
            "name_range": {"start": 45, "end": 49},
        },
    ]
    result = gate_c.match_seed_cases(labels_entry, actual)
    assert result["positive_expected"] == 2
    assert result["positive_matched"] == 1
    assert result["negative_expected"] == 1
    assert result["negative_rejected"] == 0
    assert result["negative_false_name_overlaps"] == 1


def test_localization_sync_windows(tmp_path: pathlib.Path) -> None:
    valid = b"<template>\n  x\n</template>\n<script>\n</script>\n"
    malformed = valid[: valid.index(b"</template>")] + valid[valid.index(b"</template>") + 11 :]
    valid_path = tmp_path / "valid" / "u" / "a.vue"
    valid_path.parent.mkdir(parents=True)
    valid_path.write_bytes(valid)
    start = valid.index(b"</template>")
    entry = {
        "group": "delimiter",
        "mutation": "remove_closing_region_tag",
        "error_location_bytes": {"start": start, "end": start},
        "mutation_diff": {
            "valid_mutation_start": start,
            "valid_mutation_end": start + len(b"</template>"),
        },
        "valid_counterpart": {"path": "u/a.vue"},
    }
    windows = evaluate.allowed_localization_windows(malformed, entry, tmp_path)
    opening = malformed.index(b"<template>")
    assert any(
        evaluate.diagnostic_hits_window(
            [{"start": opening, "end": opening + 10}], window
        )
        for window in windows
    )
    eof_entry = {
        "group": "delimiter",
        "mutation": "remove_closing_delimiter",
        "error_location_bytes": {"start": 3, "end": 4},
    }
    assert (len(malformed), len(malformed)) in evaluate.allowed_localization_windows(
        malformed, eof_entry, tmp_path
    )


def test_raw_file_materialization_keeps_crlf(tmp_path: pathlib.Path) -> None:
    source = tmp_path / "sample.c"
    source.write_bytes(b"int main(void) {\r\n  return 0;\r\n}\r\n")
    text = source.read_text(encoding="utf-8", newline="")
    assert "\r\n" in text
    again = tmp_path / "copy.c"
    again.write_text(text, encoding="utf-8")
    assert again.read_bytes() == source.read_bytes()


def test_oracle_distinguishes_valid_and_invalid_rust(tmp_path: pathlib.Path) -> None:
    good = tmp_path / "good.rs"
    bad = tmp_path / "bad.rs"
    good.write_text("fn main() {\n    let value = 1;\n    let _ = value;\n}\n", encoding="utf-8")
    bad.write_text("fn main( {\n", encoding="utf-8")
    # Exercise oracle behavior with the locally available rustfmt. Formal
    # environment pin readiness is checked separately by pin_oracles.validate.
    pins = oracles.load_pins()
    command = pins["commands"]["rustfmt"].copy()
    executable = shutil.which(pathlib.Path(command["path"]).name)
    assert executable is not None, "rustfmt is required for the local oracle self-test"
    command["path"] = executable
    command["sha256"] = oracles.sha256(pathlib.Path(executable).resolve())
    pins["commands"]["rustfmt"] = command
    result = oracles.oracle_rust([str(good), str(bad)], pins)
    assert result[str(good)]["status"] == "valid", result[str(good)]
    assert result[str(bad)]["status"] == "invalid", result[str(bad)]


def test_pinned_command_resolution_uses_matching_hash(tmp_path: pathlib.Path) -> None:
    path_node = tmp_path / "path" / "node"
    path_node.parent.mkdir()
    path_node.write_bytes(b"different executable")
    path_node.chmod(0o755)

    fnm_root = tmp_path / "fnm"
    pinned_node = (
        fnm_root / "node-versions" / "v26.8.2" / "installation" / "bin" / "node"
    )
    pinned_node.parent.mkdir(parents=True)
    pinned_node.write_bytes(b"pinned executable")
    pinned_node.chmod(0o755)
    entry = {
        "path": str(tmp_path / "retired-multishell" / "node"),
        "version": "v26.8.2",
        "sha256": oracles.sha256(pinned_node),
    }

    resolved = oracles.resolve_pinned_command(
        "node",
        entry,
        which=lambda _: str(path_node),
        fnm_roots=[fnm_root],
    )
    assert resolved == str(pinned_node.resolve())

    relocated_after_replacement = oracles.resolve_pinned_command(
        "node",
        {**entry, "path": str(path_node)},
        which=lambda _: str(path_node),
        fnm_roots=[fnm_root],
    )
    assert relocated_after_replacement == str(pinned_node.resolve())

    try:
        oracles.resolve_pinned_command(
            "node",
            {**entry, "sha256": "0" * 64},
            which=lambda _: str(path_node),
            fnm_roots=[],
        )
    except RuntimeError as error:
        assert "expected hash" in str(error)
    else:
        raise AssertionError("a missing pinned binary must not fall back to a different hash")

    try:
        oracles.resolve_pinned_command(
            "node",
            {**entry, "path": str(path_node)},
            which=lambda _: str(path_node),
            fnm_roots=[],
        )
    except RuntimeError as error:
        assert "hash mismatch" in str(error)
    else:
        raise AssertionError("an existing pinned path with changed bytes must reject")


def test_pinned_file_resolution_rejects_changed_bytes(tmp_path: pathlib.Path) -> None:
    pinned_file = tmp_path / "oracle.mjs"
    pinned_file.write_bytes(b"pinned oracle bytes")
    entry = {"path": str(pinned_file), "sha256": oracles.sha256(pinned_file)}
    assert oracles.resolve_pinned_file("fixture", entry) == str(pinned_file.resolve())

    pinned_file.write_bytes(b"changed oracle bytes")
    try:
        oracles.resolve_pinned_file("fixture", entry)
    except RuntimeError as error:
        assert "hash mismatch" in str(error)
    else:
        raise AssertionError("an oracle file changed after verification must reject")


def test_pinned_command_resolution_preserves_symlink_invocation_name(
    tmp_path: pathlib.Path,
) -> None:
    shim = tmp_path / "rustup-shim"
    shim.write_text("#!/bin/sh\nprintf '%s\\n' \"${0##*/}\"\n", encoding="utf-8")
    shim.chmod(0o755)
    rustfmt = tmp_path / "rustfmt"
    rustfmt.symlink_to(shim)
    entry = {"path": str(rustfmt), "sha256": oracles.sha256(shim)}

    resolved = oracles.resolve_pinned_command("rustfmt", entry, which=lambda _: None)
    assert resolved == str(rustfmt)
    result = subprocess.run([resolved, "--version"], capture_output=True, text=True)
    assert result.returncode == 0
    assert result.stdout.strip() == "rustfmt"



def test_gate_d_label_validation_and_finding_matching() -> None:
    document = {
        "schema_version": 1,
        "label_scope": "seed",
        "label_source": "selftest_independent_fixture",
        "manifest_sha256": "0" * 64,
        "languages": {
            language: {"findings": [], "clean_files": []}
            for language in gate_d.LANGUAGES
        },
    }
    gate_d.validate_labels(document)
    complete = {
        **document,
        "label_scope": "complete",
        "review": {
            "reviewer": "selftest",
            "reviewed_on": "2026-12-30",
            "independent": True,
            "protocol_version": 1,
            "parser_output_used_as_oracle": False,
        },
    }
    gate_d.validate_labels(complete)
    incomplete = {**complete}
    incomplete["review"] = {"independent": True}
    try:
        gate_d.validate_labels(incomplete)
    except RuntimeError:
        pass
    else:
        raise AssertionError("complete labels without review metadata must reject")
    actual = [
        {
            "kind": "WrongArity",
            "name": "f",
            "range": {"start": 10, "end": 20},
            "uncertain": False,
        }
    ]
    expected = {
        "kind": "WrongArity",
        "name": "f",
        "range": {"start": 10, "end": 20},
    }
    assert gate_d.match_finding(expected, actual) == 0
    assert gate_d.match_finding({**expected, "kind": "MissingReturn"}, actual) is None
    assert gate_d.match_finding({**expected, "name": "g"}, actual) is None


def test_gate_e_timing_summary_percentiles() -> None:
    samples = [1000, 2000, 3000, 4000, 5000]
    summary = gate_e.summarize_ns(samples)
    assert summary["samples"] == 5
    assert summary["p50_us"] == 3.0
    assert summary["p95_us"] == 5.0
    items = [(5, 7, b"b"), (1, 2, b"a")]
    assert gate_e.identifier_digest(items) == gate_e.identifier_digest(
        list(reversed(items))
    )
    assert gate_e.identifier_digest(items) != gate_e.identifier_digest(
        [(1, 2, b"b"), (5, 7, b"a")]
    )

def main() -> int:
    test_crlf_offsets_preserve_bytes()
    test_gate_b_evaluation_matching_and_localization()
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_raw_file_materialization_keeps_crlf(pathlib.Path(directory))
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_gate_b_evaluate_uses_owner_and_intact_precision_denominator(
            pathlib.Path(directory)
        )
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_oracle_distinguishes_valid_and_invalid_rust(pathlib.Path(directory))
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_pinned_command_resolution_uses_matching_hash(pathlib.Path(directory))
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_pinned_file_resolution_rejects_changed_bytes(pathlib.Path(directory))
    test_independent_declaration_extractor_scopes()
    test_gate_c_l2_seed_matching_counts_recall_and_negative_overlap()
    test_gate_d_label_validation_and_finding_matching()
    test_gate_e_timing_summary_percentiles()
    print("qualification tooling self-tests: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
