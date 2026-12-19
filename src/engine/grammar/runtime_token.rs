//! Leaf runtime token type shared by token mapping and the LR runtime.

use super::TerminalId;
use crate::span::Span;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeToken {
    pub terminal: TerminalId,
    pub span: Span,
}
