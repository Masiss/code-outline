//! Language-specific import/export directive scanning over the lightweight
//! token stream. Specifiers are recorded textually and never resolved here.

use crate::application::types::ByteRange;
use crate::language::Language;

use super::super::types::{
    RelationshipExport, RelationshipExportKind, RelationshipImport, RelationshipImportKind,
};
mod c_like;
mod go_java;
mod js;
mod python;
mod rust;

use c_like::{scan_c_directive, scan_cpp_using};
use go_java::{scan_csharp, scan_go, scan_java};
use js::scan_js;
use python::scan_python;
use rust::scan_rust;

use super::token::{Token, TokenKind, TokenSlice, TokenStream};

type ImportScanner = fn(&str, TokenSlice<'_>, usize, &mut ImportScan) -> usize;

struct PendingJsImport {
    kind: RelationshipImportKind,
    imported_name: Option<String>,
    local_name: Option<String>,
    name_range: Option<ByteRange>,
    local_range: Option<ByteRange>,
}

pub(super) struct ImportScan {
    pub imports: Vec<RelationshipImport>,
    pub exports: Vec<RelationshipExport>,
    /// Token index ranges consumed by import/export syntax; the usage pass
    /// skips these tokens so specifier/export lists are not double-counted.
    pub skipped: Vec<(usize, usize)>,
}

impl ImportScan {
    pub(super) fn new() -> Self {
        Self {
            imports: Vec::new(),
            exports: Vec::new(),
            skipped: Vec::new(),
        }
    }

    pub(super) fn skip(&mut self, start: usize, end: usize) {
        if end <= start {
            return;
        }
        if let Some(last) = self.skipped.last_mut()
            && last.1 >= start
        {
            last.1 = last.1.max(end);
            return;
        }
        self.skipped.push((start, end));
    }
}

fn text(token: Token, source: &str) -> &str {
    token.text(source)
}

pub(super) fn is_punct(token: Token, source: &str, punct: &str) -> bool {
    token.kind == TokenKind::Punct && token.text(source) == punct
}

pub(super) fn is_ident(token: Token, source: &str, word: &str) -> bool {
    token.kind == TokenKind::Ident && token.text(source) == word
}

pub(super) fn byte_range(token: Token) -> ByteRange {
    ByteRange {
        start: token.start,
        end: token.end,
    }
}

pub(super) fn unquote(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        let first = bytes[0];
        let last = bytes[trimmed.len() - 1];
        if (first == b'"' || first == b'\'' || first == b'`') && last == first {
            return trimmed[1..trimmed.len() - 1].to_owned();
        }
    }
    trimmed.to_owned()
}

pub(super) fn push_import(
    scan: &mut ImportScan,
    specifier: String,
    imported_name: Option<String>,
    local_name: Option<String>,
    kind: RelationshipImportKind,
    range: ByteRange,
    ranges: (Option<ByteRange>, Option<ByteRange>),
) {
    let (name_range, local_range) = ranges;
    scan.imports.push(RelationshipImport {
        specifier,
        imported_name,
        local_name,
        kind,
        range,
        name_range,
        local_range,
    });
}

pub(super) fn scan_imports(source: &str, language: Language, stream: &TokenStream) -> ImportScan {
    let tokens = stream.view();
    let mut scan = ImportScan::new();
    let mut index = 0usize;
    let component = matches!(language, Language::Vue | Language::Svelte);
    let scanner: Option<ImportScanner> = match language {
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            Some(scan_js)
        }
        Language::Python if !component => Some(scan_python),
        Language::Rust => Some(scan_rust),
        Language::Go => Some(scan_go),
        Language::Java => Some(scan_java),
        Language::CSharp => Some(scan_csharp),
        Language::C | Language::Cpp => Some(scan_cpp_using),
        Language::Python => None,
    };
    while index < tokens.len() {
        let kind = tokens.kind_at(index);
        if kind == TokenKind::Directive && matches!(language, Language::C | Language::Cpp) {
            scan_c_directive(source, tokens.at(index), &mut scan);
            index += 1;
            continue;
        }
        if kind != TokenKind::Ident {
            index += 1;
            continue;
        }
        if let Some(scanner) = scanner {
            let next = scanner(source, tokens, index, &mut scan);
            if next != index + 1 {
                index = next;
                continue;
            }
        }
        index += 1;
    }
    scan
}
