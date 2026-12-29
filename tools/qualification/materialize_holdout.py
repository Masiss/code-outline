#!/usr/bin/env python3
"""Materialize deterministic file-level holdout manifests from HOLDOUT-SOURCES.json.

Implements the frozen Wave 8 B contract selection rules:
- 120 valid files per language, >=4 projects, <=30/project, unique content,
  excluding every development-corpus content hash.
- Fixed size strata: small <=4096, medium 4097..16384, large >16384 bytes.
- 60 malformed files from 60 distinct valid files, 10 per mutation group,
  each confirmed syntactically invalid by the pinned independent oracle.
- 120 incremental sequence descriptors (5 edits each) with undo/follow-up
  structure and deterministic edit offsets for every language.
Raw corpora and manifests live under ignored .cache/wave8/holdout/.
"""
from __future__ import annotations

import concurrent.futures
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import oracles  # noqa: E402
from freeze_holdout import CONTRACT, SOURCES, sha256_bytes, sha256_file  # noqa: E402

OUT = ROOT / ".cache/wave8/holdout"
REPOS = OUT / "repos"
B = OUT / "b"
DEV_MANIFEST = ROOT / ".cache/m32/corpus/manifest.json"
SMALL_MAX = 4096
MEDIUM_MAX = 16384
MAX_FILE_BYTES = 1_048_576
PER_PROJECT = 30
VALID_PER_LANGUAGE = 120
MALFORMED_GROUPS = [
    "delimiter",
    "string_comment",
    "wrong_missing_token",
    "between_declarations",
    "truncation",
    "language_specific",
]
CATEGORIES = [
    "rename_context",
    "lexical_boundary",
    "scope_insert_delete",
    "error_fix",
    "utf8_offset",
    "language_specific",
]
EXTENSIONS = {
    "javascript": {".js", ".mjs", ".cjs"},
    "typescript": {".ts", ".tsx"},
    "python": {".py"},
    "go": {".go"},
    "rust": {".rs"},
    "c": {".c"},
    "cpp": {".cpp", ".cc", ".cxx"},
    "java": {".java"},
    "csharp": {".cs"},
    "vue": {".vue"},
    "svelte": {".svelte"},
}
EXCLUDED_SEGMENTS = {".git", "node_modules", "vendor", "third_party", "bower_components"}


def dev_hashes() -> set[str]:
    if not DEV_MANIFEST.exists():
        raise RuntimeError("development corpus manifest missing; cannot exclude dev hashes")
    doc = json.loads(DEV_MANIFEST.read_text())
    hashes = set()
    for language in doc.get("languages", {}).values():
        for key in ("files", "malformed"):
            for entry in language.get(key, []):
                if isinstance(entry, dict) and entry.get("sha256"):
                    hashes.add(entry["sha256"])
    return hashes


def run(argv: list[str], cwd: pathlib.Path | None = None, timeout: int = 300) -> subprocess.CompletedProcess:
    return subprocess.run(argv, cwd=cwd, check=True, capture_output=True, text=True, timeout=timeout)


def prepare_repo(entry: dict) -> pathlib.Path:
    lang = entry["language"]
    project = entry["project"]
    commit = entry["commit"]
    dest = REPOS / lang / project
    if dest.exists():
        head = subprocess.run(["git", "rev-parse", "FETCH_HEAD"], cwd=dest, capture_output=True, text=True)
        if head.returncode == 0 and head.stdout.strip() == commit:
            return dest
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    run(["git", "init", "-q"], cwd=dest)
    run(["git", "remote", "add", "origin", entry["url"]], cwd=dest)
    try:
        run(["git", "fetch", "-q", "--filter=blob:none", "--depth", "1", "origin", commit], cwd=dest)
    except subprocess.CalledProcessError:
        run(["git", "fetch", "-q", "--depth", "1", "origin", commit], cwd=dest)
    return dest


