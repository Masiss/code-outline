//! Bounded statement-level control-flow facts over lexical tokens.
//!
//! The analysis is deliberately conservative: it reports definite fallthrough
//! and definite unreachable statements, while unknown constructs (switch/match,
//! try/catch, loops with break) stay neither terminating nor falling through.

use crate::application::relationship::types::{
    FunctionFlowFact, RelationshipDeclaration, UnreachableFact,
};
use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::token::TokenSlice;

mod brace;
mod python;
mod skip;

const MAX_UNREACHABLE_FACTS: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Flow {
    Terminates,
    FallsThrough,
    Unknown,
}

pub(super) struct ControlAnalysis {
    pub flow: Vec<FunctionFlowFact>,
    pub unreachable: Vec<UnreachableFact>,
    pub truncated: bool,
}

pub(super) fn collect_control_flow(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declarations: &[RelationshipDeclaration],
) -> ControlAnalysis {
    let mut analysis = ControlAnalysis {
        flow: Vec::new(),
        unreachable: Vec::new(),
        truncated: false,
    };
    for (index, declaration) in declarations.iter().enumerate() {
        if declaration.kind != AppSymbolKind::Function {
            continue;
        }
        let declaration_id = Some(u32::try_from(index).unwrap_or(u32::MAX));
        let falls_through = if language == Language::Python {
            python::python_function_flow(
                source,
                declaration_id,
                declaration,
                &mut analysis.unreachable,
                &mut analysis.truncated,
            )
        } else {
            brace::brace_function_flow(
                source,
                language,
                tokens,
                declaration,
                declaration_id,
                &mut analysis.unreachable,
                &mut analysis.truncated,
            )
        };
        if let Some(falls_through) = falls_through {
            analysis.flow.push(FunctionFlowFact {
                declaration: u32::try_from(index).unwrap_or(u32::MAX),
                falls_through,
            });
        }
    }
    analysis
}

pub(super) fn combine(left: &Flow, right: &Flow) -> Flow {
    match (left, right) {
        (Flow::Terminates, Flow::Terminates) => Flow::Terminates,
        (Flow::FallsThrough, _) | (_, Flow::FallsThrough) => Flow::FallsThrough,
        _ => Flow::Unknown,
    }
}
