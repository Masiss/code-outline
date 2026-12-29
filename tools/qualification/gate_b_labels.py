#!/usr/bin/env python3
"""Freeze deterministic Gate B construct-inventory and recovery labels.

This tool reads a materialized Wave 8 holdout B directory (valid, malformed,
incremental manifests plus source files) and emits a content-hashed labels file
**without running the parser under qualification**. It therefore never reads
DS output and can be run before a formal split is measured; it also never
touches the independent reserve unless pointed at a reserve manifest directory.

Labels are derived only from frozen manifest metadata, source bytes and the
pinned independent oracle diagnostics already recorded in the manifest:
- per-valid-file source-feature construct inventory (deterministic independent
  scanner over comment/string-stripped tokens; not DS output);
- malformed valid counterpart path/hash and exact contiguous mutation diff;
- normalized error location (byte offsets) and intact prefix/suffix regions;
- oracle invalid diagnostics.

Intact-declaration labels are extracted with pinned Tree-sitter grammars via
`tree_sitter_declarations.py` (independent of DS output); owner acceptance of
the extractor/matching rule remains part of formal qualification.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from tree_sitter_declarations import (  # noqa: E402
    TreeSitterDeclarations,
    declaration_extractor_pin,
)
ROOT = HERE.parents[1]
CONTRACT = ROOT / "docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md"
DEFAULT_MANIFEST = ROOT / ".cache/wave8/holdout/b"
SCHEMA_VERSION = 1

CONSTRUCTS = {
    "c": {
        "function": r"\b[A-Za-z_]\w*\s*\([^;{}]*\)\s*\{",
        "struct": r"\bstruct\b",
        "union": r"\bunion\b",
        "enum": r"\benum\b",
        "typedef": r"\btypedef\b",
        "pointer": r"\*",
        "preprocessor": r"^\s*#",
        "control_flow": r"\b(if|else|for|while|switch|case|do|goto)\b",
        "macro_call": r"\b[A-Z_][A-Z0-9_]*\s*\(",
    },
    "cpp": {
        "function": r"\b[A-Za-z_]\w*\s*\([^;{}]*\)\s*\{",
        "class": r"\bclass\b",
        "struct": r"\bstruct\b",
        "enum": r"\benum\b",
        "namespace": r"\bnamespace\b",
        "template": r"\btemplate\b",
        "using": r"\busing\b",
        "pointer": r"\*",
        "reference": r"&",
        "preprocessor": r"^\s*#",
        "control_flow": r"\b(if|else|for|while|switch|case|do|try|catch|throw)\b",
        "lambda": r"\[[^\]]*\]\s*\(",
        "macro_call": r"\b[A-Z_][A-Z0-9_]*\s*\(",
    },
    "java": {
        "class": r"\bclass\b",
        "interface": r"\binterface\b",
        "enum": r"\benum\b",
        "record": r"\brecord\b",
        "package": r"\bpackage\b",
        "import": r"\bimport\b",
        "annotation": r"@[A-Za-z_]\w*",
        "generic": r"<[^<>;{}]+>",
        "control_flow": r"\b(if|else|for|while|switch|case|try|catch|finally|throw|synchronized)\b",
        "lambda": r"->",
    },
    "csharp": {
        "class": r"\bclass\b",
        "struct": r"\bstruct\b",
        "interface": r"\binterface\b",
        "enum": r"\benum\b",
        "record": r"\brecord\b",
        "namespace": r"\bnamespace\b",
        "using": r"\busing\b",
        "attribute": r"\[[A-Za-z_][^\]]*\]",
        "generic": r"<[^<>;{}]+>",
        "control_flow": r"\b(if|else|foreach|for|while|switch|case|try|catch|finally|throw|lock)\b",
        "lambda": r"=>",
        "preprocessor": r"^\s*#",
        "nullable": r"\?",
    },
    "go": {
        "package": r"\bpackage\b",
        "import": r"\bimport\b",
        "function": r"\bfunc\b",
        "struct": r"\bstruct\b",
        "interface": r"\binterface\b",
        "generic": r"\[[A-Za-z_]\w*\s+[^\]]+\]",
        "control_flow": r"\b(if|else|for|range|switch|case|select|go|defer|return)\b",
        "composite": r"\b[A-Za-z_]\w*\s*\{",
    },
    "rust": {
        "function": r"\bfn\b",
        "struct": r"\bstruct\b",
        "enum": r"\benum\b",
        "trait": r"\btrait\b",
        "impl": r"\bimpl\b",
        "module": r"\b(mod|use|crate)\b",
        "macro": r"[A-Za-z_]\w*!\s*[\(\[\{]",  # noqa: W605
        "attribute": r"#!?\[",
        "generic": r"<[^<>;{}]+>",
        "control_flow": r"\b(if|else|match|loop|while|for|return|break|continue)\b",
        "closure": r"\|[^|]*\|",
        "lifetime": r"'[A-Za-z_]\w*",
    },
    "javascript": {
        "function": r"\bfunction\b|=>",
        "class": r"\bclass\b",
        "import_export": r"\b(import|export)\b",
        "async": r"\b(async|await)\b",
        "arrow": r"=>",
        "template": r"`",
        "destructuring": r"[\[{][^\]}]*[\]}]\s*=",
        "control_flow": r"\b(if|else|for|while|switch|case|try|catch|finally|throw|return)\b",
        "decorator": r"@[A-Za-z_]\w*",
        "optional_chain": r"\?\.",
    },
    "typescript": {
        "function": r"\bfunction\b|=>",
        "class": r"\bclass\b",
        "interface": r"\binterface\b",
        "type_alias": r"\btype\s+[A-Za-z_]\w*",
        "enum": r"\benum\b",
        "import_export": r"\b(import|export)\b",
        "async": r"\b(async|await)\b",
        "arrow": r"=>",
        "generic": r"<[^<>;{}]+>",
        "decorator": r"@[A-Za-z_]\w*",
        "control_flow": r"\b(if|else|for|while|switch|case|try|catch|finally|throw|return)\b",
        "jsx": r"</?[A-Za-z][^>]*>",
    },
    "python": {
        "function": r"\bdef\b",
        "class": r"\bclass\b",
        "import": r"\b(import|from)\b",
        "async": r"\b(async|await)\b",
        "decorator": r"^\s*@",
        "control_flow": r"\b(if|elif|else|for|while|try|except|finally|with|match|case|return|yield|raise)\b",
        "comprehension": r"[\[{][^\]}]*\bfor\b",
        "walrus": r":=",
        "fstring": r"(?i)\b[rf]?['\"]",
    },
    "vue": {
        "template": r"<template\b",
        "script": r"<script\b",
        "style": r"<style\b",
        "element": r"<[A-Za-z][^>]*>",
        "attribute_directive": r"\bv-(if|for|model|on|bind|slot)\b|[:@#][A-Za-z_]\w*",
        "interpolation": r"\{\{",
    },
    "svelte": {
        "template": r"\b(markup|template)\b",
        "script": r"<script\b",
        "style": r"<style\b",
        "element": r"<[A-Za-z][^>]*>",
        "block_directive": r"\{#(if|each|await|key|snippet)\b",
        "interpolation": r"\{[A-Za-z_]\w*\}",
    },
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_json(path: pathlib.Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def strip_comments_and_strings(language: str, source: str) -> str:
    """Independent deterministic scanner removing comments/literal bodies."""
    out = []
    i = 0
    n = len(source)
    python_like = language in ("python",)
    slash_comments = language not in ("python", "vue", "svelte")
    hash_comments = language in ("python", "vue", "svelte")
    while i < n:
        c = source[i]
        nxt = source[i + 1] if i + 1 < n else ""
        if slash_comments and c == "/" and nxt == "/":
            i += 2
            while i < n and source[i] not in "\r\n":
                i += 1
            continue
        if slash_comments and c == "/" and nxt == "*":
            i += 2
            while i + 1 < n and not (source[i] == "*" and source[i + 1] == "/"):
                i += 1
            i = min(n, i + 2)
            out.append(" ")
            continue
        if hash_comments and c == "#":
            i += 1
            while i < n and source[i] not in "\r\n":
                i += 1
            continue
        if python_like and source.startswith(('"""', "'''"), i):
            quote = source[i : i + 3]
            i += 3
            while i + 2 < n and source[i : i + 3] != quote:
                i += 2 if source[i] == "\\" else 1
            i = min(n, i + 3)
            out.append(" ")
            continue
        if c in ('"', "'", "`"):
            quote = c
            i += 1
            while i < n and source[i] != quote:
                if source[i] == "\\":
                    i += 2
                else:
                    i += 1
            i = min(n, i + 1)
            out.append(" ")
            continue
        out.append(c)
        i += 1
    return "".join(out)


