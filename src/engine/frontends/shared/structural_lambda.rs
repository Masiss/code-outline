//! Shared lambda/closure expression parsing for the structural body post-pass.
//!
//! Language frontends declare their syntax family through `LambdaSyntax`; this
//! module owns delimiter/body matching and produces existing schema role kinds.

use super::structural::LambdaSyntax;
use super::structural_expr::ExprCursor;
use super::structural_parse::Ast;

pub(super) fn try_parse_lambda(cursor: &mut ExprCursor<'_, '_, '_>) -> Option<Ast> {
    let syntax = cursor.parser.language.lambda_syntax();
    if matches!(syntax, LambdaSyntax::None) || cursor.parser.kinds.lambda_expression.is_none() {
        return None;
    }
    let start = cursor.pos;
    let parsed = match syntax {
        LambdaSyntax::None => None,
        LambdaSyntax::Arrow(arrow) => parse_arrow_lambda(cursor, arrow),
        LambdaSyntax::RustClosure => parse_rust_closure(cursor),
        LambdaSyntax::CppCapture => parse_cpp_lambda(cursor),
    };
    if parsed.is_none() {
        cursor.pos = start;
    }
    parsed
}

fn lambda_kind(cursor: &ExprCursor<'_, '_, '_>) -> crate::engine::schema::NodeKindId {
    cursor
        .parser
        .kinds
        .lambda_expression
        .expect("lambda kind checked")
}

fn arrow_at(cursor: &ExprCursor<'_, '_, '_>, pos: usize, arrow: &str) -> Option<usize> {
    let (operator, consumed) = cursor.parser.operator_at(pos, cursor.hi)?;
    (operator == arrow).then_some(consumed)
}

fn parse_body(cursor: &mut ExprCursor<'_, '_, '_>, pos: usize) -> Option<Ast> {
    if cursor.parser.text(pos) != Some("{") {
        cursor.pos = pos;
        return cursor.parse_assignment();
    }
    let (block, next) = cursor.parser.parse_block_at(pos)?;
    if next > cursor.hi {
        return None;
    }
    cursor.pos = next;
    Some(block)
}

fn arrow_lambda(
    cursor: &mut ExprCursor<'_, '_, '_>,
    start_flat: usize,
    body_pos: usize,
) -> Option<Ast> {
    let body = parse_body(cursor, body_pos)?;
    let kind = lambda_kind(cursor);
    Some(
        cursor
            .parser
            .ast_from_flat(kind, start_flat, body.end_flat, vec![body]),
    )
}

fn parse_arrow_lambda(cursor: &mut ExprCursor<'_, '_, '_>, arrow: &str) -> Option<Ast> {
    let start = cursor.pos;
    let start_flat = cursor.parser.syntax[start].flat;
    if cursor.parser.text(start) == Some("(") {
        let close = cursor.parser.find_matching(start, "(", ")")?;
        let consumed = arrow_at(cursor, close + 1, arrow)?;
        return arrow_lambda(cursor, start_flat, close + 1 + consumed);
    }
    let token = cursor.parser.text(start)?;
    let first = token.chars().next()?;
    if !(first == '_' || first.is_alphabetic()) {
        return None;
    }
    let consumed = arrow_at(cursor, start + 1, arrow)?;
    arrow_lambda(cursor, start_flat, start + 1 + consumed)
}

fn parse_rust_closure(cursor: &mut ExprCursor<'_, '_, '_>) -> Option<Ast> {
    let start = cursor.pos;
    let start_flat = cursor.parser.syntax[start].flat;
    let mut pipe = start;
    if cursor.parser.text(pipe) == Some("move") {
        pipe += 1;
    }
    let open = cursor.parser.text(pipe)?;
    let body_pos = if open == "||" {
        pipe + 1
    } else if open == "|" {
        let mut close = None;
        for pos in pipe + 1..cursor.hi {
            if cursor.parser.text(pos) == Some("|") {
                close = Some(pos);
                break;
            }
        }
        close? + 1
    } else {
        return None;
    };
    arrow_lambda(cursor, start_flat, body_pos)
}

fn parse_cpp_lambda(cursor: &mut ExprCursor<'_, '_, '_>) -> Option<Ast> {
    let start = cursor.pos;
    if cursor.parser.text(start) != Some("[") {
        return None;
    }
    let start_flat = cursor.parser.syntax[start].flat;
    let close = cursor.parser.find_matching(start, "[", "]")?;
    let mut pos = close + 1;
    if cursor.parser.text(pos) == Some("(") {
        let params_close = cursor.parser.find_matching(pos, "(", ")")?;
        pos = params_close + 1;
    }
    let mut brace = None;
    while pos < cursor.hi {
        match cursor.parser.text(pos)? {
            "{" => {
                brace = Some(pos);
                break;
            }
            ";" | "," | "}" | ")" | "]" | "=" => return None,
            _ => pos += 1,
        }
    }
    let brace = brace?;
    let (block, next) = cursor.parser.parse_block_at(brace)?;
    if next > cursor.hi {
        return None;
    }
    cursor.pos = next;
    let kind = lambda_kind(cursor);
    Some(
        cursor
            .parser
            .ast_from_flat(kind, start_flat, block.end_flat, vec![block]),
    )
}
