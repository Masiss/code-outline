//! Production-to-schema binding table for the generated JavaScript subset.

use super::super::*;
use super::wrapper_kinds::*;
use crate::engine::grammar::semantics::coretree_binding::{ProductionBehavior, ProductionBinding};
use crate::engine::grammar::{Grammar, SymbolId};
use crate::engine::schema::{FieldId, NodeKindId};

pub(super) fn fields(count: usize) -> Vec<FieldId> {
    vec![0; count]
}

pub(super) fn node(kind: NodeKindId, field_map: Vec<FieldId>) -> ProductionBinding {
    ProductionBinding {
        behavior: ProductionBehavior::Node {
            kind,
            fields: field_map,
        },
    }
}

pub(super) fn transparent_or(
    kind: NodeKindId,
    field_map: Vec<FieldId>,
    rhs_len: usize,
) -> ProductionBinding {
    if rhs_len == 1 {
        ProductionBinding {
            behavior: ProductionBehavior::Transparent,
        }
    } else {
        node(kind, field_map)
    }
}

pub(super) fn production_binding(
    grammar: &Grammar,
    _index: usize,
    production: &crate::engine::grammar::Production,
) -> ProductionBinding {
    let lhs = grammar.nonterminals[production.lhs as usize].as_str();
    let rhs = production
        .rhs
        .iter()
        .map(|symbol| match symbol {
            SymbolId::Terminal(id) => grammar.terminals[*id as usize].as_str(),
            SymbolId::Nonterminal(id) => grammar.nonterminals[*id as usize].as_str(),
        })
        .collect::<Vec<_>>();
    let len = rhs.len();
    match lhs {
        "program" => node(PROGRAM, fields(len)),
        "statements" => node(GENERATED_STATEMENTS, fields(len)),
        "statement" => transparent_or(ERROR, fields(len), len),
        "variable_decl" => node(VARIABLE_DECLARATION, fields(len)),
        "import_stmt" => node(IMPORT_STATEMENT, fields(len)),
        "import_clause" => node(GENERATED_IMPORT_CLAUSE, fields(len)),
        "import_specs" => node(GENERATED_IMPORT_SPECS, fields(len)),
        "import_spec_list" => node(GENERATED_IMPORT_SPEC_LIST, fields(len)),
        "import_spec" => node(GENERATED_IMPORT_SPEC, fields(len)),
        "export_stmt" => node(EXPORT_STATEMENT, fields(len)),
        "export_specs" => node(GENERATED_EXPORT_SPECS, fields(len)),
        "export_spec_list" => node(GENERATED_EXPORT_SPEC_LIST, fields(len)),
        "export_spec" => node(GENERATED_EXPORT_SPEC, fields(len)),
        "binding_list" => node(GENERATED_BINDING_LIST, fields(len)),
        "binding" => match rhs.as_slice() {
            ["IDENT"] => node(VARIABLE_DECLARATOR, vec![FIELD_NAME]),
            ["IDENT", "ASSIGN", _] => node(VARIABLE_DECLARATOR, vec![FIELD_NAME, 0, FIELD_VALUE]),
            _ => node(VARIABLE_DECLARATOR, fields(len)),
        },
        "for_binding_decl" => node(VARIABLE_DECLARATION, fields(len)),
        "for_init" | "for_cond" | "for_update" => transparent_or(FOR_HEADER, fields(len), len),
        "function_decl" => match rhs.as_slice() {
            [
                "ASYNC",
                "FUNCTION",
                "IDENT",
                "LPAREN",
                "params",
                "RPAREN",
                "block",
            ] => node(
                FUNCTION_DECLARATION,
                vec![0, 0, FIELD_NAME, 0, FIELD_PARAMETERS, 0, FIELD_BODY],
            ),
            _ => node(
                FUNCTION_DECLARATION,
                vec![0, FIELD_NAME, 0, FIELD_PARAMETERS, 0, FIELD_BODY],
            ),
        },
        "params" => node(FORMAL_PARAMETERS, fields(len)),
        "param_list" => node(GENERATED_PARAM_LIST, fields(len)),
        "class_decl" => node(
            CLASS_DECLARATION,
            vec![0, FIELD_NAME, FIELD_SUPERCLASS, 0, FIELD_BODY, 0],
        ),
        "class_heritage" => node(GENERATED_CLASS_HERITAGE, fields(len)),
        "class_body" => node(CLASS_BODY, fields(len)),
        "class_members" => node(GENERATED_CLASS_MEMBERS, fields(len)),
        "class_member" => match len {
            5 => node(
                METHOD_DEFINITION,
                vec![FIELD_NAME, 0, FIELD_PARAMETERS, 0, FIELD_BODY],
            ),
            2 => node(FIELD_DEFINITION, vec![FIELD_NAME, 0]),
            _ => node(FIELD_DEFINITION, fields(len)),
        },
        "if_stmt" => match len {
            5 => node(
                IF_STATEMENT,
                vec![0, 0, FIELD_CONDITION, 0, FIELD_CONSEQUENT],
            ),
            7 => node(
                IF_STATEMENT,
                vec![
                    0,
                    0,
                    FIELD_CONDITION,
                    0,
                    FIELD_CONSEQUENT,
                    0,
                    FIELD_ALTERNATIVE,
                ],
            ),
            _ => node(IF_STATEMENT, fields(len)),
        },
        "while_stmt" => node(WHILE_STATEMENT, vec![0, 0, FIELD_CONDITION, 0, FIELD_BODY]),
        "do_while_stmt" => node(
            DO_STATEMENT,
            vec![0, FIELD_BODY, 0, 0, FIELD_CONDITION, 0, 0],
        ),
        "for_stmt" => match rhs.as_slice() {
            ["FOR", "LPAREN", "for_binding_decl", "OF", _, "RPAREN", _] => node(
                FOR_STATEMENT,
                vec![0, 0, FIELD_LEFT, 0, FIELD_RIGHT, 0, FIELD_BODY],
            ),
            _ => node(FOR_STATEMENT, fields(len)),
        },
        "switch_stmt" => node(
            SWITCH_STATEMENT,
            vec![0, 0, FIELD_VALUE, 0, 0, FIELD_BODY, 0],
        ),
        "switch_cases" => node(GENERATED_SWITCH_CASES, fields(len)),
        "switch_case" => match rhs.as_slice() {
            ["CASE", _, "COLON", _] => node(GENERATED_SWITCH_CASE, vec![0, FIELD_VALUE, 0, 0]),
            ["DEFAULT", "COLON", _] => node(GENERATED_SWITCH_CASE, vec![0, 0, 0]),
            _ => node(GENERATED_SWITCH_CASE, fields(len)),
        },
        "break_stmt" => node(GENERATED_BREAK_STATEMENT, fields(len)),
        "continue_stmt" => node(GENERATED_CONTINUE_STATEMENT, fields(len)),
        "throw_stmt" => node(THROW_STATEMENT, vec![0, FIELD_VALUE, 0]),
        "try_stmt" => node(TRY_STATEMENT, fields(len)),
        "catch_clauses" => node(GENERATED_CATCH_CLAUSES, fields(len)),
        "catch_clause" => node(
            GENERATED_CATCH_CLAUSE,
            vec![0, 0, FIELD_HANDLER, 0, FIELD_BODY],
        ),
        "finally_clause" => match len {
            2 => node(GENERATED_FINALLY_CLAUSE, vec![0, FIELD_BODY]),
            _ => node(GENERATED_FINALLY_CLAUSE, fields(len)),
        },
        "return_stmt" => match len {
            2 => node(RETURN_STATEMENT, vec![0, 0]),
            _ => node(RETURN_STATEMENT, vec![0, FIELD_VALUE, 0]),
        },
        "block" => node(STATEMENT_BLOCK, fields(len)),
        "expr_stmt" => node(EXPRESSION_STATEMENT, vec![FIELD_VALUE, 0]),
        "empty_stmt" => node(ERROR, fields(len)),
        "expr" => match rhs.as_slice() {
            ["FUNCTION", "LPAREN", "params", "RPAREN", "block"] => node(
                FUNCTION_EXPRESSION,
                vec![0, 0, FIELD_PARAMETERS, 0, FIELD_BODY],
            ),
            ["ASYNC", "FUNCTION", "LPAREN", "params", "RPAREN", "block"] => node(
                FUNCTION_EXPRESSION,
                vec![0, 0, 0, FIELD_PARAMETERS, 0, FIELD_BODY],
            ),
            ["CLASS", "class_heritage", "LBRACE", "class_body", "RBRACE"] => node(
                CLASS_EXPRESSION,
                vec![0, FIELD_SUPERCLASS, 0, FIELD_BODY, 0],
            ),
            ["postfix", "ARROW", _] => {
                let field = if len == 3 && rhs[2] == "block" {
                    FIELD_BODY
                } else {
                    FIELD_VALUE
                };
                node(ARROW_FUNCTION, vec![FIELD_PARAMETERS, 0, field])
            }
            ["ASYNC", "postfix", "ARROW", _] => {
                let field = if len == 4 && rhs[3] == "block" {
                    FIELD_BODY
                } else {
                    FIELD_VALUE
                };
                node(ARROW_FUNCTION, vec![0, FIELD_PARAMETERS, 0, field])
            }
            [_] => ProductionBinding {
                behavior: ProductionBehavior::Transparent,
            },
            _ => node(ERROR, fields(len)),
        },
        "template" => match rhs.as_slice() {
            ["TEMPLATE_HEAD", _, "template_chunks"] => {
                node(TEMPLATE_LITERAL, vec![0, FIELD_VALUE, 0])
            }
            _ => node(TEMPLATE_LITERAL, fields(len)),
        },
        "template_chunks" => match rhs.as_slice() {
            ["TEMPLATE_TAIL"] => node(GENERATED_TEMPLATE_CHUNK, vec![0]),
            ["TEMPLATE_MIDDLE", _, "template_chunks"] => {
                node(GENERATED_TEMPLATE_CHUNK, vec![0, FIELD_VALUE, 0])
            }
            _ => node(GENERATED_TEMPLATE_CHUNK, fields(len)),
        },
        "assignment_expr" => match rhs.as_slice() {
            [_] => ProductionBinding {
                behavior: ProductionBehavior::Transparent,
            },
            [_, "ASSIGN", _]
            | [_, "PLUS_ASSIGN", _]
            | [_, "MINUS_ASSIGN", _]
            | [_, "STAR_ASSIGN", _]
            | [_, "SLASH_ASSIGN", _]
            | [_, "PERCENT_ASSIGN", _] => {
                node(ASSIGNMENT_EXPRESSION, vec![FIELD_LEFT, 0, FIELD_RIGHT])
            }
            _ => node(ASSIGNMENT_EXPRESSION, fields(len)),
        },
        "conditional_expr" => match rhs.as_slice() {
            [_] => ProductionBinding {
                behavior: ProductionBehavior::Transparent,
            },
            [_, "QUESTION", _, "COLON", _] => node(
                CONDITIONAL_EXPRESSION,
                vec![FIELD_CONDITION, 0, FIELD_CONSEQUENT, 0, FIELD_ALTERNATIVE],
            ),
            _ => node(CONDITIONAL_EXPRESSION, fields(len)),
        },
        "logical_or_expr"
        | "logical_and_expr"
        | "equality_expr"
        | "relational_expr"
        | "additive_expr"
        | "multiplicative_expr" => {
            if len == 1 {
                ProductionBinding {
                    behavior: ProductionBehavior::Transparent,
                }
            } else {
                node(BINARY_EXPRESSION, vec![FIELD_LEFT, 0, FIELD_RIGHT])
            }
        }
        "unary_expr" => match rhs.as_slice() {
            [_] => ProductionBinding {
                behavior: ProductionBehavior::Transparent,
            },
            ["INC", _] | ["DEC", _] => node(UPDATE_EXPRESSION, vec![0, FIELD_VALUE]),
            ["MINUS", _] | ["BANG", _] | ["TYPEOF", _] | ["VOID", _] | ["AWAIT", _] => {
                node(UNARY_EXPRESSION, vec![0, FIELD_VALUE])
            }
            _ => node(UNARY_EXPRESSION, fields(len)),
        },
        "postfix" => match rhs.as_slice() {
            ["postfix", "LPAREN", _, "RPAREN"] => {
                node(CALL_EXPRESSION, vec![FIELD_CALLEE, 0, FIELD_ARGUMENTS, 0])
            }
            ["postfix", "DOT", "IDENT"] => {
                node(MEMBER_EXPRESSION, vec![FIELD_OBJECT, 0, FIELD_PROPERTY])
            }
            ["postfix", "LBRACKET", _, "RBRACKET"] => {
                node(SUBSCRIPT_EXPRESSION, vec![FIELD_OBJECT, 0, FIELD_INDEX, 0])
            }
            ["postfix", "INC"] | ["postfix", "DEC"] => {
                node(UPDATE_EXPRESSION, vec![FIELD_VALUE, 0])
            }
            ["primary"] => ProductionBinding {
                behavior: ProductionBehavior::Transparent,
            },
            _ => node(MEMBER_EXPRESSION, fields(len)),
        },
        "args" => node(ARGUMENTS, fields(len)),
        "arg_list" => node(GENERATED_ARG_LIST, fields(len)),
        "primary" => match rhs.as_slice() {
            ["IDENT"] => node(IDENTIFIER, vec![0]),
            ["NUMBER"] => node(NUMBER, vec![0]),
            ["STRING"] => node(STRING, vec![0]),
            ["TEMPLATE"] => node(TEMPLATE_LITERAL, vec![0]),
            ["REGEX"] => node(REGEX, vec![0]),
            ["TRUE"] | ["FALSE"] | ["NULL"] | ["THIS"] => node(LITERAL, vec![0]),
            ["LPAREN", _, "RPAREN"] => node(PARENTHESIZED_EXPRESSION, vec![0, FIELD_VALUE, 0]),
            ["NEW", "IDENT", "LPAREN", _, "RPAREN"] => {
                node(NEW_EXPRESSION, vec![0, FIELD_CALLEE, 0, FIELD_ARGUMENTS, 0])
            }
            ["LBRACKET", _, "RBRACKET"] => node(ARRAY, vec![0, FIELD_VALUE, 0]),
            ["LBRACE_OBJECT", _, "RBRACE"] => node(OBJECT, vec![0, FIELD_VALUE, 0]),
            ["template"] => transparent_or(TEMPLATE_LITERAL, fields(len), len),
            _ => node(IDENTIFIER, fields(len)),
        },
        "elements" => node(GENERATED_ELEMENTS, fields(len)),
        "element_list" => node(GENERATED_ELEMENT_LIST, fields(len)),
        "element" => match rhs.as_slice() {
            ["expr"] => ProductionBinding {
                behavior: ProductionBehavior::Transparent,
            },
            ["ELLIPSIS", _] => node(SPREAD_ELEMENT, vec![0, FIELD_VALUE]),
            _ => node(SPREAD_ELEMENT, fields(len)),
        },
        "object_entries" => node(GENERATED_OBJECT_ENTRIES, fields(len)),
        "object_entry_list" => node(GENERATED_OBJECT_ENTRY_LIST, fields(len)),
        "object_entry" => match rhs.as_slice() {
            ["IDENT", "COLON", _] | ["STRING", "COLON", _] | ["NUMBER", "COLON", _] => {
                node(PROPERTY, vec![FIELD_KEY, 0, FIELD_VALUE])
            }
            ["IDENT"] => node(PROPERTY, vec![FIELD_VALUE]),
            ["ELLIPSIS", _] => node(SPREAD_ELEMENT, vec![0, FIELD_VALUE]),
            _ => node(PROPERTY, fields(len)),
        },
        _ => node(ERROR, fields(len)),
    }
}