def construct_inventory(language: str, source: str) -> dict[str, int]:
    stripped = strip_comments_and_strings(language, source)
    patterns = CONSTRUCTS[language]
    inventory = {}
    for name, pattern in patterns.items():
        flags = re.MULTILINE
        count = len(re.findall(pattern, stripped, flags))
        if count:
            inventory[name] = count
    return dict(sorted(inventory.items()))


def char_to_byte(text: str, char_offset: int) -> int:
    offset = max(0, min(len(text), char_offset))
    return len(text[:offset].encode("utf-8"))


def mutation_error_range(label: dict, valid: str, malformed: str) -> dict:
    """Normalize frozen mutation labels to byte offsets without DS output."""
    if "byte_start" in label:
        start = int(label["byte_start"])
        end = int(label.get("byte_end", len(malformed.encode("utf-8"))))
        return {"start": start, "end": end, "kind": "truncation"}
    if "offset" in label:
        start = char_to_byte(valid, int(label["offset"]))
        inserted = str(label.get("inserted", "")).encode("utf-8")
        return {"start": start, "end": start + len(inserted), "kind": "insert"}
    if "start" in label and "end" in label:
        start = char_to_byte(valid, int(label["start"]))
        end = char_to_byte(valid, int(label["end"]))
        return {"start": start, "end": end, "kind": "delete"}
    prefix, _, _ = source_diff(valid, malformed)
    return {"start": prefix, "end": prefix, "kind": "unknown"}


