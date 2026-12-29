#!/usr/bin/env python3
"""Evaluate exposed/local Gate C L2 seed labels and Gate D clean preflight.

Reads a probe receipt produced by `examples/gate_preflight_probe.rs` on an
explicitly supplied development/exposed manifest. Seed labels are unreviewed
Gate C seed cases and never yield a formal PASS; L3/L4 and formal Gate D
remain NOT_MEASURED.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from gate_b_evaluate import names_match, spans_match  # noqa: E402
from gate_c_labels import LANGUAGES, validate as validate_labels  # noqa: E402


def load_json(path: pathlib.Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def match_seed_cases(labels_entry: dict, actual: list[dict]) -> dict:
    cases = labels_entry.get("cases", [])
    positives = [case for case in cases if case.get("polarity") == "positive"]
    negatives = [case for case in cases if case.get("polarity") == "negative"]
    by_name: dict[str, list[int]] = {}
    for index, declaration in enumerate(actual):
        name = declaration.get("name")
        if name:
            by_name.setdefault(str(name), []).append(index)
            by_name.setdefault(str(name).split("::")[-1].split(".")[-1], []).append(index)

    consumed: set[int] = set()
    matched = 0
    for case in positives:
        expected_name = str(case["name"])
        expected_range = case["range"]
        candidates: list[tuple[tuple[int, int, int], int]] = []
        indices = set(by_name.get(expected_name, ()))
        indices.update(by_name.get(expected_name.split("::")[-1].split(".")[-1], ()))
        for index in indices:
            if index in consumed:
                continue
            declaration = actual[index]
            if not names_match(expected_name, str(declaration.get("name", ""))):
                continue
            actual_range = declaration["range"]
            if not spans_match(
                int(expected_range["start"]),
                int(expected_range["end"]),
                int(actual_range["start"]),
                int(actual_range["end"]),
            ):
                continue
            overlap = max(
                0,
                min(int(expected_range["end"]), int(actual_range["end"]))
                - max(int(expected_range["start"]), int(actual_range["start"])),
            )
            score = (
                1 if expected_name == declaration.get("name") else 0,
                1
                if (
                    int(expected_range["start"]) == int(actual_range["start"])
                    and int(expected_range["end"]) == int(actual_range["end"])
                )
                else 0,
                overlap,
            )
            candidates.append((score, index))
        if candidates:
            candidates.sort(reverse=True)
            consumed.add(candidates[0][1])
            matched += 1

    negative_overlaps = 0
    for case in negatives:
        negative_range = case["range"]
        n_start = int(negative_range["start"])
        n_end = int(negative_range["end"])
        for declaration in actual:
            name_range = declaration.get("name_range", {})
            a_start = int(name_range.get("start", -1))
            a_end = int(name_range.get("end", -1))
            if max(n_start, a_start) < min(n_end, a_end):
                negative_overlaps += 1
                break
            if a_start == n_start and a_end == n_end:
                negative_overlaps += 1
                break
    return {
        "positive_expected": len(positives),
        "positive_matched": matched,
        "positive_recall": (matched / len(positives)) if positives else None,
        "negative_expected": len(negatives),
        "negative_rejected": len(negatives) - negative_overlaps,
        "negative_false_name_overlaps": negative_overlaps,
        "negative_rejection_rate": (
            (len(negatives) - negative_overlaps) / len(negatives)
            if negatives
            else None
        ),
        "actual_declarations": len(actual),
        "seed_limitation": (
            "positive labels are truncated seed cases; precision cannot be "
            "derived from unmatched actual declarations"
        ),
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-dir", required=True, type=pathlib.Path)
    parser.add_argument("--labels", required=True, type=pathlib.Path)
    parser.add_argument("--probe", required=True, type=pathlib.Path)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args(argv)
    labels = load_json(args.labels)
    validate_labels(labels)
    probe = load_json(args.probe)
    valid_manifest = args.manifest_dir / "valid-manifest.json"
    manifest_sha = sha256_file(valid_manifest)
    if labels.get("valid_manifest_sha256") != manifest_sha:
        raise RuntimeError("seed labels do not match supplied manifest hash")
    probe_manifest = pathlib.Path(str(probe.get("manifest", "")))
    if probe_manifest.resolve() != valid_manifest.resolve():
        raise RuntimeError("probe receipt manifest does not match supplied manifest")

    report: dict[str, dict] = {}
    for language in LANGUAGES:
        probe_language = probe["languages"].get(language)
        if probe_language is None:
            raise RuntimeError(f"probe receipt missing language {language}")
        actual_by_file = {
            entry["path"]: entry.get("declarations", [])
            for entry in probe_language.get("files", [])
        }
        labels_entry = labels["languages"][language]
        positives = [
            case
            for case in labels_entry["cases"]
            if case.get("polarity") == "positive"
        ]
        grouped: dict[str, list[dict]] = {}
        for case in positives:
            grouped.setdefault(case["file"], []).append(case)
        # Evaluate per file with all seed cases in that file so 1-1 matching
        # stays local; negatives are sampled independently per file too.
        file_results = []
        totals = {
            "positive_expected": 0,
            "positive_matched": 0,
            "negative_expected": 0,
            "negative_rejected": 0,
            "negative_false_name_overlaps": 0,
            "actual_declarations": 0,
        }
        files = set(actual_by_file)
        files.update(
            case["file"] for case in labels_entry["cases"]
        )
        for file in sorted(files):
            relevant = {
                "cases": [
                    case
                    for case in labels_entry["cases"]
                    if case["file"] == file
                ]
            }
            result = match_seed_cases(relevant, actual_by_file.get(file, []))
            file_results.append({"file": file, **result})
            for key in totals:
                totals[key] += result[key]
        positives_total = totals["positive_expected"]
        negatives_total = totals["negative_expected"]
        report[language] = {
            "gate_c_l2_seed": {
                "positive_expected": positives_total,
                "positive_matched": totals["positive_matched"],
                "positive_recall": (
                    totals["positive_matched"] / positives_total
                    if positives_total
                    else None
                ),
                "negative_expected": negatives_total,
                "negative_rejected": totals["negative_rejected"],
                "negative_false_name_overlaps": totals[
                    "negative_false_name_overlaps"
                ],
                "negative_rejection_rate": (
                    totals["negative_rejected"] / negatives_total
                    if negatives_total
                    else None
                ),
                "actual_declarations_in_probe": totals["actual_declarations"],
                "formal_status": "NOT_MEASURED",
                "label_review_status": "UNREVIEWED_SEED",
            },
            "gate_c_tiers": {
                "L2": "SEED_PREFLIGHT_ONLY",
                "L3": "NOT_MEASURED",
                "L4": "NOT_MEASURED",
            },
            "gate_d_clean_preflight": probe_language.get("summary", {}).get(
                "checks", {}
            ),
            "parse_preflight": probe_language.get("summary", {}).get(
                "parse_us", {}
            ),
            "files_evaluated": len(file_results),
        }

    output = {
        "schema_version": 1,
        "tool": "gate_c_evaluate.py",
        "formal_status": "NOT_MEASURED",
        "manifest_sha256": manifest_sha,
        "labels_sha256": sha256_file(args.labels),
        "probe_sha256": sha256_file(args.probe),
        "note": (
            "Exposed/development preflight only; Gate C L2 uses unreviewed "
            "Tree-sitter seed labels with truncated positives, L3/L4 and "
            "formal Gate D labels remain NOT_MEASURED."
        ),
        "languages": report,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({
        "out": str(args.out),
        "sha256": sha256_file(args.out),
        "formal_status": output["formal_status"],
    }, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
