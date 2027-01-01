#!/usr/bin/env python3
"""Capture and validate immutable external oracle pins for the Wave 8 contract."""
from __future__ import annotations

import hashlib
import json
import pathlib
import shutil
import subprocess
import sys

from oracles import resolve_pinned_command, resolve_pinned_file

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = pathlib.Path(__file__).with_name("ORACLE-PINS.json")
CONTRACT = ROOT / "docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md"

COMMANDS = {
    "python": ["python3", "--version"],
    "node": ["node", "--version"],
    "java": ["java", "-version"],
    "javac": ["javac", "-version"],
    "go": ["go", "version"],
    "rustc": ["rustc", "--version"],
    "clang": ["clang", "--version"],
    "gcc": ["gcc", "--version"],
    "g++": ["g++", "--version"],
    "dotnet": ["dotnet", "--version"],
    "tree_sitter": ["tree-sitter", "--version"],
    "rustfmt": ["rustfmt", "--version"],
    "gofmt": ["gofmt", "-h"],
}

EXTRA_FILES = {
    "typescript_tsc": "/home/masis/.local/share/nvim/mason/packages/vue-language-server/node_modules/typescript/bin/tsc",
    "typescript_package_json": "/home/masis/.local/share/nvim/mason/packages/vue-language-server/node_modules/typescript/package.json",
    "vue_compiler_sfc_package": "/home/masis/app/file-manager/node_modules/@vue/compiler-sfc/package.json",
    "vue_compiler_sfc_index": "/home/masis/app/file-manager/node_modules/@vue/compiler-sfc/dist/compiler-sfc.cjs.js",
    "svelte_oracle_typescript_lib": "/home/masis/.local/share/zed/languages/typescript-language-server/node_modules/typescript/lib/typescript.js",
    "csharp_csc_dll": "/usr/share/dotnet/sdk/10.0.114/Roslyn/bincore/csc.dll",
    "csharp_ref_system_runtime": "/usr/share/dotnet/packs/Microsoft.NETCore.App.Ref/10.0.14/ref/net10.0/System.Runtime.dll",
    "repo_java_oracle": str(ROOT / "tools/java_parse_oracle.java"),
    "repo_vue_oracle": str(ROOT / "tools/vue_parse_oracle.mjs"),
    "repo_svelte_oracle": str(ROOT / "tools/svelte_parse_oracle.mjs"),
}

TSLIBS = ROOT / ".cache/wave3/tslibs"


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def contract_sha() -> str:
    return sha256(CONTRACT)


def capture() -> dict:
    commands = {}
    for name, argv in COMMANDS.items():
        exe = shutil.which(argv[0])
        entry = {"argv": argv, "path": exe}
        if exe:
            result = subprocess.run(argv, capture_output=True, text=True)
            output = (result.stdout + result.stderr).strip().splitlines()
            entry["version"] = output[0] if output else ""
            entry["exit_code"] = result.returncode
            entry["sha256"] = sha256(pathlib.Path(exe).resolve())
        commands[name] = entry
    files = {}
    for name, raw in EXTRA_FILES.items():
        path = pathlib.Path(raw)
        if path.exists():
            files[name] = {"path": raw, "sha256": sha256(path)}
        else:
            files[name] = {"path": raw, "sha256": None}
    tree_sitter_libs = {}
    if TSLIBS.is_dir():
        for path in sorted(TSLIBS.glob("*.so")):
            tree_sitter_libs[path.name] = sha256(path)
    return {
        "schema_version": 1,
        "contract_sha256": contract_sha(),
        "commands": commands,
        "files": files,
        "tree_sitter_libs": tree_sitter_libs,
    }


def validate() -> None:
    doc = json.loads(OUT.read_text())
    if doc.get("schema_version") != 1:
        raise RuntimeError("unsupported oracle pin manifest schema")
    if doc.get("contract_sha256") != contract_sha():
        raise RuntimeError("oracle pin manifest does not match the frozen contract")
    failures = []
    for name, entry in doc["commands"].items():
        try:
            resolve_pinned_command(name, entry)
        except RuntimeError as error:
            failures.append(str(error))
    for name, entry in doc["files"].items():
        try:
            resolve_pinned_file(name, entry)
        except RuntimeError as error:
            failures.append(str(error))
    for name, expected in doc.get("tree_sitter_libs", {}).items():
        path = TSLIBS / name
        if not path.is_file():
            failures.append(f"pinned Tree-sitter library missing: {path}")
        elif sha256(path.resolve()) != expected:
            failures.append(f"pinned Tree-sitter library hash mismatch: {path}")
    if not doc.get("tree_sitter_libs"):
        failures.append("pinned Tree-sitter grammar libraries missing")
    if failures:
        raise RuntimeError("oracle pin preflight failed:\n- " + "\n- ".join(failures))
    print("oracle pin manifest is valid")


def main() -> int:
    if len(sys.argv) > 1 and sys.argv[1] == "--write":
        OUT.write_text(json.dumps(capture(), indent=2, sort_keys=True) + "\n")
        print(f"wrote {OUT}")
    try:
        validate()
    except RuntimeError as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
