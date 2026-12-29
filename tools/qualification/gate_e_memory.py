#!/usr/bin/env python3
"""Gate E peak-memory exposed/development preflight.

Runs one isolated Core probe process per language and a compiled C harness
against the pinned Tree-sitter runtime/grammar libraries. Both workloads parse
all valid files for a language while retaining trees and report process VmHWM
delta from a warmed baseline. Preflight only: retained-tree workload, process
boundary and allocator behavior remain part of the frozen formal method.
"""
from __future__ import annotations

import argparse
import ctypes.util
import hashlib
import json
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from gate_e_compare import BENCH_LANG_CONFIG  # noqa: E402
from tree_sitter_declarations import TreeSitterDeclarations  # noqa: E402

HARNESS_SOURCE = HERE / "tree_sitter_memory_harness.c"


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def runtime_library() -> pathlib.Path:
    name = ctypes.util.find_library("tree-sitter")
    candidates = [
        pathlib.Path(name) if name else None,
        pathlib.Path("/usr/lib/libtree-sitter.so"),
        pathlib.Path("/usr/lib/libtree-sitter.so.0.26"),
    ]
    for candidate in candidates:
        if candidate is not None and candidate.exists():
            return candidate
    raise RuntimeError("tree-sitter runtime library path not found")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--valid-manifest", required=True, type=pathlib.Path)
    parser.add_argument("--core-probe-bin", required=True, type=pathlib.Path)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    parser.add_argument("--work-dir", type=pathlib.Path, default=ROOT / ".cache/qualification")
    args = parser.parse_args(argv)
    manifest = json.loads(args.valid_manifest.read_text(encoding="utf-8"))
    if not args.core_probe_bin.is_file():
        raise RuntimeError(f"missing Core memory probe binary: {args.core_probe_bin}")
    args.work_dir.mkdir(parents=True, exist_ok=True)
    harness_bin = args.work_dir / "tree_sitter_memory_harness"
    compiler = "/usr/sbin/gcc" if pathlib.Path("/usr/sbin/gcc").exists() else "gcc"
    compiled = subprocess.run(
        [compiler, "-O2", "-std=c11", str(HARNESS_SOURCE), "-o", str(harness_bin), "-ldl"],
        capture_output=True,
        text=True,
    )
    if compiled.returncode != 0:
        raise RuntimeError(f"harness compile failed: {compiled.stderr.strip()}")
    compiler_version = subprocess.run(
        [compiler, "--version"], capture_output=True, text=True, check=True
    ).stdout.splitlines()[0]
    extractor = TreeSitterDeclarations()
    runtime = runtime_library()
    valid_base = args.valid_manifest.parent / "valid"
    report_languages: dict[str, dict] = {}
    used_grammars: dict[str, str] = {}
    for language in sorted(manifest["languages"]):
        paths = [valid_base / entry["path"] for entry in manifest["languages"][language]["files"]]
        core_out = args.work_dir / f"memory-core-{language}.json"
        result = subprocess.run(
            [
                str(args.core_probe_bin),
                str(args.valid_manifest),
                language,
                str(core_out),
            ],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            raise RuntimeError(f"Core memory probe failed for {language}: {result.stderr.strip()}")
        core = json.loads(core_out.read_text(encoding="utf-8"))
        lib_name, symbol, _key = BENCH_LANG_CONFIG[language]
        grammar_path = extractor.tslib_dir / lib_name
        if not grammar_path.is_file():
            raise RuntimeError(f"missing pinned grammar library: {grammar_path}")
        digest = sha256_file(grammar_path)
        expected = extractor.pins["tree_sitter_libs"].get(lib_name)
        if digest != expected:
            raise RuntimeError(f"pinned grammar hash mismatch: {lib_name}")
        used_grammars[lib_name] = digest
        ts_result = subprocess.run(
            [str(harness_bin), str(runtime), str(grammar_path), symbol, *[str(p) for p in paths]],
            capture_output=True,
            text=True,
        )
        if ts_result.returncode != 0:
            raise RuntimeError(
                f"Tree-sitter memory harness failed for {language}: {ts_result.stderr.strip()}"
            )
        ts = json.loads(ts_result.stdout)
        core_delta = int(core["peak_delta_kib"])
        ts_delta = int(ts["peak_delta_kib"])
        ratio = core_delta / ts_delta if ts_delta > 0 else None
        report_languages[language] = {
            "files": int(core["files"]),
            "bytes": int(core["bytes"]),
            "core": core,
            "tree_sitter": ts,
            "peak_delta_ratio": ratio,
            "meets_mandatory_preflight": ratio is not None and ratio <= 1.0,
        }
    output = {
        "schema_version": 1,
        "tool": "gate_e_memory.py",
        "formal_status": "NOT_MEASURED",
        "valid_manifest_sha256": sha256_file(args.valid_manifest),
        "runtime_sha256": sha256_file(runtime),
        "grammar_libs": dict(sorted(used_grammars.items())),
        "harness_source_sha256": sha256_file(HARNESS_SOURCE),
        "harness_sha256": sha256_file(harness_bin),
        "compiler": compiler_version,
        "workload": "retained_trees_all_valid_files_one_language_per_process_hwm_delta",
        "note": (
            "Exposed/development Gate E memory preflight only. Reports process "
            "VmHWM delta for retaining all trees of a language; allocator/process "
            "boundary and formal workload freeze remain required for formal PASS."
        ),
        "languages": report_languages,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({
        "out": str(args.out),
        "sha256": sha256_file(args.out),
        "formal_status": "NOT_MEASURED",
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