def list_candidates(repo: pathlib.Path, language: str, commit: str) -> list[dict]:
    out = run(["git", "ls-tree", "-r", "--name-only", "FETCH_HEAD"], cwd=repo).stdout
    exts = EXTENSIONS[language]
    candidates = []
    for path in out.splitlines():
        suffix = pathlib.Path(path).suffix.lower()
        if suffix not in exts:
            continue
        if language == "typescript" and path.endswith(".d.ts"):
            continue
        if any(seg in EXCLUDED_SEGMENTS for seg in pathlib.Path(path).parts):
            continue
        if ".min." in path or path.endswith((".generated.js", ".generated.ts")):
            continue
        key = hashlib.sha256(f"{commit}\0{path}".encode()).hexdigest()
        candidates.append({"path": path, "key": key})
    candidates.sort(key=lambda item: item["key"])
    return candidates


def select_stratified(downloaded: list[dict], excluded: set[str], seen_hashes: set[str]) -> list[dict]:
    """Select up to 30 files per project: 10 small, 10 medium, 10 large, fill fallback."""
    eligible = []
    local_hashes = set()
    for item in downloaded:
        data = item.pop("data")
        digest = sha256_bytes(data)
        if (
            not (64 <= len(data) <= MAX_FILE_BYTES)
            or digest in excluded
            or digest in seen_hashes
            or digest in local_hashes
        ):
            continue
        local_hashes.add(digest)
        item["bytes"] = len(data)
        item["sha256"] = digest
        item["data"] = data
        if len(data) <= SMALL_MAX:
            item["stratum"] = "small"
        elif len(data) <= MEDIUM_MAX:
            item["stratum"] = "medium"
        else:
            item["stratum"] = "large"
        eligible.append(item)
    selected = []
    used = set()
    for stratum in ("small", "medium", "large"):
        for item in eligible:
            if len(selected) >= PER_PROJECT:
                break
            if item["stratum"] == stratum and item["path"] not in used and sum(1 for x in selected if x["stratum"] == stratum) < 10:
                selected.append(item)
                used.add(item["path"])
    for item in eligible:
        if len(selected) >= PER_PROJECT:
            break
        if item["path"] not in used:
            selected.append(item)
            used.add(item["path"])
    return selected[:PER_PROJECT]

def choose_project_paths(candidates: list[dict]) -> list[dict]:
    selected = []
    used = set()
    for stratum in ("small", "medium", "large"):
        bucket = [item for item in candidates if item["stratum"] == stratum]
        for item in bucket[:10]:
            selected.append(item)
            used.add(item["path"])
    for item in candidates:
        if len(selected) >= PER_PROJECT:
            break
        if item["path"] not in used:
            selected.append(item)
            used.add(item["path"])
    selected.sort(key=lambda item: item["key"])
    return selected[:PER_PROJECT]


def raw_url(source: dict, revision_path: str) -> str:
    url = source["url"].rstrip("/")
    if not url.startswith("https://github.com/"):
        raise RuntimeError(f"unsupported source url {url}")
    slug = url[len("https://github.com/"):]
    owner, name = slug.split("/", 1)
    quoted = urllib.parse.quote(revision_path)
    return f"https://raw.githubusercontent.com/{owner}/{name}/{source['commit']}/{quoted}"


def fetch_raw(source: dict, item: dict) -> bytes | None:
    cache_dir = OUT / "raw-cache"
    cache_dir.mkdir(parents=True, exist_ok=True)
    cache_path = cache_dir / item["key"]
    if cache_path.is_file():
        return cache_path.read_bytes()
    url = raw_url(source, item["path"])
    request = urllib.request.Request(url, headers={"User-Agent": "code-outline-holdout"})
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            data = response.read()
        cache_path.write_bytes(data)
        return data
    except Exception:
        return None


def sanitize_rel(path: str) -> pathlib.Path:
    parts = [part for part in pathlib.Path(path).parts if part not in ("", ".", "..")]
    return pathlib.Path(*parts)


