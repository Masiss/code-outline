#!/usr/bin/env python3
"""Gate E exposed/development comparison preflight against pinned Tree-sitter.

Runs the pinned Tree-sitter runtime/grammar libraries on the same valid files
and incremental edit sequences as `examples/gate_e_core_probe.rs`, joins the
timing receipts and reports per-language latency ratios. This is development
preflight evidence only: exact `(identifier) @id` capture equivalence and
optional malformed detection ratios are reported as preflight proxies, while
broader query equivalence, peak memory, grammar coverage and full recovery
quality remain explicit NOT_MEASURED and no formal Gate E PASS is claimed.
"""
from __future__ import annotations

import argparse
import ctypes
import ctypes.util
import hashlib
import json
import pathlib
import struct
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from tree_sitter_declarations import LANG_CONFIG, TreeSitterDeclarations, TSNode  # noqa: E402

BENCH_LANG_CONFIG = {
    **LANG_CONFIG,
    "vue": ("libtree_sitter_vue.so", "tree_sitter_vue", "vue"),
    "svelte": ("libtree_sitter_svelte.so", "tree_sitter_svelte", "svelte"),
}


class TSPoint(ctypes.Structure):
    _fields_ = [("row", ctypes.c_uint32), ("column", ctypes.c_uint32)]


class TSInputEdit(ctypes.Structure):
    _fields_ = [
        ("start_byte", ctypes.c_uint32),
        ("old_end_byte", ctypes.c_uint32),
        ("new_end_byte", ctypes.c_uint32),
        ("start_point", TSPoint),
        ("old_end_point", TSPoint),
        ("new_end_point", TSPoint),
    ]


class TSQueryCapture(ctypes.Structure):
    _fields_ = [("node", TSNode), ("index", ctypes.c_uint32)]


