//! Predicate evaluation for the textual query engine.

use super::{MatchState, PredArg, Predicate, PredicateKind, QueryError};

pub(super) fn evaluate_predicates(
    predicates: &[Predicate],
    state: &mut MatchState<'_>,
) -> Result<bool, QueryError> {
    for predicate in predicates {
        state.tick()?;
        if !evaluate_predicate(predicate, state)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn evaluate_predicate(predicate: &Predicate, state: &MatchState<'_>) -> Result<bool, QueryError> {
    match predicate.kind {
        PredicateKind::Eq | PredicateKind::NotEq => {
            let values = predicate_values(&predicate.args, state);
            let equal = match values {
                Some(values) if !values.is_empty() => {
                    let first = &values[0];
                    values.iter().all(|value| value == first)
                }
                _ => return Ok(false),
            };
            Ok(if predicate.kind == PredicateKind::Eq {
                equal
            } else {
                !equal
            })
        }
        PredicateKind::StartsWith
        | PredicateKind::EndsWith
        | PredicateKind::Contains
        | PredicateKind::NotContains => {
            let PredArg::Capture(name) = &predicate.args[0] else {
                return Ok(false);
            };
            let Some(text) = predicate_text_arg(&predicate.args[1]) else {
                return Ok(false);
            };
            let values = state.capture_values(name);
            if values.is_empty() {
                return Ok(false);
            }
            let positive = match predicate.kind {
                PredicateKind::StartsWith => values.iter().all(|value| value.starts_with(text)),
                PredicateKind::EndsWith => values.iter().all(|value| value.ends_with(text)),
                PredicateKind::Contains => values.iter().all(|value| value.contains(text)),
                PredicateKind::NotContains => values.iter().all(|value| !value.contains(text)),
                _ => unreachable!(),
            };
            Ok(positive)
        }
        PredicateKind::AnyOf => {
            let PredArg::Capture(name) = &predicate.args[0] else {
                return Ok(false);
            };
            let values = state.capture_values(name);
            if values.is_empty() {
                return Ok(false);
            }
            let mut allowed = Vec::new();
            for arg in &predicate.args[1..] {
                let Some(text) = predicate_text_arg(arg) else {
                    return Ok(false);
                };
                allowed.push(text);
            }
            Ok(values.iter().all(|value| allowed.contains(value)))
        }
    }
}

fn predicate_text_arg(arg: &PredArg) -> Option<&str> {
    match arg {
        PredArg::Text(text) => Some(text.as_str()),
        PredArg::Capture(_) => None,
    }
}

fn predicate_values(args: &[PredArg], state: &MatchState<'_>) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for arg in args {
        match arg {
            PredArg::Capture(name) => {
                let values = state.capture_values(name);
                if values.is_empty() {
                    return None;
                }
                out.extend(values.into_iter().map(str::to_owned));
            }
            PredArg::Text(text) => out.push(text.clone()),
        }
    }
    Some(out)
}
