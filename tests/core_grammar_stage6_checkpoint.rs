#![cfg(feature = "grammar-dev")]

#[path = "support/coretree_real_js_frontend.rs"]
#[allow(dead_code)]
mod real_js_frontend;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::Frontend;
use code_outline::engine::grammar::semantics::coretree_checkpoint::parse_bound_entry_checkpointed;
use code_outline::engine::schema::TokenFlags;
use code_outline::engine::tree::CoreTree;
use real_js_frontend::GeneratedJsSubsetFrontend;
use std::time::Instant;

fn statements(count: usize) -> String {
    let mut source = String::new();
    for index in 0..count {
        source.push_str(&format!("let v{index} = {index} + 1;\n"));
    }
    source
}

fn mapped_input(
    frontend: &GeneratedJsSubsetFrontend,
    source: &str,
) -> Vec<code_outline::engine::grammar::semantics::coretree_parser::BoundInputToken> {
    let lexed = frontend.tokenize(source);
    frontend.map_tokens(source, &lexed.tokens).unwrap()
}

fn parse_fresh(
    frontend: &GeneratedJsSubsetFrontend,
    source: &str,
    input: &[code_outline::engine::grammar::semantics::coretree_parser::BoundInputToken],
    record_at: &[usize],
) -> code_outline::engine::grammar::semantics::coretree_checkpoint::CheckpointedEntryOutcome {
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    parse_bound_entry_checkpointed(
        frontend.table(),
        frontend.binding(),
        frontend.spec(),
        source,
        input,
        &mut budget,
        None,
        record_at,
    )
    .expect("fresh checkpointed parse")
}

fn resume_with(
    frontend: &GeneratedJsSubsetFrontend,
    source: &str,
    input: &[code_outline::engine::grammar::semantics::coretree_parser::BoundInputToken],
    checkpoint: &code_outline::engine::grammar::semantics::coretree_checkpoint::EntryCheckpoint,
) -> Result<
    code_outline::engine::grammar::semantics::coretree_checkpoint::CheckpointedEntryOutcome,
    &'static str,
> {
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    parse_bound_entry_checkpointed(
        frontend.table(),
        frontend.binding(),
        frontend.spec(),
        source,
        input,
        &mut budget,
        Some(checkpoint),
        &[],
    )
}

