#!/usr/bin/env python3
"""Preflight validation for a materialized valid-manifest.json directory.

Checks contract hash, declared file byte lengths/SHA-256 hashes, unique content
per language, and the owner decision that C/C++ files entering a valid corpus
when the compiler oracle abstains must parse without syntax errors under the
pinned Tree-sitter grammar. It never invokes or reads code-outline parser
output. Intended to be run on exposed/development splits and, only immediately
before a formal run, on the frozen formal split.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from gate_b_labels import CONTRACT, sha256_file  # noqa: E402
from tree_sitter_declarations import TreeSitterDeclarations  # noqa: E402


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-dir", required=True, type=pathlib.Path)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    args = parser.parse_args(argv)
    manifest_path = args.manifest_dir / "valid-manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    violations: list[dict] = []
    if manifest.get("contract_sha256") != sha256_file(CONTRACT):
        violations.append({"kind": "contract_sha256_mismatch"})
    extractor = TreeSitterDeclarations()
    languages_summary: dict[str, dict] = {}
    for language, entry in sorted(manifest.get("languages", {}).items()):
        files = entry.get("files", [])
        seen_hashes: dict[str, str] = {}
        c_family = language in ("c", "cpp")
        tree_sitter_checked = 0
        for file_entry in files:
            relative = file_entry.get("path")
            if not isinstance(relative, str):
                violations.append({"kind": "missing_path", "language": language})
                continue
            path = args.manifest_dir / "valid" / relative
            if not path.is_file():
                violations.append({"kind": "missing_file", "language": language, "path": relative})
                continue
            data = path.read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            if len(data) != int(file_entry.get("bytes", -1)):
                violations.append({
                    "kind": "byte_length_mismatch",
                    "language": language,
                    "path": relative,
                    "manifest": file_entry.get("bytes"),
                    "actual": len(data),
                })
            if digest != file_entry.get("sha256"):
                violations.append({
                    "kind": "sha256_mismatch",
                    "language": language,
                    "path": relative,
                    "manifest": file_entry.get("sha256"),
                    "actual": digest,
                })
            if digest in seen_hashes:
                violations.append({
                    "kind": "duplicate_content",
                    "language": language,
                    "path": relative,
                    "duplicate_of": seen_hashes[digest],
                })
            seen_hashes[digest] = relative
            oracle = file_entry.get("oracle", {})
            oracle_status = oracle.get("status")
            if oracle_status == "invalid":
                violations.append({
                    "kind": "oracle_invalid_in_valid_manifest",
                    "language": language,
                    "path": relative,
                    "diagnostics": oracle.get("diagnostics", [])[:5],
                })
            if c_family and oracle_status == "abstain":
                tree_sitter_checked += 1
                if extractor.has_parse_error(language, data):
                    violations.append({
                        "kind": "c_family_abstain_tree_sitter_parse_error",
                        "language": language,
                        "path": relative,
                        "oracle_diagnostics": oracle.get("diagnostics", [])[:5],
                    })
        languages_summary[language] = {
            "files": len(files),
            "unique_hashes": len(seen_hashes),
            "c_family_abstain_tree_sitter_checked": tree_sitter_checked,
        }
    report = {
        "schema_version": 1,
        "tool": "validate_manifest.py",
        "mode": "preflight_validation",
        "formal_status": "NOT_MEASURED",
        "manifest": str(manifest_path),
        "manifest_sha256": sha256_file(manifest_path),
        "contract_sha256": sha256_file(CONTRACT),
        "languages": languages_summary,
        "violations": violations,
        "clean": not violations,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({
        "out": str(args.out),
        "sha256": sha256_file(args.out),
        "clean": report["clean"],
        "violations": len(violations),
    }))
    return 0 if not violations else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
