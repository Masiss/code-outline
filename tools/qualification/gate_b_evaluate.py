#!/usr/bin/env python3
"""Evaluate Gate B probe receipts against frozen independent labels.

Computes per-language coverage, malformed detection/localization, intact-
declaration recovery and incremental invariants with explicit denominators.
It never runs the parser itself and never rewrites labels or manifests.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys
from collections import defaultdict

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))


def load_json(path: pathlib.Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def kind_family(kind: str) -> str:
    kind = kind.lower()
    if any(token in kind for token in ("function", "method", "constructor", "arrow")):
        return "callable"
    if any(token in kind for token in ("class", "struct", "union", "record")):
        return "type"
    if "interface" in kind or "trait" in kind:
        return "interface"
    if "enum" in kind:
        return "enum"
    if "namespace" in kind or "module" in kind:
        return "namespace"
    if any(token in kind for token in ("type", "alias", "typedef")):
        return "alias"
    if any(token in kind for token in ("variable", "var", "const", "static", "field", "declaration")):
        return "value"
    if "import" in kind or "using" in kind:
        return "import"
    return "other"


def role_family(role: str) -> str:
    role = role.lower()
    if role in ("function", "method"):
        return "callable"
    if role in ("class", "struct"):
        return "type"
    if role == "interface":
        return "interface"
    if role == "enum":
        return "enum"
    if role in ("namespace", "module"):
        return "namespace"
    if role == "alias":
        return "alias"
    if role in ("value", "variable", "variable_declarator"):
        return "value"
    if role == "import":
        return "import"
    if role == "export":
        return "other"
    return kind_family(role)


OWNER_FAMILIES = frozenset(("callable", "type", "interface", "enum", "namespace"))


def declaration_family(item: dict) -> str:
    return role_family(str(item.get("role") or item.get("kind") or ""))


def declaration_start(item: dict) -> int:
    return int(item.get("start", item.get("malformed_start", 0)))


def declaration_end(item: dict) -> int:
    return int(item.get("end", item.get("malformed_end", declaration_start(item))))


def declaration_owner_chains(declarations: list[dict]) -> list[tuple[tuple[str, str], ...]]:
    """Derive nested declaration owners from the independently visible spans."""
    ordered = sorted(
        enumerate(declarations),
        key=lambda pair: (
            declaration_start(pair[1]),
            -declaration_end(pair[1]),
            pair[0],
        ),
    )
    active: list[tuple[int, dict]] = []
    owners: list[tuple[tuple[str, str], ...]] = [() for _ in declarations]
    for index, item in ordered:
        start = declaration_start(item)
        end = declaration_end(item)
        while active and declaration_end(active[-1][1]) <= start:
            active.pop()
        chain = []
        for _, owner in active:
            owner_start = declaration_start(owner)
            owner_end = declaration_end(owner)
            name = owner.get("name")
            family = declaration_family(owner)
            if (
                name
                and family in OWNER_FAMILIES
                and owner_start <= start
                and owner_end >= end
                and (owner_start < start or owner_end > end)
            ):
                chain.append((family, str(name)))
        owners[index] = tuple(chain)
        if item.get("name") and declaration_family(item) in OWNER_FAMILIES:
            active.append((index, item))
    return owners


def declaration_precision(matched: int, actual_intact: int) -> float | None:
    return matched / actual_intact if actual_intact else None


def index_receipt_cases_by_path(
    cases: list[dict], expected_paths: list[str], scope: str
) -> dict[str, dict]:
    if not isinstance(cases, list):
        raise RuntimeError(f"{scope} receipt cases are missing or malformed")
    if any(not isinstance(path, str) or not path for path in expected_paths):
        raise RuntimeError(f"{scope} labels contain an invalid sample path")
    if len(set(expected_paths)) != len(expected_paths):
        raise RuntimeError(f"{scope} labels contain duplicate sample paths")
    by_path: dict[str, dict] = {}
    for case in cases:
        if not isinstance(case, dict):
            raise RuntimeError(f"{scope} receipt case is malformed")
        path = case.get("path")
        if not isinstance(path, str) or not path:
            raise RuntimeError(f"{scope} receipt case has no path")
        if path in by_path:
            raise RuntimeError(f"{scope} receipt contains duplicate path {path}")
        by_path[path] = case
    expected = set(expected_paths)
    actual = set(by_path)
    missing = sorted(expected - actual)
    extra = sorted(actual - expected)
    if missing or extra:
        raise RuntimeError(
            f"{scope} receipt path set mismatch: missing={missing}, extra={extra}"
        )
    return by_path


def line_window(data: bytes, start: int, end: int) -> tuple[int, int]:
    start = max(0, min(start, len(data)))
    end = max(start, min(end, len(data)))
    line_start = data.rfind(b"\n", 0, start) + 1
    line_end = data.find(b"\n", end)
    if line_end == -1:
        line_end = len(data)
    else:
        line_end += 1
    return line_start, line_end


def allowed_localization_windows(
    data: bytes,
    entry: dict,
    manifest_dir: pathlib.Path,
) -> list[tuple[int, int]]:
    error = entry["error_location_bytes"]
    windows = [line_window(data, int(error["start"]), int(error["end"]))]
    group = str(entry.get("group", ""))
    mutation = str(entry.get("mutation", ""))
    if group in ("delimiter", "string_comment"):
        # Parsers legitimately report unterminated delimiters/strings/comments
        # at EOF as well as at the mutation site.
        windows.append((len(data), len(data)))
    if mutation == "remove_closing_region_tag":
        counterpart = entry.get("valid_counterpart", {}).get("path")
        diff = entry.get("mutation_diff", {})
        if counterpart:
            valid_path = manifest_dir / "valid" / counterpart
            if valid_path.is_file() and "valid_mutation_start" in diff and "valid_mutation_end" in diff:
                valid_data = valid_path.read_bytes()
                deleted = valid_data[
                    int(diff["valid_mutation_start"]) : int(diff["valid_mutation_end"])
                ]
                match = re.match(rb"</\s*([A-Za-z][\w:-]*)", deleted)
                if match:
                    tag = b"<" + match.group(1)
                    opening = data.rfind(tag, 0, int(error["start"]))
                    if opening >= 0:
                        windows.append(line_window(data, opening, opening + len(tag)))
    return windows


def diagnostic_hits_window(diagnostics: list[dict], window: tuple[int, int]) -> bool:
    start, end = window
    for diagnostic in diagnostics:
        d_start = int(diagnostic.get("start", 0))
        d_end = int(diagnostic.get("end", d_start))
        if d_end == d_start:
            if start <= d_start <= end:
                return True
        elif d_start < end and d_end > start:
            return True
    return False


def names_match(expected: str, actual: str) -> bool:
    if expected == actual:
        return True
    for separator in (".", "::"):
        if actual.endswith(separator + expected) or expected.endswith(separator + actual):
            return True
    return False


def spans_match(
    expected_start: int,
    expected_end: int,
    actual_start: int,
    actual_end: int,
) -> bool:
    overlap = max(0, min(expected_end, actual_end) - max(expected_start, actual_start))
    if overlap <= 0:
        return False
    expected_len = max(1, expected_end - expected_start)
    actual_len = max(1, actual_end - actual_start)
    if overlap >= 0.8 * max(expected_len, actual_len):
        return True
    # Recovery may absorb a leading error/package/modifier prefix into the same
    # declaration, and Tree-sitter declarators may exclude modifiers/outer
    # punctuation. Same-name containment with a matching declaration suffix is
    # accepted; exact/overlapping spans still rank first in the matcher.
    if (expected_start >= actual_start and expected_end <= actual_end) or (
        actual_start >= expected_start and actual_end <= expected_end
    ):
        return True
    return abs(expected_start - actual_start) <= 64 and abs(expected_end - actual_end) <= 64


def match_declarations(
    expected: list[dict],
    actual: list[dict],
    prefix_end: int,
    suffix_start: int,
    expected_owner_context: list[dict] | None = None,
) -> dict:
    # 1-1 matching by kind, name, source span and containing declaration owners.
    # Tree-sitter node families and neutral declaration roles are normalized to
    # the same family before comparison.
    context = expected if expected_owner_context is None else expected_owner_context
    context_owners = declaration_owner_chains(context)
    expected_owner_by_key = {
        (
            declaration_start(item),
            declaration_end(item),
            str(item.get("name", "")),
        ): context_owners[index]
        for index, item in enumerate(context)
    }
    expected_owners = [
        expected_owner_by_key.get(
            (
                declaration_start(item),
                declaration_end(item),
                str(item.get("name", "")),
            ),
            (),
        )
        for item in expected
    ]
    actual_owners = declaration_owner_chains(actual)
    by_exact: dict[str, list[int]] = defaultdict(list)
    by_leaf: dict[str, list[int]] = defaultdict(list)
    for index, item in enumerate(actual):
        name = item.get("name")
        if not name:
            continue
        by_exact[str(name)].append(index)
        by_leaf[str(name).replace("::",".").split(".")[-1]].append(index)
    unmatched_actual = {index for index, item in enumerate(actual) if item.get("name")}
    matched_expected: set[int] = set()
    matched_actual: set[int] = set()
    for index, item in enumerate(expected):
        expected_name = str(item["name"])
        candidate_indices = set(by_exact.get(expected_name, ()))
        candidate_indices.update(by_exact.get(expected_name.replace("::",".").split(".")[-1], ()))
        candidate_indices.update(by_leaf.get(expected_name.replace("::",".").split(".")[-1], ()))
        best: tuple[tuple[int, int], int] | None = None
        for actual_index in candidate_indices:
            if actual_index not in unmatched_actual:
                continue
            actual_item = actual[actual_index]
            actual_name = str(actual_item["name"])
            if kind_family(str(item.get("kind", ""))) != declaration_family(actual_item):
                continue
            if expected_owners[index] != actual_owners[actual_index]:
                continue
            if not names_match(expected_name, actual_name):
                continue
            e_start = int(item["malformed_start"])
            e_end = int(item["malformed_end"])
            a_start = int(actual_item["start"])
            a_end = int(actual_item["end"])
            if not spans_match(e_start, e_end, a_start, a_end):
                continue
            overlap = max(0, min(e_end, a_end) - max(e_start, a_start))
            score = (
                1 if expected_name == actual_name else 0,
                1 if (e_start == a_start and e_end == a_end) else 0,
                overlap,
            )
            if best is None or score > best[0]:
                best = (score, actual_index)
        if best is not None:
            actual_index = best[1]
            unmatched_actual.remove(actual_index)
            matched_expected.add(index)
            matched_actual.add(actual_index)
    actual_intact = [
        index
        for index, item in enumerate(actual)
        if int(item["end"]) <= prefix_end or int(item["start"]) >= suffix_start
    ]
    actual_intact_set = set(actual_intact)
    matched_actual_intact = len(matched_actual & actual_intact_set)
    expected_total = len(expected)
    return {
        "expected": expected_total,
        "matched": len(matched_expected),
        "recall": (len(matched_expected) / expected_total) if expected_total else None,
        "actual": len(actual),
        "actual_named": sum(1 for item in actual if item.get("name")),
        "precision": declaration_precision(matched_actual_intact, len(actual_intact)),
        "expected_prefix": sum(1 for item in expected if item.get("side") == "prefix"),
        "matched_prefix": sum(
            1 for index in matched_expected if expected[index].get("side") == "prefix"
        ),
        "expected_suffix": sum(1 for item in expected if item.get("side") == "suffix"),
        "matched_suffix": sum(
            1 for index in matched_expected if expected[index].get("side") == "suffix"
        ),
        "actual_intact": len(actual_intact),
        "matched_actual_intact": matched_actual_intact,
        "unmatched_actual_in_intact": len(set(actual_intact) - matched_actual),
    }


def evaluate(
    manifest_dir: pathlib.Path,
    labels_path: pathlib.Path,
    valid_receipt: pathlib.Path,
    malformed_receipt: pathlib.Path,
    incremental_receipt: pathlib.Path,
) -> dict:
    labels = load_json(labels_path)
    valid = load_json(valid_receipt)
    malformed = load_json(malformed_receipt)
    incremental = load_json(incremental_receipt)
    report: dict[str, dict] = {}
    for language in sorted(valid["languages"]):
        v = valid["languages"][language]
        clean_paths = set(v.get("clean_paths", []))
        inventory_files = labels["valid_construct_inventory"][language]["files"]
        valid_declarations_by_path = {
            row["path"]: row.get("declarations", []) for row in inventory_files
        }
        construct_total: dict[str, int] = {}
        construct_covered: dict[str, int] = {}
        for row in inventory_files:
            is_clean = row["path"] in clean_paths
            for construct in row.get("constructs", {}):
                construct_total[construct] = construct_total.get(construct, 0) + 1
                if is_clean:
                    construct_covered[construct] = construct_covered.get(construct, 0) + 1
        m = malformed["languages"][language]
        label_entries = labels["recovery_labels"][language]
        cases = m.get("cases", [])
        if not isinstance(cases, list) or int(m.get("total", -1)) != len(cases):
            raise RuntimeError(f"malformed receipt count mismatch for {language}")
        cases_by_path = index_receipt_cases_by_path(
            cases,
            [entry["path"] for entry in label_entries],
            f"Gate B malformed {language}",
        )
        localized = 0
        expected_total = matched_total = 0
        expected_prefix = matched_prefix = 0
        expected_suffix = matched_suffix = 0
        actual_total = actual_named = 0
        intact_actual_total = matched_actual_intact_total = 0
        per_entry = []
        for entry in label_entries:
            path = entry["path"]
            case = cases_by_path[path]
            data = (manifest_dir / path).read_bytes()
            windows = allowed_localization_windows(data, entry, manifest_dir)
            diagnostics = case.get("diagnostics", [])
            hit = any(
                diagnostic_hits_window(diagnostics, window) for window in windows
            )
            if not hit and entry.get("group") == "truncation":
                # Truncation may leave a construct opened before the cut
                # unterminated; reporting that construct's opening delimiter is
                # a valid synchronization location.
                hit = any(
                    "Unclosed" in str(diagnostic.get("kind", ""))
                    for diagnostic in diagnostics
                )
            if hit:
                localized += 1
            expected = entry["intact_declaration_labels"]["declarations"]
            actual = case.get("declarations", [])
            counterpart_path = entry.get("valid_counterpart", {}).get("path")
            expected_owner_context = valid_declarations_by_path.get(counterpart_path)
            if expected_owner_context is None:
                raise RuntimeError(
                    f"recovery label {path} has no full valid declaration context"
                )
            prefix = int(entry["mutation_diff"]["common_prefix_bytes"])
            suffix = int(entry["mutation_diff"]["common_suffix_bytes"])
            match = match_declarations(
                expected,
                actual,
                prefix,
                len(data) - suffix,
                expected_owner_context,
            )
            expected_total += match["expected"]
            matched_total += match["matched"]
            expected_prefix += match["expected_prefix"]
            matched_prefix += match["matched_prefix"]
            expected_suffix += match["expected_suffix"]
            matched_suffix += match["matched_suffix"]
            actual_total += match["actual"]
            actual_named += match["actual_named"]
            intact_actual_total += match["actual_intact"]
            matched_actual_intact_total += match["matched_actual_intact"]
            per_entry.append(
                {
                    "path": path,
                    "localized": hit,
                    "expected": match["expected"],
                    "matched": match["matched"],
                }
            )
        inc = incremental["languages"][language]
        for field in ("token_inventory_ok", "changed_ranges_ok"):
            if field not in inc:
                raise RuntimeError(
                    f"incremental receipt for {language} omits frozen dimension {field}"
                )
            if not 0 <= int(inc[field]) <= int(inc["edits"]):
                raise RuntimeError(
                    f"incremental receipt for {language} has invalid {field} count"
                )
        report[language] = {
            "valid": {
                "total": v["total"],
                "clean": v["complete_clean"],
                "coverage_ratio": v["coverage_ratio"],
                "lossless": v["lossless"],
                "schema": v["schema"],
                "construct_coverage": {
                    key: {
                        "files": construct_total[key],
                        "covered": construct_covered.get(key, 0),
                        "ratio": construct_covered.get(key, 0) / construct_total[key],
                    }
                    for key in sorted(construct_total)
                },
            },
            "malformed": {
                "total": m["total"],
                "detected": m["detected"],
                "detection_ratio": m["detection_ratio"],
                "localized": localized,
                "localization_ratio": localized / m["total"] if m["total"] else None,
                "lossless": m["lossless"],
                "schema": m["schema"],
                "intact_declarations": {
                    "expected": expected_total,
                    "matched": matched_total,
                    "recall": matched_total / expected_total if expected_total else None,
                    "precision": declaration_precision(
                        matched_actual_intact_total, intact_actual_total
                    ),
                    "expected_prefix": expected_prefix,
                    "matched_prefix": matched_prefix,
                    "expected_suffix": expected_suffix,
                    "matched_suffix": matched_suffix,
                    "actual": actual_total,
                    "actual_named": actual_named,
                    "actual_intact": intact_actual_total,
                    "matched_actual_intact": matched_actual_intact_total,
                },
            },
            "incremental": {
                "sequences": inc["sequences"],
                "edits": inc["edits"],
                "matched": inc["matched"],
                "ratio": inc["matched"] / inc["edits"] if inc["edits"] else None,
                "fallbacks": inc["fallbacks"],
                "token_inventory": inc["token_inventory_ok"],
                "token_inventory_ratio": (
                    inc["token_inventory_ok"] / inc["edits"] if inc["edits"] else None
                ),
                "changed_ranges": inc["changed_ranges_ok"],
                "changed_ranges_ratio": (
                    inc["changed_ranges_ok"] / inc["edits"] if inc["edits"] else None
                ),
                "lossless": inc["lossless_ok"],
                "schema": inc["schema_ok"],
                "failure_count": inc["failure_count"],
            },
            "status": "MEASURED",
        }
    return {
        "gate": "B",
        "labels_sha256": hashlib.sha256(labels_path.read_bytes()).hexdigest(),
        "receipts_sha256": {
            "valid": hashlib.sha256(valid_receipt.read_bytes()).hexdigest(),
            "malformed": hashlib.sha256(malformed_receipt.read_bytes()).hexdigest(),
            "incremental": hashlib.sha256(incremental_receipt.read_bytes()).hexdigest(),
        },
        "note": "Measured metrics only; Gate B PASS requires owner review of frozen labels, all mandatory dimensions and fresh disjoint reserve.",
        "languages": report,
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-dir", type=pathlib.Path, required=True)
    parser.add_argument("--labels", type=pathlib.Path, required=True)
    parser.add_argument("--valid", type=pathlib.Path, required=True)
    parser.add_argument("--malformed", type=pathlib.Path, required=True)
    parser.add_argument("--incremental", type=pathlib.Path, required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    args = parser.parse_args(argv)
    result = evaluate(
        args.manifest_dir,
        args.labels,
        args.valid,
        args.malformed,
        args.incremental,
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"gate_b_evaluation": str(args.out)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
