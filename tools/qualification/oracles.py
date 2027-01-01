#!/usr/bin/env python3
"""Independent syntax-oracle adapters pinned by ORACLE-PINS.json.

Adapters return a stable JSON-able result per file:
  {"status": "valid"|"invalid"|"abstain", "diagnostics": [...], ...}
They are intended for holdout qualification only and never call DS output.
"""
from __future__ import annotations

import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
from functools import lru_cache

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PINS = HERE / "ORACLE-PINS.json"


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


@lru_cache(maxsize=64)
def _matches_pinned_hash_cached(
    path: str,
    expected_hash: str,
    _device: int,
    _inode: int,
    _size: int,
    _modified_ns: int,
    _changed_ns: int,
) -> bool:
    return sha256(pathlib.Path(path)) == expected_hash


def _matches_pinned_hash(path: str, expected_hash: str) -> bool:
    stat = pathlib.Path(path).stat()
    return _matches_pinned_hash_cached(
        path,
        expected_hash,
        stat.st_dev,
        stat.st_ino,
        stat.st_size,
        stat.st_mtime_ns,
        stat.st_ctime_ns,
    )


def _fnm_node_candidates(version: str) -> list[pathlib.Path]:
    if not version.startswith("v"):
        return []
    home = pathlib.Path.home()
    data_home = pathlib.Path(os.environ.get("XDG_DATA_HOME", home / ".local/share"))
    roots = []
    if os.environ.get("FNM_DIR"):
        roots.append(pathlib.Path(os.environ["FNM_DIR"]))
    roots.extend((data_home / "fnm", home / ".fnm"))
    return [
        root / "node-versions" / version / "installation" / "bin" / "node"
        for root in dict.fromkeys(roots)
    ]


def resolve_pinned_command(
    name: str,
    entry: dict,
    *,
    which=shutil.which,
    fnm_roots: list[pathlib.Path] | None = None,
) -> str:
    pinned_path = entry.get("path")
    expected_hash = entry.get("sha256")
    if not pinned_path or not expected_hash:
        raise RuntimeError(f"pinned oracle missing path or hash: {name}")

    recorded = pathlib.Path(pinned_path)
    candidates = [recorded] if recorded.exists() else []
    path_candidate = which(recorded.name)
    if path_candidate:
        candidates.append(pathlib.Path(path_candidate))
    if name == "node":
        roots = fnm_roots
        if roots is None:
            candidates.extend(_fnm_node_candidates(entry.get("version", "")))
        else:
            candidates.extend(
                root / "node-versions" / entry.get("version", "") / "installation" / "bin" / "node"
                for root in roots
            )
    candidates = list(dict.fromkeys(candidates))

    seen = set()
    recorded_mismatch = None
    for candidate in candidates:
        try:
            resolved = candidate.resolve(strict=True)
        except OSError:
            continue
        if resolved in seen:
            continue
        seen.add(resolved)
        if not resolved.is_file() or not os.access(resolved, os.X_OK):
            continue
        if _matches_pinned_hash(str(resolved), expected_hash):
            # Verify the target bytes but invoke through the candidate path so
            # symlink shims (for example rustup's rustfmt) retain their tool name.
            return str(candidate)
        if candidate == recorded:
            try:
                recorded_mismatch = sha256(resolved)
            except OSError:
                recorded_mismatch = "unavailable"

    attempted = ", ".join(str(path) for path in candidates) or str(recorded)
    if recorded_mismatch is not None:
        raise RuntimeError(
            f"pinned oracle hash mismatch: {name} expected {expected_hash}, "
            f"got {recorded_mismatch}; tried {attempted}"
        )
    raise RuntimeError(
        f"pinned oracle unavailable with expected hash: {name} ({expected_hash}); tried {attempted}"
    )


def load_pins() -> dict:
    return json.loads(PINS.read_text())


def _command(pins: dict, name: str) -> str:
    entry = pins["commands"][name]
    if "_resolved_path" not in entry:
        entry["_resolved_path"] = resolve_pinned_command(name, entry)
    return entry["_resolved_path"]


def resolve_pinned_file(name: str, entry: dict) -> str:
    raw_path = entry.get("path")
    expected_hash = entry.get("sha256")
    if not raw_path or not expected_hash:
        raise RuntimeError(f"pinned oracle file missing path or hash: {name}")
    path = pathlib.Path(raw_path)
    try:
        resolved = path.resolve(strict=True)
    except OSError as error:
        raise RuntimeError(f"pinned oracle file unavailable: {name} ({path})") from error
    if not resolved.is_file():
        raise RuntimeError(f"pinned oracle file unavailable: {name} ({path})")
    if not _matches_pinned_hash(str(resolved), expected_hash):
        actual_hash = sha256(resolved)
        raise RuntimeError(
            f"pinned oracle file hash mismatch: {name} expected {expected_hash}, got {actual_hash}"
        )
    return str(resolved)