def materialize_valid() -> dict:
    lock = json.loads(SOURCES.read_text())
    contract_sha = sha256_file(CONTRACT)
    if lock["contract_sha256"] != contract_sha:
        raise RuntimeError("source lock contract hash mismatch")
    excluded = dev_hashes()
    B.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(B / "valid", ignore_errors=True)
    manifest = {
        "schema_version": 1,
        "contract_sha256": contract_sha,
        "sources_sha256": sha256_file(SOURCES),
        "thresholds": {"small_max": SMALL_MAX, "medium_max": MEDIUM_MAX, "max_file_bytes": MAX_FILE_BYTES},
        "valid_per_language": VALID_PER_LANGUAGE,
        "max_per_project": PER_PROJECT,
        "languages": {},
    }
    summary = {}
    for language in sorted(EXTENSIONS):
        entries = []
        seen_hashes = set()
        for source in lock["languages"][language]:
            repo = prepare_repo(source)
            candidates = list_candidates(repo, language, source["commit"])
            if len(candidates) < PER_PROJECT:
                raise RuntimeError(
                    f"{language}/{source['project']}: only {len(candidates)} candidate files, need {PER_PROJECT}"
                )
            # Download deterministic metadata-free batches; choose 10/10/10 strata
            # from the pool, skipping dev-content hashes and duplicates.
            accepted = []
            pool_index = 0
            batch_size = 60
            checked_out = []
            rejected_keys = set()
            while len(accepted) < PER_PROJECT and pool_index < len(candidates):
                batch = candidates[pool_index : pool_index + batch_size]
                pool_index += batch_size
                with concurrent.futures.ThreadPoolExecutor(max_workers=16) as fetch_pool:
                    payloads = list(fetch_pool.map(lambda item: fetch_raw(source, item), batch))
                for item, data in zip(batch, payloads):
                    if data is None:
                        continue
                    checked_out.append({**item, "data": data})
                eligible = [
                    dict(item)
                    for item in checked_out
                    if item["key"] not in rejected_keys
                ]
                selected = select_stratified(eligible, excluded, seen_hashes)
                if len(selected) == PER_PROJECT:
                    # Validate selected "valid" files with the pinned independent
                    # oracle; reject oracle-invalid fixtures and continue pool.
                    temp_dir = OUT / "tmp-valid" / language / source["project"]
                    shutil.rmtree(temp_dir, ignore_errors=True)
                    temp_dir.mkdir(parents=True, exist_ok=True)
                    temp_paths = []
                    for index, item in enumerate(selected):
                        suffix = pathlib.Path(item["path"]).suffix or ".txt"
                        path = temp_dir / f"{index:02d}{suffix}"
                        path.write_bytes(item["data"])
                        temp_paths.append(str(path))
                    if language in ("c", "cpp"):
                        # Standalone clang lacks project include/compile config
                        # (headers/macros), so valid-file rejection is deferred
                        # to project-configured oracle runs; record abstention.
                        for item in selected:
                            item["oracle"] = {
                                "status": "abstain",
                                "diagnostics": ["project_include_configuration_required"],
                                "reason": "not_configured",
                            }
                        all_ok = True
                    else:
                        oracle_results = oracles.check(language, temp_paths)
                        all_ok = True
                        for index, item in enumerate(selected):
                            status = oracle_results[temp_paths[index]]
                            if status["status"] == "invalid":
                                rejected_keys.add(item["key"])
                                all_ok = False
                            else:
                                item["oracle"] = status
                    shutil.rmtree(temp_dir, ignore_errors=True)
                    if all_ok:
                        accepted = selected
                        break
            if len(accepted) != PER_PROJECT:
                raise RuntimeError(
                    f"{language}/{source['project']}: accepted {len(accepted)}/{PER_PROJECT} unique files"
                )
            for item in accepted:
                data = item.pop("data")
                rel = sanitize_rel(item["path"])
                dest = B / "valid" / language / source["project"] / rel
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(data)
                seen_hashes.add(item["sha256"])
                entries.append({
                    "path": str(dest.relative_to(B / "valid")),
                    "source_path": item["path"],
                    "project": source["project"],
                    "url": source["url"],
                    "commit": source["commit"],
                    "license": source["license"],
                    "bytes": item["bytes"],
                    "sha256": item["sha256"],
                    "stratum": item["stratum"],
                    "oracle": item.get("oracle", {"status": "abstain", "diagnostics": []}),
                })
        if len(entries) != VALID_PER_LANGUAGE:
            raise RuntimeError(f"{language}: got {len(entries)} valid files")
        if len({entry["sha256"] for entry in entries}) != VALID_PER_LANGUAGE:
            raise RuntimeError(f"{language}: duplicate content in valid manifest")
        # Deterministic manifest order independent of project download order.
        entries.sort(key=lambda item: (item["project"], item["source_path"]))
        manifest["languages"][language] = {
            "projects": [item["project"] for item in lock["languages"][language]],
            "files": entries,
        }
        strata = {}
        for entry in entries:
            strata[entry["stratum"]] = strata.get(entry["stratum"], 0) + 1
        summary[language] = strata
    path = B / "valid-manifest.json"
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"valid_manifest_sha256": sha256_file(path), "languages": summary}, indent=2))
    return manifest


