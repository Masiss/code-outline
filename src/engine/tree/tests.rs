use super::*;

fn token(kind: TokenKindId, width: u32, flags: TokenFlags) -> GreenToken {
    GreenToken::new(kind, width, flags)
}

fn sample_tree() -> CoreTree {
    let inner = Arc::new(GreenNode::new(
        2,
        3,
        NodeFlags::NONE,
        vec![
            GreenChild::Token(token(16, 1, TokenFlags::NONE)),
            GreenChild::Token(token(17, 2, TokenFlags::TRIVIA)),
        ]
        .into_boxed_slice(),
    ));
    let root = Arc::new(GreenNode::new(
        1,
        4,
        NodeFlags::NONE,
        vec![
            GreenChild::Node {
                field: 1,
                node: inner,
            },
            GreenChild::Token(token(16, 1, TokenFlags::NONE)),
        ]
        .into_boxed_slice(),
    ));
    CoreTree::new(root)
}

#[test]
fn lossless_validation_and_walk_find_tokens() {
    let tree = sample_tree();
    let source = "abcd";
    assert_eq!(tree.validate_lossless(source), Ok(()));
    assert_eq!(lossless_yield(&tree, source).as_deref(), Some(source));
    let walk = tree.walk();
    let mut seen = Vec::new();
    for item in walk {
        match item {
            WalkItem::Node { kind, span, .. } => seen.push(('N', kind, span)),
            WalkItem::Token { kind, span, .. } => seen.push(('T', kind, span)),
        }
    }
    assert_eq!(
        seen,
        vec![
            ('N', 1, Span::new(0, 4)),
            ('N', 2, Span::new(0, 3)),
            ('T', 16, Span::new(0, 1)),
            ('T', 17, Span::new(1, 3)),
            ('T', 16, Span::new(3, 4)),
        ]
    );
}

#[test]
fn invalid_gap_fails_lossless_validation() {
    let tree = CoreTree::new(Arc::new(GreenNode::new(
        1,
        2,
        NodeFlags::NONE,
        vec![GreenChild::Token(token(16, 1, TokenFlags::NONE))].into_boxed_slice(),
    )));
    assert!(tree.validate_lossless("ab").is_err());
}

#[test]
fn cursor_navigation_and_spans() {
    let tree = sample_tree();
    let mut cursor = tree.cursor();
    assert_eq!(cursor.kind(), Some(1));
    assert_eq!(cursor.span(), Some(Span::new(0, 4)));
    assert!(cursor.goto_first_child());
    assert_eq!(cursor.kind(), Some(2));
    assert_eq!(cursor.field(), 1);
    assert_eq!(cursor.span(), Some(Span::new(0, 3)));
    assert!(cursor.goto_first_child());
    assert_eq!(cursor.token().map(|t| t.kind), Some(16));
    assert_eq!(cursor.span(), Some(Span::new(0, 1)));
    assert!(cursor.goto_next_sibling());
    assert_eq!(cursor.token().map(|t| t.kind), Some(17));
    assert_eq!(cursor.span(), Some(Span::new(1, 3)));
    assert!(!cursor.goto_next_sibling());
    assert!(cursor.goto_parent());
    assert!(cursor.goto_next_sibling());
    assert_eq!(cursor.token().map(|t| t.kind), Some(16));
    assert_eq!(cursor.span(), Some(Span::new(3, 4)));
    assert!(cursor.goto_parent());
    assert_eq!(cursor.kind(), Some(1));
}
