//! Language-owned structural syntax roles for the shared body parser.

use crate::engine::frontends::shared::structural::{
    LambdaSyntax, StructuralKeyword, StructuralLanguage,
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
            "foreach" => Some(StructuralKeyword::For),
            "return" => Some(StructuralKeyword::Return),
            "break" => Some(StructuralKeyword::Break),
            "continue" => Some(StructuralKeyword::Continue),
            "do" => Some(StructuralKeyword::Do),
            "switch" => Some(StructuralKeyword::Switch),
            "throw" => Some(StructuralKeyword::Throw),
            "try" => Some(StructuralKeyword::Try),
            _ => None,
        }
    }

    fn parenthesized_control_headers(&self) -> bool {
        true
    }

    fn supports_ternary(&self) -> bool {
        true
    }

    fn supports_generic_arguments(&self) -> bool {
        true
    }

    fn lambda_syntax(&self) -> LambdaSyntax {
        LambdaSyntax::Arrow("=>")
    }

    fn supports_prefix_cast(&self) -> bool {
        true
    }

    fn declaration_name_spans(
        &self,
        spec: &crate::engine::schema::LanguageSpec,
        source: &str,
        node: &crate::engine::tree::GreenNode,
        base: u32,
    ) -> Vec<crate::span::Span> {
        super::declarations::node_name_spans(spec, source, node, base)
    }
}
