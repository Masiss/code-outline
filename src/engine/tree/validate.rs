//! Core tree invariant and schema validation.

use super::*;

pub(crate) enum ParseTreeValidationError {
    Lossless(String),
    Schema(String),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TreeOpaqueKind {
    ProjectionCut,
    OpaqueToken,
    ExcludedGap,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TreeOpaqueRegion {
    pub span: Span,
    pub kind: TreeOpaqueKind,
}

impl CoreTree {
    /// Validate that every node/field/token kind in the tree is declared by
    /// the language spec, and that the root/error kinds match the spec.
    pub fn validate_schema(&self, spec: &LanguageSpec) -> Result<(), String> {
        if self.root.kind != spec.root_kind {
            return Err(format!(
                "root kind {} != spec root {}",
                self.root.kind, spec.root_kind
            ));
        }
        let max_node = spec
            .node_kinds
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0) as usize;
        let mut node_declared = vec![false; max_node + 1];
        for item in spec.node_kinds.iter() {
            node_declared[item.id as usize] = true;
        }
        let max_field = spec.fields.iter().map(|item| item.id).max().unwrap_or(0) as usize;
        let mut field_declared = vec![false; max_field + 1];
        for item in spec.fields.iter() {
            field_declared[item.id as usize] = true;
        }
        let max_token = spec
            .token_kinds
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0) as usize;
        let mut token_declared = vec![false; max_token + 1];
        for item in spec.token_kinds.iter() {
            token_declared[item.id as usize] = true;
        }
        let node_is_declared =
            |kind: NodeKindId| node_declared.get(kind as usize).copied().unwrap_or(false);
        let field_is_declared = |field: FieldId| {
            field == 0 || field_declared.get(field as usize).copied().unwrap_or(false)
        };
        let token_is_declared = |kind: TokenKindId| {
            matches!(kind, TOKEN_EOF | TOKEN_ERROR | TOKEN_MISSING)
                || (kind >= FIRST_CUSTOM_TOKEN
                    && token_declared.get(kind as usize).copied().unwrap_or(false))
        };
        for item in self.walk() {
            match item {
                WalkItem::Node {
                    kind, field, span, ..
                } => {
                    if !node_is_declared(kind) {
                        return Err(format!(
                            "node kind {kind} not declared in spec {} at {span}",
                            spec.id
                        ));
                    }
                    if !field_is_declared(field) {
                        return Err(format!(
                            "field {field} not declared in spec {} at {span}",
                            spec.id
                        ));
                    }
                }
                WalkItem::Token {
                    kind,
                    field,
                    span,
                    token,
                    ..
                } => {
                    if field != 0 {
                        return Err(format!("token has nonzero field {field} at {span}"));
                    }
                    if !token_is_declared(kind) {
                        return Err(format!(
                            "token kind {kind} not declared in spec {} at {span}",
                            spec.id
                        ));
                    }
                    if token.width != span.end.saturating_sub(span.start) {
                        return Err(format!("token span width mismatch at {span}"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Combined lossless + schema validation for the parse driver: one
    /// direct iterative traversal over children (no double child scan, no
    /// WalkItem materialization), preserving lossless-before-schema precedence
    /// and collecting opaque regions in pre-order.
    pub(crate) fn validate_parse_invariants(
        &self,
        source: &str,
        spec: &LanguageSpec,
        opaque_regions: &mut Vec<TreeOpaqueRegion>,
    ) -> Result<(), ParseTreeValidationError> {
        let mut schema_err = if self.root.kind != spec.root_kind {
            Some(format!(
                "root kind {} != spec root {}",
                self.root.kind, spec.root_kind
            ))
        } else {
            None
        };
        let max_node = spec
            .node_kinds
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0) as usize;
        let mut node_declared = vec![false; max_node + 1];
        for item in spec.node_kinds.iter() {
            node_declared[item.id as usize] = true;
        }
        let max_field = spec.fields.iter().map(|item| item.id).max().unwrap_or(0) as usize;
        let mut field_declared = vec![false; max_field + 1];
        for item in spec.fields.iter() {
            field_declared[item.id as usize] = true;
        }
        let max_token = spec
            .token_kinds
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0) as usize;
        let mut token_declared = vec![false; max_token + 1];
        for item in spec.token_kinds.iter() {
            token_declared[item.id as usize] = true;
        }

        let check_node_schema = |kind: NodeKindId,
                                 field: FieldId,
                                 span: Span,
                                 schema_err: &mut Option<String>| {
            if schema_err.is_some() {
                return;
            }
            if !node_declared.get(kind as usize).copied().unwrap_or(false) {
                *schema_err = Some(format!(
                    "node kind {kind} not declared in spec {} at {span}",
                    spec.id
                ));
            } else if field != 0 && !field_declared.get(field as usize).copied().unwrap_or(false) {
                *schema_err = Some(format!(
                    "field {field} not declared in spec {} at {span}",
                    spec.id
                ));
            }
        };
        let root_span = Span::new(0, self.root.width);
        if self.root.flags.contains(NodeFlags::OPAQUE) {
            opaque_regions.push(TreeOpaqueRegion {
                span: root_span,
                kind: TreeOpaqueKind::ProjectionCut,
            });
        }
        check_node_schema(self.root.kind, 0, root_span, &mut schema_err);

        enum Child<'a> {
            Token(GreenToken),
            Node(FieldId, &'a GreenNode),
        }
        struct Frame<'a> {
            node: &'a GreenNode,
            start: u32,
            next_child: usize,
            child_offset: u32,
            child_sum: u32,
        }

        let mut offset = 0u32;
        let mut stack = Vec::with_capacity(16);
        stack.push(Frame {
            node: &self.root,
            start: 0,
            next_child: 0,
            child_offset: 0,
            child_sum: 0,
        });
        while let Some(frame) = stack.last() {
            if frame.next_child >= frame.node.children.len() {
                let done = stack.pop().expect("non-empty validation stack");
                if done.child_sum != done.node.width {
                    let node_span =
                        Span::new(done.start, done.start.saturating_add(done.node.width));
                    return Err(ParseTreeValidationError::Lossless(format!(
                        "node span {node_span} width {} != sum of child widths {}",
                        done.node.width, done.child_sum
                    )));
                }
                continue;
            }
            let child = match &frame.node.children[frame.next_child] {
                GreenChild::Token(token) => Child::Token(*token),
                GreenChild::Node { field, node } => Child::Node(*field, node),
            };
            let width = match &child {
                Child::Token(token) => token.width,
                Child::Node(_, node) => node.width,
            };
            let frame = stack.last_mut().expect("non-empty validation stack");
            let child_start = frame.child_offset;
            frame.next_child += 1;
            frame.child_offset = frame.child_offset.saturating_add(width);
            frame.child_sum = frame.child_sum.checked_add(width).ok_or_else(|| {
                ParseTreeValidationError::Lossless(format!(
                    "node child width overflow at {}",
                    Span::new(child_start, child_start.saturating_add(width))
                ))
            })?;
            let span = Span::new(child_start, child_start.saturating_add(width));
            match child {
                Child::Token(token) => {
                    if token.is_missing() || token.kind == TOKEN_MISSING || token.is_synthetic() {
                        if token.width != 0 {
                            return Err(ParseTreeValidationError::Lossless(format!(
                                "synthetic/missing token must be zero-width: span {span}"
                            )));
                        }
                    } else if !(token.kind == TOKEN_ERROR && token.width == 0) {
                        if span.start != offset {
                            return Err(ParseTreeValidationError::Lossless(format!(
                                "leaf starts at {} but expected {offset}",
                                span.start
                            )));
                        }
                        validate_span_len(source, span.start as usize, span.end as usize).map_err(
                            |error| {
                                ParseTreeValidationError::Lossless(format!(
                                    "invalid leaf span {span}: {error}"
                                ))
                            },
                        )?;
                        offset = span.end;
                    }
                    if schema_err.is_none() {
                        // Tokens in GreenChild have no explicit field.
                        if !(matches!(token.kind, TOKEN_EOF | TOKEN_ERROR | TOKEN_MISSING)
                            || (token.kind >= FIRST_CUSTOM_TOKEN
                                && token_declared
                                    .get(token.kind as usize)
                                    .copied()
                                    .unwrap_or(false)))
                        {
                            schema_err = Some(format!(
                                "token kind {} not declared in spec {} at {span}",
                                token.kind, spec.id
                            ));
                        } else if token.width != span.end.saturating_sub(span.start) {
                            schema_err = Some(format!("token span width mismatch at {span}"));
                        }
                    }
                    if token.flags.contains(TokenFlags::OPAQUE)
                        && token.width > 0
                        && !opaque_regions.iter().any(|region| {
                            span.start >= region.span.start && span.end <= region.span.end
                        })
                    {
                        opaque_regions.push(TreeOpaqueRegion {
                            span,
                            kind: if token.kind == TOKEN_ERROR {
                                TreeOpaqueKind::ExcludedGap
                            } else {
                                TreeOpaqueKind::OpaqueToken
                            },
                        });
                    }
                }
                Child::Node(field, node) => {
                    check_node_schema(node.kind, field, span, &mut schema_err);
                    if node.flags.contains(NodeFlags::OPAQUE)
                        && !opaque_regions.iter().any(|region| {
                            span.start >= region.span.start && span.end <= region.span.end
                        })
                    {
                        opaque_regions.push(TreeOpaqueRegion {
                            span,
                            kind: TreeOpaqueKind::ProjectionCut,
                        });
                    }
                    stack.push(Frame {
                        node,
                        start: child_start,
                        next_child: 0,
                        child_offset: child_start,
                        child_sum: 0,
                    });
                }
            }
        }
        if offset as usize != source.len() {
            return Err(ParseTreeValidationError::Lossless(format!(
                "leaves cover {offset} bytes but source has {} bytes",
                source.len()
            )));
        }
        if self.root.width as usize != source.len() {
            return Err(ParseTreeValidationError::Lossless(format!(
                "root width {} != source len {}",
                self.root.width,
                source.len()
            )));
        }
        if let Some(error) = schema_err {
            return Err(ParseTreeValidationError::Schema(error));
        }
        Ok(())
    }

    /// Collect opaque node/token descriptors for a trusted built-in tree
    /// without re-running schema/width/UTF-8 invariant validation. Used only
    /// when a `Frontend` explicitly guarantees its tree invariants by
    /// construction; external frontends and debug builds keep full validation.
    pub(crate) fn collect_opaque_regions_only(&self, opaque_regions: &mut Vec<TreeOpaqueRegion>) {
        struct Frame<'a> {
            node: &'a GreenNode,
            next_child: usize,
            child_offset: u32,
        }
        let root_span = Span::new(0, self.root.width);
        if self.root.flags.contains(NodeFlags::OPAQUE) {
            opaque_regions.push(TreeOpaqueRegion {
                span: root_span,
                kind: TreeOpaqueKind::ProjectionCut,
            });
        }
        let mut stack = vec![Frame {
            node: &self.root,
            next_child: 0,
            child_offset: 0,
        }];
        while let Some(frame) = stack.last_mut() {
            let Some(child) = frame.node.children.get(frame.next_child) else {
                stack.pop();
                continue;
            };
            frame.next_child += 1;
            let child_start = frame.child_offset;
            let (width, opaque, kind) = match child {
                GreenChild::Token(token) => (
                    token.width,
                    token.flags.contains(TokenFlags::OPAQUE) && token.width > 0,
                    if token.kind == TOKEN_ERROR {
                        TreeOpaqueKind::ExcludedGap
                    } else {
                        TreeOpaqueKind::OpaqueToken
                    },
                ),
                GreenChild::Node { node, .. } => (
                    node.width,
                    node.flags.contains(NodeFlags::OPAQUE),
                    TreeOpaqueKind::ProjectionCut,
                ),
            };
            frame.child_offset = frame.child_offset.saturating_add(width);
            let span = Span::new(child_start, child_start.saturating_add(width));
            if opaque
                && !opaque_regions
                    .iter()
                    .any(|region| span.start >= region.span.start && span.end <= region.span.end)
            {
                opaque_regions.push(TreeOpaqueRegion { span, kind });
            }
            if let GreenChild::Node { node, .. } = child {
                stack.push(Frame {
                    node,
                    next_child: 0,
                    child_offset: child_start,
                });
            }
        }
    }

    /// Validate that source-bearing leaves cover every byte of `source`
    /// exactly once in order, on UTF-8 boundaries, and that missing/synthetic
    /// leaves are zero-width.
    pub fn validate_lossless(&self, source: &str) -> Result<(), String> {
        let mut offset = 0u32;
        let walk = self.walk();
        for item in walk {
            if let WalkItem::Node { node, span, .. } = item {
                let mut sum = 0u32;
                for child in node.children.iter() {
                    sum = sum
                        .checked_add(child.width())
                        .ok_or_else(|| format!("node child width overflow at {span}"))?;
                }
                if sum != node.width {
                    return Err(format!(
                        "node span {span} width {} != sum of child widths {sum}",
                        node.width
                    ));
                }
                continue;
            }
            if let WalkItem::Token { token, span, .. } = item {
                if token.is_missing() || token.kind == TOKEN_MISSING || token.is_synthetic() {
                    if token.width != 0 {
                        return Err(format!(
                            "synthetic/missing token must be zero-width: span {span}"
                        ));
                    }
                    continue;
                }
                if token.kind == TOKEN_ERROR && token.width == 0 {
                    continue;
                }
                if span.start != offset {
                    return Err(format!(
                        "leaf starts at {} but expected {offset}",
                        span.start
                    ));
                }
                validate_span_len(source, span.start as usize, span.end as usize)
                    .map_err(|error| format!("invalid leaf span {span}: {error}"))?;
                offset = span.end;
            }
        }
        if offset as usize != source.len() {
            return Err(format!(
                "leaves cover {offset} bytes but source has {} bytes",
                source.len()
            ));
        }
        if self.root.width as usize != source.len() {
            return Err(format!(
                "root width {} != source len {}",
                self.root.width,
                source.len()
            ));
        }
        Ok(())
    }
}
