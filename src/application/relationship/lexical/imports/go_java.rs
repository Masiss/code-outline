use super::*;

fn go_local_from_path(path: &str) -> Option<String> {
    path.rsplit('/')
        .find(|segment| !segment.is_empty())
        .map(|segment| {
            let segment = segment.split('.').next().unwrap_or(segment);
            segment.to_owned()
        })
        .filter(|segment| !segment.is_empty())
}

fn push_go_import(
    scan: &mut ImportScan,
    prefix: Option<Token>,
    specifier_token: Token,
    source: &str,
    import_token: Token,
    end_token: Token,
) {
    let specifier = unquote(text(specifier_token, source));
    let range = ByteRange {
        start: import_token.start,
        end: end_token.end,
    };
    let (kind, imported_name, local_name, name_range, local_range, is_wildcard) =
        if let Some(alias) = prefix {
            let alias_text = text(alias, source);
            if alias_text == "_" {
                (
                    RelationshipImportKind::SideEffect,
                    None,
                    None,
                    None,
                    None,
                    false,
                )
            } else if alias_text == "." {
                (
                    RelationshipImportKind::Wildcard,
                    None,
                    None,
                    None,
                    None,
                    true,
                )
            } else {
                (
                    RelationshipImportKind::WholeModule,
                    Some(alias_text.to_owned()),
                    Some(alias_text.to_owned()),
                    Some(byte_range(alias)),
                    Some(byte_range(alias)),
                    false,
                )
            }
        } else {
            let local = go_local_from_path(&specifier);
            (
                RelationshipImportKind::WholeModule,
                local.clone(),
                local,
                None,
                None,
                false,
            )
        };
    if is_wildcard {
        push_import(
            scan,
            specifier,
            None,
            None,
            RelationshipImportKind::Wildcard,
            range,
            (None, None),
        );
        return;
    }
    push_import(
        scan,
        specifier,
        imported_name,
        local_name,
        kind,
        range,
        (name_range, local_range),
    );
}

pub(super) fn scan_go(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    if !is_ident(token, source, "import") {
        return index + 1;
    }
    let mut cursor = index + 1;
    if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "(") {
        cursor += 1;
        let mut entries = Vec::new();
        while cursor < tokens.len() && !is_punct(tokens.at(cursor), source, ")") {
            let mut prefix = None;
            if tokens.at(cursor).kind == TokenKind::Ident {
                prefix = Some(tokens.at(cursor));
                cursor += 1;
            } else if is_punct(tokens.at(cursor), source, ".")
                || is_punct(tokens.at(cursor), source, "_")
            {
                cursor += 1;
            }
            if cursor < tokens.len() && tokens.at(cursor).kind == TokenKind::String {
                entries.push((prefix, tokens.at(cursor)));
                cursor += 1;
            } else {
                cursor += 1;
            }
        }
        let end = if cursor < tokens.len() {
            cursor + 1
        } else {
            cursor
        };
        let end_token = tokens.at(end.saturating_sub(1).max(index));
        for (prefix, specifier_token) in entries {
            push_go_import(scan, prefix, specifier_token, source, token, end_token);
        }
        scan.skip(index, end);
        return end;
    }
    let mut prefix = None;
    if cursor < tokens.len()
        && tokens.at(cursor).kind == TokenKind::Ident
        && (cursor + 1 < tokens.len() && tokens.at(cursor + 1).kind == TokenKind::String)
    {
        prefix = Some(tokens.at(cursor));
        cursor += 1;
    }
    if cursor < tokens.len() && tokens.at(cursor).kind == TokenKind::String {
        let specifier_token = tokens.at(cursor);
        cursor += 1;
        if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
            cursor += 1;
        }
        push_go_import(
            scan,
            prefix,
            specifier_token,
            source,
            token,
            tokens.at(cursor.saturating_sub(1).max(index)),
        );
        scan.skip(index, cursor);
        return cursor;
    }
    index + 1
}

