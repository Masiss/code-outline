//! Language-owned structural syntax roles for the shared body parser.

use crate::engine::frontends::rust::schema::TOK_MACRO;
use crate::engine::frontends::shared::structural::{
    LambdaSyntax, StructuralKeyword, StructuralLanguage, StructuralRole,
};

pub(super) struct Language;

pub(super) static LANGUAGE: Language = Language;

impl StructuralLanguage for Language {
    fn keyword(&self, text: &str) -> Option<StructuralKeyword> {
        match text {
            "if" => Some(StructuralKeyword::If),
            "else" => Some(StructuralKeyword::Else),
            "while" => Some(StructuralKeyword::While),
            "for" => Some(StructuralKeyword::For),
            "return" => Some(StructuralKeyword::Return),
            "break" => Some(StructuralKeyword::Break),
            "continue" => Some(StructuralKeyword::Continue),
            "loop" => Some(StructuralKeyword::Loop),
            "match" => Some(StructuralKeyword::Match),
            _ => None,
        }
    }

    fn parenthesized_control_headers(&self) -> bool {
        false
    }

    fn supports_ternary(&self) -> bool {
        false
    }

    fn supports_generic_arguments(&self) -> bool {
        true
    }

    fn lambda_syntax(&self) -> LambdaSyntax {
        LambdaSyntax::RustClosure
    }

    fn kind_name(&self, role: StructuralRole) -> &'static str {
        match role {
            StructuralRole::ParenthesizedExpression => "tuple_expression",
            StructuralRole::IfStatement => "if_expression",
            StructuralRole::WhileStatement => "while_expression",
            StructuralRole::ForStatement => "for_expression",
            StructuralRole::ReturnStatement => "return_expression",
            StructuralRole::ThrowStatement => "return_expression",
            StructuralRole::BreakStatement => "break_expression",
            StructuralRole::ContinueStatement => "continue_expression",
            StructuralRole::LocalDeclaration => "let_declaration",
            StructuralRole::MemberExpression => "field_expression",
            StructuralRole::ConditionalExpression => "if_expression",
            StructuralRole::LoopExpression => "loop_expression",
            StructuralRole::MatchExpression => "match_expression",
            StructuralRole::MatchArm => "match_arm",
            StructuralRole::MacroInvocation => "macro_invocation",
            StructuralRole::TryExpression => "try_expression",
            StructuralRole::LambdaExpression => "closure_expression",
            _ => role.default_name(),
        }
    }

    fn is_macro_invocation(&self, token_kind: u16) -> bool {
        token_kind == TOK_MACRO
    }
}
