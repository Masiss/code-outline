#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::standard_exactness_cases;
use code_outline::engine::grammar::research::runtime::compact::{
    CompactTables, parse_lr_compact, parse_lr_compact_with_reference_handoff_after,
};
use code_outline::engine::grammar::research::runtime::contract::{
    outcome_mismatch, reference_outcome,
};

#[test]
fn compact_matches_reference_exactly_for_standard_cases() {
    for case in &standard_exactness_cases() {
        let reference = reference_outcome(case);
        let compact = CompactTables::build(&case.table);
        assert!(
            compact.structure_valid() && compact.supported(),
            "{}: compact table must support standard case",
            case.name
        );
        assert!(compact.cell_bytes() > 0);
        let actual = parse_lr_compact(
            &case.table,
            &compact,
            &case.tokens,
            case.eof_pos,
            case.limits,
        );
        if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
            panic!("{}: {mismatch}", case.name);
        }
    }
}

#[test]
fn compact_matches_reference_under_mid_parse_handoff() {
    for case in &standard_exactness_cases() {
        let reference = reference_outcome(case);
        let compact = CompactTables::build(&case.table);
        let mut thresholds = vec![0u64, 1, 2, 7, 17];
        if reference.steps > 3 {
            thresholds.push(reference.steps / 2);
            thresholds.push(reference.steps - 1);
        }
        for threshold in thresholds {
            let actual = parse_lr_compact_with_reference_handoff_after(
                &case.table,
                &compact,
                &case.tokens,
                case.eof_pos,
                case.limits,
                threshold,
            );
            if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
                panic!("{} at handoff {threshold}: {mismatch}", case.name);
            }
        }
    }
}

#[test]
fn compact_falls_back_exactly_when_table_is_unsupported() {
    let cases = standard_exactness_cases();
    let base = cases
        .iter()
        .find(|case| case.name == "js_subset_valid_u1")
        .expect("js case");
    let mut unsupported = base.clone();
    // Unsupported RHS width (>31) must reject the compact layout and fall back.
    unsupported.table.production_rhs_len[0] = 32;
    let compact = CompactTables::build(&unsupported.table);
    assert!(compact.structure_valid());
    assert!(!compact.supported());
    let actual = parse_lr_compact(
        &unsupported.table,
        &compact,
        &unsupported.tokens,
        unsupported.eof_pos,
        unsupported.limits,
    );
    assert_eq!(reference_outcome(&unsupported), actual);

    let mut malformed = base.clone();
    malformed.table.action_codes[0] = 999_999;
    let compact = CompactTables::build(&malformed.table);
    assert!(!compact.structure_valid());
    assert!(!compact.supported());
    let actual = parse_lr_compact(
        &malformed.table,
        &compact,
        &malformed.tokens,
        malformed.eof_pos,
        malformed.limits,
    );
    assert_eq!(reference_outcome(&malformed), actual);
}
