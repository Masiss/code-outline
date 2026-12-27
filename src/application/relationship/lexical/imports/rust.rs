use super::*;

struct RustUse {
    specifier: String,
    imported_name: Option<String>,
    local_name: Option<String>,
    name_range: Option<ByteRange>,
    local_range: Option<ByteRange>,
    wildcard: bool,
}

fn flush_rust_use(
    prefix: &[String],
    segments: &[String],
    alias: Option<(String, ByteRange)>,
    name_tok: Option<ByteRange>,
    out: &mut Vec<RustUse>,
) {
    let mut full: Vec<String> = prefix.to_vec();
    full.extend(segments.iter().cloned());
    if full.is_empty() {
        return;
    }
    if full.last().is_some_and(|segment| segment == "self") && full.len() > 1 {
        full.pop();
    }
    let imported = full.last().cloned();
    let local = alias
        .as_ref()
        .map(|(name, _)| name.clone())
        .or(imported.clone());
    let local_range = alias.as_ref().map(|(_, range)| *range).or(name_tok);
    out.push(RustUse {
        specifier: full.join("::"),
        imported_name: imported,
        local_name: local,
        name_range: name_tok,
        local_range,
        wildcard: false,
    });
}

fn parse_rust_use_node(
    source: &str,
    tokens: TokenSlice<'_>,
    cursor: &mut usize,
    end: usize,
    prefix: &[String],
    out: &mut Vec<RustUse>,
) {
    let mut segments: Vec<String> = Vec::new();
    let mut name_tok = None;
    let mut alias: Option<(String, ByteRange)> = None;
    while *cursor < end {
        let token = tokens.at(*cursor);
        if token.kind == TokenKind::Ident && text(token, source) == "as" {
            *cursor += 1;
            if *cursor < end && tokens.at(*cursor).kind == TokenKind::Ident {
                let alias_token = tokens.at(*cursor);
                alias = Some((
                    text(alias_token, source).to_owned(),
                    byte_range(alias_token),
                ));
                *cursor += 1;
            }
            break;
        }
        if token.kind == TokenKind::Ident {
            let segment = text(token, source);
            segments.push(segment.to_owned());
            name_tok = Some(byte_range(token));
            *cursor += 1;
            if *cursor < end && is_punct(tokens.at(*cursor), source, "::") {
                *cursor += 1;
                if *cursor < end && is_punct(tokens.at(*cursor), source, "{") {
                    *cursor += 1;
                    let mut nested = prefix.to_vec();
                    nested.append(&mut segments);
                    while *cursor < end {
                        if is_punct(tokens.at(*cursor), source, ",") {
                            *cursor += 1;
                            continue;
                        }
                        if is_punct(tokens.at(*cursor), source, "}") {
                            *cursor += 1;
                            break;
                        }
                        let before = *cursor;
                        parse_rust_use_node(source, tokens, cursor, end, &nested, out);
                        if *cursor == before {
                            *cursor += 1;
                        }
                    }
                    return;
                }
                continue;
            }
            if *cursor < end
                && tokens.at(*cursor).kind == TokenKind::Ident
                && text(tokens.at(*cursor), source) == "as"
            {
                continue;
            }
            if *cursor < end && is_punct(tokens.at(*cursor), source, "{") {
                *cursor += 1;
                let mut nested = prefix.to_vec();
                nested.append(&mut segments);
                while *cursor < end {
                    if is_punct(tokens.at(*cursor), source, ",") {
                        *cursor += 1;
                        continue;
                    }
                    if is_punct(tokens.at(*cursor), source, "}") {
                        *cursor += 1;
                        break;
                    }
                    let before = *cursor;
                    parse_rust_use_node(source, tokens, cursor, end, &nested, out);
                    if *cursor == before {
                        *cursor += 1;
                    }
                }
                return;
            }
            break;
        }
        if is_punct(token, source, "*") {
            let mut full = prefix.to_vec();
            full.extend(segments.iter().cloned());
            out.push(RustUse {
                specifier: full.join("::"),
                imported_name: None,
                local_name: None,
                name_range: None,
                local_range: None,
                wildcard: true,
            });
            *cursor += 1;
            return;
        }
        break;
    }
    if !segments.is_empty() || alias.is_some() {
        flush_rust_use(prefix, &segments, alias, name_tok, out);
    }
}

pub(super) fn scan_rust(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    if !is_ident(token, source, "use") {
        return index + 1;
    }
    let mut cursor = index + 1;
    let mut end = cursor;
    while end < tokens.len() && !is_punct(tokens.at(end), source, ";") {
        end += 1;
    }
    let mut uses = Vec::new();
    while cursor < end {
        let before = cursor;
        parse_rust_use_node(source, tokens, &mut cursor, end, &[], &mut uses);
        if cursor == before {
            cursor += 1;
        }
        while cursor < end && is_punct(tokens.at(cursor), source, ",") {
            cursor += 1;
        }
    }
    if end < tokens.len() && is_punct(tokens.at(end), source, ";") {
        end += 1;
    }
    let range = ByteRange {
        start: token.start,
        end: tokens.at(end.saturating_sub(1).max(index)).end,
    };
    let is_public = index > 0 && is_ident(tokens.at(index - 1), source, "pub");
    for item in uses {
        if item.wildcard {
            push_import(
                scan,
                item.specifier,
                None,
                None,
                RelationshipImportKind::Wildcard,
                range,
                (None, None),
            );
        } else {
            if is_public && let Some(local) = &item.local_name {
                scan.exports.push(RelationshipExport {
                    name: item.imported_name.clone(),
                    exported_name: local.clone(),
                    specifier: Some(item.specifier.clone()),
                    kind: RelationshipExportKind::Reexport,
                    range,
                    name_range: item.name_range,
                });
            }
            push_import(
                scan,
                item.specifier,
                item.imported_name,
                item.local_name,
                RelationshipImportKind::Named,
                range,
                (item.name_range, item.local_range),
            );
        }
    }
    scan.skip(index, end);
    end
}