pub(super) fn scan_java(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    if !is_ident(token, source, "import") {
        return index + 1;
    }
    let mut cursor = index + 1;
    if cursor < tokens.len() && is_ident(tokens.at(cursor), source, "static") {
        cursor += 1;
    }
    let start_cursor = cursor;
    let mut wildcard = false;
    let mut last_ident = None;
    let mut path = String::new();
    while cursor < tokens.len() && !is_punct(tokens.at(cursor), source, ";") {
        let current = tokens.at(cursor);
        if current.kind == TokenKind::Ident {
            if !path.is_empty() && !path.ends_with('.') {
                path.push('.');
            }
            path.push_str(text(current, source));
            last_ident = Some(current);
            cursor += 1;
        } else if is_punct(current, source, ".") {
            path.push('.');
            cursor += 1;
        } else if is_punct(current, source, "*") {
            wildcard = true;
            path.push('*');
            cursor += 1;
        } else {
            cursor += 1;
        }
    }
    if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
        cursor += 1;
    }
    if cursor > start_cursor {
        let range = ByteRange {
            start: token.start,
            end: tokens.at(cursor.saturating_sub(1).max(index)).end,
        };
        if wildcard {
            push_import(
                scan,
                path.trim_end_matches(".*").to_owned(),
                None,
                None,
                RelationshipImportKind::Wildcard,
                range,
                (None, None),
            );
        } else if let Some(last) = last_ident {
            let name = text(last, source).to_owned();
            push_import(
                scan,
                path,
                Some(name.clone()),
                Some(name),
                RelationshipImportKind::Named,
                range,
                (Some(byte_range(last)), Some(byte_range(last))),
            );
        }
        scan.skip(index, cursor);
    }
    cursor.max(index + 1)
}

pub(super) fn scan_csharp(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    if !is_ident(token, source, "using") {
        return index + 1;
    }
    if index + 1 < tokens.len() && is_punct(tokens.at(index + 1), source, "(") {
        return index + 1;
    }
    let mut cursor = index + 1;
    if cursor < tokens.len() && is_ident(tokens.at(cursor), source, "static") {
        cursor += 1;
    }
    if cursor < tokens.len() && is_ident(tokens.at(cursor), source, "global") {
        cursor += 1;
    }
    let mut first_path = String::new();
    let mut first_last = None;
    let mut alias = None;
    let mut target_path = String::new();
    let mut target_last = None;
    let path_end = |source: &str,
                    tokens: TokenSlice<'_>,
                    cursor: &mut usize,
                    path: &mut String,
                    last: &mut Option<Token>,
                    stop_at_equal: bool| {
        while *cursor < tokens.len() {
            let current = tokens.at(*cursor);
            if current.kind == TokenKind::Punct {
                let text_value = current.text(source);
                if text_value == ";"
                    || (stop_at_equal && text_value == "=")
                    || current.has_line_break_before()
                {
                    break;
                }
                if text_value == "." || text_value == "::" {
                    path.push_str(text_value);
                    *cursor += 1;
                    continue;
                }
                break;
            }
            if current.kind == TokenKind::Ident {
                if !path.is_empty() && !path.ends_with("::") && !path.ends_with('.') {
                    path.push('.');
                }
                path.push_str(current.text(source));
                *last = Some(current);
                *cursor += 1;
                continue;
            }
            break;
        }
    };
    path_end(
        source,
        tokens,
        &mut cursor,
        &mut first_path,
        &mut first_last,
        true,
    );
    if cursor < tokens.len() && is_punct(tokens.at(cursor), source, "=") {
        alias = first_last;
        cursor += 1;
        path_end(
            source,
            tokens,
            &mut cursor,
            &mut target_path,
            &mut target_last,
            false,
        );
    }
    while cursor < tokens.len() && !is_punct(tokens.at(cursor), source, ";") {
        if cursor > index + 1 && tokens.at(cursor).has_line_break_before() {
            break;
        }
        cursor += 1;
    }
    if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
        cursor += 1;
    }
    let range = ByteRange {
        start: token.start,
        end: tokens.at(cursor.saturating_sub(1).max(index)).end,
    };
    if let Some(alias_token) = alias {
        let alias_name = text(alias_token, source).to_owned();
        let imported = target_last.map(|last| text(last, source).to_owned());
        push_import(
            scan,
            target_path,
            imported,
            Some(alias_name),
            RelationshipImportKind::Named,
            range,
            (Some(byte_range(alias_token)), Some(byte_range(alias_token))),
        );
    } else if let Some(last) = first_last {
        let name = text(last, source).to_owned();
        push_import(
            scan,
            first_path,
            Some(name.clone()),
            Some(name),
            RelationshipImportKind::WholeModule,
            range,
            (Some(byte_range(last)), Some(byte_range(last))),
        );
    }
    scan.skip(index, cursor);
    cursor.max(index + 1)
}
