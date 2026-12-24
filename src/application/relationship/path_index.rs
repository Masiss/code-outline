//! Shared workspace path candidate lookup for import resolution.
//!
//! Bounded and compact workspace indexes both avoid scanning every workspace
//! path per import: they index each file by extensionless basename and parent
//! directory segment, query a small candidate set, and still verify candidates
//! with the authoritative `import_resolves_to` rules.

use crate::language::Language;

use super::resolve::{
    KNOWN_EXTENSIONS, normalized, parent_dir, resolved_relative, strip_known_extension,
};

pub(crate) fn languages_compatible(left: Language, right: Language) -> bool {
    if left == right {
        return true;
    }
    let left_js = matches!(
        left,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    let right_js = matches!(
        right,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    left_js && right_js
        || matches!(
            (left, right),
            (Language::C, Language::Cpp) | (Language::Cpp, Language::C)
        )
}

/// Keys under which a workspace path is indexed for import candidate lookup.
/// The extensionless basename covers file targets; the parent directory name
/// covers package/directory targets such as Python `__init__` and Go packages.
pub(crate) fn path_index_keys(path: &str) -> Vec<String> {
    let norm = normalized(path);
    let stem = strip_known_extension(&norm);
    let basename = stem.rsplit('/').next().unwrap_or(&stem);
    let parent = parent_dir(&norm);
    let parent_name = parent.rsplit('/').next().unwrap_or("");
    let mut keys = Vec::with_capacity(2);
    if !basename.is_empty() {
        keys.push(basename.to_owned());
    }
    if !parent_name.is_empty() && parent_name != basename {
        keys.push(parent_name.to_owned());
    }
    keys
}

fn last_segment(value: &str) -> Option<&str> {
    value
        .split(['/', '\\'])
        .rev()
        .find(|part| !part.is_empty() && *part != "." && *part != "..")
}

fn strip_extension_key(value: &str) -> String {
    let trimmed = value.trim_end_matches('/');
    let last = last_segment(trimmed).unwrap_or(trimmed);
    strip_known_extension(last)
}

/// Query keys for candidate paths that could match `specifier`.
pub(crate) fn specifier_lookup_keys(
    consumer_path: &str,
    specifier: &str,
    language: Language,
) -> Vec<String> {
    let mut keys = Vec::new();
    let mut push = |key: &str| {
        let key = strip_extension_key(key);
        if !key.is_empty() && !keys.iter().any(|existing| existing == &key) {
            keys.push(key);
        }
    };
    match language {
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            let cleaned = specifier
                .split('?')
                .next()
                .unwrap_or(specifier)
                .trim_end_matches('/');
            if cleaned.starts_with('.') {
                let resolved = resolved_relative(consumer_path, cleaned);
                push(&resolved);
            } else if cleaned.starts_with('/') {
                let resolved = normalized(cleaned.trim_start_matches('/'));
                push(&resolved);
            } else {
                push(cleaned);
            }
        }
        Language::Python => {
            let dots = specifier.chars().take_while(|ch| *ch == '.').count();
            let remainder = specifier[dots..].trim();
            if dots > 0 {
                let mut base = super::resolve::normalize_segments(&parent_dir(consumer_path));
                for _ in 1..dots {
                    base.pop();
                }
                if !remainder.is_empty() {
                    base.extend(remainder.split('.').map(str::to_owned));
                }
                if let Some(last) = base.last() {
                    push(last);
                }
            } else if !remainder.is_empty() {
                let module_path = remainder.replace('.', "/");
                if let Some(last) = module_path.rsplit('/').next() {
                    push(last);
                }
            }
        }
        Language::Rust => {
            let segments: Vec<&str> = specifier
                .split("::")
                .map(str::trim)
                .filter(|segment| !segment.is_empty() && !matches!(*segment, "pub" | "use"))
                .collect();
            for segment in &segments {
                push(segment);
            }
            if segments
                .first()
                .is_some_and(|segment| matches!(*segment, "crate" | "self" | "super"))
            {
                for root in ["lib", "main", "mod"] {
                    push(root);
                }
            }
        }
        Language::Go => {
            let cleaned = specifier.trim().trim_end_matches('/');
            if let Some(last) = cleaned.rsplit('/').next() {
                push(last);
            }
        }
        Language::Java | Language::CSharp => {
            let segments: Vec<&str> = specifier
                .split('.')
                .map(str::trim)
                .filter(|part| !part.is_empty() && *part != "*")
                .collect();
            if let Some(last) = segments.last() {
                push(last);
            }
        }
        Language::C | Language::Cpp => {
            let cleaned = specifier
                .trim()
                .trim_matches(|ch| ch == '"' || ch == '<' || ch == '>')
                .trim_start_matches("./");
            if let Some(last) = last_segment(cleaned) {
                push(last);
            }
        }
    }
    keys
}

const RELATIVE_EXTENSIONS: &[&str] = KNOWN_EXTENSIONS;

/// Exact candidate paths for relative JS/Python imports where resolution
/// requires path equality to the consumer-relative target rather than a
/// workspace suffix match. Returns `None` when fallback key lookup is needed.
pub(crate) fn exact_relative_candidates(
    consumer_path: &str,
    specifier: &str,
    language: Language,
) -> Option<Vec<String>> {
    match language {
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            let cleaned = specifier
                .split('?')
                .next()
                .unwrap_or(specifier)
                .trim_end_matches('/');
            if !(cleaned.starts_with('.') || cleaned.starts_with('/')) {
                return None;
            }
            let resolved = if cleaned.starts_with('/') {
                normalized(cleaned.trim_start_matches('/'))
            } else {
                resolved_relative(consumer_path, cleaned)
            };
            let stem = strip_known_extension(&resolved);
            let mut paths = Vec::new();
            let mut push = |path: String| {
                if !paths.contains(&path) {
                    paths.push(path);
                }
            };
            push(resolved.clone());
            push(stem.clone());
            for ext in RELATIVE_EXTENSIONS {
                push(format!("{stem}{ext}"));
                push(format!("{stem}/index{ext}"));
            }
            push(format!("{stem}/index"));
            Some(paths)
        }
        Language::Python if specifier.starts_with('.') => {
            let dots = specifier.chars().take_while(|ch| *ch == '.').count();
            let remainder = specifier[dots..].trim();
            let mut base = super::resolve::normalize_segments(&parent_dir(consumer_path));
            for _ in 1..dots {
                base.pop();
            }
            if !remainder.is_empty() {
                base.extend(remainder.split('.').map(str::to_owned));
            }
            if base.is_empty() {
                return Some(Vec::new());
            }
            let module_path = base.join("/");
            Some(vec![
                module_path.clone(),
                module_path.clone() + ".py",
                format!("{module_path}/__init__.py"),
            ])
        }
        _ => None,
    }
}

/// Whether candidates for this import must be resolved by exact path rather
/// than workspace key lookup.
pub(crate) fn has_exact_relative_resolution(specifier: &str, language: Language) -> bool {
    match language {
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            specifier.starts_with('.') || specifier.starts_with('/')
        }
        Language::Python => specifier.starts_with('.'),
        _ => false,
    }
}
