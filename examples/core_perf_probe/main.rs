//! Phase 12 performance/memory qualification probe (run via
//! `tools/run_phase12_qualification.py`). It uses only public core APIs.

mod alloc;
mod corpus;
mod incremental;
mod parse;
mod system;

use std::process::ExitCode;

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = raw.first().map(String::as_str) else {
        eprintln!(
            "usage: core_perf_probe <parse-workload|profile-phases|profile-alloc|memory-churn|incremental-trace> [--key value ...]"
        );
        return ExitCode::from(2);
    };
    let rest = &raw[1..];
    let outcome = match command {
        "parse-workload" => parse::run_parse_workload(rest),
        "profile-phases" => parse::run_profile_phases(rest),
        "profile-alloc" => parse::run_profile_alloc(rest),
        "memory-churn" => parse::run_memory_churn(rest),
        "incremental-trace" => incremental::run_trace(rest),
        other => Err(format!("unknown command '{other}'")),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("core_perf_probe error: {error}");
            ExitCode::FAILURE
        }
    }
}
