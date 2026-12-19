#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::standard_exactness_cases;
use code_outline::engine::grammar::research::runtime::contract::{
    outcome_mismatch, reference_outcome,
};
use code_outline::engine::grammar::research::runtime::{
    KernelConfig, KernelTables, parse_lr, parse_lr_kernel,
    parse_lr_kernel_with_reference_handoff_after,
};

const CONFIGS: [(&str, KernelConfig); 8] = [
    (
        "B_predecode",
        KernelConfig {
            predecode: true,
            constant_goto: false,
            cached_top: false,
        },
    ),
    (
        "C_constant_goto",
        KernelConfig {
            predecode: false,
            constant_goto: true,
            cached_top: false,
        },
    ),
    (
        "D_cached_top",
        KernelConfig {
            predecode: false,
            constant_goto: false,
            cached_top: true,
        },
    ),
    (
        "E_predecode_constant_goto",
        KernelConfig {
            predecode: true,
            constant_goto: true,
            cached_top: false,
        },
    ),
    (
        "F_predecode_cached_top",
        KernelConfig {
            predecode: true,
            constant_goto: false,
            cached_top: true,
        },
    ),
    (
        "G_constant_goto_cached_top",
        KernelConfig {
            predecode: false,
            constant_goto: true,
            cached_top: true,
        },
    ),
    (
        "H_all",
        KernelConfig {
            predecode: true,
            constant_goto: true,
            cached_top: true,
        },
    ),
    (
        "A_kernel_baseline",
        KernelConfig {
            predecode: false,
            constant_goto: false,
            cached_top: false,
        },
    ),
];

#[test]
fn kernel_v0_matches_reference_exactly_for_all_toggle_combinations() {
    for case in &standard_exactness_cases() {
        let reference = reference_outcome(case);
        let kernel = KernelTables::build(&case.table);
        assert!(
            kernel.structure_valid(),
            "{}: valid grammar table must be supported",
            case.name
        );
        for (name, config) in CONFIGS {
            let actual = parse_lr_kernel(
                &case.table,
                &kernel,
                &case.tokens,
                case.eof_pos,
                case.limits,
                config,
            );
            if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
                panic!("{} in {}: {mismatch}", case.name, name);
            }
        }
    }
}

#[test]
fn kernel_v0_reports_predecode_and_constant_goto_capabilities() {
    let cases = standard_exactness_cases();
    let js_case = cases
        .iter()
        .find(|case| case.name == "js_subset_valid_u1")
        .expect("js case");
    let python_case = cases
        .iter()
        .find(|case| case.name == "python_subset_valid_u1")
        .expect("python case");
    for case in [js_case, python_case] {
        let kernel = KernelTables::build(&case.table);
        assert!(kernel.structure_valid());
        assert!(kernel.predecode_supported());
        assert!(kernel.predecoded_bytes() > 0);
        assert!(kernel.constant_goto_entries() > 0);
    }
}

#[test]
fn kernel_v0_falls_back_exactly_for_unsupported_or_malformed_tables() {
    let cases = standard_exactness_cases();
    let case = cases
        .iter()
        .find(|case| case.name == "js_subset_valid_u1")
        .expect("js case");
    let configs = CONFIGS;

    // RHS length overflow: predecode disabled, canonical path remains exact.
    let mut overflow_table = case.table.clone();
    overflow_table.production_rhs_len[0] = u32::MAX;
    let overflow_kernel = KernelTables::build(&overflow_table);
    assert!(overflow_kernel.structure_valid());
    assert!(!overflow_kernel.predecode_supported());
    let reference = parse_lr(&overflow_table, &case.tokens, case.eof_pos, case.limits);
    for (variant, config) in configs {
        let actual = parse_lr_kernel(
            &overflow_table,
            &overflow_kernel,
            &case.tokens,
            case.eof_pos,
            case.limits,
            config,
        );
        assert_eq!(actual, reference, "rhs overflow mismatch {variant}");
    }

    // Invalid shift target: structure invalid -> reference handoff at state 0.
    let mut malformed_table = case.table.clone();
    if let Some(first) = case.tokens.first() {
        let cell = first.terminal as usize;
        malformed_table.action_codes[cell] = (malformed_table.state_count + 7) as i32;
    }
    let malformed_kernel = KernelTables::build(&malformed_table);
    assert!(!malformed_kernel.structure_valid());
    let reference = parse_lr(&malformed_table, &case.tokens, case.eof_pos, case.limits);
    for (variant, config) in configs {
        let actual = parse_lr_kernel(
            &malformed_table,
            &malformed_kernel,
            &case.tokens,
            case.eof_pos,
            case.limits,
            config,
        );
        assert_eq!(actual, reference, "invalid shift mismatch {variant}");
    }
}

#[test]
fn optimized_kernel_handoff_resumes_at_logical_state_without_replaying_prefix() {
    for case in &standard_exactness_cases() {
        let reference = reference_outcome(case);
        let kernel = KernelTables::build(&case.table);
        for (name, config) in CONFIGS {
            for handoff_after in [0, 1, 2, 7, 17] {
                let actual = parse_lr_kernel_with_reference_handoff_after(
                    &case.table,
                    &kernel,
                    &case.tokens,
                    case.eof_pos,
                    case.limits,
                    config,
                    handoff_after,
                );
                assert_eq!(
                    actual, reference,
                    "{} with {name} after {handoff_after} actions",
                    case.name
                );
            }
        }
    }
}

#[test]
fn unary_reduction_closure_matches_reference_across_outcomes_and_limits() {
    let cases = standard_exactness_cases();
    for case in &cases {
        let reference = reference_outcome(case);
        let kernel = KernelTables::build_with_unary_reduction_closures(&case.table);
        assert!(kernel.structure_valid(), "{}: table structure", case.name);
        assert!(
            kernel.predecode_supported(),
            "{}: closure predecode",
            case.name
        );
        for (name, config) in CONFIGS {
            let actual = parse_lr_kernel(
                &case.table,
                &kernel,
                &case.tokens,
                case.eof_pos,
                case.limits,
                config,
            );
            if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
                panic!("{} with closure {name}: {mismatch}", case.name);
            }
        }
    }
    let js_case = cases
        .iter()
        .find(|case| case.name == "js_subset_valid_u1")
        .expect("JS case");
    let closure = KernelTables::build_with_unary_reduction_closures(&js_case.table);
    assert!(closure.reduction_chain_count() > 0);
    assert!(closure.reduction_chain_step_count() >= 2 * closure.reduction_chain_count());
    assert!(closure.reduction_chain_bytes() > 0);
    let reference = reference_outcome(js_case);
    for handoff_after in [0, 1, 2, 7, 17] {
        let actual = parse_lr_kernel_with_reference_handoff_after(
            &js_case.table,
            &closure,
            &js_case.tokens,
            js_case.eof_pos,
            js_case.limits,
            CONFIGS[6].1,
            handoff_after,
        );
        assert_eq!(actual, reference, "closure handoff after {handoff_after}");
    }
}
