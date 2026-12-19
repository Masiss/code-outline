//! Production wrapper node kinds appended after the production JS schema.

use crate::engine::schema::{NodeKindId, NodeKindSpec};

pub(super) const GENERATED_STATEMENTS: NodeKindId = 61;
pub(super) const GENERATED_BINDING_LIST: NodeKindId = 62;
pub(super) const GENERATED_PARAM_LIST: NodeKindId = 63;
pub(super) const GENERATED_CLASS_HERITAGE: NodeKindId = 64;
pub(super) const GENERATED_CLASS_MEMBERS: NodeKindId = 65;
pub(super) const GENERATED_ARG_LIST: NodeKindId = 66;
pub(super) const GENERATED_ELEMENTS: NodeKindId = 67;
pub(super) const GENERATED_ELEMENT_LIST: NodeKindId = 68;
pub(super) const GENERATED_SWITCH_CASES: NodeKindId = 69;
pub(super) const GENERATED_SWITCH_CASE: NodeKindId = 70;
pub(super) const GENERATED_CATCH_CLAUSES: NodeKindId = 71;
pub(super) const GENERATED_CATCH_CLAUSE: NodeKindId = 72;
pub(super) const GENERATED_FINALLY_CLAUSE: NodeKindId = 73;
pub(super) const GENERATED_BREAK_STATEMENT: NodeKindId = 74;
pub(super) const GENERATED_CONTINUE_STATEMENT: NodeKindId = 75;
pub(super) const GENERATED_OBJECT_ENTRIES: NodeKindId = 76;
pub(super) const GENERATED_OBJECT_ENTRY_LIST: NodeKindId = 77;
pub(super) const GENERATED_IMPORT_CLAUSE: NodeKindId = 78;
pub(super) const GENERATED_IMPORT_SPECS: NodeKindId = 79;
pub(super) const GENERATED_IMPORT_SPEC_LIST: NodeKindId = 80;
pub(super) const GENERATED_IMPORT_SPEC: NodeKindId = 81;
pub(super) const GENERATED_EXPORT_SPECS: NodeKindId = 82;
pub(super) const GENERATED_EXPORT_SPEC_LIST: NodeKindId = 83;
pub(super) const GENERATED_EXPORT_SPEC: NodeKindId = 84;
pub(super) const GENERATED_TEMPLATE_CHUNK: NodeKindId = 85;

pub(super) const GENERATED_WRAPPER_KINDS: [NodeKindSpec; 25] = [
    NodeKindSpec {
        id: GENERATED_STATEMENTS,
        name: "generated_statements",
    },
    NodeKindSpec {
        id: GENERATED_BINDING_LIST,
        name: "generated_binding_list",
    },
    NodeKindSpec {
        id: GENERATED_PARAM_LIST,
        name: "generated_param_list",
    },
    NodeKindSpec {
        id: GENERATED_CLASS_HERITAGE,
        name: "generated_class_heritage",
    },
    NodeKindSpec {
        id: GENERATED_CLASS_MEMBERS,
        name: "generated_class_members",
    },
    NodeKindSpec {
        id: GENERATED_ARG_LIST,
        name: "generated_arg_list",
    },
    NodeKindSpec {
        id: GENERATED_ELEMENTS,
        name: "generated_elements",
    },
    NodeKindSpec {
        id: GENERATED_ELEMENT_LIST,
        name: "generated_element_list",
    },
    NodeKindSpec {
        id: GENERATED_SWITCH_CASES,
        name: "generated_switch_cases",
    },
    NodeKindSpec {
        id: GENERATED_SWITCH_CASE,
        name: "generated_switch_case",
    },
    NodeKindSpec {
        id: GENERATED_CATCH_CLAUSES,
        name: "generated_catch_clauses",
    },
    NodeKindSpec {
        id: GENERATED_CATCH_CLAUSE,
        name: "generated_catch_clause",
    },
    NodeKindSpec {
        id: GENERATED_FINALLY_CLAUSE,
        name: "generated_finally_clause",
    },
    NodeKindSpec {
        id: GENERATED_BREAK_STATEMENT,
        name: "generated_break_statement",
    },
    NodeKindSpec {
        id: GENERATED_CONTINUE_STATEMENT,
        name: "generated_continue_statement",
    },
    NodeKindSpec {
        id: GENERATED_OBJECT_ENTRIES,
        name: "generated_object_entries",
    },
    NodeKindSpec {
        id: GENERATED_OBJECT_ENTRY_LIST,
        name: "generated_object_entry_list",
    },
    NodeKindSpec {
        id: GENERATED_IMPORT_CLAUSE,
        name: "generated_import_clause",
    },
    NodeKindSpec {
        id: GENERATED_IMPORT_SPECS,
        name: "generated_import_specs",
    },
    NodeKindSpec {
        id: GENERATED_IMPORT_SPEC_LIST,
        name: "generated_import_spec_list",
    },
    NodeKindSpec {
        id: GENERATED_IMPORT_SPEC,
        name: "generated_import_spec",
    },
    NodeKindSpec {
        id: GENERATED_EXPORT_SPECS,
        name: "generated_export_specs",
    },
    NodeKindSpec {
        id: GENERATED_EXPORT_SPEC_LIST,
        name: "generated_export_spec_list",
    },
    NodeKindSpec {
        id: GENERATED_EXPORT_SPEC,
        name: "generated_export_spec",
    },
    NodeKindSpec {
        id: GENERATED_TEMPLATE_CHUNK,
        name: "generated_template_chunk",
    },
];
