#!/usr/bin/env python3
"""Freeze and validate independent Core 0.1 holdout source manifests.

Contract authority: docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md.
This tool locks upstream project commits and license hashes before any formal
measurement. It intentionally excludes all files/content already present in the
development corpus when materializing file manifests.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import pathlib
import subprocess
import sys
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
CONTRACT = ROOT / "docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md"
OUT = ROOT / ".cache/wave8/holdout"
SOURCES = pathlib.Path(__file__).with_name("HOLDOUT-SOURCES.json")

# Four new independent projects per language, chosen outside the development
# corpus projects. File selection is deterministic at the pinned commit.
PROJECTS = {
    "javascript": [
        "https://github.com/lodash/lodash",
        "https://github.com/jquery/jquery",
        "https://github.com/moment/moment",
        "https://github.com/chartjs/Chart.js",
    ],
    "typescript": [
        "https://github.com/colinhacks/zod",
        "https://github.com/pmndrs/zustand",
        "https://github.com/reduxjs/redux-toolkit",
        "https://github.com/microsoft/TypeScript",
    ],
    "python": [
        "https://github.com/pallets/flask",
        "https://github.com/psf/requests",
        "https://github.com/sqlalchemy/sqlalchemy",
        "https://github.com/celery/celery",
    ],
    "go": [
        "https://github.com/gin-gonic/gin",
        "https://github.com/spf13/cobra",
        "https://github.com/urfave/cli",
        "https://github.com/stretchr/testify",
    ],
    "rust": [
        "https://github.com/serde-rs/serde",
        "https://github.com/tokio-rs/bytes",
        "https://github.com/clap-rs/clap",
        "https://github.com/BurntSushi/ripgrep",
    ],
    "c": [
        "https://github.com/libexpat/libexpat",
        "https://github.com/pnggroup/libpng",
        "https://github.com/jqlang/jq",
        "https://github.com/kkos/oniguruma",
    ],
    "cpp": [
        "https://github.com/catchorg/Catch2",
        "https://github.com/fmtlib/fmt",
        "https://github.com/simdjson/simdjson",
        "https://github.com/google/benchmark",
    ],
    "java": [
        "https://github.com/google/gson",
        "https://github.com/apache/commons-io",
        "https://github.com/junit-team/junit4",
        "https://github.com/assertj/assertj-core",
    ],
    "csharp": [
        "https://github.com/JamesNK/Newtonsoft.Json",
        "https://github.com/DapperLib/Dapper",
        "https://github.com/App-vNext/Polly",
        "https://github.com/AutoMapper/AutoMapper",
    ],
    "vue": [
        "https://github.com/vuetifyjs/vuetify",
        "https://github.com/quasarframework/quasar",
        "https://github.com/epicmaxco/vuestic-ui",
        "https://github.com/Tencent/tdesign-vue-next",
    ],
    "svelte": [
        "https://github.com/sveltejs/svelte",
        "https://github.com/carbon-design-system/carbon-components-svelte",
        "https://github.com/huntabyte/shadcn-svelte",
        "https://github.com/ggml-org/llama.cpp",
    ],
}

LICENSE_NAMES = [
    "LICENSE", "LICENSE.txt", "LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE",
    "COPYING", "COPYING.txt", "COPYING.md", "UNLICENSE", "LICENCE",
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def git_head(url: str) -> str:
    out = subprocess.run(
        ["git", "ls-remote", url, "HEAD"],
        check=True, capture_output=True, text=True, timeout=60,
    ).stdout.strip()
    if not out:
        raise RuntimeError(f"no HEAD for {url}")
    return out.split()[0]


def detect_license(data: bytes) -> str:
    text = data.decode("utf-8", "replace").lower()
    if "apache license" in text and "version 2.0" in text or "apache.org/licenses/license-2.0" in text:
        return "Apache-2.0"
    if "mit license" in text or "permission is hereby granted, free of charge" in text:
        return "MIT"
    if "redistribution and use in source and binary forms" in text:
        if "neither the name" in text:
            return "BSD-3-Clause"
        return "BSD-2-Clause"
    if "png reference library license version 2" in text:
        return "libpng-2.0"
    if "reciprocal public license" in text and "1.5" in text:
        return "RPL-1.5"
    if "eclipse public license" in text and "v 1.0" in text or "eclipse public license - v 1.0" in text:
        return "EPL-1.0"
    if "gnu lesser general public license" in text:
        return "LGPL"
    if "gnu general public license" in text:
        return "GPL"
    if "mozilla public license" in text:
        return "MPL-2.0"
    return "NOASSERTION"


def fetch_license(repo: str, commit: str) -> dict:
    name = repo.rstrip("/").split("/")[-1]
    owner = repo.rstrip("/").split("/")[-2]
    last_error = None
    for filename in LICENSE_NAMES:
        url = f"https://raw.githubusercontent.com/{owner}/{name}/{commit}/{filename}"
        try:
            with urllib.request.urlopen(url, timeout=30) as response:
                data = response.read()
            pointer = data.decode("utf-8", "replace").strip()
            if "\n" not in pointer and len(pointer) < 120 and ("/" in pointer or pointer.lower().endswith((".md", ".txt"))):
                target_url = f"https://raw.githubusercontent.com/{owner}/{name}/{commit}/{pointer}"
                with urllib.request.urlopen(target_url, timeout=30) as response:
                    target_data = response.read()
                return {
                    "path": pointer,
                    "url": target_url,
                    "sha256": sha256_bytes(target_data),
                    "name": detect_license(target_data),
                    "pointer_from": filename,
                }
            return {
                "path": filename,
                "url": url,
                "sha256": sha256_bytes(data),
                "name": detect_license(data),
            }
        except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError) as exc:
            last_error = str(exc)
            continue
    try:
        api = f"https://api.github.com/repos/{owner}/{name}/license?ref={commit}"
        req = urllib.request.Request(api, headers={"User-Agent": "code-outline-qualification"})
        with urllib.request.urlopen(req, timeout=30) as response:
            meta = json.loads(response.read())
        url = meta["download_url"]
        with urllib.request.urlopen(url, timeout=30) as response:
            data = response.read()
        return {
            "path": meta.get("path", "LICENSE"),
            "url": url,
            "sha256": sha256_bytes(data),
            "name": detect_license(data),
        }
    except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, KeyError) as exc:
        raise RuntimeError(
            f"no root license file for {repo}@{commit}: {last_error}; api={exc}"
        )


def lock_one(entry: tuple[str, str]) -> dict:
    language, url = entry
    commit = git_head(url)
    license_info = fetch_license(url, commit)
    name = url.rstrip("/").split("/")[-1]
    return {
        "language": language,
        "project": name,
        "url": url,
        "commit": commit,
        "license": license_info,
    }


def lock_sources() -> None:
    entries = [(lang, url) for lang, urls in PROJECTS.items() for url in urls]
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lock_one, entries))
    doc = {
        "schema_version": 1,
        "contract_sha256": sha256_file(CONTRACT),
        "languages": {},
    }
    for item in results:
        doc["languages"].setdefault(item["language"], []).append(item)
    for items in doc["languages"].values():
        items.sort(key=lambda item: item["project"])
    SOURCES.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")
    print(f"locked {len(results)} projects across {len(doc['languages'])} languages")


def validate_sources() -> None:
    doc = json.loads(SOURCES.read_text())
    assert doc["schema_version"] == 1
    assert doc["contract_sha256"] == sha256_file(CONTRACT)
    assert set(doc["languages"]) == set(PROJECTS)
    seen_commits = set()
    for language in sorted(PROJECTS):
        items = doc["languages"][language]
        assert len(items) >= 4, f"{language}: fewer than 4 projects"
        assert len({item["url"] for item in items}) == len(items)
        for item in items:
            assert len(item["commit"]) == 40
            assert item["license"]["sha256"]
            key = (item["url"], item["commit"])
            assert key not in seen_commits
            seen_commits.add(key)
    print("holdout source lock is valid")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["lock", "validate"])
    args = parser.parse_args()
    if args.command == "lock":
        lock_sources()
    validate_sources()
    return 0


if __name__ == "__main__":
    sys.exit(main())
