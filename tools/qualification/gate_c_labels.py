#!/usr/bin/env python3
"""Seed deterministic Gate C L2 declaration labels from independent Tree-sitter ASTs.

This is label/harness tooling only. It never runs or reads code-outline parser
output and never touches an independent reserve unless explicitly pointed at a
reserve manifest directory. Generated labels are unreviewed seed labels for
formal case acquisition; L3/L4 tiers and independent review remain owner
decisions, so no formal Gate C PASS can be derived from this file alone.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from gate_b_labels import CONTRACT, load_json, sha256_file, write_json  # noqa: E402
from tree_sitter_declarations import (  # noqa: E402
    TreeSitterDeclarations,
    declaration_extractor_pin,
)

SEED_PER_POLARITY = 150
MINIMUM_PER_POLARITY = 100
SCHEMA_VERSION = 1
LANGUAGES = (
    "c", "cpp", "java", "csharp", "go", "rust",
    "javascript", "typescript", "python", "vue", "svelte",
)


def in_any_range(start: int, end: int, ranges: list[tuple[int, int]]) -> bool:
    return any(range_start <= start and end <= range_end for range_start, range_end in ranges)


def seed_l2(manifest_dir: pathlib.Path, tslib_dir: pathlib.Path | None = None) -> dict:
    valid_doc = load_json(manifest_dir / "valid-manifest.json")
    contract_sha = sha256_file(CONTRACT)
    if valid_doc.get("contract_sha256") != contract_sha:
        raise RuntimeError("valid manifest contract hash mismatch")
    extractor = TreeSitterDeclarations(tslib_dir)
    languages: dict[str, dict] = {}
    for language in LANGUAGES:
        entries = valid_doc["languages"].get(language, {}).get("files", [])
        if not entries:
            raise RuntimeError(f"missing language in valid manifest: {language}")
        positives = []
        negatives = []
        for entry in sorted(entries, key=lambda item: item["path"]):
            path = manifest_dir / "valid" / entry["path"]
            data = path.read_bytes()
            if hashlib_sha256(data) != entry["sha256"]:
                raise RuntimeError(f"valid file hash mismatch: {path}")
            declarations = extractor.extract_declarations(language, data)
            declaration_names = [
                (item["name_start"], item["name_end"]) for item in declarations
            ]
            for declaration in declarations:
                positives.append(
                    {
                        "language": language,
                        "tier": "L2",
                        "polarity": "positive",
                        "role": "declaration",
                        "file": entry["path"],
                        "project": entry["project"],
                        "kind": declaration["kind"],
                        "name": declaration["name"],
                        "range": {
                            "start": declaration["start"],
                            "end": declaration["end"],
                        },
                        "name_range": {
                            "start": declaration["name_start"],
                            "end": declaration["name_end"],
                        },
                    }
                )
            identifiers = extractor.extract_identifiers(language, data)
            for identifier in identifiers:
                if in_any_range(
                    identifier["start"], identifier["end"], declaration_names
                ):
                    continue
                negatives.append(
                    {
                        "language": language,
                        "tier": "L2",
                        "polarity": "negative",
                        "role": "identifier_occurrence_not_declaration_name",
                        "file": entry["path"],
                        "project": entry["project"],
                        "name": identifier["name"],
                        "range": {
                            "start": identifier["start"],
                            "end": identifier["end"],
                        },
                    }
                )
        positives.sort(key=lambda item: (item["file"], item["range"]["start"], item["name"], item["kind"]))
        negatives.sort(key=lambda item: (item["file"], item["range"]["start"], item["name"]))
        positives = positives[:SEED_PER_POLARITY]
        negatives = negatives[:SEED_PER_POLARITY]
        for index, item in enumerate(positives):
            item["id"] = f"{language}:L2:positive:{index:03d}"
            item["label_source"] = "independent_tree_sitter_declarations"
            item["review_status"] = "unreviewed_seed_not_formal"
        for index, item in enumerate(negatives):
            item["id"] = f"{language}:L2:negative:{index:03d}"
            item["label_source"] = "independent_tree_sitter_identifiers"
            item["review_status"] = "unreviewed_seed_not_formal"
        languages[language] = {
            "positive_count": len(positives),
            "negative_count": len(negatives),
            "meets_seed_minimum": (
                len(positives) >= MINIMUM_PER_POLARITY
                and len(negatives) >= MINIMUM_PER_POLARITY
            ),
            "cases": positives + negatives,
        }
    return {
        "schema_version": SCHEMA_VERSION,
        "contract_sha256": contract_sha,
        "valid_manifest_sha256": sha256_file(manifest_dir / "valid-manifest.json"),
        "label_source": "independent pinned Tree-sitter declaration/identifier ASTs (no DS output)",
        "selection": {
            "seed_per_polarity": SEED_PER_POLARITY,
            "minimum_per_polarity": MINIMUM_PER_POLARITY,
        },
        "extractor_pin": declaration_extractor_pin(extractor),
        "tiers": {
            "L2": "SEEDED_UNREVIEWED_NOT_FORMAL",
            "L3": "NOT_MEASURED",
            "L4": "NOT_MEASURED",
        },
        "formal_status": "NOT_MEASURED",
        "languages": languages,
    }


def hashlib_sha256(data: bytes) -> str:
    import hashlib

    return hashlib.sha256(data).hexdigest()


def validate(doc: dict) -> None:
    if doc.get("schema_version") != SCHEMA_VERSION:
        raise RuntimeError("unsupported Gate C seed schema version")
    if doc.get("formal_status") != "NOT_MEASURED":
        raise RuntimeError("seed labels must never claim formal status")
    for language in LANGUAGES:
        entry = doc["languages"].get(language)
        if not entry:
            raise RuntimeError(f"missing language {language}")
        cases = entry["cases"]
        if len(cases) != entry["positive_count"] + entry["negative_count"]:
            raise RuntimeError(f"{language}: count mismatch")
        ids = [case["id"] for case in cases]
        if len(set(ids)) != len(ids):
            raise RuntimeError(f"{language}: duplicate ids")
        for polarity in ("positive", "negative"):
            count = sum(1 for case in cases if case["polarity"] == polarity)
            expected = entry[f"{polarity}_count"]
            if count != expected:
                raise RuntimeError(f"{language}: {polarity} count mismatch")
        if entry["meets_seed_minimum"] != (
            entry["positive_count"] >= MINIMUM_PER_POLARITY
            and entry["negative_count"] >= MINIMUM_PER_POLARITY
        ):
            raise RuntimeError(f"{language}: minimum flag mismatch")
    if doc.get("tiers", {}).get("L3") != "NOT_MEASURED":
        raise RuntimeError("L3 must remain NOT_MEASURED")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("seed-l2", "validate"))
    parser.add_argument("path", type=pathlib.Path, help="manifest-dir or labels file")
    parser.add_argument("--out", type=pathlib.Path, default=None)
    parser.add_argument("--tslib-dir", type=pathlib.Path, default=None)
    args = parser.parse_args(argv)
    if args.command == "seed-l2":
        doc = seed_l2(args.path, args.tslib_dir)
        validate(doc)
        out = args.out or (args.path / "gate-c-l2-seed.json")
        write_json(out, doc)
        print(json.dumps({"labels": str(out), "sha256": sha256_file(out)}, indent=2))
        return 0
    doc = load_json(args.path)
    validate(doc)
    counts = {
        language: {
            "positive": entry["positive_count"],
            "negative": entry["negative_count"],
            "meets_seed_minimum": entry["meets_seed_minimum"],
        }
        for language, entry in sorted(doc["languages"].items())
    }
    print(json.dumps({"validated": str(args.path), "counts": counts, "formal_status": doc["formal_status"]}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
