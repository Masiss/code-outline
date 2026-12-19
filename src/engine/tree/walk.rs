use super::*;

#[derive(Clone, Copy, Debug)]
pub enum WalkItem<'a> {
    Node {
        depth: usize,
        field: FieldId,
        kind: NodeKindId,
        flags: NodeFlags,
        span: Span,
        node: &'a GreenNode,
    },
    Token {
        depth: usize,
        field: FieldId,
        kind: TokenKindId,
        flags: TokenFlags,
        span: Span,
        token: GreenToken,
    },
}

impl WalkItem<'_> {
    #[must_use]
    pub const fn span(self) -> Span {
        match self {
            Self::Node { span, .. } | Self::Token { span, .. } => span,
        }
    }
}

struct WalkFrame<'a> {
    node: &'a GreenNode,
    field: FieldId,
    start: u32,
    depth: usize,
    next_child: usize,
    child_offset: u32,
}

pub struct Walk<'a> {
    stack: Vec<WalkFrame<'a>>,
    root_emitted: bool,
}

impl<'a> Walk<'a> {
    #[must_use]
    pub fn new(root: &'a GreenNode) -> Self {
        Self {
            stack: vec![WalkFrame {
                node: root,
                field: 0,
                start: 0,
                depth: 0,
                next_child: 0,
                child_offset: 0,
            }],
            root_emitted: false,
        }
    }
}

impl<'a> Iterator for Walk<'a> {
    type Item = WalkItem<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.root_emitted {
            self.root_emitted = true;
            let frame = self.stack.last()?;
            return Some(WalkItem::Node {
                depth: frame.depth,
                field: frame.field,
                kind: frame.node.kind,
                flags: frame.node.flags,
                span: Span::new(frame.start, frame.start.saturating_add(frame.node.width)),
                node: frame.node,
            });
        }
        loop {
            let frame = self.stack.last_mut()?;
            if frame.next_child >= frame.node.children.len() {
                self.stack.pop();
                continue;
            }
            let child = &frame.node.children[frame.next_child];
            let child_start = frame.child_offset;
            let width = child.width();
            frame.next_child += 1;
            frame.child_offset = frame.child_offset.saturating_add(width);
            let depth = frame.depth + 1;
            match child {
                GreenChild::Node { field, node } => {
                    let field = *field;
                    let node = &**node;
                    let item = WalkItem::Node {
                        depth,
                        field,
                        kind: node.kind,
                        flags: node.flags,
                        span: Span::new(child_start, child_start.saturating_add(node.width)),
                        node,
                    };
                    self.stack.push(WalkFrame {
                        node,
                        field,
                        start: child_start,
                        depth,
                        next_child: 0,
                        child_offset: child_start,
                    });
                    return Some(item);
                }
                GreenChild::Token(token) => {
                    return Some(WalkItem::Token {
                        depth,
                        field: 0,
                        kind: token.kind,
                        flags: token.flags,
                        span: Span::new(child_start, child_start.saturating_add(token.width)),
                        token: *token,
                    });
                }
            }
        }
    }
}

fn child_is_trivia(child: &GreenChild) -> bool {
    matches!(
        child,
        GreenChild::Token(token) if token.flags.contains(TokenFlags::TRIVIA)
    )
}

/// Inline leading-trivia prefix returned by `hoist_node`.
///
/// Leading prefixes are overwhelmingly zero or one token; keeping that case
/// inline avoids one heap allocation per changed node during normalization.
fn normalized_child_count(node: &GreenNode) -> usize {
    let mut count = 0usize;
    let mut seen_content = false;
    for child in node.children.iter() {
        match child {
            GreenChild::Token(token) => {
                if !seen_content && token.flags.contains(TokenFlags::TRIVIA) {
                    continue;
                }
                seen_content = true;
                count += 1;
            }
            GreenChild::Node { node, .. } => {
                let prefix = leading_prefix_count(node);
                if seen_content {
                    count += prefix + 1;
                } else {
                    seen_content = true;
                    count += 1;
                }
            }
        }
    }
    count
}

