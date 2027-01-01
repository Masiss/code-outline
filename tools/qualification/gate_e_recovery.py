#!/usr/bin/env python3
"""Gate E exposed/development recovery localization/reachability preflight.

Compares Core's malformed receipt against pinned Tree-sitter error ranges and
declaration extraction using the frozen Gate B recovery labels and the same
localization-window + declaration-matching rules. Always reports
formal_status NOT_MEASURED; this is independent-of-Core-baseline preflight
tooling, not a formal reserve qualification verdict.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from gate_b_evaluate import (  # noqa: E402
    allowed_localization_windows,
    diagnostic_hits_window,
    index_receipt_cases_by_path,
    match_declarations,
)
from gate_e_compare import TreeSitterBench  # noqa: E402


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_sitter_error_ranges(
    bench: TreeSitterBench, language: str, data: bytes
) -> list[dict]:
    parser = bench.parser(language)
    tree = bench.parse(parser, data)
    lib = bench.lib
    lib.ts_node_is_missing.argtypes = [bench.extractor.lib.ts_node_type.argtypes[0]]
    lib.ts_node_is_missing.restype = __import__("ctypes").c_bool
    ranges: list[dict] = []

    def walk(node) -> None:
        if not lib.ts_node_has_error(node):
            return
        node_type = lib.ts_node_type(node)
        name = node_type.decode("utf-8", "replace") if node_type else ""
        start = int(lib.ts_node_start_byte(node))
        end = int(lib.ts_node_end_byte(node))
        if name == "ERROR" or bool(lib.ts_node_is_missing(node)):
            ranges.append({"kind": "Missing" if name != "ERROR" else "Error", "start": start, "end": end})
            if name == "ERROR":
                # Still descend: missing tokens often live inside ERROR nodes,
                # but the ERROR range itself is already a valid diagnostic.
                pass
        count = lib.ts_node_child_count(node)
        for index in range(count):
            child = lib.ts_node_child(node, index)
            if not lib.ts_node_is_null(child):
                walk(child)

    try:
        walk(lib.ts_tree_root_node(tree))
    finally:
        lib.ts_tree_delete(tree)
        lib.ts_parser_delete(parser)
    ranges.sort(key=lambda item: (int(item["start"]), int(item["end"]), item["kind"]))
    return ranges


def localization_hit(
    data: bytes,
    entry: dict,
    manifest_dir: pathlib.Path,
    diagnostics: list[dict],
) -> bool:
    windows = allowed_localization_windows(data, entry, manifest_dir)
    if any(diagnostic_hits_window(diagnostics, window) for window in windows):
        return True
    if entry.get("group") == "truncation":
        return any("Unclosed" in str(item.get("kind", "")) for item in diagnostics)
    return False


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-dir", required=True, type=pathlib.Path)
    parser.add_argument("--labels", required=True, type=pathlib.Path)
    parser.add_argument("--malformed-core-probe", required=True, type=pathlib.Path)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args(argv)

    labels = json.loads(args.labels.read_text(encoding="utf-8"))
    malformed_manifest_path = args.manifest_dir / "malformed-manifest.json"
    malformed_manifest_sha = sha256_file(malformed_manifest_path)
    labels_manifest_sha = labels.get("manifest_sha256", {}).get("malformed")
    labels_manifest_hash_match = labels_manifest_sha == malformed_manifest_sha
    core = json.loads(args.malformed_core_probe.read_text(encoding="utf-8"))
    if core.get("mode") != "malformed":
        raise RuntimeError("unexpected malformed Core probe mode")
    extractor_bench = TreeSitterBench()
    report_languages: dict[str, dict] = {}
    for language in sorted(labels["recovery_labels"]):
        valid_declarations_by_path = {
            item["path"]: item.get("declarations", [])
            for item in labels["valid_construct_inventory"][language]["files"]
        }
        core_cases = index_receipt_cases_by_path(
            core["languages"].get(language, {}).get("cases", []),
            [entry["path"] for entry in labels["recovery_labels"][language]],
            f"Gate E Core malformed {language}",
        )
        counts = {
            "files": 0,
            "core_localized": 0,
            "tree_sitter_localized": 0,
            "core_expected_intact": 0,
            "core_matched_intact": 0,
            "core_actual_intact": 0,
            "core_matched_actual": 0,
            "tree_sitter_expected_intact": 0,
            "tree_sitter_matched_intact": 0,
            "tree_sitter_actual_intact": 0,
            "tree_sitter_matched_actual": 0,
        }
        for entry in labels["recovery_labels"][language]:
            path = entry["path"]
            case = core_cases.get(path)
            if case is None:
                raise RuntimeError(f"Core malformed receipt missing {path}")
            data = (args.manifest_dir / path).read_bytes()
            if hashlib.sha256(data).hexdigest() != entry.get("sha256"):
                raise RuntimeError(f"malformed label file hash mismatch: {path}")
            counts["files"] += 1
            core_diagnostics = case.get("diagnostics", [])
            if localization_hit(data, entry, args.manifest_dir, core_diagnostics):
                counts["core_localized"] += 1
            ts_diagnostics = tree_sitter_error_ranges(extractor_bench, language, data)
            if localization_hit(data, entry, args.manifest_dir, ts_diagnostics):
                counts["tree_sitter_localized"] += 1
            expected = entry["intact_declaration_labels"]["declarations"]
            counterpart_path = entry.get("valid_counterpart", {}).get("path")
            expected_owner_context = valid_declarations_by_path.get(counterpart_path)
            if expected_owner_context is None:
                raise RuntimeError(
                    f"recovery label {path} has no full valid declaration context"
                )
            prefix = int(entry["mutation_diff"]["common_prefix_bytes"])
            suffix = int(entry["mutation_diff"]["common_suffix_bytes"])
            core_match = match_declarations(
                expected,
                case.get("declarations", []),
                prefix,
                len(data) - suffix,
                expected_owner_context,
            )
            ts_actual = extractor_bench.extractor.extract_declarations(language, data)
            ts_match = match_declarations(
                expected,
                ts_actual,
                prefix,
                len(data) - suffix,
                expected_owner_context,
            )
            counts["core_expected_intact"] += core_match["expected"]
            counts["core_matched_intact"] += core_match["matched"]
            counts["core_actual_intact"] += core_match["actual_intact"]
            counts["core_matched_actual"] += core_match["matched_actual_intact"]
            counts["tree_sitter_expected_intact"] += ts_match["expected"]
            counts["tree_sitter_matched_intact"] += ts_match["matched"]
            counts["tree_sitter_actual_intact"] += ts_match["actual_intact"]
            counts["tree_sitter_matched_actual"] += ts_match[
                "matched_actual_intact"
            ]
        total = counts["files"]
        core_expected = counts["core_expected_intact"]
        ts_expected = counts["tree_sitter_expected_intact"]
        report_languages[language] = {
            **counts,
            "core_localization_ratio": counts["core_localized"] / total if total else None,
            "tree_sitter_localization_ratio": (
                counts["tree_sitter_localized"] / total if total else None
            ),
            "core_intact_recall": (
                counts["core_matched_intact"] / core_expected if core_expected else None
            ),
            "tree_sitter_intact_recall": (
                counts["tree_sitter_matched_intact"] / ts_expected if ts_expected else None
            ),
            "core_intact_precision": (
                counts["core_matched_actual"] / counts["core_actual_intact"]
                if counts["core_actual_intact"]
                else None
            ),
            "tree_sitter_intact_precision": (
                counts["tree_sitter_matched_actual"] / counts["tree_sitter_actual_intact"]
                if counts["tree_sitter_actual_intact"]
                else None
            ),
        }
    output = {
        "schema_version": 1,
        "tool": "gate_e_recovery.py",
        "formal_status": "NOT_MEASURED",
        "malformed_manifest_sha256": malformed_manifest_sha,
        "labels_manifest_sha256": labels_manifest_sha,
        "labels_manifest_hash_match": labels_manifest_hash_match,
        "labels_sha256": sha256_file(args.labels),
        "malformed_core_probe_sha256": sha256_file(args.malformed_core_probe),
        "note": (
            "Exposed/development Gate E recovery preflight only using frozen "
            "Gate B exposed labels and pinned Tree-sitter error ranges/declaration "
            "extraction; localization and intact-declaration recall/precision only. "
            "Unsupported/error-node reachability beyond intact declarations and "
            "formal reserve qualification remain open."
        ),
        "languages": report_languages,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({
        "out": str(args.out),
        "sha256": sha256_file(args.out),
        "formal_status": "NOT_MEASURED",
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
