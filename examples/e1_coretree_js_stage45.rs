//! Stage 4–5 selected-target experiments over production JavaScript CoreTrees.
//! `glr` models branch-local value ownership; `incremental` exercises the real
//! IncrementalSession reuse/splice protocol and snapshot lifetime.

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/alloc.rs"]
mod alloc;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::budget::{ParseLimits, WorkCounters};
    use code_outline::engine::frontend::ParsePlan;
    use code_outline::engine::frontend::parse;
    use code_outline::engine::frontends::javascript as js;
    use code_outline::engine::registry::find;
    use code_outline::engine::schema::TokenFlags;
    use code_outline::engine::session::{DocumentSnapshot, IncrementalSession};
    use code_outline::engine::source::Edit;
    use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode, GreenToken};
    use std::collections::VecDeque;
    use std::sync::{Arc, Weak};
    use std::time::Instant;

    const ITEMS: usize = 32;
    const HISTORY_LIMIT: usize = 2;

    #[derive(Clone)]
    struct Branch {
        complete_values: Vec<Arc<GreenNode>>,
        pending: Arc<Vec<GreenChild>>,
        counters: WorkCounters,
    }

    struct HeldSnapshot {
        snapshot: DocumentSnapshot,
        root: Weak<GreenNode>,
        source: Weak<str>,
    }

    fn source_with_items() -> String {
        (0..ITEMS)
            .map(|index| format!("function f{index}(x) {{ return x + {index}; }}\n"))
            .collect()
    }

    fn top_items(tree: &CoreTree) -> Vec<Arc<GreenNode>> {
        tree.root
            .children
            .iter()
            .filter_map(|child| match child {
                GreenChild::Node { node, .. } if node.is_clean_top_item() => Some(Arc::clone(node)),
                _ => None,
            })
            .collect()
    }

    fn item_kinds() -> Vec<u16> {
        vec![js::TOK_WHITESPACE; 4]
    }

    fn run_glr_style(frontend: &'static dyn code_outline::engine::frontend::Frontend) {
        let source = source_with_items();
        let session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .expect("production JS parse");
        let tree = session.tree();
        tree.validate_schema(frontend.spec()).expect("schema valid");
        tree.validate_lossless(session.source().as_ref())
            .expect("lossless");
        let complete_values = top_items(&tree);
        assert_eq!(complete_values.len(), ITEMS, "expected top-level JS items");
        let pending = item_kinds()
            .into_iter()
            .map(|kind| GreenChild::Token(GreenToken::new(kind, 1, TokenFlags::TRIVIA)))
            .collect();
        let base = Branch {
            complete_values,
            pending: Arc::new(pending),
            counters: session.work().clone(),
        };
        let base_work = base.counters.clone();
        let base_pending_ptr = Arc::as_ptr(&base.pending);
        let base_pending_len = base.pending.len();
        let base_counts: Vec<_> = base.complete_values.iter().map(Arc::strong_count).collect();
        let alloc_before_eager_pending = alloc::snapshot();
        let eager_pending = base.pending.as_ref().clone();
        let alloc_after_eager_pending = alloc::snapshot();
        assert_eq!(eager_pending.len(), base_pending_len);
        drop(eager_pending);

        let alloc_before = alloc::snapshot();
        let start = Instant::now();
        let mut discarded = base.clone();
        let fork_elapsed_ns = start.elapsed().as_nanos();
        let alloc_after_fork = alloc::snapshot();
        assert!(Arc::ptr_eq(
            &base.complete_values[0],
            &discarded.complete_values[0]
        ));
        assert!(Arc::ptr_eq(&base.pending, &discarded.pending));
        for (node, count) in base.complete_values.iter().zip(&base_counts) {
            assert_eq!(Arc::strong_count(node), count + 1);
        }

        let alloc_before_cow = alloc::snapshot();
        let cow_start = Instant::now();
        let _ = Arc::make_mut(&mut discarded.pending);
        let cow_elapsed_ns = cow_start.elapsed().as_nanos();
        let alloc_after_cow = alloc::snapshot();
        assert!(!Arc::ptr_eq(&base.pending, &discarded.pending));
        assert_eq!(Arc::as_ptr(&base.pending), base_pending_ptr);
        assert_eq!(base.pending.len(), base_pending_len);
        Arc::make_mut(&mut discarded.pending).push(GreenChild::Token(GreenToken::new(
            js::TOK_WHITESPACE,
            1,
            TokenFlags::TRIVIA,
        )));
        discarded.counters.speculative_steps += 1;
        assert_eq!(base.counters, base_work, "branch counters are isolated");

        // Compare with copying each completed GreenNode value and its direct
        // Box<[GreenChild]>; descendant node Arcs remain shared in this baseline.
        let alloc_before_value_copy = alloc::snapshot();
        let copied_values: Vec<GreenNode> = base
            .complete_values
            .iter()
            .map(|node| (**node).clone())
            .collect();
        let alloc_after_value_copy = alloc::snapshot();
        assert_eq!(copied_values.len(), ITEMS);
        drop(copied_values);

        let alloc_before_discard = alloc::snapshot();
        let discard_start = Instant::now();
        drop(discarded);
        let discard_elapsed_ns = discard_start.elapsed().as_nanos();
        let alloc_after_discard = alloc::snapshot();
        assert_eq!(base.counters, base_work);
        assert_eq!(base.pending.len(), base_pending_len);
        for (node, count) in base.complete_values.iter().zip(base_counts) {
            assert_eq!(Arc::strong_count(node), count);
        }
        assert_eq!(
            alloc_after_discard.live_bytes, alloc_before.live_bytes,
            "fork/COW scratch should be fully released"
        );
        println!(
            "stage4_glr_style items={} stack_clone_allocs={} stack_clone_bytes={} fork_ns={} eager_pending_clone_allocs={} eager_pending_clone_bytes={} pending_cow_allocs={} pending_cow_bytes={} cow_ns={} value_copy_allocs={} value_copy_bytes={} discard_frees={} discard_live_delta={} discard_ns={} shared_completed_values={} arc_ptr_identity=true base_counters_unchanged=true pending_isolated=true",
            base.complete_values.len(),
            alloc_after_fork.alloc_calls - alloc_before.alloc_calls,
            alloc_after_fork.total_allocated_bytes - alloc_before.total_allocated_bytes,
            fork_elapsed_ns,
            alloc_after_eager_pending.alloc_calls - alloc_before_eager_pending.alloc_calls,
            alloc_after_eager_pending.total_allocated_bytes
                - alloc_before_eager_pending.total_allocated_bytes,
            alloc_after_cow.alloc_calls - alloc_before_cow.alloc_calls,
            alloc_after_cow.total_allocated_bytes - alloc_before_cow.total_allocated_bytes,
            cow_elapsed_ns,
            alloc_after_value_copy.alloc_calls - alloc_before_value_copy.alloc_calls,
            alloc_after_value_copy.total_allocated_bytes
                - alloc_before_value_copy.total_allocated_bytes,
            alloc_after_discard.free_calls - alloc_before_discard.free_calls,
            alloc_after_discard.live_bytes as i64 - alloc_before_discard.live_bytes as i64,
            discard_elapsed_ns,
            base.complete_values.len(),
        );
        println!(
            "stage4_scope=GLR-style ownership scaffold only; no ambiguous JS grammar/executor; direct child-slice clone comparator is not a recursive subtree deep clone"
        );
    }

    fn run_incremental(frontend: &'static dyn code_outline::engine::frontend::Frontend) {
        let source = source_with_items();
        let live_before_session = alloc::snapshot().live_bytes;
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.clone(),
            ParseLimits::default(),
        )
        .expect("open production JS session");
        let initial = session.snapshot();
        assert_eq!(top_items(&initial.tree).len(), ITEMS);
        let initial_tree_bytes = initial.tree.retained_bytes();
        drop(initial);

        let mut history: VecDeque<HeldSnapshot> = VecDeque::new();
        let mut edits = 0u64;
        let mut total_reused_nodes = 0u64;
        let mut total_reused_bytes = 0u64;
        let mut total_reused_tokens = 0u64;
        let mut total_bytes_lexed = 0u64;
        let mut total_bytes_reparsed = 0u64;
        let mut edit_ns_samples = Vec::new();
        let mut fresh_ns_samples = Vec::new();
        let mut pointer_shared_items = 0usize;
        let mut roots_reclaimed = 0usize;

        for target in 12..20 {
            let before = session.snapshot();
            let old_root = Arc::downgrade(&before.tree.root);
            let old_source = Arc::downgrade(&before.source);
            let old_items = top_items(&before.tree);
            let marker = format!("return x + {target};");
            let start = before.source().find(&marker).expect("target statement") as u32
                + "return x + ".len() as u32;
            let replacement = format!("{}0", target);
            let edit_start = Instant::now();
            let result = session
                .apply_edit(Edit::new(
                    start,
                    start + target.to_string().len() as u32,
                    replacement,
                ))
                .expect("incremental JS edit");
            edit_ns_samples.push(edit_start.elapsed().as_nanos());
            assert_eq!(
                result.status,
                code_outline::engine::diagnostics::ParseStatus::Complete
            );
            assert_eq!(result.work.incremental_fallbacks, 0);
            assert!(session.last_fallback_reason().is_none());

            let new_source = session.source().as_ref().to_owned();
            result
                .tree
                .validate_schema(frontend.spec())
                .expect("edited schema");
            result
                .tree
                .validate_lossless(&new_source)
                .expect("edited lossless");
            let fresh_start = Instant::now();
            let fresh = parse(
                frontend,
                &new_source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .expect("fresh JS parse");
            fresh_ns_samples.push(fresh_start.elapsed().as_nanos());
            assert_eq!(
                result.tree.structural_dump(),
                fresh.tree.structural_dump(),
                "incremental/full parse mismatch at edit {edits}"
            );

            let new_items = top_items(&result.tree);
            assert_eq!(new_items.len(), ITEMS);
            assert_eq!(old_items.len(), ITEMS);
            let mut shared_this_edit = 0;
            for index in 0..ITEMS {
                if index != target {
                    assert!(
                        Arc::ptr_eq(&old_items[index], &new_items[index]),
                        "clean top item {index} was not structurally shared after editing {target}"
                    );
                    shared_this_edit += 1;
                } else {
                    assert!(
                        !Arc::ptr_eq(&old_items[index], &new_items[index]),
                        "edited top item should be rebuilt"
                    );
                }
            }
            assert!(
                result.work.reused_nodes > 0,
                "reuse work: {:?}",
                result.work
            );
            assert!(
                result.work.reused_bytes > 0,
                "reuse work: {:?}",
                result.work
            );
            assert!(
                result.work.reused_tokens > 0,
                "reuse work: {:?}",
                result.work
            );
            edits += 1;
            total_reused_nodes += result.work.reused_nodes;
            total_reused_bytes += result.work.reused_bytes;
            total_reused_tokens += result.work.reused_tokens;
            total_bytes_lexed += result.work.bytes_lexed;
            total_bytes_reparsed += result.work.bytes_reparsed;
            pointer_shared_items += shared_this_edit;
            drop(old_items);
            drop(new_items);
            drop(fresh);
            drop(result);

            history.push_back(HeldSnapshot {
                snapshot: before,
                root: old_root,
                source: old_source,
            });
            if history.len() > HISTORY_LIMIT {
                let held = history.pop_front().expect("oldest snapshot");
                assert_eq!(held.snapshot.tree.root.kind, frontend.spec().root_kind);
                drop(held.snapshot);
                assert!(held.root.upgrade().is_none(), "old root snapshot leaked");
                assert!(
                    held.source.upgrade().is_none(),
                    "old source snapshot leaked"
                );
                roots_reclaimed += 1;
            }
        }

        let retained_history = alloc::snapshot().live_bytes;
        while let Some(held) = history.pop_front() {
            drop(held.snapshot);
            assert!(held.root.upgrade().is_none(), "root survives snapshot drop");
            assert!(
                held.source.upgrade().is_none(),
                "source survives snapshot drop"
            );
            roots_reclaimed += 1;
        }
        let after_history_release = alloc::snapshot().live_bytes;

        edit_ns_samples.sort_unstable();
        fresh_ns_samples.sort_unstable();
        let median_edit_ns = edit_ns_samples[edit_ns_samples.len() / 2];
        let median_fresh_ns = fresh_ns_samples[fresh_ns_samples.len() / 2];
        let current = session.snapshot();
        let current_root = Arc::downgrade(&current.tree.root);
        let current_source = Arc::downgrade(&current.source);
        drop(current);
        let final_source = session.source().as_ref().to_owned();
        let fresh_final = parse(
            frontend,
            &final_source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("final full parse");
        assert_eq!(
            session.tree().structural_dump(),
            fresh_final.tree.structural_dump()
        );
        drop(fresh_final);
        let live_before_session_drop = alloc::snapshot().live_bytes;
        drop(session);
        assert!(current_root.upgrade().is_none());
        assert!(current_source.upgrade().is_none());
        let live_after_session_drop = alloc::snapshot().live_bytes;
        println!(
            "stage5_incremental edits={edits} items_per_snapshot={ITEMS} history_limit={HISTORY_LIMIT} shared_clean_items={} reused_nodes={} reused_bytes={} reused_tokens={} bytes_lexed={} bytes_reparsed={} median_apply_edit_ns={median_edit_ns} median_fresh_parse_ns={median_fresh_ns} roots_and_sources_reclaimed={} initial_tree_retained_bytes={} live_before_session={} live_with_history={} live_after_history_release={} live_before_session_drop={} live_after_session_drop={} session_drop_live_delta={} full_parse_parity=pass schema=pass lossless=pass fallback_count=0",
            pointer_shared_items,
            total_reused_nodes,
            total_reused_bytes,
            total_reused_tokens,
            total_bytes_lexed,
            total_bytes_reparsed,
            roots_reclaimed,
            initial_tree_bytes,
            live_before_session,
            retained_history,
            after_history_release,
            live_before_session_drop,
            live_after_session_drop,
            live_before_session_drop as i64 - live_after_session_drop as i64,
        );
    }

    let mode = std::env::args().nth(1).unwrap_or_default();
    let frontend = find("javascript").expect("registered JavaScript frontend");
    match mode.as_str() {
        "glr" => run_glr_style(frontend),
        "incremental" => run_incremental(frontend),
        _ => {
            eprintln!("usage: e1_coretree_js_stage45 <glr|incremental>");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_coretree_js_stage45 requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