fn leading_prefix_count(node: &GreenNode) -> usize {
    let mut count = 0usize;
    for child in node.children.iter() {
        match child {
            GreenChild::Token(token) if token.flags.contains(TokenFlags::TRIVIA) => {
                count += 1;
            }
            GreenChild::Token(_) => break,
            GreenChild::Node { node, .. } => {
                count += leading_prefix_count(node);
                break;
            }
        }
    }
    count
}

fn ensure_children<'a>(
    node: &Arc<GreenNode>,
    out: &'a mut Option<Vec<GreenChild>>,
    seen_content: bool,
    child_index: usize,
) -> &'a mut Vec<GreenChild> {
    if out.is_none() {
        let mut children = Vec::with_capacity(normalized_child_count(node));
        if seen_content {
            children.extend(node.children[..child_index].iter().cloned());
        }
        *out = Some(children);
    }
    out.as_mut().expect("children initialized")
}

struct HoistFrame {
    node: Arc<GreenNode>,
    next_child: usize,
    leading: Leading,
    out: Option<Vec<GreenChild>>,
    changed: bool,
    seen_content: bool,
}

impl HoistFrame {
    fn new(node: Arc<GreenNode>) -> Self {
        Self {
            node,
            next_child: 0,
            leading: Leading::None,
            out: None,
            changed: false,
            seen_content: false,
        }
    }
}

fn append_hoisted_child(
    frame: &mut HoistFrame,
    child_index: usize,
    prefix: Leading,
    normalized: Arc<GreenNode>,
) {
    let GreenChild::Node {
        field,
        node: original,
    } = &frame.node.children[child_index]
    else {
        unreachable!("hoisted child must be a node")
    };
    if !prefix.is_empty() || !Arc::ptr_eq(original, &normalized) {
        frame.changed = true;
    }
    if let Some(children) = frame.out.as_mut() {
        prefix.extend_into(children);
        children.push(GreenChild::Node {
            field: *field,
            node: normalized,
        });
    } else if frame.changed {
        if frame.seen_content {
            let children = ensure_children(&frame.node, &mut frame.out, true, child_index);
            prefix.extend_into(children);
            children.push(GreenChild::Node {
                field: *field,
                node: normalized,
            });
        } else {
            // Prior children were leading trivia only; they were already
            // collected in `leading` and must not be copied.
            frame.leading.append(prefix);
            let children = ensure_children(&frame.node, &mut frame.out, false, child_index);
            children.push(GreenChild::Node {
                field: *field,
                node: normalized,
            });
        }
    }
    frame.seen_content = true;
}

fn finish_hoist_frame(mut frame: HoistFrame) -> (Leading, Arc<GreenNode>) {
    if !frame.changed {
        return (Leading::None, frame.node);
    }
    let children = frame.out.take().unwrap_or_default();
    let mut width = 0u32;
    let mut token_count = 0u32;
    for child in &children {
        width = width.saturating_add(child.width());
        token_count = token_count.saturating_add(match child {
            GreenChild::Node { node, .. } => node.token_count,
            GreenChild::Token(_) => 1,
        });
    }
    let normalized = Arc::new(GreenNode {
        kind: frame.node.kind,
        width,
        token_count,
        flags: frame.node.flags,
        children: children.into(),
    });
    (frame.leading, normalized)
}

