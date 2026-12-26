use std::time::Instant;

use code_outline::application::{
    ApplicationRuntime, IndexLimits, RelationshipIndex, RelationshipLimits,
    RelationshipUpdateContext, RuntimeLimits, WorkspaceIndex, WorkspaceRoot, structural_delta,
};
use code_outline::engine::frontend::ParsePlan;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::{Language, parse_outline};

fn main() {
    let mut source = String::new();
    let mut index = 0;
    while source.len() < 5 * 1024 * 1024 {
        source.push_str(&format!(
            "export function fn{index}(a, b) {{ const local{index} = a + b; return helper{index}(local{index}, b + 1); }}\n"
        ));
        index += 1;
    }
    let edit_at = source.find("b + 1").unwrap();
    let after_edit = source.replacen("b + 1", "b + 2", 1);
    let edit = Edit::new(edit_at as u32, (edit_at + 5) as u32, "b + 2");
    let edit2_at = source.find("helper").unwrap();
    let after_edit2 = source.replacen("helper", "helprx", 1);
    let edit2 = Edit::new(edit2_at as u32, (edit2_at + 6) as u32, "helprx");

    let start = Instant::now();
    let before_parsed = parse_outline(&source, Language::JavaScript).unwrap();
    let parse_before = start.elapsed();
    let start = Instant::now();
    let after_parsed = parse_outline(&after_edit, Language::JavaScript).unwrap();
    let parse_after = start.elapsed();

    let start = Instant::now();
    let structural = structural_delta(&source, &before_parsed, &after_edit, &after_parsed);
    let structural_time = start.elapsed();

    let limits = RelationshipLimits {
        max_source_bytes: 8 * 1024 * 1024,
        max_declarations_per_file: 131_072,
        max_usages_per_file: 1_048_576,
        max_workspace_files: 50_000,
        max_retained_bytes: 128 * 1024 * 1024,
        ..RelationshipLimits::default()
    };
    let mut rel = RelationshipIndex::new(limits);
    let start = Instant::now();
    rel.index_snapshot_parsed(
        "src/big.js",
        Language::JavaScript,
        1,
        &source,
        &before_parsed,
    )
    .unwrap();
    let rel_initial = start.elapsed();
    let start = Instant::now();
    let update = rel
        .upsert_active_parsed(
            "src/big.js",
            Language::JavaScript,
            2,
            &after_edit,
            &after_parsed,
            RelationshipUpdateContext {
                before: Some((&source, &before_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    let rel_edit = start.elapsed();

    let start = Instant::now();
    let mut ws_index = WorkspaceIndex::new(
        WorkspaceRoot::new("probe").unwrap(),
        IndexLimits {
            max_files: 50_000,
            max_source_bytes_per_file: 8 * 1024 * 1024,
            max_declarations: 5_000_000,
            max_retained_logical_bytes: 320 * 1024 * 1024,
            ..IndexLimits::default()
        },
    );
    ws_index
        .upsert_parsed("src/big.js", Language::JavaScript, &source, &before_parsed)
        .unwrap();
    let ws_initial = start.elapsed();
    let start = Instant::now();
    let _ = ws_index
        .upsert_parsed_incremental(
            "src/big.js",
            Language::JavaScript,
            &after_edit,
            &after_parsed,
            &source,
            &before_parsed,
        )
        .unwrap();
    let ws_edit = start.elapsed();

    let mut session = IncrementalSession::open(
        code_outline::engine::frontends::javascript::frontend(),
        ParsePlan::FullSyntax,
        source.clone(),
        code_outline::engine::budget::ParseLimits {
            max_source_bytes: 8 * 1024 * 1024,
            max_steps: 50_000_000,
            max_tokens: 4_000_000,
            max_nodes: 4_000_000,
            max_diagnostics: 128,
            max_depth: 128,
            max_inspected_bytes: 20 * 1024 * 1024,
            max_recovery_attempts: 10_000,
            max_glr_branches: 8,
            ..Default::default()
        },
    )
    .unwrap();
    let start = Instant::now();
    let applied = session.apply_edit(edit.clone()).unwrap();
    let core_edit1 = start.elapsed();
    let start = Instant::now();
    let applied2 = session.apply_edit(edit2.clone()).unwrap();
    let core_edit2 = start.elapsed();

    let mut runtime = ApplicationRuntime::new(RuntimeLimits {
        max_source_bytes: 8 * 1024 * 1024,
        max_total_source_bytes: 40 * 1024 * 1024,
        parse_limits: code_outline::engine::budget::ParseLimits {
            max_source_bytes: 8 * 1024 * 1024,
            max_steps: 50_000_000,
            max_tokens: 4_000_000,
            max_nodes: 4_000_000,
            max_diagnostics: 128,
            max_depth: 128,
            max_inspected_bytes: 20 * 1024 * 1024,
            max_recovery_attempts: 10_000,
            max_glr_branches: 8,
            ..Default::default()
        },
        ..RuntimeLimits::default()
    });
    let snap = runtime.open(Language::JavaScript, source.clone()).unwrap();
    let start = Instant::now();
    let _ = runtime
        .apply_edit_with_parsed(snap.document_id, snap.revision, edit.clone(), &after_parsed)
        .unwrap();
    let app_edit = start.elapsed();

    let _ = (applied, applied2, update, structural_time);
    println!(
        "source={}B decls={} parse_before={:?} parse_after={:?} structural={:?}",
        source.len(),
        before_parsed.declarations.len(),
        parse_before,
        parse_after,
        structural_time
    );
    println!(
        "rel_initial={:?} rel_edit={:?} ws_initial={:?} ws_edit={:?}",
        rel_initial, rel_edit, ws_initial, ws_edit
    );
    println!(
        "core_edit1={:?} core_edit2={:?} app_edit={:?}",
        core_edit1, core_edit2, app_edit
    );
    let _ = (after_edit2, edit2_at);
}