def source_diff(valid: str, malformed: str) -> tuple[int, int, int]:
    """Return (common_prefix_bytes, malformed_mutation_end, common_suffix_bytes)."""
    vb = valid.encode("utf-8")
    mb = malformed.encode("utf-8")
    limit = min(len(vb), len(mb))
    prefix = 0
    while prefix < limit and vb[prefix] == mb[prefix]:
        prefix += 1
    suffix_limit = min(len(vb) - prefix, len(mb) - prefix)
    suffix = 0
    while suffix < suffix_limit and vb[len(vb) - 1 - suffix] == mb[len(mb) - 1 - suffix]:
        suffix += 1
    mutation_end = len(mb) - suffix
    if mutation_end < prefix:
        mutation_end = prefix
    return prefix, mutation_end, suffix


def freeze(manifest_dir: pathlib.Path, tslib_dir: pathlib.Path | None = None) -> dict:
    extractor = TreeSitterDeclarations(tslib_dir)
    valid_path = manifest_dir / "valid-manifest.json"
    malformed_path = manifest_dir / "malformed-manifest.json"
    incremental_path = manifest_dir / "incremental-manifest.json"
    valid_doc = load_json(valid_path)
    malformed_doc = load_json(malformed_path)
    incremental_doc = load_json(incremental_path)
    contract_sha = sha256_file(CONTRACT)
    if valid_doc.get("contract_sha256") != contract_sha:
        raise RuntimeError("valid manifest contract hash mismatch")
    if malformed_doc.get("contract_sha256") != contract_sha:
        raise RuntimeError("malformed manifest contract hash mismatch")
    if incremental_doc.get("contract_sha256") != contract_sha:
        raise RuntimeError("incremental manifest contract hash mismatch")

    valid_by_sha: dict[str, dict] = {}
    valid_by_language: dict[str, list[dict]] = {}
    for language, entry in sorted(valid_doc["languages"].items()):
        valid_by_language[language] = entry["files"]
        for item in entry["files"]:
            path = manifest_dir / "valid" / item["path"]
            data = path.read_bytes()
            if sha256_bytes(data) != item["sha256"]:
                raise RuntimeError(f"valid file hash mismatch: {path}")
            source = data.decode("utf-8")
            valid_by_sha[item["sha256"]] = item
            item_inventory = construct_inventory(language, source)
            if not item_inventory:
                item_inventory = {"plain_source": 1}
            item["_inventory"] = item_inventory
            item["_declarations"] = extractor.extract_declarations(language, data)

    source_text_cache: dict[str, str] = {}
    label_languages: dict[str, dict] = {}
    for language in sorted(malformed_doc["languages"]):
        malformed_entries = []
        for entry in malformed_doc["languages"][language]:
            counterpart = valid_by_sha.get(entry["source_sha256"])
            if counterpart is None:
                raise RuntimeError(
                    f"malformed entry {entry['path']} has no valid counterpart"
                )
            valid_path_rel = counterpart["path"]
            if valid_path_rel not in source_text_cache:
                source_text_cache[valid_path_rel] = (
                    manifest_dir / "valid" / valid_path_rel
                ).read_text(encoding="utf-8", newline="")
            malformed_path = manifest_dir / entry["path"]
            malformed_data = malformed_path.read_bytes()
            if sha256_bytes(malformed_data) != entry["sha256"]:
                raise RuntimeError(f"malformed file hash mismatch: {malformed_path}")
            malformed_text = malformed_data.decode("utf-8")
            valid_text = source_text_cache[valid_path_rel]
            valid_len = len(valid_text.encode("utf-8"))
            malformed_len = len(malformed_data)
            prefix, mutation_end, suffix = source_diff(valid_text, malformed_text)
            error_range = mutation_error_range(entry.get("label", {}), valid_text, malformed_text)
            intact_declarations = []
            for declaration in counterpart.get("_declarations", []):
                if declaration["end"] <= prefix:
                    intact_declarations.append(
                        {
                            **declaration,
                            "side": "prefix",
                            "malformed_start": declaration["start"],
                            "malformed_end": declaration["end"],
                            "malformed_name_start": declaration["name_start"],
                            "malformed_name_end": declaration["name_end"],
                        }
                    )
                elif declaration["start"] >= valid_len - suffix:
                    delta = malformed_len - valid_len
                    intact_declarations.append(
                        {
                            **declaration,
                            "side": "suffix",
                            "malformed_start": declaration["start"] + delta,
                            "malformed_end": declaration["end"] + delta,
                            "malformed_name_start": declaration["name_start"] + delta,
                            "malformed_name_end": declaration["name_end"] + delta,
                        }
                    )
            malformed_entries.append(
                {
                    "path": entry["path"],
                    "sha256": entry["sha256"],
                    "project": entry["project"],
                    "group": entry["group"],
                    "mutation": entry["mutation"],
                    "label": entry.get("label", {}),
                    "oracle": entry.get("oracle", {}),
                    "valid_counterpart": {
                        "path": valid_path_rel,
                        "sha256": counterpart["sha256"],
                        "source_path": counterpart.get("source_path", ""),
                    },
                    "error_location_bytes": error_range,
                    "mutation_diff": {
                        "common_prefix_bytes": prefix,
                        "malformed_mutation_start": prefix,
                        "malformed_mutation_end": mutation_end,
                        "common_suffix_bytes": suffix,
                        "valid_mutation_start": prefix,
                        "valid_mutation_end": len(valid_text.encode("utf-8")) - suffix,
                    },
                    "intact_regions_bytes": [
                        {"start": 0, "end": prefix},
                        {"start": mutation_end, "end": malformed_len},
                    ],
                    "intact_declaration_labels": {
                        "status": "FROZEN",
                        "extractor": "tree_sitter_declarations",
                        "declarations": intact_declarations,
                    },
                }
            )
        malformed_entries.sort(key=lambda item: (item["group"], item["path"]))
        label_languages[language] = malformed_entries

    valid_inventory = {}
    for language, items in sorted(valid_by_language.items()):
        rows = []
        for item in sorted(items, key=lambda x: x["path"]):
            rows.append(
                {
                    "path": item["path"],
                    "sha256": item["sha256"],
                    "project": item["project"],
                    "stratum": item["stratum"],
                    "oracle_status": item.get("oracle", {}).get("status", "unknown"),
                    "constructs": item.pop("_inventory"),
                    "declarations": item.pop("_declarations"),
                }
            )
        aggregate: dict[str, int] = {}
        for row in rows:
            for construct in row["constructs"]:
                aggregate[construct] = aggregate.get(construct, 0) + 1
        valid_inventory[language] = {
            "files": rows,
            "construct_file_counts": dict(sorted(aggregate.items())),
        }

    return {
        "schema_version": SCHEMA_VERSION,
        "contract_sha256": contract_sha,
        "manifest_sha256": {
            "valid": sha256_file(valid_path),
            "malformed": sha256_file(malformed_path),
            "incremental": sha256_file(incremental_path),
        },
        "label_source": "frozen manifests + source bytes + pinned oracle diagnostics + pinned Tree-sitter declaration ASTs (no DS output)",
        "declaration_extractor_pin": declaration_extractor_pin(extractor),
        "valid_construct_inventory": valid_inventory,
        "recovery_labels": label_languages,
        "incremental": {
            "sequences_per_language": {
                language: len(sequences)
                for language, sequences in sorted(
                    incremental_doc["languages"].items()
                )
            }
        },
    }


def write_json(path: pathlib.Path, doc: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(doc, indent=2, sort_keys=True, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("freeze", "verify"))
    parser.add_argument(
        "--manifest-dir",
        type=pathlib.Path,
        default=DEFAULT_MANIFEST,
        help="materialized holdout B directory (exposed or reserve)",
    )
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=None,
        help="labels output path (default: <manifest-dir>/gate-b-labels.json)",
    )
    parser.add_argument(
        "--tslib-dir",
        type=pathlib.Path,
        default=None,
        help="directory containing pinned Tree-sitter grammar libraries",
    )
    args = parser.parse_args(argv)
    out = args.out or (args.manifest_dir / "gate-b-labels.json")
    doc = freeze(args.manifest_dir, args.tslib_dir)
    if args.command == "freeze":
        write_json(out, doc)
        print(json.dumps({"labels": str(out), "sha256": sha256_file(out)}, indent=2))
        return 0
    if not out.is_file():
        print(f"missing labels file: {out}", file=sys.stderr)
        return 1
    expected = load_json(out)
    if expected != doc:
        print("labels file does not match recomputed frozen labels", file=sys.stderr)
        return 1
    print(json.dumps({"verified": str(out), "sha256": sha256_file(out)}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
