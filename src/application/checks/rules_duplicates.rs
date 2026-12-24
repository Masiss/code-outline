use std::collections::BTreeMap;

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::{CheckEvidence, CheckFinding, CheckKind, CheckState};

pub(super) fn check_duplicate_rules(state: &mut CheckState<'_>) {
    let language = state.language;
    let snapshot = state.snapshot;
    // Language-appropriate duplicate declarations in the same scope.
    let duplicate_language = matches!(
        language,
        Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Vue
            | Language::Svelte
    );
    if duplicate_language {
        let mut seen_declarations: BTreeMap<(u8, &str, Option<u32>), ByteRange> = BTreeMap::new();
        for declaration in &snapshot.declarations {
            let eligible = match language {
                Language::Rust => {
                    declaration.parent.is_none()
                        && matches!(
                            declaration.kind,
                            AppSymbolKind::Function | AppSymbolKind::Value | AppSymbolKind::Alias
                        )
                }
                Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
                    declaration.parent.is_none()
                        && matches!(
                            declaration.kind,
                            AppSymbolKind::Value | AppSymbolKind::Class
                        )
                }
                _ => false,
            };
            if !eligible {
                continue;
            }
            let key = (
                declaration.kind as u8,
                declaration.name.as_str(),
                declaration.parent,
            );
            if let Some(previous) = seen_declarations.get(&key) {
                state.push(CheckFinding {
                    kind: CheckKind::DuplicateDeclaration,
                    name: declaration.name.clone(),
                    range: declaration.name_range,
                    related_path: None,
                    related_range: Some(*previous),
                    suggestion: None,
                    fix: None,
                    evidence: CheckEvidence::DeclarationFact,
                    uncertain: false,
                });
            } else {
                seen_declarations.insert(key, declaration.name_range);
            }
        }
    }
}
