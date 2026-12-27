use super::*;

fn js_statement_end(tokens: TokenSlice<'_>, source: &str, start: usize) -> usize {
    let mut depth = 0usize;
    let mut index = start;
    while index < tokens.len() {
        let token = tokens.at(index);
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                ";" if depth == 0 => return index + 1,
                _ => {}
            }
        }
        if depth == 0 && index > start && token.has_line_break_before() {
            let previous = tokens.at(index - 1);
            if previous.kind == TokenKind::Ident
                && matches!(
                    previous.text(source),
                    "from" | "import" | "as" | "export" | "default" | "type"
                )
            {
                index += 1;
                continue;
            }
            if previous.kind == TokenKind::Punct && matches!(previous.text(source), "," | "{" | "*")
            {
                index += 1;
                continue;
            }
            return index;
        }
        index += 1;
    }
    index
}

pub(super) fn scan_js(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    let word = text(token, source);
    if word != "import" && word != "export" {
        return index + 1;
    }
    if word == "import" {
        let mut cursor = index + 1;
        if cursor >= tokens.len()
            || is_punct(tokens.at(cursor), source, "(")
            || is_punct(tokens.at(cursor), source, ".")
        {
            return index + 1;
        }
        let statement_start = token.start;
        if is_ident(tokens.at(cursor), source, "type")
            && cursor + 1 < tokens.len()
            && !is_ident(tokens.at(cursor + 1), source, "from")
        {
            cursor += 1;
        }
        let mut pending = Vec::new();
        let specifier;
        if cursor < tokens.len() && tokens.at(cursor).kind == TokenKind::String {
            specifier = Some(unquote(text(tokens.at(cursor), source)));
            pending.push(PendingJsImport {
                kind: RelationshipImportKind::SideEffect,
                imported_name: None,
                local_name: None,
                name_range: None,
                local_range: None,
            });
            cursor += 1;
        } else {
            if cursor < tokens.len()
                && tokens.at(cursor).kind == TokenKind::Ident
                && !is_ident(tokens.at(cursor), source, "from")
            {
                let local_token = tokens.at(cursor);
                pending.push(PendingJsImport {
                    kind: RelationshipImportKind::Default,
                    imported_name: Some("default".to_owned()),
                    local_name: Some(text(local_token, source).to_owned()),
                    name_range: Some(byte_range(local_token)),
                    local_range: Some(byte_range(local_token)),
                });
                cursor += 1;
                if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ",") {
                    cursor += 1;
                }
            }
            if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "*") {
                cursor += 1;
                if cursor + 1 < tokens.len()
                    && is_ident(tokens.at(cursor), source, "as")
                    && tokens.at(cursor + 1).kind == TokenKind::Ident
                {
                    let local_token = tokens.at(cursor + 1);
                    pending.push(PendingJsImport {
                        kind: RelationshipImportKind::Namespace,
                        imported_name: None,
                        local_name: Some(text(local_token, source).to_owned()),
                        name_range: Some(byte_range(local_token)),
                        local_range: Some(byte_range(local_token)),
                    });
                    cursor += 2;
                }
            } else if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "{") {
                cursor += 1;
                while cursor < tokens.len() && !is_punct(tokens.at(cursor), source, "}") {
                    if is_punct(tokens.at(cursor), source, ",") {
                        cursor += 1;
                        continue;
                    }
                    if tokens.at(cursor).kind != TokenKind::Ident {
                        cursor += 1;
                        continue;
                    }
                    let imported_token = tokens.at(cursor);
                    let imported = text(imported_token, source).to_owned();
                    cursor += 1;
                    let mut local_token = imported_token;
                    if cursor + 1 < tokens.len()
                        && is_ident(tokens.at(cursor), source, "as")
                        && tokens.at(cursor + 1).kind == TokenKind::Ident
                    {
                        local_token = tokens.at(cursor + 1);
                        cursor += 2;
                    }
                    pending.push(PendingJsImport {
                        kind: RelationshipImportKind::Named,
                        imported_name: Some(imported),
                        local_name: Some(text(local_token, source).to_owned()),
                        name_range: Some(byte_range(imported_token)),
                        local_range: Some(byte_range(local_token)),
                    });
                }
                if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "}") {
                    cursor += 1;
                }
            }
            if cursor + 1 < tokens.len()
                && is_ident(tokens.at(cursor), source, "from")
                && tokens.at(cursor + 1).kind == TokenKind::String
            {
                specifier = Some(unquote(text(tokens.at(cursor + 1), source)));
                cursor += 2;
            } else {
                let end = js_statement_end(tokens, source, cursor)
                    .max(cursor)
                    .min(tokens.len());
                scan.skip(index, end);
                return end;
            }
        }
        if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
            cursor += 1;
        }
        if let Some(specifier) = specifier {
            let range_end = tokens.at(cursor.saturating_sub(1).max(index)).end;
            let range = ByteRange {
                start: statement_start,
                end: range_end,
            };
            for item in pending {
                push_import(
                    scan,
                    specifier.clone(),
                    item.imported_name,
                    item.local_name,
                    item.kind,
                    range,
                    (item.name_range, item.local_range),
                );
            }
        }
        scan.skip(index, cursor);
        return cursor;
    }
    if word == "export" {
        let statement_start = token.start;
        let mut cursor = index + 1;
        if cursor >= tokens.len() {
            return cursor;
        }
        if is_punct(tokens.at(cursor), source, "*") {
            cursor += 1;
            let mut exported_name = "*".to_owned();
            if cursor + 1 < tokens.len()
                && is_ident(tokens.at(cursor), source, "as")
                && tokens.at(cursor + 1).kind == TokenKind::Ident
            {
                exported_name = text(tokens.at(cursor + 1), source).to_owned();
                cursor += 2;
            }
            let mut specifier = None;
            if cursor + 1 < tokens.len()
                && is_ident(tokens.at(cursor), source, "from")
                && tokens.at(cursor + 1).kind == TokenKind::String
            {
                specifier = Some(unquote(text(tokens.at(cursor + 1), source)));
                cursor += 2;
            }
            if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
                cursor += 1;
            }
            let range = ByteRange {
                start: statement_start,
                end: tokens.at(cursor.saturating_sub(1).max(index)).end,
            };
            scan.exports.push(RelationshipExport {
                name: None,
                exported_name,
                specifier,
                kind: RelationshipExportKind::Wildcard,
                range,
                name_range: None,
            });
            scan.skip(index, cursor);
            return cursor;
        }
        if is_punct(tokens.at(cursor), source, "{") {
            cursor += 1;
            let mut entries: Vec<(String, String, ByteRange)> = Vec::new();
            while cursor < tokens.len() && !is_punct(tokens.at(cursor), source, "}") {
                if is_punct(tokens.at(cursor), source, ",") {
                    cursor += 1;
                    continue;
                }
                if tokens.at(cursor).kind != TokenKind::Ident {
                    cursor += 1;
                    continue;
                }
                let name_token = tokens.at(cursor);
                let local_name = text(name_token, source).to_owned();
                cursor += 1;
                let mut exported_name = local_name.clone();
                if cursor + 1 < tokens.len()
                    && is_ident(tokens.at(cursor), source, "as")
                    && tokens.at(cursor + 1).kind == TokenKind::Ident
                {
                    exported_name = text(tokens.at(cursor + 1), source).to_owned();
                    cursor += 2;
                }
                entries.push((local_name, exported_name, byte_range(name_token)));
            }
            if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "}") {
                cursor += 1;
            }
            let mut specifier = None;
            if cursor + 1 < tokens.len()
                && is_ident(tokens.at(cursor), source, "from")
                && tokens.at(cursor + 1).kind == TokenKind::String
            {
                specifier = Some(unquote(text(tokens.at(cursor + 1), source)));
                cursor += 2;
            }
            if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
                cursor += 1;
            }
            let end = tokens.at(cursor.saturating_sub(1).max(index)).end;
            let range = ByteRange {
                start: statement_start,
                end,
            };
            for (local_name, exported_name, name_range) in entries {
                scan.exports.push(RelationshipExport {
                    name: Some(local_name),
                    exported_name,
                    specifier: specifier.clone(),
                    kind: if specifier.is_some() {
                        RelationshipExportKind::Reexport
                    } else {
                        RelationshipExportKind::Named
                    },
                    range,
                    name_range: Some(name_range),
                });
            }
            scan.skip(index, cursor);
            return cursor;
        }
        if is_ident(tokens.at(cursor), source, "default") {
            cursor += 1;
            let mut name = None;
            let mut name_range = None;
            let mut probe = cursor;
            while probe < tokens.len()
                && tokens.at(probe).kind == TokenKind::Ident
                && matches!(
                    text(tokens.at(probe), source),
                    "function" | "class" | "async"
                )
            {
                probe += 1;
            }
            if probe < tokens.len()
                && tokens.at(probe).kind == TokenKind::Punct
                && text(tokens.at(probe), source) == "*"
            {
                probe += 1;
            }
            if probe < tokens.len()
                && tokens.at(probe).kind == TokenKind::Ident
                && !matches!(
                    text(tokens.at(probe), source),
                    "function" | "class" | "async" | "new"
                )
            {
                name = Some(text(tokens.at(probe), source).to_owned());
                name_range = Some(byte_range(tokens.at(probe)));
            }
            let range = ByteRange {
                start: statement_start,
                end: tokens.at(cursor.saturating_sub(1).max(index)).end,
            };
            scan.exports.push(RelationshipExport {
                name,
                exported_name: "default".to_owned(),
                specifier: None,
                kind: RelationshipExportKind::Default,
                range,
                name_range,
            });
            scan.skip(index, cursor);
            return cursor;
        }
        scan.skip(index, cursor);
        return cursor;
    }
    index + 1
}