class TSQueryMatch(ctypes.Structure):
    _fields_ = [
        ("id", ctypes.c_uint32),
        ("pattern_index", ctypes.c_uint16),
        ("capture_count", ctypes.c_uint16),
        ("captures", ctypes.POINTER(TSQueryCapture)),
    ]


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def percentile(sorted_values: list[float], fraction: float) -> float:
    if not sorted_values:
        return 0.0
    index = int(-(-(len(sorted_values) - 1) * fraction // 1))
    return sorted_values[index]


def summarize_ns(samples_ns: list[int]) -> dict:
    ordered = sorted(float(value) for value in samples_ns)
    return {
        "samples": len(ordered),
        "p50_us": percentile(ordered, 0.50) / 1000.0,
        "p95_us": percentile(ordered, 0.95) / 1000.0,
    }


def char_to_byte(text: str, char_offset: int) -> int:
    if char_offset == 0:
        return 0
    encoded = text[:char_offset].encode("utf-8")
    return len(encoded)


def point_at(data: bytes, offset: int) -> TSPoint:
    prefix = data[:offset]
    row = prefix.count(b"\n")
    last_newline = prefix.rfind(b"\n")
    column = offset if last_newline < 0 else offset - last_newline - 1
    return TSPoint(row=row, column=column)


class TreeSitterBench:
    def __init__(self) -> None:
        self.extractor = TreeSitterDeclarations()
        self.lib = self.extractor.lib
        self.lib.ts_tree_edit.argtypes = [ctypes.c_void_p, ctypes.POINTER(TSInputEdit)]
        self.lib.ts_tree_edit.restype = None
        self.lib.ts_query_new.argtypes = [
            ctypes.c_void_p,
            ctypes.c_char_p,
            ctypes.c_uint32,
            ctypes.POINTER(ctypes.c_uint32),
            ctypes.POINTER(ctypes.c_uint32),
        ]
        self.lib.ts_query_new.restype = ctypes.c_void_p
        self.lib.ts_query_delete.argtypes = [ctypes.c_void_p]
        self.lib.ts_query_delete.restype = None
        self.lib.ts_query_cursor_new.argtypes = []
        self.lib.ts_query_cursor_new.restype = ctypes.c_void_p
        self.lib.ts_query_cursor_delete.argtypes = [ctypes.c_void_p]
        self.lib.ts_query_cursor_delete.restype = None
        self.lib.ts_query_cursor_exec.argtypes = [
            ctypes.c_void_p,
            ctypes.c_void_p,
            TSNode,
        ]
        self.lib.ts_query_cursor_exec.restype = None
        self.lib.ts_query_cursor_next_capture.argtypes = [
            ctypes.c_void_p,
            ctypes.POINTER(TSQueryMatch),
            ctypes.POINTER(ctypes.c_uint32),
        ]
        self.lib.ts_query_cursor_next_capture.restype = ctypes.c_bool

    def grammar(self, language: str):
        config = BENCH_LANG_CONFIG[language]
        lib_name, symbol, key = config
        if key not in self.extractor.grammar_libs:
            path = self.extractor.tslib_dir / lib_name
            if not path.is_file():
                raise RuntimeError(f"missing pinned grammar library: {path}")
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            expected = self.extractor.pins["tree_sitter_libs"].get(lib_name)
            if expected != digest:
                raise RuntimeError(f"pinned grammar hash mismatch: {lib_name}")
            grammar = ctypes.CDLL(str(path))
            grammar_fn = getattr(grammar, symbol)
            grammar_fn.restype = ctypes.c_void_p
            grammar_fn.argtypes = []
            language_ptr = grammar_fn()
            self.extractor.grammar_libs[key] = grammar
            self.extractor.grammar_hashes[lib_name] = digest
            setattr(grammar, "_language_ptr", language_ptr)
        grammar = self.extractor.grammar_libs[key]
        return getattr(grammar, "_language_ptr")

    def parser(self, language: str) -> int:
        parser = self.lib.ts_parser_new()
        if not parser:
            raise RuntimeError("tree-sitter parser allocation failed")
        if not self.lib.ts_parser_set_language(parser, self.grammar(language)):
            self.lib.ts_parser_delete(parser)
            raise RuntimeError(f"incompatible tree-sitter language {language}")
        return parser

    def parse(self, parser: int, data: bytes, old_tree=None) -> int:
        tree = self.lib.ts_parser_parse_string(parser, old_tree, data, len(data))
        if not tree:
            raise RuntimeError("tree-sitter parse returned null")
        return tree

    def has_parse_error(self, language: str, data: bytes) -> bool:
        parser = self.parser(language)
        tree = self.parse(parser, data)
        try:
            root = self.lib.ts_tree_root_node(tree)
            return bool(self.lib.ts_node_has_error(root))
        finally:
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)

    def new_query(self, language: str, query_source: bytes) -> int:
        error_offset = ctypes.c_uint32(0)
        error_type = ctypes.c_uint32(0)
        query = self.lib.ts_query_new(
            self.grammar(language),
            query_source,
            len(query_source),
            ctypes.byref(error_offset),
            ctypes.byref(error_type),
        )
        if not query:
            raise RuntimeError(
                f"tree-sitter query compile failed for {language}: "
                f"offset={error_offset.value} type={error_type.value}"
            )
        return query

    def delete_query(self, query: int) -> None:
        self.lib.ts_query_delete(query)

    def query_parse(
        self,
        language: str,
        source: bytes,
        iterations: int,
        query: int,
    ) -> list[int]:
        parser = self.parser(language)
        tree = self.parse(parser, source)
        cursor = self.lib.ts_query_cursor_new()
        if not cursor:
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
            raise RuntimeError("tree-sitter query cursor allocation failed")
        match = TSQueryMatch()
        capture_index = ctypes.c_uint32(0)
        samples: list[int] = []

        def execute() -> None:
            self.lib.ts_query_cursor_exec(cursor, query, self.lib.ts_tree_root_node(tree))
            while self.lib.ts_query_cursor_next_capture(
                cursor,
                ctypes.byref(match),
                ctypes.byref(capture_index),
            ):
                pass

        try:
            execute()
            for _ in range(iterations):
                started = time.perf_counter_ns()
                execute()
                samples.append(time.perf_counter_ns() - started)
        finally:
            self.lib.ts_query_cursor_delete(cursor)
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
        return samples

    def extract_identifier_items(
        self,
        language: str,
        source: bytes,
        query: int,
    ) -> list[tuple[int, int, bytes]]:
        parser = self.parser(language)
        tree = self.parse(parser, source)
        cursor = self.lib.ts_query_cursor_new()
        if not cursor:
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
            raise RuntimeError("tree-sitter query cursor allocation failed")
        match = TSQueryMatch()
        capture_index = ctypes.c_uint32(0)
        items: list[tuple[int, int, bytes]] = []
        try:
            self.lib.ts_query_cursor_exec(cursor, query, self.lib.ts_tree_root_node(tree))
            while self.lib.ts_query_cursor_next_capture(
                cursor,
                ctypes.byref(match),
                ctypes.byref(capture_index),
            ):
                for index in range(match.capture_count):
                    capture = match.captures[index]
                    start = int(self.lib.ts_node_start_byte(capture.node))
                    end = int(self.lib.ts_node_end_byte(capture.node))
                    items.append((start, end, source[start:end]))
        finally:
            self.lib.ts_query_cursor_delete(cursor)
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
        items.sort()
        return items

    def full_parse(self, language: str, source: bytes, iterations: int) -> list[int]:
        parser = self.parser(language)
        samples: list[int] = []
        try:
            warm = self.parse(parser, source)
            self.lib.ts_tree_delete(warm)
            for _ in range(iterations):
                started = time.perf_counter_ns()
                tree = self.parse(parser, source)
                elapsed = time.perf_counter_ns() - started
                self.lib.ts_tree_delete(tree)
                samples.append(elapsed)
        finally:
            self.lib.ts_parser_delete(parser)
        return samples

    def incremental(self, language: str, source: bytes, steps: list[dict]) -> list[int]:
        parser = self.parser(language)
        tree = self.parse(parser, source)
        current_text = source.decode("utf-8")
        current_bytes = source
        samples: list[int] = []
        try:
            for step in steps:
                start_char = int(step["start"])
                end_char = int(step["end"])
                replacement = str(step["replacement"])
                start_byte = char_to_byte(current_text, start_char)
                old_end_byte = char_to_byte(current_text, end_char)
                replacement_bytes = replacement.encode("utf-8")
                new_end_byte = start_byte + len(replacement_bytes)
                next_text = current_text[:start_char] + replacement + current_text[end_char:]
                next_bytes = current_bytes[:start_byte] + replacement_bytes + current_bytes[old_end_byte:]
                edit = TSInputEdit(
                    start_byte=start_byte,
                    old_end_byte=old_end_byte,
                    new_end_byte=new_end_byte,
                    start_point=point_at(current_bytes, start_byte),
                    old_end_point=point_at(current_bytes, old_end_byte),
                    new_end_point=point_at(next_bytes, new_end_byte),
                )
                started = time.perf_counter_ns()
                self.lib.ts_tree_edit(tree, ctypes.byref(edit))
                new_tree = self.parse(parser, next_bytes, tree)
                elapsed = time.perf_counter_ns() - started
                self.lib.ts_tree_delete(tree)
                tree = new_tree
                samples.append(elapsed)
                current_text = next_text
                current_bytes = next_bytes
        finally:
            if tree:
                self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
        return samples


def ratio(core: float, baseline: float) -> float | None:
    if baseline <= 0:
        return None
    return core / baseline


def identifier_digest(items: list[tuple[int, int, bytes]]) -> str:
    value = 0xCBF29CE484222325
    for start, end, text in sorted(items):
        payload = struct.pack("<II", start, end) + text
        for byte in payload:
            value ^= byte
            value = (value * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{value:016x}"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--valid-manifest", required=True, type=pathlib.Path)
    parser.add_argument("--incremental-manifest", required=True, type=pathlib.Path)
    parser.add_argument("--core-probe", required=True, type=pathlib.Path)
    parser.add_argument("--malformed-manifest", type=pathlib.Path, default=None)
    parser.add_argument("--malformed-core-probe", type=pathlib.Path, default=None)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args(argv)

    core = json.loads(args.core_probe.read_text(encoding="utf-8"))
    if core.get("mode") != "gate_e_core_preflight":
        raise RuntimeError("unexpected core probe mode")
    valid_manifest = json.loads(args.valid_manifest.read_text(encoding="utf-8"))
    incremental_manifest = json.loads(args.incremental_manifest.read_text(encoding="utf-8"))
    valid_base = args.valid_manifest.parent / "valid"
    malformed_manifest = (
        json.loads(args.malformed_manifest.read_text(encoding="utf-8"))
        if args.malformed_manifest is not None
        else None
    )
    malformed_core = (
        json.loads(args.malformed_core_probe.read_text(encoding="utf-8"))
        if args.malformed_core_probe is not None
        else None
    )
    if (malformed_manifest is None) != (malformed_core is None):
        raise RuntimeError("--malformed-manifest and --malformed-core-probe must be supplied together")
    malformed_base = (
        args.malformed_manifest.parent if args.malformed_manifest is not None else None
    )
    iterations = int(core.get("iterations", 5))
    bench = TreeSitterBench()
    report: dict[str, dict] = {}
    used_grammars: dict[str, str] = {}

    for language, core_entry in sorted(core["languages"].items()):
        files = valid_manifest["languages"][language]["files"]
        ts_full_samples: list[int] = []
        ts_query_samples: list[int] = []
        query = bench.new_query(language, b"(_) @node")
        identifier_query_core = core_entry.get("identifier_query", {})
        core_identifier_files = {
            item["path"]: (int(item["identifier_count"]), str(item["identifier_digest"]))
            for item in identifier_query_core.get("files", [])
        }
        identifier_query_supported = bool(
            identifier_query_core.get("supported") and core_identifier_files
        )
        identifier_query = None
        identifier_totals = {
            "files": 0,
            "files_equal": 0,
            "core_identifiers": 0,
            "tree_sitter_identifiers": 0,
        }
        if identifier_query_supported:
            try:
                identifier_query = bench.new_query(language, b"(identifier) @id")
            except RuntimeError:
                identifier_query_supported = False
        bytes_total = 0
        try:
            for entry in files:
                data = (valid_base / entry["path"]).read_bytes()
                bytes_total += len(data)
                ts_full_samples.extend(bench.full_parse(language, data, iterations))
                ts_query_samples.extend(
                    bench.query_parse(language, data, iterations, query)
                )
                if identifier_query is not None:
                    items = bench.extract_identifier_items(language, data, identifier_query)
                    ts_count = len(items)
                    ts_digest = identifier_digest(items)
                    core_item = core_identifier_files.get(entry["path"])
                    core_count, core_digest = core_item if core_item is not None else (-1, "")
                    identifier_totals["files"] += 1
                    identifier_totals["core_identifiers"] += max(0, core_count)
                    identifier_totals["tree_sitter_identifiers"] += ts_count
                    if core_item is not None and core_count == ts_count and core_digest == ts_digest:
                        identifier_totals["files_equal"] += 1
        finally:
            bench.delete_query(query)
            if identifier_query is not None:
                bench.delete_query(identifier_query)
        ts_full = summarize_ns(ts_full_samples)
        ts_query = summarize_ns(ts_query_samples)
        core_full = core_entry["full_parse"]
        core_query = core_entry.get("structural_query", {})
        ratio_p50 = ratio(float(core_full["p50_us"]), float(ts_full["p50_us"]))
        ratio_p95 = ratio(float(core_full["p95_us"]), float(ts_full["p95_us"]))
        query_ratio_p50 = ratio(
            float(core_query.get("p50_us", 0.0)),
            float(ts_query["p50_us"]),
        )
        query_ratio_p95 = ratio(
            float(core_query.get("p95_us", 0.0)),
            float(ts_query["p95_us"]),
        )

        sequences = incremental_manifest["languages"][language]
        ts_edit_samples: list[int] = []
        for sequence in sequences:
            source = (valid_base / sequence["path"]).read_bytes()
            ts_edit_samples.extend(bench.incremental(language, source, sequence["steps"]))
        ts_edit = summarize_ns(ts_edit_samples)
        core_edit = core_entry["incremental"]["timing"]
        edit_ratio_p50 = ratio(float(core_edit["p50_us"]), float(ts_edit["p50_us"]))
        edit_ratio_p95 = ratio(float(core_edit["p95_us"]), float(ts_edit["p95_us"]))

        error_recovery = None
        if malformed_manifest is not None and malformed_core is not None:
            entries = malformed_manifest["languages"][language]
            core_cases = {
                case["path"]: bool(case.get("detected"))
                for case in malformed_core["languages"][language].get("cases", [])
            }
            detected = 0
            ts_detected = 0
            for malformed_entry in entries:
                relative = malformed_entry["path"]
                data = (malformed_base / relative).read_bytes()
                if core_cases.get(relative, False):
                    detected += 1
                if bench.has_parse_error(language, data):
                    ts_detected += 1
            total = len(entries)
            error_recovery = {
                "total": total,
                "core_detected": detected,
                "tree_sitter_detected": ts_detected,
                "core_detection_ratio": detected / total if total else None,
                "tree_sitter_detection_ratio": ts_detected / total if total else None,
                "quality_dimensions": "DETECTION_ONLY_PREFLIGHT",
                "localization_reachability_quality": "NOT_MEASURED",
            }

        report[language] = {
            "files": len(files),
            "source_bytes": bytes_total,
            "full_parse": {
                "core": core_full,
                "tree_sitter": ts_full,
                "ratio_p50": ratio_p50,
                "ratio_p95": ratio_p95,
                "meets_mandatory_preflight": (
                    ratio_p50 is not None
                    and ratio_p95 is not None
                    and ratio_p50 <= 1.0
                    and ratio_p95 <= 1.0
                ),
            },
            "structural_query": {
                "core": core_query,
                "tree_sitter": ts_query,
                "ratio_p50": query_ratio_p50,
                "ratio_p95": query_ratio_p95,
                "meets_mandatory_preflight": (
                    query_ratio_p50 is not None
                    and query_ratio_p95 is not None
                    and query_ratio_p50 <= 1.0
                    and query_ratio_p95 <= 1.0
                ),
                "query_equivalence": (
                    "PREFLIGHT_IDENTIFIER_QUERY" if identifier_query_supported else "NOT_MEASURED"
                ),
                "identifier_query": {
                    "supported": identifier_query_supported,
                    **identifier_totals,
                    "file_equivalence_ratio": (
                        identifier_totals["files_equal"] / identifier_totals["files"]
                        if identifier_totals["files"]
                        else None
                    ),
                    "pattern": "(identifier) @id",
                },
                "pattern": "(_) @node (all-node capture latency proxy)",
            },
            "incremental": {
                "core": {
                    **core_edit,
                    "sequences": core_entry["incremental"]["sequences"],
                    "edits": core_entry["incremental"]["edits"],
                    "fallbacks": core_entry["incremental"]["fallbacks"],
                },
                "tree_sitter": {
                    **ts_edit,
                    "sequences": len(sequences),
                    "edits": sum(len(sequence["steps"]) for sequence in sequences),
                },
                "ratio_p50": edit_ratio_p50,
                "ratio_p95": edit_ratio_p95,
                "meets_mandatory_preflight": (
                    edit_ratio_p50 is not None
                    and edit_ratio_p95 is not None
                    and edit_ratio_p50 <= 1.0
                    and edit_ratio_p95 <= 1.0
                ),
            },
            "error_recovery": error_recovery,
            "dimensions": {
                "full_parse": "MEASURED_PREFLIGHT",
                "incremental": "MEASURED_PREFLIGHT",
                "structural_query": (
                    "MEASURED_PREFLIGHT_LATENCY_AND_IDENTIFIER_QUERY"
                    if identifier_query_supported
                    else "MEASURED_PREFLIGHT_LATENCY_ONLY"
                ),
                "peak_memory": "NOT_MEASURED",
                "grammar_coverage": "NOT_MEASURED",
                "error_recovery": (
                    "MEASURED_PREFLIGHT_DETECTION_ONLY"
                    if error_recovery is not None
                    else "NOT_MEASURED"
                ),
            },
        }

    for lib_name, digest in sorted(bench.extractor.grammar_hashes.items()):
        used_grammars[lib_name] = digest
    runtime_name = ctypes.util.find_library("tree-sitter")
    runtime_candidates = [
        pathlib.Path(runtime_name) if runtime_name else None,
        pathlib.Path("/usr/lib/libtree-sitter.so"),
        pathlib.Path("/usr/lib/libtree-sitter.so.0.26"),
    ]
    runtime_path = next(
        (path for path in runtime_candidates if path is not None and path.exists()),
        None,
    )
    if runtime_path is None:
        raise RuntimeError("tree-sitter runtime library path not found")
    extractor_pins = {
        "runtime_sha256": sha256_file(runtime_path),
        "oracle_pins_sha256": sha256_file(HERE / "ORACLE-PINS.json"),
        "grammar_libs": used_grammars,
        "lang_config": {key: value[0] for key, value in sorted(BENCH_LANG_CONFIG.items())},
    }
    output = {
        "schema_version": 1,
        "tool": "gate_e_compare.py",
        "formal_status": "NOT_MEASURED",
        "valid_manifest_sha256": sha256_file(args.valid_manifest),
        "incremental_manifest_sha256": sha256_file(args.incremental_manifest),
        "core_probe_sha256": sha256_file(args.core_probe),
        "malformed_manifest_sha256": (
            sha256_file(args.malformed_manifest)
            if args.malformed_manifest is not None
            else None
        ),
        "malformed_core_probe_sha256": (
            sha256_file(args.malformed_core_probe)
            if args.malformed_core_probe is not None
            else None
        ),
        "extractor": extractor_pins,
        "note": (
            "Exposed/development Gate E timing preflight only. Full parse, "
            "incremental edit and all-node structural-query latency use the same "
            "files and edit sequences; identifier-query capture equivalence and "
            "malformed detection are preflight-only proxies while broader query "
            "equivalence, peak memory, grammar coverage and recovery localization/"
            "reachability remain NOT_MEASURED, and no formal Gate E PASS is claimed."
        ),
        "languages": report,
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
