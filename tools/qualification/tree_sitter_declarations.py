#!/usr/bin/env python3
"""Independent declaration-label extractor using pinned Tree-sitter grammars.

This module never imports or executes code-outline parser output. It loads the
pinned Tree-sitter runtime and grammar shared libraries, verifies grammar hashes
against ORACLE-PINS.json, parses source bytes, and returns declaration labels
(kind, name, declaration span, name span) for the Gate B/C label harness.
"""
from __future__ import annotations

import ctypes
import ctypes.util
import hashlib
import json
import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PINS = HERE / "ORACLE-PINS.json"
DEFAULT_TSLIB_DIR = ROOT / ".cache/wave3/tslibs"

LANG_CONFIG = {
    "c": ("libtree_sitter_c.so", "tree_sitter_c", "c"),
    "cpp": ("libtree_sitter_cpp.so", "tree_sitter_cpp", "cpp"),
    "java": ("libtree_sitter_java.so", "tree_sitter_java", "java"),
    "csharp": ("libtree_sitter_c_sharp.so", "tree_sitter_c_sharp", "csharp"),
    "go": ("libtree_sitter_go.so", "tree_sitter_go", "go"),
    "rust": ("libtree_sitter_rust.so", "tree_sitter_rust", "rust"),
    "python": ("libtree_sitter_python.so", "tree_sitter_python", "python"),
    "javascript": ("libtree_sitter_javascript.so", "tree_sitter_javascript", "js"),
    "typescript": ("libtree_sitter_typescript.so", "tree_sitter_typescript", "ts"),
}

VUE_SCRIPT_RE = re.compile(
    rb"<script\b[^>]*>(.*?)</script\s*>", re.IGNORECASE | re.DOTALL
)

DECL_TYPES = {
    "c": {
        "function_definition", "declaration", "field_declaration",
        "struct_specifier", "union_specifier", "enum_specifier",
        "type_definition", "namespace_definition", "using_declaration",
    },
    "cpp": {
        "function_definition", "declaration", "field_declaration",
        "struct_specifier", "union_specifier", "enum_specifier",
        "class_specifier", "namespace_definition", "type_definition",
        "alias_declaration", "using_declaration", "template_declaration",
    },
    "java": {
        "class_declaration", "interface_declaration", "enum_declaration",
        "record_declaration", "method_declaration", "field_declaration",
        "constructor_declaration", "annotation_type_declaration",
    },
    "csharp": {
        "namespace_declaration", "class_declaration", "struct_declaration",
        "interface_declaration", "enum_declaration", "record_declaration",
        "method_declaration", "property_declaration", "field_declaration",
        "constructor_declaration", "delegate_declaration",
    },
    "go": {
        "function_declaration", "method_declaration", "type_spec",
        "var_spec", "const_spec", "field_declaration", "method_elem",
    },
    "rust": {
        "function_item", "struct_item", "enum_item", "trait_item",
        "type_item", "mod_item", "const_item", "static_item",
        "field_declaration", "enum_variant", "associated_type",
    },
    "python": {"function_definition", "class_definition", "assignment"},
    "js": {
        "function_declaration", "generator_function_declaration",
        "class_declaration", "method_definition", "variable_declarator",
        "lexical_declaration", "function_expression", "arrow_function",
        "field_definition",
    },
    "ts": {
        "function_declaration", "generator_function_declaration",
        "class_declaration", "method_definition", "variable_declarator",
        "interface_declaration", "type_alias_declaration",
        "enum_declaration", "namespace_declaration", "module",
        "property_signature", "method_signature", "public_field_definition",
        "abstract_method_signature", "enum_assignment", "field_definition",
    },
}


CALLABLE_BODY_TYPES = {
    "function_definition",
    "function_declaration",
    "function_item",
    "method_declaration",
    "method_definition",
    "constructor_declaration",
    "generator_function_declaration",
    "function_expression",
    "arrow_function",
    "lambda_expression",
    "func_literal",
}


class TSNode(ctypes.Structure):
    _fields_ = [
        ("context", ctypes.c_uint32 * 4),
        ("id", ctypes.c_void_p),
        ("tree", ctypes.c_void_p),
    ]


