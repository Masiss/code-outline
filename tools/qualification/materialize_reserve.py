#!/usr/bin/env python3
"""Materialize an independent reserve split for formal Core 0.1 qualification.

The reserve split uses the frozen independent holdout projects from
HOLDOUT-SOURCES.json plus pinned additional projects in RESERVE-SOURCES.json so
that at least four projects and 120 files per language remain after excluding
all development-corpus and exposed-holdout content hashes. It reuses the frozen
Wave 8 selection/mutation/incremental contract and writes under an ignored
.cache/wave8/holdout/reserve directory; exposed manifests are never modified.
"""
from __future__ import annotations

import concurrent.futures
import json
import os
import pathlib
import shutil
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import materialize_holdout as base  # noqa: E402
from tree_sitter_declarations import TreeSitterDeclarations  # noqa: E402

ROOT = HERE.parents[1]
OUT = ROOT / ".cache/wave8/holdout"
RESERVE_NAME = os.environ.get("RESERVE_SPLIT", "reserve")
RESERVE = OUT / RESERVE_NAME
EXCLUDE_SPLITS = [
    name for name in os.environ.get("RESERVE_EXCLUDE", "b").split(",") if name
]
SOURCES = pathlib.Path(os.environ.get("RESERVE_SOURCES", str(HERE / "RESERVE-SOURCES.json")))
_TS_EXTRACTOR: TreeSitterDeclarations | None = None


def tree_sitter_has_error(language: str, data: bytes) -> bool:
    global _TS_EXTRACTOR
    if _TS_EXTRACTOR is None:
        _TS_EXTRACTOR = TreeSitterDeclarations()
    return _TS_EXTRACTOR.has_parse_error(language, data)


def sha256_file(path: pathlib.Path) -> str:
    return base.sha256_file(path)


def exposed_hashes() -> set[str]:
    hashes: set[str] = set()
    for split in EXCLUDE_SPLITS:
        base = OUT / split
        if base == RESERVE:
            continue
        for name in ("valid-manifest.json", "malformed-manifest.json", "incremental-manifest.json"):
            path = base / name
            if not path.is_file():
                continue
            doc = json.loads(path.read_text())
            for language in doc.get("languages", {}).values():
                if isinstance(language, list):
                    entries = language
                elif isinstance(language, dict) and "files" in language:
                    entries = language["files"]
                else:
                    continue
                for entry in entries:
                    for key in ("sha256", "source_sha256"):
                        if entry.get(key):
                            hashes.add(entry[key])
    return hashes


def accepted_files_for_project(
    language: str,
    source: dict,
    target: int,
    excluded: set[str],
    seen_hashes: set[str],
) -> list[dict]:
    repo = base.prepare_repo(source)
    candidates = base.list_candidates(repo, language, source["commit"])
    if not candidates:
        return []
    selected_any: list[dict] = []
    pool_index = 0
    checked_out: list[dict] = []
    rejected_keys: set[str] = set()
    while len(selected_any) < target and pool_index < len(candidates):
        batch = candidates[pool_index : pool_index + 60]
        pool_index += 60
        with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
            payloads = list(pool.map(lambda item: base.fetch_raw(source, item), batch))
        for item, data in zip(batch, payloads):
            if data is None:
                continue
            try:
                data.decode("utf-8")
            except UnicodeDecodeError:
                rejected_keys.add(item["key"])
                continue
            checked_out.append({**item, "data": data})
        eligible = [dict(item) for item in checked_out if item["key"] not in rejected_keys]
        selected = base.select_stratified(eligible, excluded, seen_hashes | {i["sha256"] for i in selected_any if "sha256" in i})
        if not selected:
            continue
        selected = selected[: target - len(selected_any)]
        if language in ("c", "cpp"):
            good = []
            for item in selected:
                if tree_sitter_has_error(language, item["data"]):
                    rejected_keys.add(item["key"])
                    continue
                item["oracle"] = {
                    "status": "abstain",
                    "diagnostics": ["project_include_configuration_required"],
                    "reason": "not_configured",
                    "tree_sitter_clean": True,
                }
                rejected_keys.add(item["key"])
                good.append(item)
            if good:
                selected_any.extend(good)
            if len(selected_any) >= target:
                selected_any = selected_any[:target]
                break
            continue
        temp_dir = OUT / "tmp-reserve" / language / source["project"]
        shutil.rmtree(temp_dir, ignore_errors=True)
        temp_dir.mkdir(parents=True, exist_ok=True)
        temp_paths = []
        for index, item in enumerate(selected):
            suffix = pathlib.Path(item["path"]).suffix or ".txt"
            path = temp_dir / f"{index:02d}{suffix}"
            path.write_bytes(item["data"])
            temp_paths.append(str(path))
        results = base.oracles.check(language, temp_paths)
        good = []
        for index, item in enumerate(selected):
            result = results[temp_paths[index]]
            if result["status"] == "invalid":
                rejected_keys.add(item["key"])
                continue
            item["oracle"] = result
            good.append(item)
        shutil.rmtree(temp_dir, ignore_errors=True)
        if not good:
            continue
        if len(good) == len(selected):
            selected_any = good
            break
    return selected_any


