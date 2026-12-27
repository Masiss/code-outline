use super::*;

pub(super) fn scan_c_directive(source: &str, token: Token, scan: &mut ImportScan) {
    let text_value = text(token, source);
    let trimmed = text_value.trim_start_matches('#').trim_start();
    let Some(rest) = trimmed.strip_prefix("include") else {
        return;
    };
    if !rest.starts_with(|ch: char| ch.is_whitespace() || ch == '"' || ch == '<') {
        return;
    }
    let rest = rest.trim_start();
    let specifier = if let Some(inner) = rest.strip_prefix('"') {
        inner.split('"').next().unwrap_or("")
    } else if let Some(inner) = rest.strip_prefix('<') {
        inner.split('>').next().unwrap_or("")
    } else {
        ""
    };
    if specifier.is_empty() {
        return;
    }
    push_import(
        scan,
        specifier.to_owned(),
        None,
        None,
        RelationshipImportKind::Include,
        byte_range(token),
        (None, None),
    );
}

pub(super) fn scan_cpp_using(
    source: &str,
    tokens: TokenSlice<'_>,
    index: usize,
    scan: &mut ImportScan,
) -> usize {
    let token = tokens.at(index);
    if !is_ident(token, source, "using") {
        return index + 1;
    }
    let mut cursor = index + 1;
    let mut namespace_using = false;
    if cursor < tokens.len() && is_ident(tokens.at(cursor), source, "namespace") {
        namespace_using = true;
        cursor += 1;
    }
    let start_cursor = cursor;
    let mut path = String::new();
    let mut last_ident = None;
    let mut alias = None;
    while cursor < tokens.len() && !is_punct(tokens.at(cursor), source, ";") {
        let current = tokens.at(cursor);
        if current.kind == TokenKind::Ident {
            if !path.is_empty() && !path.ends_with("::") && !path.ends_with('.') {
                path.push('.');
            }
            path.push_str(text(current, source));
            last_ident = Some(current);
            cursor += 1;
        } else if current.kind == TokenKind::Punct
            && (is_punct(current, source, "::")
                || is_punct(current, source, ".")
                || is_punct(current, source, "->"))
        {
            path.push_str(text(current, source));
            cursor += 1;
        } else if is_punct(current, source, "=") {
            alias = last_ident;
            path.clear();
            last_ident = None;
            cursor += 1;
        } else if is_punct(current, source, "<") {
            let mut depth = 1usize;
            cursor += 1;
            while cursor < tokens.len() && depth > 0 {
                if is_punct(tokens.at(cursor), source, "<") {
                    depth += 1;
                } else if is_punct(tokens.at(cursor), source, ">") {
                    depth -= 1;
                }
                cursor += 1;
            }
        } else {
            cursor += 1;
        }
    }
    if cursor < tokens.len() && is_punct(tokens.at(cursor), source, ";") {
        cursor += 1;
    }
    if cursor == start_cursor {
        return index + 1;
    }
    let range = ByteRange {
        start: token.start,
        end: tokens.at(cursor.saturating_sub(1).max(index)).end,
    };
    if namespace_using && let Some(last) = last_ident {
        let local = text(last, source).to_owned();
        push_import(
            scan,
            path,
            Some(local.clone()),
            Some(local),
            RelationshipImportKind::WholeModule,
            range,
            (None, None),
        );
        scan.skip(index, cursor);
        return cursor.max(index + 1);
    }
    if let Some(local_token) = alias.or(last_ident) {
        let local_name = text(local_token, source).to_owned();
        let imported_name = path
            .rsplit("::")
            .next()
            .map(|part| part.trim_start_matches('.').to_owned())
            .filter(|part| !part.is_empty());
        push_import(
            scan,
            path,
            imported_name,
            Some(local_name),
            RelationshipImportKind::Named,
            range,
            (Some(byte_range(local_token)), Some(byte_range(local_token))),
        );
        scan.skip(index, cursor);
    }
    cursor.max(index + 1)
}