class TreeSitterDeclarations:
    def __init__(self, tslib_dir: pathlib.Path | None = None):
        self.pins = json.loads(PINS.read_text(encoding="utf-8"))
        self.tslib_dir = tslib_dir or DEFAULT_TSLIB_DIR
        runtime = ctypes.util.find_library("tree-sitter")
        candidates = [
            pathlib.Path(runtime) if runtime else None,
            pathlib.Path("/usr/lib/libtree-sitter.so"),
            pathlib.Path("/usr/lib/libtree-sitter.so.0.26"),
        ]
        lib_path = next((p for p in candidates if p and p.exists()), None)
        if lib_path is None:
            raise RuntimeError("tree-sitter runtime library not found")
        self.lib = ctypes.CDLL(str(lib_path))
        self._bind()
        self.grammar_libs: dict[str, ctypes.CDLL] = {}
        self.grammar_hashes: dict[str, str] = {}

    def _bind(self) -> None:
        lib = self.lib
        lib.ts_parser_new.restype = ctypes.c_void_p
        lib.ts_parser_delete.argtypes = [ctypes.c_void_p]
        lib.ts_parser_set_language.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        lib.ts_parser_set_language.restype = ctypes.c_bool
        lib.ts_parser_parse_string.argtypes = [
            ctypes.c_void_p, ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint32,
        ]
        lib.ts_parser_parse_string.restype = ctypes.c_void_p
        lib.ts_tree_delete.argtypes = [ctypes.c_void_p]
        lib.ts_tree_root_node.argtypes = [ctypes.c_void_p]
        lib.ts_tree_root_node.restype = TSNode
        lib.ts_node_type.argtypes = [TSNode]
        lib.ts_node_type.restype = ctypes.c_char_p
        lib.ts_node_start_byte.argtypes = [TSNode]
        lib.ts_node_start_byte.restype = ctypes.c_uint32
        lib.ts_node_end_byte.argtypes = [TSNode]
        lib.ts_node_end_byte.restype = ctypes.c_uint32
        lib.ts_node_child_count.argtypes = [TSNode]
        lib.ts_node_child_count.restype = ctypes.c_uint32
        lib.ts_node_child.argtypes = [TSNode, ctypes.c_uint32]
        lib.ts_node_child.restype = TSNode
        lib.ts_node_child_by_field_name.argtypes = [
            TSNode, ctypes.c_char_p, ctypes.c_uint32,
        ]
        lib.ts_node_child_by_field_name.restype = TSNode
        lib.ts_node_is_null.argtypes = [TSNode]
        lib.ts_node_is_null.restype = ctypes.c_bool
        lib.ts_node_has_error.argtypes = [TSNode]
        lib.ts_node_has_error.restype = ctypes.c_bool

    def _grammar(self, grammar_key: str):
        lang = next(
            name for name, config in LANG_CONFIG.items() if config[2] == grammar_key
        )
        lib_name, symbol, key = LANG_CONFIG[lang]
        if key not in self.grammar_libs:
            path = self.tslib_dir / lib_name
            if not path.is_file():
                raise RuntimeError(f"missing pinned grammar library: {path}")
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            expected = self.pins["tree_sitter_libs"].get(lib_name)
            if expected != digest:
                raise RuntimeError(f"pinned grammar hash mismatch: {lib_name}")
            grammar = ctypes.CDLL(str(path))
            grammar_fn = getattr(grammar, symbol)
            grammar_fn.restype = ctypes.c_void_p
            grammar_fn.argtypes = []
            self.grammar_libs[key] = grammar
            self.grammar_hashes[lib_name] = digest
            setattr(grammar, "_language_ptr", grammar_fn())
        grammar = self.grammar_libs[key]
        return grammar, getattr(grammar, "_language_ptr")

    def _parse(self, lang_key: str, data: bytes):
        grammar, language = self._grammar(lang_key)
        parser = self.lib.ts_parser_new()
        if not parser:
            raise RuntimeError("tree-sitter parser allocation failed")
        try:
            if not self.lib.ts_parser_set_language(parser, language):
                raise RuntimeError(f"incompatible tree-sitter language {lang_key}")
            tree = self.lib.ts_parser_parse_string(parser, None, data, len(data))
            if not tree:
                raise RuntimeError("tree-sitter parse returned null")
            root = self.lib.ts_tree_root_node(tree)
            return parser, tree, root
        except Exception:
            self.lib.ts_parser_delete(parser)
            raise

    def _node_text(self, data: bytes, node: TSNode) -> str:
        return data[
            self.lib.ts_node_start_byte(node) : self.lib.ts_node_end_byte(node)
        ].decode("utf-8", errors="replace")

    def _node_type(self, node: TSNode) -> str:
        raw = self.lib.ts_node_type(node)
        return raw.decode("utf-8", errors="replace") if raw else ""

    def _find_name_node(self, node: TSNode, depth: int = 0):
        if depth > 8:
            return None
        for field in (b"name", b"declarator", b"left", b"property"):
            child = self.lib.ts_node_child_by_field_name(node, field, len(field))
            if self.lib.ts_node_is_null(child):
                continue
            child_type = self._node_type(child)
            if child_type.endswith("identifier") or child_type in (
                "identifier", "field_identifier", "type_identifier",
                "property_identifier", "namespace_identifier",
            ):
                return child
            nested = self._find_name_node(child, depth + 1)
            if nested is not None:
                return nested
        node_type = self._node_type(node)
        if node_type in ("field_declaration", "variable_declaration", "variable_declarator") and depth < 8:
            count = self.lib.ts_node_child_count(node)
            for index in range(count):
                child = self.lib.ts_node_child(node, index)
                child_type = self._node_type(child)
                if node_type == "field_declaration" and child_type != "variable_declaration":
                    continue
                if node_type == "variable_declaration" and child_type != "variable_declarator":
                    continue
                if node_type == "variable_declarator":
                    if child_type.endswith("identifier") or child_type == "identifier":
                        return child
                    continue
                nested = self._find_name_node(child, depth + 1)
                if nested is not None:
                    return nested
        return None

    def _binding_name_nodes(self, node: TSNode, depth: int = 0) -> list[TSNode]:
        if depth > 16:
            return []
        node_type = self._node_type(node)
        if node_type in (
            "identifier",
            "shorthand_property_identifier_pattern",
            "shorthand_property_identifier",
        ):
            return [node]
        if node_type == "pair_pattern":
            value = self.lib.ts_node_child_by_field_name(node, b"value", 5)
            return [] if self.lib.ts_node_is_null(value) else self._binding_name_nodes(value, depth + 1)
        if node_type == "assignment_pattern":
            left = self.lib.ts_node_child_by_field_name(node, b"left", 4)
            return [] if self.lib.ts_node_is_null(left) else self._binding_name_nodes(left, depth + 1)
        if node_type == "object_assignment_pattern":
            left = self.lib.ts_node_child_by_field_name(node, b"left", 4)
            return [] if self.lib.ts_node_is_null(left) else self._binding_name_nodes(left, depth + 1)
        if node_type in ("computed_property_name", "property_identifier"):
            return []
        out = []
        count = self.lib.ts_node_child_count(node)
        for index in range(count):
            child = self.lib.ts_node_child(node, index)
            child_type = self._node_type(child)
            if child_type in ("{", "}", "[", "]", ",", ":", "=", "...", "(" , ")"):
                continue
            out.extend(self._binding_name_nodes(child, depth + 1))
        return out

    def extract_identifiers(self, language: str, data: bytes) -> list[dict]:
        if language in ("vue", "svelte"):
            labels = []
            for match in VUE_SCRIPT_RE.finditer(data):
                script_start = match.start(1)
                payload = match.group(1)
                if not payload.strip():
                    continue
                script_labels = self.extract_identifiers("typescript", payload)
                for item in script_labels:
                    item["start"] += script_start
                    item["end"] += script_start
                    item["region"] = "script"
                    labels.append(item)
            return labels
        grammar_key = LANG_CONFIG[language][2]
        parser, tree, root = self._parse(grammar_key, data)
        out: list[dict] = []
        try:
            stack = [(root, 0)]
            while stack:
                node, depth = stack.pop()
                if depth > 512:
                    continue
                node_type = self._node_type(node)
                if node_type.endswith("identifier"):
                    text = self._node_text(data, node)
                    if text:
                        out.append(
                            {
                                "name": text,
                                "start": int(self.lib.ts_node_start_byte(node)),
                                "end": int(self.lib.ts_node_end_byte(node)),
                            }
                        )
                count = self.lib.ts_node_child_count(node)
                for index in range(count):
                    stack.append((self.lib.ts_node_child(node, index), depth + 1))
        finally:
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
        out.sort(key=lambda item: (item["start"], item["end"], item["name"]))
        return out

    def has_parse_error(self, language: str, data: bytes) -> bool:
        if language not in LANG_CONFIG:
            return False
        grammar_key = LANG_CONFIG[language][2]
        parser, tree, root = self._parse(grammar_key, data)
        try:
            return bool(self.lib.ts_node_has_error(root))
        finally:
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)

    def extract_declarations(self, language: str, data: bytes) -> list[dict]:
        if language in ("vue", "svelte"):
            labels = []
            from pathlib import PurePosixPath  # noqa: F401
            for match in VUE_SCRIPT_RE.finditer(data):
                script_start = match.start(1)
                payload = match.group(1)
                if not payload.strip():
                    continue
                script_labels = self.extract_declarations("typescript", payload)
                for item in script_labels:
                    item["start"] += script_start
                    item["end"] += script_start
                    item["name_start"] += script_start
                    item["name_end"] += script_start
                    item["region"] = "script"
                    labels.append(item)
            return labels
        grammar_key = LANG_CONFIG[language][2]
        allowed = DECL_TYPES[grammar_key]
        parser, tree, root = self._parse(grammar_key, data)
        out: list[dict] = []
        try:
            stack = [(root, 0)]
            while stack:
                node, depth = stack.pop()
                if depth > 512:
                    continue
                node_type = self._node_type(node)
                if node_type in allowed:
                    if node_type in (
                        "struct_specifier",
                        "union_specifier",
                        "enum_specifier",
                        "class_specifier",
                    ):
                        body = self.lib.ts_node_child_by_field_name(node, b"body", 4)
                        if self.lib.ts_node_is_null(body):
                            count = self.lib.ts_node_child_count(node)
                            for index in range(count):
                                stack.append(
                                    (self.lib.ts_node_child(node, index), depth + 1)
                                )
                            continue
                    if node_type == "variable_declarator":
                        binding = self.lib.ts_node_child_by_field_name(node, b"name", 4)
                        name_nodes = (
                            []
                            if self.lib.ts_node_is_null(binding)
                            else [binding]
                            if self._node_type(binding)
                            in (
                                "identifier",
                                "shorthand_property_identifier_pattern",
                                "shorthand_property_identifier",
                            )
                            else self._binding_name_nodes(binding)
                        )
                    else:
                        found = self._find_name_node(node)
                        name_nodes = [] if found is None else [found]
                    for name_node in name_nodes:
                        name = self._node_text(data, name_node)
                        if name and not name.startswith("<"):
                            out.append(
                                {
                                    "kind": node_type,
                                    "name": name,
                                    "start": int(self.lib.ts_node_start_byte(node)),
                                    "end": int(self.lib.ts_node_end_byte(node)),
                                    "name_start": int(self.lib.ts_node_start_byte(name_node)),
                                    "name_end": int(self.lib.ts_node_end_byte(name_node)),
                                }
                            )
                body_start = body_end = -1
                if node_type in CALLABLE_BODY_TYPES:
                    body = self.lib.ts_node_child_by_field_name(node, b"body", 4)
                    if not self.lib.ts_node_is_null(body):
                        body_start = int(self.lib.ts_node_start_byte(body))
                        body_end = int(self.lib.ts_node_end_byte(body))
                count = self.lib.ts_node_child_count(node)
                for index in range(count):
                    child = self.lib.ts_node_child(node, index)
                    if (
                        body_start >= 0
                        and int(self.lib.ts_node_start_byte(child)) == body_start
                        and int(self.lib.ts_node_end_byte(child)) == body_end
                    ):
                        continue
                    stack.append((child, depth + 1))
        finally:
            self.lib.ts_tree_delete(tree)
            self.lib.ts_parser_delete(parser)
        out.sort(key=lambda item: (item["start"], item["end"], item["name"]))
        return out


def declaration_extractor_pin(ts: TreeSitterDeclarations | None = None) -> dict:
    pins = json.loads(PINS.read_text(encoding="utf-8"))
    hashes = ts.grammar_hashes if ts is not None else {}
    if not hashes:
        hashes = dict(sorted(pins["tree_sitter_libs"].items()))
    return {
        "implementation": "tools/qualification/tree_sitter_declarations.py",
        "implementation_sha256": hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest(),
        "grammar_libraries": dict(sorted(hashes.items())),
        "oracle_pins_sha256": hashlib.sha256(PINS.read_bytes()).hexdigest(),
    }
