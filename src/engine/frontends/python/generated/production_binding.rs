//! Production-to-behavior mapping for the generated Python subset grammar.

use super::*;
use crate::engine::grammar::semantics::coretree_binding::ProductionBehavior;
use crate::engine::schema::{FieldId, NodeKindId};

fn node(kind: NodeKindId, len: usize) -> ProductionBehavior {
    ProductionBehavior::Node {
        kind,
        fields: vec![0; len],
    }
}

fn node_fields(kind: NodeKindId, fields: &[FieldId]) -> ProductionBehavior {
    ProductionBehavior::Node {
        kind,
        fields: fields.to_vec(),
    }
}

pub(super) fn production_behavior(lhs: &str, rhs: &[&str]) -> ProductionBehavior {
    if let Some(behavior) = sequence_behavior(lhs, rhs) {
        return behavior;
    }
    match (lhs, rhs) {
        ("program", ["statements"]) => node_fields(MODULE, &[0]),
        ("statement", ["simple_stmt", "NEWLINE"]) => node_fields(SIMPLE_STATEMENT, &[0, 0]),
        ("statement", ["compound_stmt"]) | ("simple_stmt", [_]) | ("compound_stmt", [_]) => {
            ProductionBehavior::Transparent
        }
        ("expr_stmt", ["assign_targets", "ASSIGN", "expr_list"]) => {
            node_fields(ASSIGNMENT, &[FIELD_TARGET, 0, FIELD_VALUE])
        }
        ("expr_stmt", ["IDENT", "augassign", "expr"]) => {
            node_fields(AUGMENTED_ASSIGNMENT, &[FIELD_TARGET, 0, FIELD_VALUE])
        }
        ("expr_stmt", ["expr"]) => ProductionBehavior::Transparent,
        ("assign_targets", ["assign_target"])
        | ("assign_target", ["IDENT"])
        | ("assign_target", ["TYPE"]) => ProductionBehavior::Transparent,
        ("assign_targets", ["assign_targets", "COMMA", "assign_target"]) => {
            node_fields(TUPLE, &[FIELD_VALUE, 0, FIELD_VALUE])
        }
        ("expr_list", ["expr"]) => ProductionBehavior::Transparent,
        ("expr_list", ["expr_list", "COMMA", "expr"]) => {
            node_fields(TUPLE, &[FIELD_VALUE, 0, FIELD_VALUE])
        }
        ("tuple_expr", ["expr", "COMMA"]) => node_fields(TUPLE, &[FIELD_VALUE, 0]),
        ("tuple_expr", ["expr", "COMMA", "expr_list"]) => {
            node_fields(TUPLE, &[FIELD_VALUE, 0, FIELD_VALUE])
        }
        ("augassign", [_]) => ProductionBehavior::Transparent,
        ("global_stmt", ["GLOBAL", "ident_list"]) => {
            node_fields(SIMPLE_STATEMENT, &[0, FIELD_VALUE])
        }
        ("nonlocal_stmt", ["NONLOCAL", "ident_list"]) => {
            node_fields(SIMPLE_STATEMENT, &[0, FIELD_VALUE])
        }
        ("ident_list", [_]) => ProductionBehavior::Transparent,
        ("ident_list", ["ident_list", "COMMA", "IDENT"]) => {
            node_fields(GEN_IDENT_LIST, &[FIELD_VALUE, 0, FIELD_VALUE])
        }
        ("yield_stmt", ["YIELD"]) => node_fields(SIMPLE_STATEMENT, &[0]),
        ("yield_stmt", ["YIELD", "yield_value"]) => {
            node_fields(SIMPLE_STATEMENT, &[0, FIELD_VALUE])
        }
        ("yield_value", ["FROM", "expr"]) => node_fields(GEN_YIELD_VALUE, &[0, FIELD_VALUE]),
        ("yield_value", ["expr_list"]) => ProductionBehavior::Transparent,
        ("type_alias", ["TYPE", "IDENT", "ASSIGN", "expr"]) => {
            node_fields(GEN_TYPE_ALIAS, &[0, FIELD_NAME, 0, FIELD_VALUE])
        }
        ("return_stmt", ["RETURN", "expr_list"]) => {
            node_fields(RETURN_STATEMENT, &[0, FIELD_VALUE])
        }
        ("return_stmt", ["RETURN"]) => node_fields(RETURN_STATEMENT, &[0]),
        ("decorated_stmt", ["decorators", "def_stmt"])
        | ("decorated_stmt", ["decorators", "class_stmt"])
        | ("decorated_stmt", ["decorators", "async_stmt"]) => {
            node_fields(DECORATED_DEFINITION, &[FIELD_DECORATOR, 0])
        }
        ("async_stmt", ["ASYNC", _]) => node_fields(GEN_ASYNC_STMT, &[0, 0]),
        ("decorators", [_]) => node_fields(GEN_DECORATORS, &[FIELD_DECORATOR]),
        ("decorators", ["decorators", "decorator"]) => {
            node_fields(GEN_DECORATORS, &[0, FIELD_DECORATOR])
        }
        ("decorator", ["AT", "expr", "NEWLINE"]) => node_fields(DECORATOR, &[0, FIELD_VALUE, 0]),
        ("pass_stmt", ["PASS"]) => node_fields(SIMPLE_STATEMENT, &[0]),
        ("break_stmt", ["BREAK"]) => node_fields(SIMPLE_STATEMENT, &[0]),
        ("continue_stmt", ["CONTINUE"]) => node_fields(SIMPLE_STATEMENT, &[0]),
        ("raise_stmt", ["RAISE"]) => node_fields(RAISE_STATEMENT, &[0]),
        ("raise_stmt", ["RAISE", "expr"]) => node_fields(RAISE_STATEMENT, &[0, FIELD_VALUE]),
        ("assert_stmt", ["ASSERT", "expr"]) => node_fields(SIMPLE_STATEMENT, &[0, FIELD_VALUE]),
        ("assert_stmt", ["ASSERT", "expr", "COMMA", "expr"]) => {
            node_fields(SIMPLE_STATEMENT, &[0, FIELD_VALUE, 0, FIELD_VALUE])
        }
        ("import_stmt", ["IMPORT", "import_items"]) => {
            node_fields(IMPORT_STATEMENT, &[0, FIELD_NAME])
        }
        ("import_stmt", ["FROM", "dotted_name", "IMPORT", "import_names"]) => {
            node_fields(IMPORT_FROM_STATEMENT, &[0, FIELD_NAME, 0, FIELD_NAME])
        }
        (
            "import_stmt",
            [
                "FROM",
                "dotted_name",
                "IMPORT",
                "LPAREN",
                "import_names",
                "RPAREN",
            ],
        ) => node_fields(IMPORT_FROM_STATEMENT, &[0, FIELD_NAME, 0, 0, FIELD_NAME, 0]),
        ("import_stmt", ["FROM", "dotted_name", "IMPORT", "STAR"]) => {
            node_fields(IMPORT_FROM_STATEMENT, &[0, FIELD_NAME, 0, 0])
        }
        ("import_items", [_]) | ("import_names", [_]) => ProductionBehavior::Transparent,
        ("import_item", [_]) => ProductionBehavior::Transparent,
        ("import_item", ["dotted_name", "AS", "IDENT"]) => {
            node_fields(IDENTIFIER, &[0, 0, FIELD_ALIAS])
        }
        ("import_name", ["IDENT"]) => node_fields(IDENTIFIER, &[0]),
        ("import_name", ["IDENT", "AS", "IDENT"]) => node_fields(IDENTIFIER, &[0, 0, FIELD_ALIAS]),
        ("dotted_name", ["IDENT"]) => node_fields(IDENTIFIER, &[0]),
        ("dotted_name", ["dotted_name", "DOT", "IDENT"]) => {
            node_fields(IDENTIFIER, &[0, 0, FIELD_ATTRIBUTE])
        }
        (
            "def_stmt",
            [
                "DEF",
                "IDENT",
                "LPAREN",
                "params",
                "RPAREN",
                "COLON",
                "suite",
            ],
        ) => node_fields(
            FUNCTION_DEFINITION,
            &[0, FIELD_NAME, 0, FIELD_PARAMETERS, 0, 0, FIELD_BODY],
        ),
        (
            "def_stmt",
            [
                "DEF",
                "IDENT",
                "LPAREN",
                "params",
                "RPAREN",
                "ARROW",
                "expr",
                "COLON",
                "suite",
            ],
        ) => node_fields(
            FUNCTION_DEFINITION,
            &[
                0,
                FIELD_NAME,
                0,
                FIELD_PARAMETERS,
                0,
                0,
                FIELD_TYPE,
                0,
                FIELD_BODY,
            ],
        ),
        ("params", ["param_list"]) | ("lambda_params", ["lambda_param_list"]) => {
            ProductionBehavior::Transparent
        }
        ("params", []) | ("lambda_params", []) => node_fields(GEN_PARAM_LIST, &[]),
        ("lambda_param_list", ["lambda_param"]) => ProductionBehavior::Transparent,
        ("lambda_param_list", ["lambda_param_list", "COMMA", "lambda_param"]) => {
            node_fields(GEN_PARAM_LIST, &[0, 0, 0])
        }
        ("lambda_param", ["IDENT"]) => node_fields(PARAMETER, &[FIELD_NAME]),
        ("lambda_param", ["IDENT", "ASSIGN", "expr"]) => {
            node_fields(PARAMETER, &[FIELD_NAME, 0, FIELD_VALUE])
        }
        ("param", ["IDENT"]) => node_fields(PARAMETER, &[FIELD_NAME]),
        ("param", ["IDENT", "COLON", "expr"]) => {
            node_fields(PARAMETER, &[FIELD_NAME, 0, FIELD_TYPE])
        }
        ("param", ["IDENT", "ASSIGN", "expr"]) => {
            node_fields(PARAMETER, &[FIELD_NAME, 0, FIELD_VALUE])
        }
        ("param", ["IDENT", "COLON", "expr", "ASSIGN", "expr"]) => {
            node_fields(PARAMETER, &[FIELD_NAME, 0, FIELD_TYPE, 0, FIELD_VALUE])
        }
        ("class_stmt", ["CLASS", "IDENT", "class_bases", "COLON", "suite"]) => node_fields(
            CLASS_DEFINITION,
            &[0, FIELD_NAME, FIELD_BASES, 0, FIELD_BODY],
        ),
        (
            "if_stmt",
            [
                "IF",
                "expr",
                "COLON",
                "suite",
                "elif_clauses",
                "else_clause",
            ],
        ) => node_fields(IF_STATEMENT, &[0, FIELD_CONDITION, 0, FIELD_BODY, 0, 0]),
        ("while_stmt", ["WHILE", "expr", "COLON", "suite"]) => {
            node_fields(WHILE_STATEMENT, &[0, FIELD_CONDITION, 0, FIELD_BODY])
        }
        ("for_stmt", ["FOR", "IDENT", "IN", "expr", "COLON", "suite"]) => node_fields(
            FOR_STATEMENT,
            &[0, FIELD_TARGET, 0, FIELD_ITERABLE, 0, FIELD_BODY],
        ),
        ("with_stmt", ["WITH", "with_items", "COLON", "suite"]) => {
            node_fields(WITH_STATEMENT, &[0, FIELD_VALUE, 0, FIELD_BODY])
        }
        ("with_item", ["expr"]) => ProductionBehavior::Transparent,
        ("with_item", ["expr", "AS", "IDENT"]) => {
            node_fields(GEN_WITH_ITEM, &[FIELD_VALUE, 0, FIELD_ALIAS])
        }
        (
            "try_stmt",
            [
                "TRY",
                "COLON",
                "suite",
                "except_clauses",
                "else_clause",
                "finally_clause",
            ],
        ) => node_fields(TRY_STATEMENT, &[0, 0, FIELD_BODY, 0, 0, 0]),
        ("except_clause", ["EXCEPT", "COLON", "suite"]) => {
            node_fields(EXCEPT_CLAUSE, &[0, 0, FIELD_BODY])
        }
        ("except_clause", ["EXCEPT", "expr", "COLON", "suite"]) => {
            node_fields(EXCEPT_CLAUSE, &[0, FIELD_VALUE, 0, FIELD_BODY])
        }
        ("except_clause", ["EXCEPT", "expr", "AS", "IDENT", "COLON", "suite"]) => node_fields(
            EXCEPT_CLAUSE,
            &[0, FIELD_VALUE, 0, FIELD_ALIAS, 0, FIELD_BODY],
        ),
        ("finally_clause", ["FINALLY", "COLON", "suite"]) => {
            node_fields(FINALLY_CLAUSE, &[0, 0, FIELD_BODY])
        }
        ("finally_clause", []) => node_fields(FINALLY_CLAUSE, &[]),
        ("suite", ["NEWLINE", "INDENT", "statements", "DEDENT"]) => {
            node_fields(BLOCK, &[0, 0, 0, 0])
        }
        ("expr", ["or_test"]) => ProductionBehavior::Transparent,
        ("expr", ["LAMBDA", "lambda_params", "COLON", "expr"]) => {
            node_fields(LAMBDA, &[0, FIELD_PARAMETERS, 0, FIELD_VALUE])
        }
        ("or_test", ["or_test", "OR", "and_test"])
        | ("and_test", ["and_test", "AND", "not_test"])
        | ("comparison", ["comparison", "comp_op", "bitwise_or"])
        | ("bitwise_or", ["bitwise_or", "PIPE", "bitwise_xor"])
        | ("bitwise_xor", ["bitwise_xor", "CARET", "bitwise_and"])
        | ("bitwise_and", ["bitwise_and", "AMP", "shift_expr"])
        | ("shift_expr", ["shift_expr", "SHIFT_LEFT", "additive_expr"])
        | ("shift_expr", ["shift_expr", "SHIFT_RIGHT", "additive_expr"])
        | ("additive_expr", ["additive_expr", "PLUS", "multiplicative_expr"])
        | ("additive_expr", ["additive_expr", "MINUS", "multiplicative_expr"])
        | ("multiplicative_expr", ["multiplicative_expr", "STAR", "factor"])
        | ("multiplicative_expr", ["multiplicative_expr", "SLASH", "factor"])
        | ("multiplicative_expr", ["multiplicative_expr", "SLASH_SLASH", "factor"])
        | ("multiplicative_expr", ["multiplicative_expr", "PERCENT", "factor"])
        | ("multiplicative_expr", ["multiplicative_expr", "AT", "factor"])
        | ("power", ["postfix", "STAR_STAR", "factor"]) => {
            node_fields(BINARY_OPERATOR, &[FIELD_LEFT, 0, FIELD_RIGHT])
        }
        ("or_test", ["and_test"])
        | ("and_test", ["not_test"])
        | ("not_test", ["comparison"])
        | ("comparison", ["bitwise_or"])
        | ("bitwise_or", ["bitwise_xor"])
        | ("bitwise_xor", ["bitwise_and"])
        | ("bitwise_and", ["shift_expr"])
        | ("shift_expr", ["additive_expr"])
        | ("additive_expr", ["multiplicative_expr"])
        | ("multiplicative_expr", ["factor"])
        | ("factor", ["power"])
        | ("power", ["postfix"]) => ProductionBehavior::Transparent,
        ("not_test", ["NOT", "not_test"])
        | ("factor", ["MINUS", "factor"])
        | ("factor", ["TILDE", "factor"]) => node_fields(UNARY_OPERATOR, &[0, FIELD_VALUE]),
        ("factor", ["AWAIT", "factor"]) => node_fields(AWAIT_EXPRESSION, &[0, FIELD_VALUE]),
        ("comp_op", [_]) => node_fields(GEN_COMP_OP, &[0]),
        ("comp_op", [_, _]) => node_fields(GEN_COMP_OP, &[0, 0]),
        ("postfix", ["primary"]) => ProductionBehavior::Transparent,
        ("postfix", ["postfix", "LPAREN", "args", "RPAREN"]) => {
            node_fields(CALL, &[FIELD_FUNCTION, 0, FIELD_ARGUMENTS, 0])
        }
        ("postfix", ["postfix", "DOT", "IDENT"]) => {
            node_fields(ATTRIBUTE, &[FIELD_OBJECT, 0, FIELD_ATTRIBUTE])
        }
        ("postfix", ["postfix", "LBRACKET", "subscript", "RBRACKET"]) => {
            node_fields(SUBSCRIPT, &[FIELD_OBJECT, 0, FIELD_INDEX, 0])
        }
        ("subscript", ["expr"]) | ("subscript", ["tuple_expr"]) => ProductionBehavior::Transparent,
        ("args", ["arg_list"]) => ProductionBehavior::Transparent,
        ("args", []) => node_fields(GEN_ARG_LIST, &[]),
        ("arg", ["expr"]) => ProductionBehavior::Transparent,
        ("arg", ["IDENT", "ASSIGN", "expr"]) => {
            node_fields(KEYWORD_ARGUMENT, &[FIELD_NAME, 0, FIELD_VALUE])
        }
        ("primary", ["IDENT"]) | ("primary", ["TYPE"]) => node_fields(IDENTIFIER, &[0]),
        ("primary", ["NUMBER"]) => node_fields(NUMBER, &[0]),
        ("primary", ["STRING"]) => node_fields(STRING, &[0]),
        ("primary", ["fstring"]) => ProductionBehavior::Transparent,
        ("fstring", ["FSTRING_HEAD", "expr", "fstring_chunks"]) => {
            node_fields(STRING, &[0, FIELD_VALUE, 0])
        }
        ("fstring_chunks", ["FSTRING_TAIL"]) => node_fields(GEN_FSTRING_CHUNK, &[0]),
        ("fstring_chunks", ["FSTRING_MIDDLE", "expr", "fstring_chunks"]) => {
            node_fields(GEN_FSTRING_CHUNK, &[0, FIELD_VALUE, 0])
        }
        ("primary", ["TRUE"]) | ("primary", ["FALSE"]) | ("primary", ["NONE"]) => {
            node_fields(LITERAL, &[0])
        }
        ("primary", ["LPAREN", "expr", "RPAREN"])
        | ("primary", ["LPAREN", "tuple_expr", "RPAREN"]) => {
            node_fields(PARENTHESIZED_EXPRESSION, &[0, FIELD_VALUE, 0])
        }
        ("primary", ["LPAREN", "expr", "comp_for", "RPAREN"]) => {
            node_fields(GENERATOR_EXPRESSION, &[0, FIELD_VALUE, 0, 0])
        }
        ("primary", ["LBRACKET", "elements", "RBRACKET"]) => {
            node_fields(LIST, &[0, FIELD_VALUE, 0])
        }
        ("primary", ["LBRACKET", "expr", "comp_for", "RBRACKET"]) => {
            node_fields(LIST_COMPREHENSION, &[0, FIELD_VALUE, 0, 0])
        }
        ("primary", ["LBRACE", "dict_entries", "RBRACE"]) => {
            node_fields(DICTIONARY, &[0, FIELD_VALUE, 0])
        }
        ("elements", ["element_list"]) | ("dict_entries", ["dict_entry_list"]) => {
            ProductionBehavior::Transparent
        }
        ("elements", []) => node_fields(GEN_ELEMENT_LIST, &[]),
        ("dict_entries", []) => node_fields(GEN_DICT_ENTRIES, &[]),
        ("dict_entry", ["expr", "COLON", "expr"]) => {
            node_fields(PAIR, &[FIELD_KEY, 0, FIELD_VALUE])
        }
        ("dict_entry", ["STAR_STAR", "expr"]) => node_fields(PAIR, &[0, FIELD_VALUE]),
        ("comp_for", ["FOR", "IDENT", "IN", "expr", "comp_tail"]) => node_fields(
            COMPREHENSION_CLAUSE,
            &[0, FIELD_TARGET, 0, FIELD_ITERABLE, 0],
        ),
        ("comp_tail", ["comp_tail", "IF", "expr"]) => {
            node_fields(GEN_COMP_TAIL, &[0, 0, FIELD_CONDITION])
        }
        ("comp_tail", ["comp_tail", "FOR", "IDENT", "IN", "expr"]) => {
            node_fields(GEN_COMP_TAIL, &[0, 0, FIELD_TARGET, 0, FIELD_ITERABLE])
        }
        ("comp_tail", []) => node_fields(GEN_COMP_TAIL, &[]),
        other => panic!("unmapped generated Python production {other:?}"),
    }
}

