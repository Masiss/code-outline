//! Compact persistent encoder/decoder for JavaScript lexer restart states.

use super::*;
use crate::engine::frontends::shared::varint::{decode_u32, encode_u32};
use crate::engine::source::EngineSpan as Span;

pub(super) fn encode(state: &JsLexState, out: &mut Vec<u8>, boundary: u32) {
    out.clear();
    match &state.phase {
        JsPhase::Ready {
            scanner,
            pending_line_break,
        } => {
            out.push(0);
            let mut flags = u8::from(*pending_line_break);
            flags |= scanner_flags(*scanner) << 1;
            let lookahead = scanner.lookahead_horizon.max(scanner.offset);
            let has_lookahead = lookahead > scanner.offset;
            if has_lookahead {
                flags |= 0x80;
            }
            if state.previous_at {
                flags |= 0x40;
            }
            out.push(flags);
            let offset_rel =
                u32::try_from(scanner.offset.saturating_sub(boundary as usize)).unwrap_or(u32::MAX);
            encode_u32(out, offset_rel);
            encode_u32(out, state.cursor.saturating_sub(boundary));
            if has_lookahead {
                let lookahead_rel =
                    u32::try_from(lookahead.saturating_sub(boundary as usize)).unwrap_or(u32::MAX);
                encode_u32(out, lookahead_rel);
            }
        }
        JsPhase::PendingLexeme {
            lexeme,
            scanner_after,
            pending_line_break,
        } => {
            out.push(1);
            let mut flags = u8::from(*pending_line_break);
            flags |= u8::from(lexeme.line_break_before) << 1;
            flags |= u8::from(lexeme.line_break_within) << 2;
            flags |= scanner_flags(*scanner_after) << 3;
            let lookahead = scanner_after.lookahead_horizon.max(scanner_after.offset);
            let has_lookahead = lookahead > scanner_after.offset;
            if has_lookahead {
                flags |= 0x80;
            }
            if state.previous_at {
                flags |= 0x40;
            }
            out.push(flags);
            out.push(lexeme_kind_tag(lexeme.kind));
            encode_u32(out, lexeme.span.end.saturating_sub(lexeme.span.start));
            let offset_rel = u32::try_from(scanner_after.offset.saturating_sub(boundary as usize))
                .unwrap_or(u32::MAX);
            encode_u32(out, offset_rel);
            if has_lookahead {
                let lookahead_rel =
                    u32::try_from(lookahead.saturating_sub(boundary as usize)).unwrap_or(u32::MAX);
                encode_u32(out, lookahead_rel);
            }
        }
    }
}

pub(super) fn decode(bytes: &[u8], boundary: u32) -> Option<JsLexState> {
    let tag = *bytes.first()?;
    let flags = *bytes.get(1)?;
    let mut position = 2usize;
    match tag {
        0 => {
            if flags & !0xcf != 0 {
                return None;
            }
            let offset_rel = decode_u32(bytes, &mut position)? as usize;
            let cursor_rel = decode_u32(bytes, &mut position)?;
            let offset = (boundary as usize).checked_add(offset_rel)?;
            let lookahead_horizon = if flags & 0x80 != 0 {
                let rel = decode_u32(bytes, &mut position)? as usize;
                (boundary as usize).checked_add(rel)?
            } else {
                offset
            };
            if lookahead_horizon < offset || position != bytes.len() {
                return None;
            }
            let scanner = ScannerState {
                offset,
                can_start_regex: flags & 2 != 0,
                can_start_jsx: flags & 4 != 0,
                line_break: flags & 8 != 0,
                lookahead_horizon,
            };
            Some(JsLexState {
                cursor: boundary.checked_add(cursor_rel)?,
                phase: JsPhase::Ready {
                    scanner,
                    pending_line_break: flags & 1 != 0,
                },
                previous_at: flags & 0x40 != 0,
            })
        }
        1 => {
            let kind = kind_from_tag(*bytes.get(position)?)?;
            position += 1;
            let width = decode_u32(bytes, &mut position)?;
            let offset_rel = decode_u32(bytes, &mut position)? as usize;
            let offset = (boundary as usize).checked_add(offset_rel)?;
            let lookahead_horizon = if flags & 0x80 != 0 {
                let rel = decode_u32(bytes, &mut position)? as usize;
                (boundary as usize).checked_add(rel)?
            } else {
                offset
            };
            if lookahead_horizon < offset || position != bytes.len() {
                return None;
            }
            let end = boundary.checked_add(width)?;
            let scanner_after = ScannerState {
                offset,
                can_start_regex: flags & 8 != 0,
                can_start_jsx: flags & 16 != 0,
                line_break: flags & 32 != 0,
                lookahead_horizon,
            };
            Some(JsLexState {
                cursor: end,
                phase: JsPhase::PendingLexeme {
                    lexeme: Lexeme {
                        kind,
                        span: Span::new(boundary, end),
                        line_break_before: flags & 2 != 0,
                        line_break_within: flags & 4 != 0,
                    },
                    scanner_after,
                    pending_line_break: flags & 1 != 0,
                },
                previous_at: flags & 0x40 != 0,
            })
        }
        _ => None,
    }
}
