#!/usr/bin/env python3
"""Reproducible Phase 12 qualification harness.

Captures host/process state before/after every child measurement, preserves raw
stdout/stderr/GNU-time receipts, and writes SHA256SUMS. It never modifies source
code. Run from the repository root after the predeclared methodology exists.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import os
import resource
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_DEFAULT = ROOT / ".cache/code-parser-20261215/phase12-20261217/receipts"
BIN_DIR = ROOT / "target/release/examples"

def utc_now() -> str:
    return dt.datetime.now(dt.timezone.utc).isoformat()

def read_kv(path: str, keys: list[str]) -> list[str]:
    try:
        text = Path(path).read_text(errors="replace")
    except OSError:
        return []
    lines = []
    for line in text.splitlines():
        for key in keys:
            if line.startswith(key):
                lines.append(line)
                break
    return lines

def host_state() -> str:
    lines = [f"timestamp_utc={utc_now()}"]
    try:
        lines.append("loadavg=" + Path("/proc/loadavg").read_text().strip())
    except OSError:
        pass
    lines.extend(read_kv("/proc/meminfo", [
        "MemTotal:", "MemFree:", "MemAvailable:", "Buffers:", "Cached:",
        "SwapCached:", "Active:", "Inactive:", "SwapTotal:", "SwapFree:",
    ]))
    try:
        lines.extend("pressure_memory." + x for x in Path("/proc/pressure/memory").read_text().splitlines())
    except OSError:
        pass
    for cpu_glob in sorted(Path("/sys/devices/system/cpu").glob("cpu[0-9]*/cpufreq/scaling_governor")):
        try:
            lines.append(f"governor.{cpu_glob.parent.name}={cpu_glob.read_text().strip()}")
            break
        except OSError:
            pass
    try:
        lines.append("sched_getaffinity=" + ",".join(map(str, sorted(os.sched_getaffinity(0)))))
    except (AttributeError, OSError):
        pass
    try:
        ps = subprocess.check_output(
            ["ps", "-eo", "pid,pcpu,pmem,rss,vsz,comm,args", "--sort=-pcpu"],
            text=True,
            stderr=subprocess.DEVNULL,
        )
        lines.extend("top_process=" + line for line in ps.splitlines()[:13])
    except Exception:
        pass
    try:
        df = subprocess.check_output(["df", "-h", str(ROOT)], text=True, stderr=subprocess.DEVNULL)
        lines.extend("disk=" + line for line in df.splitlines()[:2])
    except Exception:
        pass
    return "\n".join(lines) + "\n"

def pick_cpu() -> int | None:
    try:
        cpus = sorted(os.sched_getaffinity(0))
    except (AttributeError, OSError):
        return None
    if not cpus:
        return None
    return 19 if 19 in cpus else cpus[-1]

def run_logged(cmd: list[str], cwd: Path, log_prefix: Path, cpu: int | None,
               limit_as: int | None = None) -> int:
    wrapper = ["/usr/bin/time", "-v", "-o", str(log_prefix) + ".time.txt"]
    actual = cmd
    if cpu is not None and shutil.which("taskset"):
        actual = ["taskset", "-c", str(cpu)] + actual
    complete = wrapper + actual
    (log_prefix.parent).mkdir(parents=True, exist_ok=True)
    with open(str(log_prefix) + ".stdout.txt", "wb") as out, open(str(log_prefix) + ".stderr.txt", "wb") as err:
        preexec = None
        if limit_as is not None:
            def preexec() -> None:
                resource.setrlimit(resource.RLIMIT_AS, (limit_as, limit_as))
        env = os.environ.copy()
        env.setdefault("RUST_BACKTRACE", "0")
        try:
            proc = subprocess.Popen(complete, cwd=str(cwd), stdout=out, stderr=err,
                                    preexec_fn=preexec, env=env)
            return proc.wait()
        except Exception as exc:
            err.write(f"spawn_error={exc}\n".encode())
            return 127

def case_commands() -> list[tuple[str, list[str], int | None]]:
    cases: list[tuple[str, list[str], int | None]] = []
    perf = str(BIN_DIR / "core_perf_probe")
    e1 = str(BIN_DIR / "e1_gate2_probe")

    # E1 Gate 2 table construction/codegen for all six grammars and both algorithms.
    for grammar in ["js_subset", "python_subset", "lr1_not_lalr1", "glr_dangling_else", "glr_ambiguous_expr", "nullable_delayed"]:
        for algo in ["lalr1", "canonical_lr1"]:
            cases.append((
                f"e1_table__{grammar}__{algo}",
                [e1, "--mode", "table", "--grammar", grammar, "--algo", algo],
                None,
            ))
    # E1 Gate 2 parse throughput and malformed recovery on both model languages.
    for language in ["js_subset", "python_subset"]:
        for algo in ["lalr1", "canonical_lr1"]:
            cases.append((
                f"e1_parse__{language}__{algo}__u256",
                [e1, "--mode", "parse", "--language", language, "--algo", algo,
                 "--units", "256", "--repeats", "5"],
                None,
            ))
    for fixture in ["glr_dangling_else", "glr_ambiguous_expr"]:
        cases.append((
            f"e1_glr__{fixture}",
            [e1, "--mode", "glr", "--fixture", fixture],
            None,
        ))

    # Baseline parse throughput/memory and scaling on deterministic JS/Python corpora.
    for lang in ["js", "python"]:
        for units in ["64", "256", "512"]:
            cases.append((
                f"perf_parse__{lang}__full__u{units}",
                [perf, "parse-workload", "--lang", lang, "--plan", "full",
                 "--units", units, "--repeats", "3"],
                None,
            ))
        cases.append((
            f"perf_parse__{lang}__outline__u512",
            [perf, "parse-workload", "--lang", lang, "--plan", "outline",
             "--units", "512", "--repeats", "3"],
            None,
        ))
        cases.append((
            f"perf_memory_churn__{lang}__u256",
            [perf, "memory-churn", "--lang", lang, "--units", "256", "--cycles", "12"],
            None,
        ))

    # Incremental qualification traces (7 classes) across both languages.
    for lang in ["js", "python"]:
        cases.extend([
            (f"inc__{lang}__T1_inplace__u512", [perf, "incremental-trace", "--trace", "T1", "--lang", lang, "--units", "512", "--edits", "500"], None),
            (f"inc__{lang}__T2_alternating__u512", [perf, "incremental-trace", "--trace", "T2", "--lang", lang, "--units", "512", "--edits", "500"], None),
            (f"inc__{lang}__T3_boundary__u64", [perf, "incremental-trace", "--trace", "T3", "--lang", lang, "--units", "64", "--edits", "500"], None),
            (f"inc__{lang}__T4_delete_most__u64", [perf, "incremental-trace", "--trace", "T4", "--lang", lang, "--units", "64"], None),
            (f"inc__{lang}__T5_undo_redo__u64", [perf, "incremental-trace", "--trace", "T5", "--lang", lang, "--units", "64", "--edits", "2000"], None),
            (f"inc__{lang}__T6_retain_snapshots__u64", [perf, "incremental-trace", "--trace", "T6", "--lang", lang, "--units", "64", "--edits", "1000"], None),
            (f"inc__{lang}__T7_retain_one_old__u64", [perf, "incremental-trace", "--trace", "T7", "--lang", lang, "--units", "64", "--edits", "1000"], None),
        ])
    cases.append((
        "inc__js__T6_long_history__u32__e10000",
        [perf, "incremental-trace", "--trace", "T6", "--lang", "js", "--units", "32", "--edits", "10000"],
        None,
    ))

    # Hardware ceiling under a 2 GiB address-space cap.
    limit_as = 2 * 1024 * 1024 * 1024
    for lang in ["js", "python"]:
        for units in ["2048", "8192", "16384"]:
            cases.append((
                f"ceiling__{lang}__full__u{units}__as2g",
                [perf, "parse-workload", "--lang", lang, "--plan", "full",
                 "--units", units, "--repeats", "1"],
                limit_as,
            ))
    return cases

def sha256sums(directory: Path) -> None:
    lines = []
    for path in sorted(directory.rglob("*")):
        if path.is_file() and path.name != "SHA256SUMS.txt":
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            lines.append(f"{digest}  {path.relative_to(directory)}")
    (directory / "SHA256SUMS.txt").write_text("\n".join(lines) + "\n")

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=None)
    ap.add_argument("--only", default="")
    ap.add_argument("--skip-build", action="store_true")
    args = ap.parse_args()
    out = Path(args.out) if args.out else OUT_DEFAULT / dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    out.mkdir(parents=True, exist_ok=True)
    cpu = pick_cpu()
    (out / "host_before.txt").write_text(host_state())
    (out / "environment.txt").write_text(
        f"python={sys.version}\nroot={ROOT}\ncpu_pin={cpu}\n"
        f"rustc={subprocess.check_output(['rustc', '--version'], text=True).strip()}\n"
        f"cargo={subprocess.check_output(['cargo', '--version'], text=True).strip()}\n"
        f"tree_sitter_pin=e1cd46a8f2b029821a8bbd049b56d436bf37ce37\n"
        f"started_utc={utc_now()}\n"
    )
    if not args.skip_build:
        build_dir = out / "build"
        build_dir.mkdir(parents=True, exist_ok=True)
        commands = [
            ("build_core_perf", ["cargo", "build", "--release", "--example", "core_perf_probe"]),
            ("build_e1_gate2", ["cargo", "build", "--release", "--features", "grammar-dev", "--example", "e1_gate2_probe"]),
            ("build_e1_qualification", ["cargo", "build", "--release", "--features", "grammar-dev", "--example", "e1_qualification"]),
        ]
        (build_dir / "commands.txt").write_text("\n".join(" ".join(c) for _, c in commands) + "\n")
        for name, cmd in commands:
            (build_dir / f"{name}.host_before.txt").write_text(host_state())
            rc = run_logged(cmd, ROOT, build_dir / name, cpu=None)
            (build_dir / f"{name}.exit.txt").write_text(str(rc) + "\n")
            (build_dir / f"{name}.host_after.txt").write_text(host_state())
            if rc != 0:
                print(f"build failed: {name} rc={rc}", file=sys.stderr)
                return 1
    manifest = out / "manifest.tsv"
    with manifest.open("w") as mf:
        mf.write("case\texit\thost_before_utc\thost_after_utc\tstdout\tstderr\ttime\n")
        for name, cmd, limit_as in case_commands():
            if args.only and args.only not in name:
                continue
            case_dir = out / name
            case_dir.mkdir(parents=True, exist_ok=True)
            (case_dir / "command.txt").write_text(
                " ".join(cmd) + (f"\nlimit_as={limit_as}\n" if limit_as else "\n")
            )
            (case_dir / "host_before.txt").write_text(host_state())
            before_utc = utc_now()
            rc = run_logged([str(Path(cmd[0])), *cmd[1:]], ROOT, case_dir / "run", cpu=cpu, limit_as=limit_as)
            after_utc = utc_now()
            (case_dir / "exit.txt").write_text(str(rc) + "\n")
            (case_dir / "host_after.txt").write_text(host_state())
            mf.write(f"{name}\t{rc}\t{before_utc}\t{after_utc}\t"
                     f"{name}/run.stdout.txt\t{name}/run.stderr.txt\t{name}/run.time.txt\n")
            mf.flush()
            print(f"[{rc}] {name}", flush=True)
            if rc != 0:
                print(f"case failed: {name}; see {case_dir}", file=sys.stderr)
    (out / "host_after.txt").write_text(host_state())
    sha256sums(out)
    print(f"receipts={out}", flush=True)
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