/// Hoist leading trivia without using the native call stack. `max_depth`
/// bounds parser execution, not tree height; normalization must therefore
/// remain safe for deep but resource-bounded green trees.
pub(crate) fn hoist_node(node: &Arc<GreenNode>) -> (Leading, Arc<GreenNode>) {
    let mut stack = vec![HoistFrame::new(Arc::clone(node))];
    let mut completed: Option<(Leading, Arc<GreenNode>)> = None;
    loop {
        if let Some((prefix, normalized)) = completed.take() {
            let parent = stack.last_mut().expect("child hoist has parent");
            let child_index = parent.next_child - 1;
            append_hoisted_child(parent, child_index, prefix, normalized);
        }

        let frame = stack.last_mut().expect("root hoist frame");
        if frame.next_child == frame.node.children.len() {
            let result = finish_hoist_frame(stack.pop().expect("frame exists"));
            if stack.is_empty() {
                return result;
            }
            completed = Some(result);
            continue;
        }

        let child_to_hoist = {
            let frame = stack.last_mut().expect("root hoist frame");
            let child_index = frame.next_child;
            frame.next_child += 1;
            match &frame.node.children[child_index] {
                GreenChild::Token(token) => {
                    let item = GreenChild::Token(*token);
                    if !frame.seen_content && child_is_trivia(&item) {
                        frame.leading.push(item);
                        frame.changed = true;
                    } else {
                        frame.seen_content = true;
                        if let Some(children) = frame.out.as_mut() {
                            children.push(item);
                        } else if frame.changed {
                            ensure_children(&frame.node, &mut frame.out, false, child_index)
                                .push(item);
                        }
                    }
                    None
                }
                GreenChild::Node { node, .. } => Some(Arc::clone(node)),
            }
        };
        if let Some(child) = child_to_hoist {
            stack.push(HoistFrame::new(child));
        }
    }
}

/// Hoist leading trivia from a root whose nested nodes are already normalized.
pub(crate) fn split_root_leading(node: &Arc<GreenNode>) -> (Leading, Arc<GreenNode>) {
    let split = node
        .children
        .iter()
        .take_while(|child| child_is_trivia(child))
        .count();
    if split == 0 {
        return (Leading::None, Arc::clone(node));
    }
    let mut leading = Leading::None;
    for child in node.children[..split].iter() {
        leading.push(child.clone());
    }
    let mut children = Vec::with_capacity(node.children.len() - split);
    children.extend(node.children[split..].iter().cloned());
    let mut width = 0u32;
    let mut token_count = 0u32;
    for child in children.iter() {
        width = width.saturating_add(child.width());
        token_count = token_count.saturating_add(match child {
            GreenChild::Node { node, .. } => node.token_count,
            GreenChild::Token(_) => 1,
        });
    }
    let normalized = Arc::new(GreenNode {
        kind: node.kind,
        width,
        token_count,
        flags: node.flags,
        children: children.into(),
    });
    (leading, normalized)
}

/// Move leading trivia out of semantic child nodes into their parent so node
/// spans name syntax rather than preceding whitespace/comments. Root-level
/// trivia stays in source order; total tree width and bytes are unchanged.
#[must_use]
pub fn normalize_trivia(root: &Arc<GreenNode>) -> Arc<GreenNode> {
    let mut children: Vec<GreenChild> = Vec::new();
    for child in root.children.iter() {
        match child {
            GreenChild::Node { field, node } => {
                let (prefix, normalized) = hoist_node(node);
                prefix.extend_into(&mut children);
                children.push(GreenChild::Node {
                    field: *field,
                    node: normalized,
                });
            }
            GreenChild::Token(token) => children.push(GreenChild::Token(*token)),
        }
    }
    let width = children
        .iter()
        .fold(0u32, |sum, child| sum.saturating_add(child.width()));
    Arc::new(GreenNode::new(
        root.kind,
        width,
        root.flags,
        children.into_boxed_slice(),
    ))
}

/// Red cursor over nodes/tokens; computes absolute spans lazily from widths
/// without parent pointers or per-node allocation.
#[derive(Clone, Debug)]
pub struct Cursor<'a> {
    root: &'a GreenNode,
    path: Vec<usize>,
}

impl<'a> Cursor<'a> {
    #[must_use]
    pub fn new(root: &'a GreenNode) -> Self {
        Self {
            root,
            path: Vec::new(),
        }
    }

    fn resolve_parent(&self, path: &[usize]) -> Option<(&'a GreenNode, u32)> {
        if path.is_empty() {
            return Some((self.root, 0));
        }
        let mut node = self.root;
        let mut start = 0u32;
        for &index in path {
            let mut child_start = start;
            for child in node.children.iter().take(index) {
                child_start = child_start.saturating_add(child.width());
            }
            match node.children.get(index)? {
                GreenChild::Node { node: child, .. } => {
                    node = child;
                    start = child_start;
                }
                GreenChild::Token(_) => return None,
            }
        }
        Some((node, start))
    }