#[test]
fn checkpointed_generated_entry_reuses_prefix_state_with_fresh_parse_parity() {
    let frontend = GeneratedJsSubsetFrontend::new();
    let spec = frontend.spec();
    let source = statements(48);
    let input = mapped_input(&frontend, &source);
    let terminal_count = input.iter().filter(|item| item.terminal.is_some()).count();
    assert!(terminal_count > 100);
    // Last statement `let v47 = 47 + 1;` starts at syntax index 329; the
    // checkpoint boundary is before the first literal at index 332.
    let checkpoint_at = terminal_count - 4;

    let create_start = Instant::now();
    let recorded = parse_fresh(&frontend, &source, &input, &[checkpoint_at]);
    let create_elapsed = create_start.elapsed();
    let mut plain_budget = ParseBudget::new(ParseLimits::default(), source.len());
    let plain_start = Instant::now();
    let _plain = parse_bound_entry_checkpointed(
        frontend.table(),
        frontend.binding(),
        spec,
        &source,
        &input,
        &mut plain_budget,
        None,
        &[],
    )
    .expect("plain fresh parse");
    let plain_elapsed = plain_start.elapsed();
    let checkpoint = recorded
        .checkpoints
        .first()
        .cloned()
        .expect("checkpoint recorded");
    assert_eq!(checkpoint.token_index(), checkpoint_at);
    assert!(!recorded.resumed);
    assert!(recorded.actions_executed > 100);
    let fresh = recorded;
    CoreTree::new(fresh.outcome.node.clone())
        .validate_lossless(&source)
        .unwrap();

    let edited = source.replace("let v47 = 47 + 1;", "let v47 = 40 + 2;");
    let edited_input = mapped_input(&frontend, &edited);

    let resume_start = Instant::now();
    let resumed = resume_with(&frontend, &edited, &edited_input, &checkpoint)
        .expect("resumed checkpointed parse");
    let resume_elapsed = resume_start.elapsed();
    assert!(resumed.resumed);
    assert_eq!(resumed.prefix_tokens_reused, checkpoint_at);
    assert!(
        resumed.actions_executed < fresh.actions_executed / 2,
        "resumed actions {} should be far below fresh {}",
        resumed.actions_executed,
        fresh.actions_executed
    );
    println!(
        "stage6_checkpoint_v2 fresh_actions={} resumed_actions={} prefix_tokens={} \
         logical_evidence={} source={} raw_evidence={} terminals={} \
         shared_evidence_storage={} checkpoint_struct={} branch_state={} \
         create_parse_ns={} plain_parse_ns={} resume_parse_ns={}",
        fresh.actions_executed,
        resumed.actions_executed,
        resumed.prefix_tokens_reused,
        checkpoint.prefix_evidence_bytes(),
        checkpoint.prefix_source_bytes(),
        checkpoint.prefix_raw_token_evidence_bytes(),
        checkpoint.prefix_terminal_evidence_bytes(),
        checkpoint.shared_evidence_storage_bytes(),
        checkpoint.checkpoint_struct_bytes(),
        checkpoint.branch_state_heap_bytes(),
        create_elapsed.as_nanos(),
        plain_elapsed.as_nanos(),
        resume_elapsed.as_nanos()
    );

    let mut fresh_edited_budget = ParseBudget::new(ParseLimits::default(), edited.len());
    let fresh_edited = parse_bound_entry_checkpointed(
        frontend.table(),
        frontend.binding(),
        spec,
        &edited,
        &edited_input,
        &mut fresh_edited_budget,
        None,
        &[],
    )
    .expect("fresh edited parse");
    let mut resumed_budget = ParseBudget::new(ParseLimits::default(), edited.len());
    let resumed_with_budget = parse_bound_entry_checkpointed(
        frontend.table(),
        frontend.binding(),
        spec,
        &edited,
        &edited_input,
        &mut resumed_budget,
        Some(&checkpoint),
        &[],
    )
    .expect("resumed edited parse for budget equivalence");
    assert_eq!(
        resumed_with_budget.outcome.diagnostics,
        resumed.outcome.diagnostics
    );
    assert_eq!(
        resumed_with_budget.actions_executed,
        resumed.actions_executed
    );
    assert_eq!(
        resumed_budget.counters(),
        fresh_edited_budget.counters(),
        "restored budget counters must equal a fresh full parse"
    );
    assert_eq!(resumed_budget.status(), fresh_edited_budget.status());
    let resumed_tree = CoreTree::new(resumed.outcome.node.clone());
    let fresh_tree = CoreTree::new(fresh_edited.outcome.node.clone());
    assert_eq!(
        resumed_tree.structural_dump(),
        fresh_tree.structural_dump(),
        "resumed tree must match a fresh full parse"
    );
    resumed_tree.validate_lossless(&edited).unwrap();
    resumed_tree.validate_schema(spec).unwrap();
    assert_eq!(resumed.outcome.status, fresh_edited.outcome.status);
    assert_eq!(
        resumed.outcome.diagnostics,
        fresh_edited.outcome.diagnostics
    );

    // A single shared evidence allocation serves multiple checkpoints.
    let targets = [terminal_count - 28, terminal_count - 14, checkpoint_at];
    let multi = parse_fresh(&frontend, &source, &input, &targets);
    assert_eq!(multi.checkpoints.len(), targets.len());
    let shared = multi.checkpoints[0].shared_evidence_storage_bytes();
    assert!(
        multi
            .checkpoints
            .iter()
            .all(|cp| cp.shared_evidence_storage_bytes() == shared)
    );
    let sum_logical: usize = multi
        .checkpoints
        .iter()
        .map(|cp| cp.prefix_evidence_bytes())
        .sum();
    assert!(
        sum_logical > shared,
        "shared evidence {shared} should be smaller than summed checkpoint slices {sum_logical}"
    );
    println!(
        "stage6_checkpoint_v2_multi checkpoints={} shared_evidence_storage={} sum_logical={} logical_sizes={:?}",
        multi.checkpoints.len(),
        shared,
        sum_logical,
        multi
            .checkpoints
            .iter()
            .map(|cp| cp.prefix_evidence_bytes())
            .collect::<Vec<_>>()
    );
    for cp in &multi.checkpoints {
        let resumed_multi = resume_with(&frontend, &edited, &edited_input, cp)
            .expect("resume from each multi checkpoint");
        assert_eq!(
            CoreTree::new(resumed_multi.outcome.node).structural_dump(),
            fresh_tree.structural_dump()
        );
    }

    // Edit inside the last statement's identifier: later checkpoint 332
    // rejects, while checkpoint 322 (after line 45) still resumes.
    let ident_edited = source.replace("let v47 = 47 + 1;", "let w47 = 47 + 1;");
    let ident_input = mapped_input(&frontend, &ident_edited);
    match resume_with(
        &frontend,
        &ident_edited,
        &ident_input,
        &multi.checkpoints[2],
    ) {
        Err(error) => assert_eq!(error, "checkpoint_prefix_mismatch"),
        Ok(_) => panic!("edit inside checkpoint prefix must be rejected"),
    }
    let earlier = resume_with(
        &frontend,
        &ident_edited,
        &ident_input,
        &multi.checkpoints[1],
    )
    .expect("earlier checkpoint resumes edit after its prefix");
    let fresh_ident = parse_fresh(&frontend, &ident_edited, &ident_input, &[]);
    assert_eq!(
        CoreTree::new(earlier.outcome.node).structural_dump(),
        CoreTree::new(fresh_ident.outcome.node).structural_dump()
    );
}

