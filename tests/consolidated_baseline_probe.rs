#![cfg(feature = "grammar-dev")]

//! Manual consolidated runtime-artifact footprint probe for the closed
//! semantic-representation iteration baseline.

use code_outline::engine::frontends::javascript::generated;
use code_outline::engine::grammar::codegen::CompactTable;
use code_outline::engine::grammar::generated_tables;
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedSemanticTables, FusedTables,
};

#[test]
#[ignore = "manual consolidated baseline runtime-artifact footprint probe"]
fn print_generated_js_runtime_artifact_footprint() {
    let frontend = generated::GeneratedJsFrontend::new();
    let table = frontend.table();
    let compact = CompactTable::from_dense(table);
    let fused = FusedTables::build(table);
    let semantic = FusedSemanticTables::build(table);
    let total_cells = table.state_count as usize * usize::from(table.terminal_count);
    eprintln!(
        "consolidated_runtime_artifacts frontend=javascript-generated grammar=js_subset terminals={} nonterminals={} productions={} states={} conflicts={} total_cells={} action_codes_bytes={} gotos_bytes={} production_rhs_len_bytes={} production_lhs_bytes={} dense_bytes={} compact_bytes={} compact_ratio={:.6} fused_bytes={} fused_cells={} fusion_coverage={:.6} semantic_bytes={} unique_cells={} base_grid_bytes={} recipe_pool_bytes={} goto_column_bytes={}",
        table.terminal_count,
        table.nonterminal_count,
        table.production_count,
        table.state_count,
        table.conflicts.len(),
        total_cells,
        table.action_codes.len() * std::mem::size_of::<i32>(),
        table.gotos.len() * std::mem::size_of::<u32>(),
        table.production_rhs_len.len() * std::mem::size_of::<u8>(),
        table.production_lhs.len() * std::mem::size_of::<u16>(),
        table.dense_bytes(),
        compact.compact_bytes,
        compact.compact_bytes as f64 / table.dense_bytes().max(1) as f64,
        fused.storage_bytes(),
        fused.fused_cell_count(),
        fused.fused_cell_count() as f64 / total_cells.max(1) as f64,
        semantic.storage_bytes(),
        fused.unique_cell_count(),
        fused.base_grid_bytes(),
        fused.recipe_pool_bytes(),
        usize::from(table.nonterminal_count)
            * table.state_count as usize
            * std::mem::size_of::<u16>(),
    );

    let table = generated_tables::python_subset_lalr::DENSE.to_parse_table();
    let compact = CompactTable::from_dense(&table);
    let fused = FusedTables::build(&table);
    let semantic = FusedSemanticTables::build(&table);
    let total_cells = table.state_count as usize * usize::from(table.terminal_count);
    eprintln!(
        "consolidated_runtime_artifacts frontend=python-generated grammar=python_subset terminals={} nonterminals={} productions={} states={} conflicts={} total_cells={} action_codes_bytes={} gotos_bytes={} production_rhs_len_bytes={} production_lhs_bytes={} dense_bytes={} compact_bytes={} compact_ratio={:.6} fused_bytes={} fused_cells={} fusion_coverage={:.6} semantic_bytes={} unique_cells={} base_grid_bytes={} recipe_pool_bytes={} goto_column_bytes={}",
        table.terminal_count,
        table.nonterminal_count,
        table.production_count,
        table.state_count,
        table.conflicts.len(),
        total_cells,
        table.action_codes.len() * std::mem::size_of::<i32>(),
        table.gotos.len() * std::mem::size_of::<u32>(),
        table.production_rhs_len.len() * std::mem::size_of::<u8>(),
        table.production_lhs.len() * std::mem::size_of::<u16>(),
        table.dense_bytes(),
        compact.compact_bytes,
        compact.compact_bytes as f64 / table.dense_bytes().max(1) as f64,
        fused.storage_bytes(),
        fused.fused_cell_count(),
        fused.fused_cell_count() as f64 / total_cells.max(1) as f64,
        semantic.storage_bytes(),
        fused.unique_cell_count(),
        fused.base_grid_bytes(),
        fused.recipe_pool_bytes(),
        usize::from(table.nonterminal_count)
            * table.state_count as usize
            * std::mem::size_of::<u16>(),
    );
}
