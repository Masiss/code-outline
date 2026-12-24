use std::collections::BTreeSet;

use crate::language::Language;

use crate::application::types::ByteRange;

pub(super) fn is_builtin_name(language: Language, name: &str) -> bool {
    const COMMON: &[&str] = &[
        "self",
        "this",
        "super",
        "true",
        "false",
        "null",
        "nil",
        "none",
        "undefined",
        "void",
        "new",
        "typeof",
        "sizeof",
        "print",
        "len",
        "str",
        "int",
        "float",
        "bool",
        "list",
        "dict",
        "set",
        "tuple",
        "range",
        "open",
        "Object",
        "String",
        "Number",
        "Boolean",
        "Array",
        "Math",
        "JSON",
        "console",
        "window",
        "document",
        "process",
        "require",
        "module",
        "exports",
        "main",
        "test",
        "assert",
        "panic",
        "Some",
        "None",
        "Ok",
        "Err",
        "Vec",
        "Box",
        "Option",
        "Result",
        "std",
        "crate",
        "self_",
        "Self",
        "package",
        "func",
        "var",
        "const",
        "class",
        "struct",
        "split",
        "replace",
        "pop",
        "push",
        "shift",
        "unshift",
        "slice",
        "splice",
        "join",
        "map",
        "filter",
        "reduce",
        "forEach",
        "find",
        "some",
        "every",
        "trim",
        "startsWith",
        "endsWith",
        "includes",
        "indexOf",
        "toString",
        "toLowerCase",
        "toUpperCase",
        "keys",
        "values",
        "entries",
        "get",
        "set",
        "has",
        "add",
        "delete",
        "clear",
        "size",
        "length",
        "starts",
        "ends",
        "iter",
        "into",
        "collect",
        "clone",
        "unwrap",
        "expect",
        "read",
        "write",
        "readFile",
        "writeFile",
        "mkdir",
        "resolve",
        "dirname",
        "basename",
        "extname",
        "joinPath",
        "all",
        "any",
        "cfg",
        "unix",
        "windows",
        "target_os",
        "feature",
        "deny",
        "must_use",
        "deprecated",
        "inline",
        "no_mangle",
        "macro_use",
        "doc",
        "repr",
        "strip",
        "lstrip",
        "rstrip",
        "splitlines",
        "partition",
        "rpartition",
        "rfind",
        "startswith",
        "endswith",
        "lower",
        "upper",
        "encode",
        "decode",
        "format",
        "format_map",
        "isdigit",
        "isalpha",
        "isalnum",
        "isspace",
        "islower",
        "isupper",
        "title",
        "capitalize",
        "casefold",
        "swapcase",
        "center",
        "ljust",
        "rjust",
        "zfill",
        "expandtabs",
        "count",
        "find",
        "index",
        "rindex",
        "removeprefix",
        "removesuffix",
        "append",
        "extend",
        "insert",
        "sort",
        "reverse",
        "copy",
        "update",
        "discard",
        "union",
        "intersection",
        "difference",
    ];
    if COMMON.contains(&name) {
        return true;
    }
    match language {
        Language::Python => matches!(
            name,
            "abs"
                | "all"
                | "any"
                | "bin"
                | "chr"
                | "enumerate"
                | "filter"
                | "format"
                | "getattr"
                | "hasattr"
                | "id"
                | "isinstance"
                | "issubclass"
                | "iter"
                | "map"
                | "max"
                | "min"
                | "next"
                | "object"
                | "ord"
                | "pow"
                | "property"
                | "repr"
                | "reversed"
                | "round"
                | "sorted"
                | "sum"
                | "type"
                | "vars"
                | "zip"
                | "Exception"
                | "ValueError"
        ),
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            matches!(
                name,
                "globalThis"
                    | "parseInt"
                    | "parseFloat"
                    | "isNaN"
                    | "setTimeout"
                    | "clearTimeout"
                    | "fetch"
                    | "Promise"
                    | "Error"
                    | "Map"
                    | "Set"
                    | "Date"
                    | "RegExp"
                    | "Symbol"
            )
        }
        Language::Rust => matches!(
            name,
            "println"
                | "format"
                | "vec"
                | "assert"
                | "assert_eq"
                | "derive"
                | "cfg"
                | "allow"
                | "warn"
                | "String"
                | "HashMap"
                | "HashSet"
                | "Arc"
                | "Rc"
                | "Mutex"
                | "Future"
        ),
        Language::Go => matches!(
            name,
            "fmt"
                | "errors"
                | "strings"
                | "bytes"
                | "context"
                | "time"
                | "os"
                | "io"
                | "sync"
                | "make"
                | "append"
                | "copy"
                | "delete"
                | "close"
                | "new"
                | "panic"
                | "recover"
                | "error"
                | "string"
                | "int"
                | "bool"
                | "byte"
                | "rune"
                | "any"
                | "nil"
        ),
        Language::Java | Language::CSharp => matches!(
            name,
            "System"
                | "java"
                | "Object"
                | "String"
                | "Integer"
                | "Long"
                | "Boolean"
                | "List"
                | "Map"
                | "Set"
                | "Console"
                | "Math"
                | "Exception"
                | "RuntimeException"
                | "toString"
                | "equals"
                | "hashCode"
                | "GetType"
                | "ToString"
        ),
        Language::C | Language::Cpp => matches!(
            name,
            "printf"
                | "malloc"
                | "free"
                | "memcpy"
                | "memset"
                | "strlen"
                | "std"
                | "size_t"
                | "uint32_t"
                | "int32_t"
                | "NULL"
        ),
    }
}

pub(super) fn within_one_edit(left: &str, right: &str) -> bool {
    if left == right || left.is_empty() || right.is_empty() || left.eq_ignore_ascii_case(right) {
        return false;
    }
    let a: Vec<char> = left.chars().collect();
    let b: Vec<char> = right.chars().collect();
    if a.len().abs_diff(b.len()) > 1 || a.len() < 4 || b.len() < 4 {
        return false;
    }
    if a.len() == b.len() {
        let mismatches: Vec<usize> = a
            .iter()
            .zip(&b)
            .enumerate()
            .filter(|(_, (left, right))| left != right)
            .map(|(index, _)| index)
            .collect();
        if mismatches.len() == 1 {
            return true;
        }
        return mismatches.len() == 2
            && mismatches[1] == mismatches[0] + 1
            && a[mismatches[0]] == b[mismatches[1]]
            && a[mismatches[1]] == b[mismatches[0]];
    }
    let (shorter, longer) = if a.len() < b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    let mut i = 0usize;
    let mut j = 0usize;
    let mut skipped = false;
    while i < shorter.len() && j < longer.len() {
        if shorter[i] == longer[j] {
            i += 1;
            j += 1;
        } else if skipped {
            return false;
        } else {
            skipped = true;
            j += 1;
        }
    }
    true
}

pub(super) fn nearest_unique(
    candidates: &[(String, Option<String>, ByteRange)],
    name: &str,
) -> Option<usize> {
    if name.starts_with("__") && name.ends_with("__") {
        return None;
    }
    let mut found = None;
    let mut names = BTreeSet::new();
    for (index, (candidate, _, _)) in candidates.iter().enumerate() {
        if candidate != name
            && !(candidate.starts_with("__") && candidate.ends_with("__"))
            && within_one_edit(name, candidate)
        {
            names.insert(candidate.clone());
            found = Some(index);
        }
    }
    if names.len() == 1 { found } else { None }
}
