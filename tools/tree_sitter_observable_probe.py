#!/usr/bin/env python3
"""Compare real-world fixtures across generated frontends and Tree-sitter.

Builds local Tree-sitter JavaScript/Python parser shared libraries from the
cached grammar crates (or uses --ts-libs DIR), runs `tree-sitter parse
--json-summary`, runs the repository observable probe, and writes a comparison.
This is a manual qualification tool; it is not part of tools/check.sh.
"""

import argparse
import glob
import json
import os
import pathlib
import shutil
import subprocess
import sys


def find_grammar_dir(name: str) -> pathlib.Path:
    pattern = os.path.expanduser(
        f"~/.cargo/registry/src/*/tree-sitter-{name}-*/src"
    )
    matches = sorted(glob.glob(pattern))
    if not matches:
        raise SystemExit(f"missing cached tree-sitter-{name} grammar source")
    return pathlib.Path(matches[-1])


def build_library(name: str, libs_dir: pathlib.Path) -> pathlib.Path:
    library = libs_dir / f"libtree-sitter-{name}.so"
    if library.exists():
        return library
    source = find_grammar_dir(name)
    command = [
        "cc",
        "-shared",
        "-fPIC",
        "-O2",
        f"-I{source}",
        str(source / "parser.c"),
        str(source / "scanner.c"),
        "-o",
        str(library),
    ]
    subprocess.run(command, check=True)
    return library


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--ts-libs", type=pathlib.Path, default=None)
    parser.add_argument("--out", type=pathlib.Path, default=None)
    parser.add_argument("files", nargs="+", type=pathlib.Path)
    args = parser.parse_args()
    cli = shutil.which("tree-sitter")
    if cli is None:
        raise SystemExit("tree-sitter CLI not found")
    libs_dir = args.ts_libs or pathlib.Path("/tmp/code-outline-tree-sitter-libs")
    libs_dir.mkdir(parents=True, exist_ok=True)
    libraries = {
        "javascript": build_library("javascript", libs_dir),
        "python": build_library("python", libs_dir),
    }
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)

    ts_rows = []
    for path in args.files:
        language = {"js": "javascript", "py": "python"}.get(path.suffix.lstrip("."))
        if language is None:
            continue
        command = [
            cli,
            "parse",
            "--json-summary",
            "-l",
            str(libraries[language]),
            "--lang-name",
            language,
            str(path),
        ]
        completed = subprocess.run(command, capture_output=True, text=True, check=False)
        try:
            payload = json.loads(completed.stdout)
            summary = payload["parse_summaries"][0]
            duration = summary["duration"]
            ts_rows.append(
                {
                    "file": str(path),
                    "language": language,
                    "successful": bool(summary["successful"]),
                    "duration_ns": duration["secs"] * 1_000_000_000
                    + duration["nanos"],
                    "bytes": summary["bytes"],
                    "exit": completed.returncode,
                }
            )
        except (KeyError, IndexError, json.JSONDecodeError):
            ts_rows.append(
                {
                    "file": str(path),
                    "language": language,
                    "successful": False,
                    "duration_ns": None,
                    "bytes": path.stat().st_size,
                    "exit": completed.returncode,
                    "stderr": completed.stderr[-2000:],
                }
            )

    probe = subprocess.run(
        [
            "cargo",
            "run",
            "--quiet",
            "--release",
            "--features",
            "grammar-dev",
            "--example",
            "real_world_observable_probe",
            "--",
            *(str(path) for path in args.files),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    observations = []
    for line in probe.stderr.splitlines():
        if not line.startswith("obs\t"):
            continue
        fields = line.split("\t")
        if len(fields) >= 13:
            observations.append(
                {
                    "file": fields[1],
                    "language": fields[2],
                    "plan": fields[3],
                    "status": fields[4],
                    "diagnostics": int(fields[5]),
                    "nodes": int(fields[6]),
                    "tokens": int(fields[7]),
                    "steps": int(fields[8]),
                    "projection_cuts": int(fields[9]),
                    "lossless": fields[10] == "true",
                    "schema": fields[11] == "true",
                    "yield_exact": fields[12] == "true",
                }
            )
    if probe.returncode != 0:
        print(probe.stderr, file=sys.stderr)
        return probe.returncode

    by_file = {}
    for row in observations:
        by_file.setdefault(row["file"], {})[row["plan"]] = row
    comparison = []
    print(
        "file\tlanguage\tts_ok\tfull_status\tfull_diag\tfull_lossless\toutline_status\toutline_cuts"
    )
    for ts in ts_rows:
        full = by_file.get(ts["file"], {}).get("FullSyntax", {})
        outline = by_file.get(ts["file"], {}).get("Outline", {})
        comparison.append({"tree_sitter": ts, "generated": by_file.get(ts["file"], {})})
        print(
            "\t".join(
                [
                    ts["file"],
                    ts["language"],
                    str(ts["successful"]).lower(),
                    full.get("status", "error"),
                    str(full.get("diagnostics", "-")),
                    str(full.get("lossless", False)).lower(),
                    outline.get("status", "error"),
                    str(outline.get("projection_cuts", "-")),
                ]
            )
        )
    if args.out:
        (args.out / "tree_sitter_summary.json").write_text(
            json.dumps(ts_rows, indent=2) + "\n"
        )
        (args.out / "generated_observables.json").write_text(
            json.dumps(observations, indent=2) + "\n"
        )
        (args.out / "comparison.json").write_text(
            json.dumps(comparison, indent=2) + "\n"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