    fn current(&self) -> Option<CursorElement<'a>> {
        if self.path.is_empty() {
            return Some(CursorElement::Node(self.root, 0, 0));
        }
        let (last, parent_path) = self.path.split_last()?;
        let (parent, parent_start) = self.resolve_parent(parent_path)?;
        let mut start = parent_start;
        for child in parent.children.iter().take(*last) {
            start = start.saturating_add(child.width());
        }
        match parent.children.get(*last)? {
            GreenChild::Node { field, node } => Some(CursorElement::Node(node, *field, start)),
            GreenChild::Token(token) => Some(CursorElement::Token(*token, start)),
        }
    }

    #[must_use]
    pub fn depth(&self) -> usize {
        self.path.len()
    }

    #[must_use]
    pub fn kind(&self) -> Option<NodeKindId> {
        match self.current()? {
            CursorElement::Node(node, _, _) => Some(node.kind),
            CursorElement::Token(_, _) => None,
        }
    }

    #[must_use]
    pub fn token(&self) -> Option<GreenToken> {
        match self.current()? {
            CursorElement::Token(token, _) => Some(token),
            CursorElement::Node(_, _, _) => None,
        }
    }

    #[must_use]
    pub fn field(&self) -> FieldId {
        match self.current() {
            Some(CursorElement::Node(_, field, _)) => field,
            Some(CursorElement::Token(_, _)) | None => 0,
        }
    }

    #[must_use]
    pub fn span(&self) -> Option<Span> {
        match self.current()? {
            CursorElement::Node(node, _, start) => {
                Some(Span::new(start, start.saturating_add(node.width)))
            }
            CursorElement::Token(token, start) => {
                Some(Span::new(start, start.saturating_add(token.width)))
            }
        }
    }

    #[must_use]
    pub fn node_ref(&self) -> Option<&'a GreenNode> {
        match self.current()? {
            CursorElement::Node(node, _, _) => Some(node),
            CursorElement::Token(_, _) => None,
        }
    }

    #[must_use]
    pub fn child_count(&self) -> usize {
        self.node_ref().map_or(0, |node| node.children.len())
    }

    pub fn goto_first_child(&mut self) -> bool {
        if self
            .node_ref()
            .is_some_and(|node| !node.children.is_empty())
        {
            self.path.push(0);
            true
        } else {
            false
        }
    }

    pub fn goto_child(&mut self, index: usize) -> bool {
        if self
            .node_ref()
            .is_some_and(|node| index < node.children.len())
        {
            self.path.push(index);
            true
        } else {
            false
        }
    }

    pub fn goto_next_sibling(&mut self) -> bool {
        let Some((last, parent_path)) = self.path.split_last() else {
            return false;
        };
        let Some((parent, _)) = self.resolve_parent(parent_path) else {
            return false;
        };
        if *last + 1 >= parent.children.len() {
            return false;
        }
        let next = *last + 1;
        self.path.pop();
        self.path.push(next);
        true
    }

    pub fn goto_parent(&mut self) -> bool {
        self.path.pop().is_some()
    }
}

enum CursorElement<'a> {
    Node(&'a GreenNode, FieldId, u32),
    Token(GreenToken, u32),
}

/// Helper: collect leaf tokens in source order.
#[must_use]
pub fn collect_tokens(tree: &CoreTree) -> Vec<GreenToken> {
    let mut tokens = Vec::new();
    let walk = tree.walk();
    for item in walk {
        if let WalkItem::Token { token, .. } = item {
            tokens.push(token);
        }
    }
    tokens
}

/// Yield source slices for all source-bearing leaves, concatenated as a String.
/// Returns `None` if spans are invalid for the given source.
#[must_use]
pub fn lossless_yield(tree: &CoreTree, source: &str) -> Option<String> {
    let mut out = String::with_capacity(source.len());
    let walk = tree.walk();
    for item in walk {
        if let WalkItem::Token { token, span, .. } = item {
            if token.is_missing() || token.kind == TOKEN_MISSING || token.is_synthetic() {
                continue;
            }
            let slice = source.get(span.start as usize..span.end as usize)?;
            out.push_str(slice);
        }
    }
    Some(out)
}
