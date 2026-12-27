use super::*;

fn python_statement_end(tokens: TokenSlice<'_>, source: &str, start: usize) -> usize {
    let mut depth = 0usize;
    let mut index = start;
    while index < tokens.len() {
        let token = tokens.at(index);
        if depth == 0 && token.has_line_break_before() {
            return index;
        }
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                ";" if depth == 0 => return index + 1,
                _ => {}
            }
        }
        index += 1;
    }
    index
}

pub(super) fn scan_python(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    if is_ident(token, source, "import") {
        let mut cursor = index + 1;
        let mut entries = Vec::new();
        loop {
            if cursor >= tokens.len() || tokens.at(cursor).has_line_break_before() {
                break;
            }
            if tokens.at(cursor).kind != TokenKind::Ident {
                break;
            }
            let first_token = tokens.at(cursor);
            let first = text(first_token, source).to_owned();
            let mut segments = vec![first];
            cursor += 1;
            while cursor + 1 < tokens.len()
                && is_punct(tokens.at(cursor), source, ".")
                && tokens.at(cursor + 1).kind == TokenKind::Ident
            {
                segments.push(text(tokens.at(cursor + 1), source).to_owned());
                cursor += 2;
            }
            let mut local = segments.first().cloned().unwrap_or_default();
            let mut local_token = first_token;
            let imported = segments.last().cloned();
            if cursor + 1 < tokens.len()
                && is_ident(tokens.at(cursor), source, "as")
                && tokens.at(cursor + 1).kind == TokenKind::Ident
            {
                local_token = tokens.at(cursor + 1);
                local = text(local_token, source).to_owned();
                cursor += 2;
            }
            entries.push((
                segments.join("."),
                imported,
                local,
                first_token,
                local_token,
            ));
            if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ",") {
                cursor += 1;
                continue;
            }
            break;
        }
        let end = python_statement_end(tokens, source, cursor).max(cursor);
        let range = ByteRange {
            start: token.start,
            end: tokens.at(end.saturating_sub(1).max(index)).end,
        };
        for (specifier, imported, local, first_token, local_token) in entries {
            push_import(
                scan,
                specifier,
                imported,
                Some(local),
                RelationshipImportKind::WholeModule,
                range,
                (Some(byte_range(first_token)), Some(byte_range(local_token))),
            );
        }
        scan.skip(index, end);
        return end;
    }
    if is_ident(token, source, "from") {
        let mut cursor = index + 1;
        let mut module = String::new();
        while cursor < tokens.len() && !is_ident(tokens.at(cursor), source, "import") {
            let current = tokens.at(cursor);
            if is_punct(current, source, ".") {
                module.push('.');
            } else if current.kind == TokenKind::Ident {
                if !module.is_empty() && !module.ends_with('.') {
                    module.push('.');
                }
                module.push_str(text(current, source));
            } else if current.has_line_break_before() {
                break;
            }
            cursor += 1;
            if cursor - index > 256 {
                break;
            }
        }
        if cursor >= tokens.len() || !is_ident(tokens.at(cursor), source, "import") {
            let end = python_statement_end(tokens, source, cursor).max(cursor);
            scan.skip(index, end);
            return end;
        }
        cursor += 1;
        let mut entries = Vec::new();
        let mut depth = 0usize;
        if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "(") {
            depth = 1;
            cursor += 1;
        }
        loop {
            while cursor < tokens.len()
                && (is_punct(tokens.at(cursor), source, ",")
                    || is_punct(tokens.at(cursor), source, "\\"))
            {
                cursor += 1;
            }
            if cursor >= tokens.len() {
                break;
            }
            if depth > 0 && is_punct(tokens.at(cursor), source, ")") {
                cursor += 1;
                break;
            }
            if cursor > index + 1 && depth == 0 && tokens.at(cursor).has_line_break_before() {
                break;
            }
            if is_punct(tokens.at(cursor), source, "*") {
                entries.push((None, None, None, None, RelationshipImportKind::Wildcard));
                cursor += 1;
            } else if tokens.at(cursor).kind == TokenKind::Ident {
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
                entries.push((
                    Some(imported),
                    Some(text(local_token, source).to_owned()),
                    Some(byte_range(imported_token)),
                    Some(byte_range(local_token)),
                    RelationshipImportKind::Named,
                ));
            } else {
                break;
            }
            while cursor < tokens.len() && is_punct(tokens.at(cursor), source, ",") {
                cursor += 1;
            }
            if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ")") {
                cursor += 1;
                break;
            }
            if depth == 0 && cursor < tokens.len() && tokens.at(cursor).has_line_break_before() {
                break;
            }
        }
        let end = python_statement_end(tokens, source, cursor).max(cursor);
        if module != "__future__" {
            let range = ByteRange {
                start: token.start,
                end: tokens.at(end.saturating_sub(1).max(index)).end,
            };
            for (imported, local, name_range, local_range, kind) in entries {
                push_import(
                    scan,
                    module.clone(),
                    imported,
                    local,
                    kind,
                    range,
                    (name_range, local_range),
                );
            }
        }
        scan.skip(index, end);
        return end;
    }
    if is_ident(token, source, "__all__") {
        let mut cursor = index + 1;
        if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "=") {
            cursor += 1;
            while cursor < tokens.len() && tokens.at(cursor).kind == TokenKind::String {
                let string_token = tokens.at(cursor);
                let name = unquote(text(string_token, source));
                scan.exports.push(RelationshipExport {
                    name: Some(name.clone()),
                    exported_name: name,
                    specifier: None,
                    kind: RelationshipExportKind::Named,
                    range: byte_range(string_token),
                    name_range: Some(byte_range(string_token)),
                });
                cursor += 1;
                if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ",") {
                    cursor += 1;
                } else {
                    break;
                }
            }
            let end = python_statement_end(tokens, source, cursor).max(cursor);
            scan.skip(index, end);
            return end;
        }
    }
    index + 1
}
