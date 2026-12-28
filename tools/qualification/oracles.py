#!/usr/bin/env python3
"""Independent syntax-oracle adapters pinned by ORACLE-PINS.json.

Adapters return a stable JSON-able result per file:
  {"status": "valid"|"invalid"|"abstain", "diagnostics": [...], ...}
They are intended for holdout qualification only and never call DS output.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import shutil
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PINS = HERE / "ORACLE-PINS.json"


def load_pins() -> dict:
    doc = json.loads(PINS.read_text())
    for name, entry in doc.get("commands", {}).items():
        path = entry.get("path")
        if not path or not pathlib.Path(path).exists():
            raise RuntimeError(f"pinned oracle missing: {name}")
    return doc


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _run(argv: list[str], timeout: int = 60) -> tuple[int, str, str]:
    proc = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    return proc.returncode, proc.stdout, proc.stderr


def _result(status: str, diagnostics: list[str], **extra) -> dict:
    return {"status": status, "diagnostics": diagnostics[:20], **extra}


def oracle_python(paths: list[str]) -> dict[str, dict]:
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
    rc, out, err = _run([shutil.which("python3") or "python3", "-c", code, *paths])
    if rc != 0:
        return {p: _result("abstain", [err.strip() or "oracle_failed"]) for p in paths}
    result = {}
    for line in out.splitlines():
        p, status, diagnostics = json.loads(line)
        result[p] = _result(status, diagnostics)
    return result


def oracle_javascript(paths: list[str]) -> dict[str, dict]:
    node = shutil.which("node") or "node"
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


def oracle_typescript(paths: list[str]) -> dict[str, dict]:
    pins = load_pins()
    ts_lib = pins["files"]["typescript_package_json"]["path"]
    ts_root = pathlib.Path(ts_lib).parent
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
    node = shutil.which("node") or "node"
    rc, out, err = _run([node, "-e", script, str(ts_root), *paths], timeout=120)
    if rc != 0:
        return {p: _result("abstain", [err.strip() or "oracle_failed"]) for p in paths}
    return {
        item["p"]: _result(item["status"], item.get("diagnostics", []))
        for item in json.loads(out)
    }


def oracle_java(paths: list[str]) -> dict[str, dict]:
    result = {}
    java = shutil.which("java") or "java"
    oracle = str(ROOT / "tools/java_parse_oracle.java")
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


def oracle_go(paths: list[str]) -> dict[str, dict]:
    gofmt = shutil.which("gofmt") or "gofmt"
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


def oracle_rust(paths: list[str]) -> dict[str, dict]:
    rustfmt = shutil.which("rustfmt") or "rustfmt"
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


def oracle_c_family(language: str, paths: list[str]) -> dict[str, dict]:
    compiler = shutil.which("clang") or "clang"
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


def oracle_node_script(script_path: str, paths: list[str]) -> dict[str, dict]:
    node = shutil.which("node") or "node"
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


def oracle_csharp(paths: list[str]) -> dict[str, dict]:
    pins = load_pins()
    csc = pins["files"]["csharp_csc_dll"]["path"]
    ref_runtime = pathlib.Path(pins["files"]["csharp_ref_system_runtime"]["path"])
    refs = sorted(str(path) for path in ref_runtime.parent.glob("*.dll"))
    dotnet = shutil.which("dotnet") or "dotnet"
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
        return oracle_python(paths)
    if language == "javascript":
        return oracle_javascript(paths)
    if language == "typescript":
        return oracle_typescript(paths)
    if language == "java":
        return oracle_java(paths)
    if language == "go":
        return oracle_go(paths)
    if language == "rust":
        return oracle_rust(paths)
    if language in ("c", "cpp"):
        return oracle_c_family(language, paths)
    if language == "vue":
        return oracle_node_script(str(ROOT / "tools/vue_parse_oracle.mjs"), paths)
    if language == "svelte":
        return oracle_node_script(str(ROOT / "tools/svelte_parse_oracle.mjs"), paths)
    if language == "csharp":
        return oracle_csharp(paths)
    raise ValueError(f"unknown language {language}")