def _file(pins: dict, name: str) -> str:
    entry = pins["files"][name]
    if "_resolved_path" not in entry:
        entry["_resolved_path"] = resolve_pinned_file(name, entry)
    return entry["_resolved_path"]


def _run(argv: list[str], timeout: int = 60) -> tuple[int, str, str]:
    proc = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    return proc.returncode, proc.stdout, proc.stderr


def _result(status: str, diagnostics: list[str], **extra) -> dict:
    return {"status": status, "diagnostics": diagnostics[:20], **extra}


def oracle_python(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    code = (
        "import ast,sys,json\n"
        "for p in sys.argv[1:]:\n"
        "  try:\n"
        "    ast.parse(open(p, encoding='utf-8').read(), filename=p)\n"
        "    print(json.dumps([p, 'valid', []]))\n"
        "  except SyntaxError as e:\n"
        "    print(json.dumps([p, 'invalid', [f'syntax_error:{e.lineno}:{e.msg}']]))\n"
        "  except Exception as e:\n"
        "    print(json.dumps([p, 'abstain', [str(e)]]))\n"
    )
    rc, out, err = _run([_command(pins, "python"), "-c", code, *paths])
    if rc != 0:
        return {p: _result("abstain", [err.strip() or "oracle_failed"]) for p in paths}
    result = {}
    for line in out.splitlines():
        p, status, diagnostics = json.loads(line)
        result[p] = _result(status, diagnostics)
    return result


def oracle_javascript(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    node = _command(pins, "node")
    result = {}
    for path in paths:
        rc, out, err = _run([node, "--check", path])
        if rc == 0:
            result[path] = _result("valid", [])
        elif err.strip() or out.strip():
            result[path] = _result(
                "invalid",
                [line for line in (out + "\n" + err).splitlines() if line.strip()],
            )
        else:
            result[path] = _result("abstain", ["no_diagnostic"])
    return result


def oracle_typescript(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    ts_root = pathlib.Path(_file(pins, "typescript_package_json")).parent
    ts_lib = ts_root / "lib/typescript.js"
    library_hash = pins["files"]["svelte_oracle_typescript_lib"]["sha256"]
    if not ts_lib.is_file() or not _matches_pinned_hash(str(ts_lib.resolve()), library_hash):
        raise RuntimeError(f"pinned TypeScript library hash mismatch: {ts_lib}")
    script = (
        "const ts=require(process.argv[1]); const fs=require('fs'); const out=[];\n"
        "for (const p of process.argv.slice(2)) {\n"
        "  const text=fs.readFileSync(p,'utf8');\n"
        "  const sf=ts.createSourceFile(p,text,ts.ScriptTarget.Latest,true);\n"
        "  const diags=(sf.parseDiagnostics||[]).map(d=>`syntax:${d.start}:${ts.flattenDiagnosticMessageText(d.messageText,' ')}`);\n"
        "  out.push({p,status:diags.length?'invalid':'valid',diagnostics:diags});\n"
        "}\n"
        "console.log(JSON.stringify(out));\n"
    )
    node = _command(pins, "node")
    rc, out, err = _run([node, "-e", script, str(ts_lib), *paths], timeout=120)
    if rc != 0:
        return {p: _result("abstain", [err.strip() or "oracle_failed"]) for p in paths}
    return {
        item["p"]: _result(item["status"], item.get("diagnostics", []))
        for item in json.loads(out)
    }


def oracle_java(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    result = {}
    java = _command(pins, "java")
    oracle = _file(pins, "repo_java_oracle")
    for path in paths:
        rc, out, err = _run([java, oracle, path])
        if rc == 0 and out.startswith("OK "):
            result[path] = _result("valid", [])
        elif out.startswith("FAIL ") or err.strip():
            result[path] = _result(
                "invalid",
                [line.strip() for line in (out + "\n" + err).splitlines() if line.strip()][:20],
            )
        else:
            result[path] = _result("abstain", [f"exit:{rc}"])
    return result


def oracle_go(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    gofmt = _command(pins, "gofmt")
    result = {}
    for path in paths:
        rc, out, err = _run([gofmt, "-e", path])
        if rc == 0:
            result[path] = _result("valid", [])
        else:
            result[path] = _result(
                "invalid",
                [line for line in err.splitlines() if line.strip()],
            )
    return result


def oracle_rust(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    rustfmt = _command(pins, "rustfmt")
    result = {}
    for path in paths:
        rc, out, err = _run([rustfmt, "--emit", "stdout", "--edition", "2024", "--config", "skip_children=true", path])
        if rc == 0:
            result[path] = _result("valid", [])
        else:
            result[path] = _result(
                "invalid",
                [line for line in err.splitlines() if "error" in line.lower()][:20]
                or [f"rustfmt_exit:{rc}"],
            )
    return result


def oracle_c_family(
    language: str, paths: list[str], pins: dict | None = None
) -> dict[str, dict]:
    pins = pins or load_pins()
    compiler = _command(pins, "clang")
    std = "-std=c11" if language == "c" else "-std=c++20"
    lang = "c" if language == "c" else "c++"
    result = {}
    for path in paths:
        rc, out, err = _run(
            [compiler, "-fsyntax-only", "-x", lang, std, "-Wno-everything", path],
            timeout=60,
        )
        if rc == 0:
            result[path] = _result("valid", [])
        else:
            lines = [line for line in err.splitlines() if "error:" in line]
            syntax_markers = (
                "expected",
                "unexpected",
                "invalid",
                "missing terminating",
                "unterminated",
                "extraneous",
                "stray",
                "unclosed",
                "empty character",
                "character too large",
                "hex escape",
                "octal escape",
                "unicode escape",
            )
            syntax = [
                line for line in lines
                if any(marker in line.lower() for marker in syntax_markers)
                and "file not found" not in line
                and "No such file" not in line
            ]
            if syntax:
                result[path] = _result("invalid", syntax[:20])
            elif lines:
                result[path] = _result(
                    "abstain", lines[:20], reason="missing_include_or_semantic"
                )
            else:
                result[path] = _result("abstain", [f"exit:{rc}"])
    return result


def oracle_node_script(
    script_path: str,
    paths: list[str],
    pins: dict | None = None,
    pinned_file: str | None = None,
) -> dict[str, dict]:
    pins = pins or load_pins()
    node = _command(pins, "node")
    if pinned_file is not None:
        script_path = _file(pins, pinned_file)
    result = {}
    for path in paths:
        rc, out, err = _run([node, script_path, path], timeout=120)
        if rc == 0 and out.startswith("OK "):
            result[path] = _result("valid", [])
        elif out.startswith("FAIL ") or err.strip():
            result[path] = _result(
                "invalid",
                [line.strip() for line in (out + "\n" + err).splitlines() if line.strip()][:20],
            )
        else:
            result[path] = _result("abstain", [f"exit:{rc}"])
    return result


def oracle_csharp(paths: list[str], pins: dict | None = None) -> dict[str, dict]:
    pins = pins or load_pins()
    csc = _file(pins, "csharp_csc_dll")
    ref_runtime = pathlib.Path(_file(pins, "csharp_ref_system_runtime"))
    refs = sorted(str(path) for path in ref_runtime.parent.glob("*.dll"))
    dotnet = _command(pins, "dotnet")
    result = {}
    tmp_root = ROOT / ".cache/wave8/tmp"
    tmp_root.mkdir(parents=True, exist_ok=True)
    for path in paths:
        with tempfile.TemporaryDirectory(dir=tmp_root) as tmp:
            out = pathlib.Path(tmp) / "oracle.dll"
            argv = [dotnet, csc, "-nologo", "-t:library", f"-out:{out}"]
            argv.extend(f"-r:{ref}" for ref in refs)
            argv.append(path)
            rc, stdout, stderr = _run(argv, timeout=120)
            text = (stdout + "\n" + stderr).splitlines()
            errors = [line.strip() for line in text if ": error CS" in line]
            if rc == 0 and not errors:
                result[path] = _result("valid", [])
            elif errors:
                parse_codes = {
                    1001, 1002, 1003, 1009, 1010, 1012, 1018, 1022, 1026, 1031,
                    1035, 1039, 1040, 1056, 1513, 1514, 1519, 1525, 1547, 1646,
                    1733, 1738, 1739, 1740, 1741, 1742, 1743, 1744, 1745, 1746,
                    1747, 1748, 1749, 1750,
                }
                syntax = [
                    line for line in errors
                    if any(f"CS{code:04d}" in line for code in parse_codes)
                ]
                if syntax:
                    result[path] = _result("invalid", syntax[:20])
                else:
                    result[path] = _result(
                        "abstain", errors[:20], reason="project_reference_or_type_error"
                    )
            else:
                result[path] = _result(
                    "abstain", [line for line in text if line.strip()][:20], reason=f"exit:{rc}"
                )
    return result


def check(language: str, paths: list[str]) -> dict[str, dict]:
    pins = load_pins()
    if language == "python":
        return oracle_python(paths, pins)
    if language == "javascript":
        return oracle_javascript(paths, pins)
    if language == "typescript":
        return oracle_typescript(paths, pins)
    if language == "java":
        return oracle_java(paths, pins)
    if language == "go":
        return oracle_go(paths, pins)
    if language == "rust":
        return oracle_rust(paths, pins)
    if language in ("c", "cpp"):
        return oracle_c_family(language, paths, pins)
    if language == "vue":
        return oracle_node_script(
            str(ROOT / "tools/vue_parse_oracle.mjs"), paths, pins, "repo_vue_oracle"
        )
    if language == "svelte":
        return oracle_node_script(
            str(ROOT / "tools/svelte_parse_oracle.mjs"), paths, pins, "repo_svelte_oracle"
        )
    if language == "csharp":
        return oracle_csharp(paths, pins)
    raise ValueError(f"unknown language {language}")
