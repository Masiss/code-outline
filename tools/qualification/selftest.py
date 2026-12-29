#!/usr/bin/env python3
"""Deterministic self-tests for qualification tooling reliability.

These tests protect byte/character offset invariants (including CRLF and UTF-8),
independent label diffing, and basic oracle separation before a reserve split or
formal run consumes tooling output. They intentionally use tiny temporary files
and never read parser-under-test output.
"""
from __future__ import annotations

import pathlib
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
    data = b"int a;\r\nint @;\r\nint b;\r\n"
    window = evaluate.line_window(data, 15, 16)
    assert window == (9, len(data))
    assert evaluate.diagnostic_hits_window([{"start": 15, "end": 16}], window)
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
    result = oracles.check("rust", [str(good), str(bad)])
    assert result[str(good)]["status"] == "valid", result[str(good)]
    assert result[str(bad)]["status"] == "invalid", result[str(bad)]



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
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_raw_file_materialization_keeps_crlf(pathlib.Path(directory))
    with tempfile.TemporaryDirectory(prefix="qualification-selftest-") as directory:
        test_oracle_distinguishes_valid_and_invalid_rust(pathlib.Path(directory))
    test_independent_declaration_extractor_scopes()
    test_gate_c_l2_seed_matching_counts_recall_and_negative_overlap()
    test_gate_d_label_validation_and_finding_matching()
    test_gate_e_timing_summary_percentiles()
    print("qualification tooling self-tests: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