def materialize_valid() -> dict:
    lock = json.loads(SOURCES.read_text())
    contract_sha = sha256_file(base.CONTRACT)
    if lock["contract_sha256"] != contract_sha:
        raise RuntimeError("reserve source lock contract hash mismatch")
    excluded = base.dev_hashes() | exposed_hashes()
    RESERVE.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(RESERVE / "valid", ignore_errors=True)
    manifest = {
        "schema_version": 1,
        "split": "independent_reserve",
        "contract_sha256": contract_sha,
        "sources_sha256": sha256_file(SOURCES),
        "exposed_sources_sha256": lock["exposed_sources_sha256"],
        "thresholds": {
            "small_max": base.SMALL_MAX,
            "medium_max": base.MEDIUM_MAX,
            "max_file_bytes": base.MAX_FILE_BYTES,
        },
        "valid_per_language": base.VALID_PER_LANGUAGE,
        "max_per_project": base.PER_PROJECT,
        "languages": {},
    }
    summary = {}
    for language in sorted(base.EXTENSIONS):
        entries = []
        seen_hashes = set()
        used_projects = set()
        for source in lock["languages"][language]:
            remaining = base.VALID_PER_LANGUAGE - len(entries)
            if remaining <= 0:
                break
            target = min(base.PER_PROJECT, remaining)
            accepted = accepted_files_for_project(
                language, source, target, excluded, seen_hashes
            )
            if not accepted:
                continue
            used_projects.add(source["project"])
            for item in accepted:
                data = item.pop("data")
                rel = base.sanitize_rel(item["path"])
                dest = RESERVE / "valid" / language / source["project"] / rel
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(data)
                seen_hashes.add(item["sha256"])
                entries.append(
                    {
                        "path": str(dest.relative_to(RESERVE / "valid")),
                        "source_path": item["path"],
                        "project": source["project"],
                        "url": source["url"],
                        "commit": source["commit"],
                        "license": source["license"],
                        "bytes": item["bytes"],
                        "sha256": item["sha256"],
                        "stratum": item["stratum"],
                        "oracle": item.get("oracle", {"status": "abstain", "diagnostics": []}),
                    }
                )
        if len(entries) != base.VALID_PER_LANGUAGE:
            raise RuntimeError(
                f"{language}: reserve accepted {len(entries)}/{base.VALID_PER_LANGUAGE} files"
            )
        if len(used_projects) < 4:
            raise RuntimeError(f"{language}: only {len(used_projects)} reserve projects")
        if len({entry["sha256"] for entry in entries}) != base.VALID_PER_LANGUAGE:
            raise RuntimeError(f"{language}: duplicate reserve content")
        entries.sort(key=lambda item: (item["project"], item["source_path"]))
        manifest["languages"][language] = {
            "projects": sorted({item["project"] for item in entries}),
            "files": entries,
        }
        strata = {}
        for entry in entries:
            strata[entry["stratum"]] = strata.get(entry["stratum"], 0) + 1
        summary[language] = {
            "files": len(entries),
            "projects": sorted({item["project"] for item in entries}),
            "strata": strata,
        }
    path = RESERVE / "valid-manifest.json"
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"reserve_valid_manifest_sha256": sha256_file(path), "languages": summary}, indent=2))
    return manifest


def configure_base() -> None:
    base.B = RESERVE
    base.SOURCES = SOURCES
    base.REPOS = OUT / "repos-reserve"
    base.OUT = OUT


def main() -> int:
    configure_base()
    command = sys.argv[1] if len(sys.argv) > 1 else "all"
    if command in ("valid", "all"):
        valid = materialize_valid()
    else:
        valid = json.loads((RESERVE / "valid-manifest.json").read_text())
    if command in ("malformed", "all"):
        base.materialize_malformed(valid)
    if command in ("incremental", "all"):
        base.materialize_incremental(valid)
    if command in ("validate", "all"):
        base.validate_materialized()
    return 0


if __name__ == "__main__":
    sys.exit(main())