#[test]
fn checkpointed_generated_entry_handles_appends_edits_and_rejects_tampering() {
    let frontend = GeneratedJsSubsetFrontend::new();
    let spec = frontend.spec();
    let source = statements(16);
    let input = mapped_input(&frontend, &source);
    let terminal_count = input.iter().filter(|item| item.terminal.is_some()).count();
    let checkpoint_at = terminal_count - 4;
    let recorded = parse_fresh(&frontend, &source, &input, &[checkpoint_at]);
    let checkpoint = recorded.checkpoints[0].clone();

    let appended = format!("{source}let tail = 9 + 1;\n");
    let appended_input = mapped_input(&frontend, &appended);
    let resumed = resume_with(&frontend, &appended, &appended_input, &checkpoint)
        .expect("resume on appended source");
    let fresh = parse_fresh(&frontend, &appended, &appended_input, &[]);
    assert_eq!(
        CoreTree::new(resumed.outcome.node).structural_dump(),
        CoreTree::new(fresh.outcome.node).structural_dump()
    );
    assert!(resumed.actions_executed < fresh.actions_executed);

    // Trivia immediately after the prefix boundary belongs to the suffix and
    // can change without invalidating the checkpoint.
    let trivia_edited = source.replace("let v15 = 15 + 1;", "let v15 =  15 + 1;");
    let trivia_input = mapped_input(&frontend, &trivia_edited);
    let resumed_trivia = resume_with(&frontend, &trivia_edited, &trivia_input, &checkpoint)
        .expect("resume with edited suffix trivia");
    let fresh_trivia = parse_fresh(&frontend, &trivia_edited, &trivia_input, &[]);
    assert_eq!(
        CoreTree::new(resumed_trivia.outcome.node.clone()).structural_dump(),
        CoreTree::new(fresh_trivia.outcome.node.clone()).structural_dump()
    );
    CoreTree::new(resumed_trivia.outcome.node)
        .validate_lossless(&trivia_edited)
        .unwrap();

    // Edits inside the prefix are rejected before any parser actions execute.
    let prefix_edit = source.replace("let v0 = 0 + 1;", "let v0 = 7 + 1;");
    let prefix_input = mapped_input(&frontend, &prefix_edit);
    match resume_with(&frontend, &prefix_edit, &prefix_input, &checkpoint) {
        Err(error) => assert_eq!(error, "checkpoint_prefix_mismatch"),
        Ok(_) => panic!("prefix edit must reject the checkpoint"),
    }
    let prefix_trivia = source.replace("let v0 = 0 + 1;", "let  v0 = 0 + 1;");
    let prefix_trivia_input = mapped_input(&frontend, &prefix_trivia);
    match resume_with(&frontend, &prefix_trivia, &prefix_trivia_input, &checkpoint) {
        Err(error) => assert_eq!(error, "checkpoint_prefix_mismatch"),
        Ok(_) => panic!("prefix trivia edit must reject the checkpoint"),
    }

    // Same source bytes but a different mapped terminal for a prefix token must
    // be rejected even though raw token metadata matches.
    let let_terminal = frontend.terminal_id("LET").expect("LET terminal");
    let ident_terminal = frontend.terminal_id("IDENT").expect("IDENT terminal");
    assert_ne!(let_terminal, ident_terminal);
    let mut tampered = input.clone();
    assert_eq!(tampered[0].terminal, Some(let_terminal));
    tampered[0].terminal = Some(ident_terminal);
    match resume_with(&frontend, &source, &tampered, &checkpoint) {
        Err(error) => assert_eq!(error, "checkpoint_prefix_mismatch"),
        Ok(_) => panic!("changed mapped terminal must reject the checkpoint"),
    }

    // Same source/tokens but altered raw prefix token metadata is rejected.
    let mut raw_tampered = input.clone();
    raw_tampered[1].token.flags = TokenFlags::NONE;
    match resume_with(&frontend, &source, &raw_tampered, &checkpoint) {
        Err(error) => assert_eq!(error, "checkpoint_prefix_mismatch"),
        Ok(_) => panic!("changed raw token must reject the checkpoint"),
    }

    // Recording new checkpoints after a resumed prefix is supported and
    // preserves fresh-parse parity.
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let combined = parse_bound_entry_checkpointed(
        frontend.table(),
        frontend.binding(),
        spec,
        &source,
        &input,
        &mut budget,
        Some(&checkpoint),
        &[terminal_count - 2, terminal_count - 1],
    )
    .expect("combined resume/record");
    assert!(combined.resumed);
    assert_eq!(combined.checkpoints.len(), 2);
    let fresh_combined = parse_fresh(&frontend, &source, &input, &[]);
    assert_eq!(
        CoreTree::new(combined.outcome.node.clone()).structural_dump(),
        CoreTree::new(fresh_combined.outcome.node).structural_dump()
    );
    CoreTree::new(combined.outcome.node)
        .validate_lossless(&source)
        .unwrap();
}

