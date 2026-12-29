//! Language syntax helpers: reserved words, parameter extraction and
//! conservative local-binding pattern recognition.

mod containers;
mod contract;
mod keywords;
mod params;
mod patterns;

use super::token::Token;

pub(in crate::application::relationship) use contract::{callable_type_info, classify_type_word};
pub(in crate::application::relationship) use keywords::is_keyword;
pub(super) use keywords::{is_brace_language, is_js_like, is_modifier, is_primitive_type};
pub(in crate::application::relationship) use params::{
    parameter_bounds_in_signature, parameter_names_for_declaration_in_range_into,
    parameter_names_for_declaration_into, parameter_names_from_tokens, parameter_shape,
    parameter_shape_from_tokens,
};
pub(super) use patterns::{
    c_like_decl_name, catch_binding_name, go_short_binding_names, go_var_names,
    js_brace_starts_function_body, js_declarator_names, python_assignment_names, python_for_names,
    rust_pattern_names,
};

pub(super) struct BindingToken {
    pub index: usize,
    pub name: String,
}

pub(super) fn binding_from_token(index: usize, token: Token, source: &str) -> BindingToken {
    BindingToken {
        index,
        name: token.text(source).to_owned(),
    }
}