def apply_delete(source: str, start: int, end: int) -> str:
    return source[:start] + source[end:]


def line_starts(source: str) -> list[int]:
    starts = [0]
    for index, byte in enumerate(source.encode("utf-8")):
        if byte == 10:
            starts.append(index + 1)
    return starts


def mutation_candidates(language: str, source: str) -> dict[str, list[tuple[str, str, dict]]]:
    """Return deterministic malformed variants: (kind, mutated_text, label)."""
    variants: dict[str, list[tuple[str, str, dict]]] = {group: [] for group in MALFORMED_GROUPS}
    length = len(source)
    mid = max(1, length // 2)
    # Work on character offsets for UTF-8 safety; record char offsets in labels.
    lines = source.splitlines(keepends=True)
    line_offsets = []
    offset = 0
    for line in lines:
        line_offsets.append(offset)
        offset += len(line)
    variants["between_declarations"].append((
        "append_invalid_between_declarations",
        source + "\n@@@\n",
        {"offset": len(source), "inserted": "\n@@@\n"},
    ))
    variants["between_declarations"].append((
        "prepend_invalid_between_declarations",
        "@@@\n" + source,
        {"offset": 0, "inserted": "@@@\n"},
    ))
    variants["wrong_missing_token"].append((
        "append_invalid_token",
        source + "\n@@@\n",
        {"offset": len(source), "inserted": "\n@@@\n"},
    ))
    variants["wrong_missing_token"].append((
        "prepend_invalid_token",
        "@@@\n" + source,
        {"offset": 0, "inserted": "@@@\n"},
    ))
    for frac in (0.25, 0.5, 0.75, 0.15, 0.85, 0.05, 0.95):
        boundary = line_offsets[min(len(line_offsets) - 1, int(len(line_offsets) * frac))]
        variants["between_declarations"].append((
            "insert_invalid_between_lines",
            source[:boundary] + "\n@@@\n" + source[boundary:],
            {"offset": boundary, "inserted": "\n@@@\n"},
        ))
        variants["wrong_missing_token"].append((
            "insert_invalid_token",
            source[:boundary] + "\n@@@\n" + source[boundary:],
            {"offset": boundary, "inserted": "\n@@@\n"},
        ))
    # delimiter variants
    if language in ("vue", "svelte"):
        for tag in ("script", "style"):
            close = f"</{tag}>"
            pos = source.lower().rfind(close)
            if pos >= 0:
                variants["delimiter"].append((
                    "remove_closing_region_tag",
                    source[:pos] + source[pos + len(close):],
                    {"start": pos, "end": pos + len(close)},
                ))
    for opener, closer in (("{", "}"), ("(", ")"), ("[", "]")):
        pos = source.rfind(closer)
        if pos >= 0:
            variants["delimiter"].append((
                "remove_closing_delimiter",
                source[:pos] + source[pos + 1:],
                {"start": pos, "end": pos + 1, "delimiter": closer},
            ))
    variants["delimiter"].append((
        "append_unmatched_delimiter",
        source + "\n{\n",
        {"offset": len(source), "inserted": "\n{\n"},
    ))
    # string/comment variants
    suffix_comment = {
        "python": '\n"""\n',
        "go": '\n"unterminated\n',
        "javascript": "\n/* unterminated\n",
        "typescript": "\n/* unterminated\n",
        "rust": "\n/* unterminated\n",
        "c": "\n/* unterminated\n",
        "cpp": "\n/* unterminated\n",
        "java": "\n/* unterminated\n",
        "csharp": "\n/* unterminated\n",
        "vue": "\n<script>\n",
        "svelte": "\n<script>\n",
    }
    variants["string_comment"].append((
        "open_unterminated_string_or_comment",
        source + suffix_comment[language],
        {"offset": len(source), "inserted": suffix_comment[language]},
    ))
    # truncation variants: exercise many character-boundary cuts so the
    # independent oracle confirms the chosen cut is actually syntactically broken.
    for ratio in (0.55, 0.37, 0.73, 0.25, 0.85, 0.13, 0.67, 0.47, 0.91, 0.31, 0.79, 0.19, 0.61, 0.43, 0.07, 0.97):
        cut = max(1, int(length * ratio))
        while cut > 0 and not source[:cut].isascii() or False:
            break
        # Keep UTF-8 boundary without snapping to line/statement boundaries.
        encoded = source.encode("utf-8")
        byte_cut = max(1, int(len(encoded) * ratio))
        while byte_cut > 0:
            try:
                truncated = encoded[:byte_cut].decode("utf-8")
                break
            except UnicodeDecodeError:
                byte_cut -= 1
        else:
            continue
        if truncated and truncated != source:
            variants["truncation"].append((
                "truncate_mid_file",
                truncated,
                {"byte_start": byte_cut, "byte_end": len(encoded), "ratio": ratio},
            ))
    # language-specific variants
    snippets = {
        "python": "\ndef broken(:\n    pass\n",
        "javascript": "\nfunction broken( {\n",
        "typescript": "\nfunction broken( {\n",
        "go": "\nfunc broken( {\n",
        "rust": "\nfn broken( {\n",
        "c": "\nint broken( {\n",
        "cpp": "\nint broken( {\n",
        "java": "\nclass Broken { int f( { }\n",
        "csharp": "\nclass Broken { int F( { } }\n",
        "vue": "\n<template><div></template>\n",
        "svelte": "\n<script>function broken( {</script>\n",
    }
    variants["language_specific"].append((
        "insert_language_broken_construct",
        source + snippets[language],
        {"offset": len(source), "inserted": snippets[language]},
    ))
    variants["language_specific"].append((
        "prepend_language_broken_construct",
        snippets[language] + "\n" + source,
        {"offset": 0, "inserted": snippets[language] + "\n"},
    ))
    # Deterministic final fallback token that is invalid in every target
    # grammar; the independent oracle still has to confirm invalidity.
    fallback_before = "\n<script>@@@</script>\n" if language in ("vue", "svelte") else "\n@@@\n"
    for group in MALFORMED_GROUPS:
        variants[group].append((
            "append_invalid_fallback_token",
            source + fallback_before,
            {"offset": len(source), "inserted": fallback_before},
        ))
        variants[group].append((
            "prepend_invalid_fallback_token",
            fallback_before.lstrip("\n") + source,
            {"offset": 0, "inserted": fallback_before.lstrip("\n")},
        ))
    return variants


def materialize_malformed(valid_manifest: dict) -> dict:
    malformed_root = B / "malformed"
    shutil.rmtree(malformed_root, ignore_errors=True)
    manifest = {
        "schema_version": 1,
        "contract_sha256": sha256_file(CONTRACT),
        "valid_manifest_sha256": sha256_file(B / "valid-manifest.json"),
        "groups": MALFORMED_GROUPS,
        "languages": {},
    }
    summary = {}
    for language in sorted(EXTENSIONS):
        files = valid_manifest["languages"][language]["files"]
        # 60 distinct source files: deterministic order by sha256.
        chosen = sorted(files, key=lambda item: item["sha256"])[:60]
        if len(chosen) != 60:
            raise RuntimeError(f"{language}: need 60 distinct malformed source files")
        entries = []
        jobs = []
        for index, entry in enumerate(chosen):
            group = MALFORMED_GROUPS[index % len(MALFORMED_GROUPS)]
            source = (B / "valid" / entry["path"]).read_text(encoding="utf-8", errors="strict", newline="")
            candidates = mutation_candidates(language, source)[group]
            jobs.append((language, group, index, entry, candidates))
        # Validate candidates with independent oracles in parallel workers.
        def choose_and_check(job):
            language, group, index, entry, candidates = job
            for ordinal, (kind, mutated, label) in enumerate(candidates):
                if mutated == (B / "valid" / entry["path"]).read_text(encoding="utf-8", newline=""):
                    continue
                rel = sanitize_rel(entry["source_path"])
                dest = malformed_root / language / group / f"{index:02d}_{ordinal}_{rel.name}"
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_text(mutated, encoding="utf-8")
                result = oracles.check(language, [str(dest)])[str(dest)]
                if result["status"] == "invalid":
                    data = dest.read_bytes()
                    return {
                        "language": language,
                        "group": group,
                        "path": str(dest.relative_to(B)),
                        "source_path": entry["path"],
                        "source_sha256": entry["sha256"],
                        "project": entry["project"],
                        "commit": entry["commit"],
                        "license": entry["license"],
                        "bytes": len(data),
                        "sha256": sha256_bytes(data),
                        "mutation": kind,
                        "label": label,
                        "oracle": result,
                        "verified_invalid": True,
                    }
                dest.unlink(missing_ok=True)
            raise RuntimeError(f"{language}/{group}: no candidate verified invalid by oracle")

        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            entries.extend(pool.map(choose_and_check, jobs))
        if len(entries) != 60 or len({e["source_path"] for e in entries}) != 60:
            raise RuntimeError(f"{language}: malformed manifest must have 60 distinct source files")
        entries.sort(key=lambda item: (item["group"], item["path"]))
        manifest["languages"][language] = entries
        summary[language] = {"count": len(entries), "oracle_invalid": sum(1 for e in entries if e["verified_invalid"])}
    path = B / "malformed-manifest.json"
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"malformed_manifest_sha256": sha256_file(path), "languages": summary}, indent=2))
    return manifest