fn sequence_behavior(lhs: &str, rhs: &[&str]) -> Option<ProductionBehavior> {
    let behavior = match (lhs, rhs) {
        ("statements", ["statements", "statement"]) => node(GEN_STATEMENTS, 2),
        ("statements", []) => node(GEN_STATEMENTS, 0),
        ("param_list", ["param_list", "COMMA", "param"]) => node(GEN_PARAM_LIST, 3),
        ("param_list", ["param"]) => node(GEN_PARAM_LIST, 1),
        ("class_bases", ["LPAREN", "args", "RPAREN"]) => node(GEN_CLASS_BASES, 3),
        ("class_bases", []) => node(GEN_CLASS_BASES, 0),
        ("elif_clauses", ["elif_clauses", "ELIF", "expr", "COLON", "suite"]) => {
            node(GEN_ELIF_CLAUSES, 5)
        }
        ("import_items", ["import_items", "COMMA", "import_item"]) => node(GEN_IMPORT_ITEMS, 3),
        ("import_items", ["import_item"]) => node(GEN_IMPORT_ITEMS, 1),
        ("import_names", ["import_names", "COMMA", "import_name"]) => node(GEN_IMPORT_NAMES, 3),
        ("import_names", ["import_name"]) => node(GEN_IMPORT_NAMES, 1),
        ("with_items", ["with_items", "COMMA", "with_item"]) => node(GEN_WITH_ITEMS, 3),
        ("with_items", ["with_item"]) => node(GEN_WITH_ITEMS, 1),
        ("except_clauses", ["except_clauses", "except_clause"]) => node(GEN_EXCEPT_CLAUSES, 2),
        ("except_clauses", []) => node(GEN_EXCEPT_CLAUSES, 0),
        ("dict_entry_list", ["dict_entry_list", "COMMA", "dict_entry"]) => {
            node(GEN_DICT_ENTRIES, 3)
        }
        ("dict_entry_list", ["dict_entry"]) => node(GEN_DICT_ENTRIES, 1),
        ("elif_clauses", []) => node(GEN_ELIF_CLAUSES, 0),
        ("else_clause", ["ELSE", "COLON", "suite"]) => node(ELSE_CLAUSE, 3),
        ("else_clause", []) => node(ELSE_CLAUSE, 0),
        ("arg_list", ["arg_list", "COMMA", "arg"]) => node(GEN_ARG_LIST, 3),
        ("arg_list", ["arg"]) => node(GEN_ARG_LIST, 1),
        ("element_list", ["element_list", "COMMA", "expr"]) => node(GEN_ELEMENT_LIST, 3),
        ("element_list", ["expr"]) => node(GEN_ELEMENT_LIST, 1),
        _ => return None,
    };
    Some(behavior)
}