#[test]
fn checkpoint_prefix_evidence_is_translation_invariant_across_entry_shift() {
    let frontend = GeneratedJsSubsetFrontend::new();
    let program = statements(12);
    let edited_program = program.replace("let v11 = 11 + 1;", "let v11 = 40 + 2;");
    let source_one = format!("// short header\n{program}");
    let source_two = format!("// much longer replacement header\n{edited_program}");
    let program_one_start = source_one.find(&program).unwrap();
    let program_two_start = source_two.find(&edited_program).unwrap();
    assert_ne!(program_one_start, program_two_start);

    let full_input_one = mapped_input(&frontend, &source_one);
    let split_one = full_input_one
        .iter()
        .position(|item| item.token.span.start as usize >= program_one_start)
        .unwrap();
    let input_one = full_input_one[split_one..].to_vec();
    let terminal_count = input_one
        .iter()
        .filter(|item| item.terminal.is_some())
        .count();
    let checkpoint_at = terminal_count - 4;
    let recorded = parse_fresh(&frontend, &source_one, &input_one, &[checkpoint_at]);
    let checkpoint = recorded.checkpoints[0].clone();
    assert!(checkpoint.prefix_source_bytes() < program.len());
    assert_eq!(
        checkpoint.prefix_byte_end() as usize,
        program_one_start + checkpoint.prefix_length() as usize
    );

    let full_input_two = mapped_input(&frontend, &source_two);
    let split_two = full_input_two
        .iter()
        .position(|item| item.token.span.start as usize >= program_two_start)
        .unwrap();
    let input_two = full_input_two[split_two..].to_vec();
    let resumed = resume_with(&frontend, &source_two, &input_two, &checkpoint)
        .expect("translated entry prefix resumes");
    let fresh = parse_fresh(&frontend, &source_two, &input_two, &[]);
    assert_eq!(
        CoreTree::new(resumed.outcome.node.clone()).structural_dump(),
        CoreTree::new(fresh.outcome.node).structural_dump()
    );
    CoreTree::new(resumed.outcome.node)
        .validate_lossless(&edited_program)
        .unwrap();
    assert!(resumed.actions_executed < fresh.actions_executed);
}

#[test]
fn checkpoint_provenance_rejects_cross_frontend_resume() {
    let frontend = GeneratedJsSubsetFrontend::new();
    let source = statements(16);
    let input = mapped_input(&frontend, &source);
    let terminal_count = input.iter().filter(|item| item.terminal.is_some()).count();
    let recorded = parse_fresh(&frontend, &source, &input, &[terminal_count - 4]);
    let checkpoint = recorded.checkpoints[0].clone();

    let other = code_outline::engine::frontends::javascript::generated::GeneratedJsFrontend::new();
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let result = parse_bound_entry_checkpointed(
        other.table(),
        other.binding(),
        other.spec(),
        &source,
        &input,
        &mut budget,
        Some(&checkpoint),
        &[],
    );
    assert_eq!(result.err(), Some("checkpoint_provenance_mismatch"));
    assert_eq!(
        budget.steps(),
        0,
        "provenance failure must precede parser actions"
    );
}
