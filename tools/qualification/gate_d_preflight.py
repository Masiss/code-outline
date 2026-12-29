#!/usr/bin/env python3
"""Gate D exposed/development preflight for check findings and ON/OFF cost.

Consumes a `examples/gate_preflight_probe.rs` receipt and reports per-language
observed certain/uncertain findings plus check-ON versus check-OFF timing from
the same probe. Optional frozen labels are validated against the manifest hash
and probed for seed recall/false-alert sensitivity; parser-observed candidates
are never labeled independent evidence. Formal Gate D precision/recall remain
NOT_MEASURED until complete independently reviewed labels exist.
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

LANGUAGES = (
    "c", "cpp", "java", "csharp", "go", "rust",
    "javascript", "typescript", "python", "vue", "svelte",
)


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_json(path: pathlib.Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def validate_labels(doc: dict) -> None:
    if doc.get("schema_version") != 1:
        raise RuntimeError("unsupported Gate D preflight label schema version")
    if doc.get("label_scope") not in ("seed", "complete"):
        raise RuntimeError("label_scope must be 'seed' or 'complete'")
    if not isinstance(doc.get("manifest_sha256"), str) or len(doc["manifest_sha256"]) != 64:
        raise RuntimeError("missing/invalid label manifest_sha256")
    if not isinstance(doc.get("label_source"), str) or not doc["label_source"]:
        raise RuntimeError("missing label_source")
    if doc["label_scope"] == "complete":
        review = doc.get("review")
        if not isinstance(review, dict):
            raise RuntimeError("complete labels require independent review metadata")
        if not isinstance(review.get("reviewer"), str) or not review["reviewer"]:
            raise RuntimeError("complete labels require review.reviewer")
        if not isinstance(review.get("reviewed_on"), str) or not review["reviewed_on"]:
            raise RuntimeError("complete labels require review.reviewed_on")
        if review.get("independent") is not True:
            raise RuntimeError("complete labels require review.independent = true")
        if review.get("protocol_version") != 1:
            raise RuntimeError("complete labels require review.protocol_version = 1")
        if review.get("parser_output_used_as_oracle") is not False:
            raise RuntimeError("complete labels require review.parser_output_used_as_oracle = false")
    languages = doc.get("languages")
    if not isinstance(languages, dict):
        raise RuntimeError("labels languages missing")
    for language in LANGUAGES:
        entry = languages.get(language)
        if not isinstance(entry, dict):
            raise RuntimeError(f"labels missing language {language}")
        ids: set[str] = set()
        for finding in entry.get("findings", []):
            for key in ("id", "file", "kind", "range"):
                if key not in finding:
                    raise RuntimeError(f"{language}: finding missing {key}")
            if finding["id"] in ids:
                raise RuntimeError(f"{language}: duplicate finding id {finding['id']}")
            ids.add(finding["id"])
            span = finding["range"]
            if int(span["start"]) > int(span["end"]):
                raise RuntimeError(f"{language}: reversed finding range")
            if finding.get("polarity", "positive") not in ("positive", "negative"):
                raise RuntimeError(f"{language}: unsupported finding polarity")
            if doc["label_scope"] == "complete":
                if finding.get("review_status") not in ("confirmed", "rejected", "uncertain"):
                    raise RuntimeError(f"{language}: complete label missing review_status")
                if finding.get("reviewer"):
                    raise RuntimeError(f"{language}: finding reviewer belongs in review metadata, not per-finding")
        for path in entry.get("clean_files", []):
            if not isinstance(path, str):
                raise RuntimeError(f"{language}: clean file path must be a string")


def summary_timing(summary: dict, key: str) -> tuple[float, float]:
    value = summary.get(key, {})
    return float(value.get("p50", 0.0)), float(value.get("p95", 0.0))


def match_finding(expected: dict, actual: list[dict]) -> int | None:
    expected_name = str(expected.get("name", ""))
    expected_span = expected["range"]
    for index, candidate in enumerate(actual):
        if not names_match(str(expected["kind"]), str(candidate.get("kind", ""))):
            continue
        if expected_name:
            if not names_match(expected_name, str(candidate.get("name", ""))):
                continue
        actual_span = candidate.get("range", {})
        if not spans_match(
            int(expected_span["start"]),
            int(expected_span["end"]),
            int(actual_span.get("start", -1)),
            int(actual_span.get("end", -1)),
        ):
            continue
        return index
    return None


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--probe", required=True, type=pathlib.Path)
    parser.add_argument("--labels", type=pathlib.Path, default=None)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    parser.add_argument("--candidates-out", type=pathlib.Path, default=None)
    args = parser.parse_args(argv)

    probe = load_json(args.probe)
    if probe.get("mode") not in (
        "gate_c_l2_gate_d_clean_preflight",
        "gate_d_clean_preflight",
    ):
        raise RuntimeError("unexpected probe mode")
    if probe.get("formal_status") != "NOT_MEASURED":
        raise RuntimeError("probe must not claim formal status")
    manifest_path = pathlib.Path(str(probe.get("manifest", "")))
    if not manifest_path.is_file():
        raise RuntimeError(f"probe manifest not found: {manifest_path}")
    manifest_sha = sha256_file(manifest_path)
    labels = load_json(args.labels) if args.labels is not None else None
    if labels is not None:
        validate_labels(labels)
        if labels["manifest_sha256"] != manifest_sha:
            raise RuntimeError("Gate D labels do not match supplied manifest hash")

    report_languages: dict[str, dict] = {}
    candidate_languages: dict[str, dict] = {}
    for language in LANGUAGES:
        entry = probe["languages"].get(language)
        if entry is None:
            raise RuntimeError(f"probe missing language {language}")
        files = entry.get("files", [])
        summary = entry.get("summary", {})
        checks = summary.get("checks", {})
        by_file: dict[str, list[dict]] = {}
        for file_entry in files:
            by_file[str(file_entry["path"])] = list(file_entry.get("findings", []))
        observed_certain = sum(
            1 for findings in by_file.values() for finding in findings if not finding.get("uncertain")
        )
        observed_uncertain = sum(
            1 for findings in by_file.values() for finding in findings if finding.get("uncertain")
        )
        observed_by_kind: dict[str, int] = {}
        for findings in by_file.values():
            for finding in findings:
                kind = str(finding.get("kind", ""))
                observed_by_kind[kind] = observed_by_kind.get(kind, 0) + 1
        parse_p50, parse_p95 = summary_timing(summary, "parse_us")
        snapshot_p50, snapshot_p95 = summary_timing(checks, "snapshot_us")
        check_only_p50, check_only_p95 = summary_timing(checks, "check_only_us")
        check_p50, check_p95 = summary_timing(checks, "check_us")
        check_off_p50 = parse_p50 + snapshot_p50
        check_on_p50 = parse_p50 + check_p50
        overhead_fraction = (
            check_only_p50 / check_off_p50 if check_off_p50 > 0 else None
        )
        on_over_off = check_on_p50 / check_off_p50 if check_off_p50 > 0 else None

        language_report: dict = {
            "files": len(files),
            "observed": {
                "certain_findings": observed_certain,
                "uncertain_findings": observed_uncertain,
                "files_with_findings": sum(1 for findings in by_file.values() if findings),
                "kinds": dict(sorted(observed_by_kind.items())),
                "check_errors": int(checks.get("errors", 0)),
                "coverage_uncertain_files": int(checks.get("coverage_uncertain_files", 0)),
            },
            "resource": {
                "parse_p50_us": parse_p50,
                "parse_p95_us": parse_p95,
                "check_off_snapshot_p50_us": snapshot_p50,
                "check_off_snapshot_p95_us": snapshot_p95,
                "check_only_p50_us": check_only_p50,
                "check_only_p95_us": check_only_p95,
                "check_on_snapshot_and_check_p50_us": check_p50,
                "check_on_total_p50_us": check_on_p50,
                "check_off_total_p50_us": check_off_p50,
                "check_only_over_check_off_p50": overhead_fraction,
                "check_on_over_check_off_p50": on_over_off,
            },
            "dimensions": {
                "confirmed_finding_precision": "NOT_MEASURED",
                "error_detection_recall": "NOT_MEASURED",
                "clean_edit_false_alert_rate": "NOT_MEASURED",
                "resource_on_off": "MEASURED_PREFLIGHT",
            },
        }
        if labels is not None:
            labels_entry = labels["languages"][language]
            expected_findings = labels_entry.get("findings", [])
            positives = [
                finding for finding in expected_findings
                if finding.get("polarity", "positive") == "positive"
            ]
            negatives = [
                finding for finding in expected_findings
                if finding.get("polarity") == "negative"
            ]
            consumed: dict[str, set[int]] = {}
            matched = 0
            for expected in positives:
                actual = by_file.get(str(expected["file"]), [])
                used = consumed.setdefault(str(expected["file"]), set())
                index = None
                for candidate_index, candidate in enumerate(actual):
                    if candidate.get("uncertain"):
                        continue
                    if candidate_index in used:
                        continue
                    if match_finding(expected, [candidate]) is not None:
                        index = candidate_index
                        break
                if index is not None:
                    used.add(index)
                    matched += 1
            clean_files = list(labels_entry.get("clean_files", []))
            clean_with_certain = sum(
                1
                for path in clean_files
                if any(not finding.get("uncertain") for finding in by_file.get(path, []))
            )
            negative_rejected = 0
            for expected in negatives:
                actual = by_file.get(str(expected["file"]), [])
                if match_finding(expected, actual) is None:
                    negative_rejected += 1
            language_report["labels"] = {
                "label_scope": labels["label_scope"],
                "positive_expected": len(positives),
                "positive_matched": matched,
                "seed_recall": matched / len(positives) if positives else None,
                "negative_expected": len(negatives),
                "negative_rejected": negative_rejected,
                "clean_files_expected": len(clean_files),
                "clean_files_with_certain_finding": clean_with_certain,
                "clean_file_false_alert_rate": (
                    clean_with_certain / len(clean_files) if clean_files else None
                ),
                "preflight_only": True,
            }
            language_report["dimensions"] = {
                "confirmed_finding_precision": (
                    "SEED_PREFLIGHT_ONLY" if labels["label_scope"] == "seed" else "LABELED_PREFLIGHT_ONLY"
                ),
                "error_detection_recall": (
                    "SEED_PREFLIGHT_ONLY" if labels["label_scope"] == "seed" else "LABELED_PREFLIGHT_ONLY"
                ),
                "clean_edit_false_alert_rate": (
                    "LABELED_PREFLIGHT_ONLY" if clean_files else "NOT_MEASURED"
                ),
                "resource_on_off": "MEASURED_PREFLIGHT",
            }
        report_languages[language] = language_report
        candidate_languages[language] = {
            "findings": [
                {
                    "id": f"{language}:finding:{file_path}:{index}",
                    "file": file_path,
                    "kind": finding.get("kind"),
                    "name": finding.get("name"),
                    "range": finding.get("range"),
                    "uncertain": bool(finding.get("uncertain")),
                    "candidate_status": "parser_observed_not_reviewed",
                }
                for file_path, findings in sorted(by_file.items())
                for index, finding in enumerate(findings)
            ]
        }

    output = {
        "schema_version": 1,
        "tool": "gate_d_preflight.py",
        "formal_status": "NOT_MEASURED",
        "manifest_sha256": manifest_sha,
        "probe_sha256": sha256_file(args.probe),
        "labels_sha256": sha256_file(args.labels) if args.labels is not None else None,
        "note": (
            "Exposed/development Gate D preflight only. ON/OFF resource timing "
            "comes from the same single-file probe; parser-observed candidates "
            "are not independent labels and no formal Gate D PASS is claimed."
        ),
        "languages": report_languages,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if args.candidates_out is not None:
        candidates = {
            "schema_version": 1,
            "formal_status": "NOT_MEASURED",
            "label_source": "parser_preflight_candidate_not_independent",
            "manifest_sha256": manifest_sha,
            "probe_sha256": sha256_file(args.probe),
            "note": "Candidates are parser-observed only and must be independently reviewed before use as Gate D labels.",
            "languages": candidate_languages,
        }
        args.candidates_out.parent.mkdir(parents=True, exist_ok=True)
        args.candidates_out.write_text(
            json.dumps(candidates, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
    print(json.dumps({
        "out": str(args.out),
        "sha256": sha256_file(args.out),
        "formal_status": "NOT_MEASURED",
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
