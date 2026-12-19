//! Tree inspection, diagnostics, and structural dump helpers.

use super::*;

impl CoreTree {
    #[must_use]
    pub fn stats(&self) -> TreeStats {
        let mut stats = TreeStats {
            retained_bytes: self.retained_bytes(),
            source_bytes: self.root.width,
            ..TreeStats::default()
        };
        let mut stack: Vec<(&GreenNode, usize)> = vec![(&self.root, 1)];
        while let Some((node, depth)) = stack.pop() {
            stats.nodes += 1;
            stats.max_depth = stats.max_depth.max(depth);
            if node.flags.contains(NodeFlags::ERROR) {
                stats.error_nodes += 1;
            }
            if node.flags.contains(NodeFlags::OPAQUE) {
                stats.opaque_nodes += 1;
            }
            for child in node.children.iter() {
                match child {
                    GreenChild::Node { node, .. } => stack.push((node, depth + 1)),
                    GreenChild::Token(token) => {
                        stats.tokens += 1;
                        if token.is_missing() {
                            stats.missing_tokens += 1;
                        }
                    }
                }
            }
        }
        stats
    }

    /// Deterministic structural dump used for differential tests. Includes
    /// depths, kinds, fields, flags, spans, and leaf tokens; no addresses/ids.
    #[must_use]
    pub fn structural_dump(&self) -> String {
        let mut dump = String::new();
        let walk = self.walk();
        for item in walk {
            match item {
                WalkItem::Node {
                    depth,
                    field,
                    kind,
                    flags,
                    span,
                    ..
                } => {
                    for _ in 0..depth {
                        dump.push_str("  ");
                    }
                    dump.push_str(&format!(
                        "N {} field={} flags={} span={}\n",
                        kind, field, flags.0, span
                    ));
                }
                WalkItem::Token {
                    depth,
                    field,
                    kind,
                    flags,
                    span,
                    ..
                } => {
                    for _ in 0..depth {
                        dump.push_str("  ");
                    }
                    dump.push_str(&format!(
                        "T {} field={} flags={} span={}\n",
                        kind, field, flags.0, span
                    ));
                }
            }
        }
        dump
    }

    /// Collect diagnostic spans from error/missing leaves when a frontend did
    /// not provide richer diagnostics.
    #[must_use]
    pub fn embedded_error_diagnostics(&self) -> Vec<CoreDiagnostic> {
        use crate::engine::diagnostics::DiagnosticKind;
        let mut out = Vec::new();
        let walk = self.walk();
        for item in walk {
            match item {
                WalkItem::Node { flags, span, .. } if flags.contains(NodeFlags::ERROR) => {
                    out.push(CoreDiagnostic::new(DiagnosticKind::Recovery, span));
                }
                WalkItem::Token {
                    kind, flags, span, ..
                } => {
                    if kind == TOKEN_MISSING || flags.contains(TokenFlags::MISSING) {
                        out.push(CoreDiagnostic::new(DiagnosticKind::MissingToken, span));
                    } else if !flags.contains(TokenFlags::OPAQUE)
                        && (kind == TOKEN_ERROR || flags.contains(TokenFlags::ERROR))
                    {
                        out.push(CoreDiagnostic::new(DiagnosticKind::Recovery, span));
                    }
                }
                _ => {}
            }
        }
        out
    }
}