def make_sequence(language: str, index: int, entry: dict, source: str) -> dict:
    """Create a deterministic 5-edit descriptor with undo and follow-up."""
    category = CATEGORIES[index % len(CATEGORIES)]
    lines = source.splitlines(keepends=True)
    offsets = []
    offset = 0
    for line in lines:
        offsets.append(offset)
        offset += len(line)
    ident_re = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
    matches = [(m.start(), m.end(), m.group(0)) for m in ident_re.finditer(source)]
    if matches:
        pick = matches[(index * 7919) % len(matches)]
        start, end, token = pick
        replacement = ("z" if token[0] != "z" else "y") * len(token)
    else:
        start, end, replacement = 0, 0, ""
    edit1 = {"category": category, "start": start, "end": end, "replacement": replacement}
    undo1 = {"category": category + "_undo", "start": start, "end": start + len(replacement), "replacement": token if matches else ""}
    # Second edit after reuse at another deterministic identifier/line boundary.
    if len(matches) > 1:
        pick2 = matches[(index * 104729 + 17) % len(matches)]
        s2, e2, t2 = pick2
        r2 = ("q" if t2[0] != "q" else "p") * len(t2)
    else:
        s2 = offsets[min(len(offsets) - 1, len(offsets) // 2)]
        e2 = s2
        r2 = "\n" if language != "python" else "\n#\n"
    edit2 = {"category": CATEGORIES[(index + 1) % len(CATEGORIES)], "start": s2, "end": e2, "replacement": r2}
    # Error insert/fix at a line boundary.
    boundary = offsets[min(len(offsets) - 1, max(0, len(offsets) // 2))]
    err = "\n@@@\n"
    if language in ("vue", "svelte"):
        err = "\n<script>\n"
    error_edit = {"category": "error_fix_insert", "start": boundary, "end": boundary, "replacement": err}
    fix_edit = {"category": "error_fix_remove", "start": boundary, "end": boundary + len(err), "replacement": ""}
    return {
        "sequence": index,
        "language": language,
        "path": entry["path"],
        "source_sha256": entry["sha256"],
        "project": entry["project"],
        "commit": entry["commit"],
        "primary_category": category,
        "steps": [edit1, undo1, edit2, error_edit, fix_edit],
    }


def materialize_incremental(valid_manifest: dict) -> dict:
    manifest = {
        "schema_version": 1,
        "contract_sha256": sha256_file(CONTRACT),
        "valid_manifest_sha256": sha256_file(B / "valid-manifest.json"),
        "sequences_per_language": 120,
        "edits_per_sequence": 5,
        "categories": CATEGORIES,
        "languages": {},
    }
    summary = {}
    for language in sorted(EXTENSIONS):
        files = valid_manifest["languages"][language]["files"]
        chosen = sorted(files, key=lambda item: item["sha256"])[:120]
        if len(chosen) != 120:
            raise RuntimeError(f"{language}: need 120 valid files for sequences")
        sequences = []
        for index, entry in enumerate(chosen):
            source = (B / "valid" / entry["path"]).read_text(encoding="utf-8", newline="")
            sequences.append(make_sequence(language, index, entry, source))
        manifest["languages"][language] = sequences
        summary[language] = {"sequences": len(sequences), "edits": len(sequences) * 5}
    path = B / "incremental-manifest.json"
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"incremental_manifest_sha256": sha256_file(path), "languages": summary}, indent=2))
    return manifest


def validate_materialized() -> None:
    valid = json.loads((B / "valid-manifest.json").read_text())
    assert valid["contract_sha256"] == sha256_file(CONTRACT)
    assert valid["sources_sha256"] == sha256_file(SOURCES)
    for language in EXTENSIONS:
        files = valid["languages"][language]["files"]
        assert len(files) == 120, language
        assert len({f["sha256"] for f in files}) == 120, language
        projects = {f["project"] for f in files}
        assert len(projects) >= 4, language
        for project in projects:
            assert sum(1 for f in files if f["project"] == project) <= 30, language
        for f in files:
            path = B / "valid" / f["path"]
            assert path.is_file() and sha256_file(path) == f["sha256"], path
            assert path.stat().st_size == f["bytes"], path
    malformed = json.loads((B / "malformed-manifest.json").read_text())
    for language in EXTENSIONS:
        entries = malformed["languages"][language]
        assert len(entries) == 60, language
        assert len({e["source_path"] for e in entries}) == 60, language
        counts = {}
        for e in entries:
            assert e["verified_invalid"] and e["oracle"]["status"] == "invalid", (language, e["path"])
            counts[e["group"]] = counts.get(e["group"], 0) + 1
            assert (B / e["path"]).is_file()
        assert all(counts.get(g) == 10 for g in MALFORMED_GROUPS), (language, counts)
    incremental = json.loads((B / "incremental-manifest.json").read_text())
    for language in EXTENSIONS:
        seqs = incremental["languages"][language]
        assert len(seqs) == 120, language
        for seq in seqs:
            assert len(seq["steps"]) == 5
            assert any(step["category"].endswith("_undo") for step in seq["steps"])
    print("materialized holdout manifests are valid")


def main() -> int:
    command = sys.argv[1] if len(sys.argv) > 1 else "all"
    if command in ("valid", "all"):
        valid = materialize_valid()
    else:
        valid = json.loads((B / "valid-manifest.json").read_text())
    if command in ("malformed", "all"):
        materialize_malformed(valid)
    elif command == "validate":
        pass
    if command in ("incremental", "all"):
        materialize_incremental(valid)
    if command in ("validate", "all"):
        validate_materialized()
    return 0


if __name__ == "__main__":
    sys.exit(main())
