//! Deterministic language frontend registry and legacy compatibility mapping.

use crate::engine::frontend::Frontend;
use crate::engine::schema::{LanguageSpec, SpecValidation, validate_spec};
#[cfg(feature = "outline")]
use crate::language::Language;
use std::sync::OnceLock;

#[derive(Clone)]
struct RegistryEntry {
    id: std::borrow::Cow<'static, str>,
    frontend: &'static dyn Frontend,
}

static REGISTRY: OnceLock<Vec<RegistryEntry>> = OnceLock::new();

/// Owned, deterministic frontend registry for embedders and tests. Built-in
/// language ids remain registered by default; custom frontends must have a
/// unique non-empty id and a valid language specification.
#[derive(Clone, Default)]
pub struct FrontendRegistry {
    entries: Vec<RegistryEntry>,
}

impl FrontendRegistry {
    #[must_use]
    pub fn builtins() -> Self {
        let mut result = Self::default();
        for entry in registry() {
            result.entries.push(RegistryEntry {
                id: entry.id.clone(),
                frontend: entry.frontend,
            });
        }
        result
    }

    /// Register one frontend, rejecting duplicate/empty ids and invalid specs.
    pub fn register(&mut self, frontend: &'static dyn Frontend) -> Result<(), String> {
        let id = frontend.spec().id.clone();
        if id.is_empty() {
            return Err("frontend id must not be empty".to_owned());
        }
        if self.entries.iter().any(|entry| entry.id == id) {
            return Err(format!("duplicate frontend id: {id}"));
        }
        let validation = validate_spec(frontend.spec());
        if !validation.is_ok() {
            return Err(format!("invalid frontend spec {id}: {validation}"));
        }
        self.entries.push(RegistryEntry { id, frontend });
        self.entries.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(())
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&'static dyn Frontend> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.frontend)
    }

    #[must_use]
    pub fn ids(&self) -> Vec<&str> {
        self.entries.iter().map(|entry| entry.id.as_ref()).collect()
    }
}

/// Register frontends in deterministic sorted-by-id order.
fn build_registry() -> Vec<RegistryEntry> {
    let mut entries = vec![
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("javascript"),
            frontend: crate::engine::frontends::javascript::frontend(),
        },
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("python"),
            frontend: crate::engine::frontends::python::frontend(),
        },
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("typescript"),
            frontend: crate::engine::frontends::javascript::typescript_frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("javascript-generated"),
            frontend: crate::engine::frontends::javascript::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("go-generated"),
            frontend: crate::engine::frontends::go::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("python-generated"),
            frontend: crate::engine::frontends::python::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("rust-generated"),
            frontend: crate::engine::frontends::rust::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("vue"),
            frontend: crate::engine::frontends::vue::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("svelte"),
            frontend: crate::engine::frontends::svelte::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("c-generated"),
            frontend: crate::engine::frontends::c::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("cpp-generated"),
            frontend: crate::engine::frontends::cpp::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("java-generated"),
            frontend: crate::engine::frontends::java::generated::frontend(),
        },
        #[cfg(feature = "grammar-dev")]
        RegistryEntry {
            id: std::borrow::Cow::Borrowed("csharp-generated"),
            frontend: crate::engine::frontends::csharp::generated::frontend(),
        },
    ];
    entries.sort_by(|left, right| left.id.cmp(&right.id));
    entries
}

fn registry() -> &'static [RegistryEntry] {
    REGISTRY.get_or_init(build_registry)
}

#[must_use]
pub fn list_ids() -> Vec<&'static str> {
    registry().iter().map(|entry| entry.id.as_ref()).collect()
}

#[must_use]
pub fn find(id: &str) -> Option<&'static dyn Frontend> {
    registry()
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.frontend)
}

#[cfg(feature = "outline")]
pub fn frontend_for_language(language: Language) -> Option<&'static dyn Frontend> {
    match language {
        Language::JavaScript => find("javascript"),
        Language::TypeScript => find("typescript"),
        Language::Python => find("python"),
        #[cfg(feature = "grammar-dev")]
        Language::C => find("c-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Cpp => find("cpp-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::CSharp => find("csharp-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Go => find("go-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Java => find("java-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Rust => find("rust-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Vue => find("vue"),
        #[cfg(feature = "grammar-dev")]
        Language::Svelte => find("svelte"),
        #[cfg(not(feature = "grammar-dev"))]
        Language::C
        | Language::Cpp
        | Language::CSharp
        | Language::Go
        | Language::Java
        | Language::Rust
        | Language::Vue
        | Language::Svelte => None,
    }
}

/// Validate every registered language specification (deterministic report).
#[must_use]
pub fn validate_registry() -> Vec<(String, SpecValidation)> {
    registry()
        .iter()
        .map(|entry| {
            (
                entry.id.as_ref().to_owned(),
                validate_spec(entry.frontend.spec()),
            )
        })
        .collect()
}

#[must_use]
pub fn spec_for(id: &str) -> Option<&'static LanguageSpec> {
    find(id).map(Frontend::spec)
}

/// Legacy language coverage metadata: existing specialized outline parsers
/// remain supported through `parse_outline`; new engine full-syntax support is
/// advertised explicitly per frontend.
#[cfg(feature = "outline")]
#[must_use]
pub fn legacy_language_support() -> Vec<(Language, bool)> {
    vec![
        (Language::C, false),
        (Language::Cpp, false),
        (Language::CSharp, false),
        (Language::Go, false),
        (Language::Java, false),
        (Language::JavaScript, true),
        (Language::Python, true),
        (Language::Rust, false),
        (Language::TypeScript, true),
        (Language::Vue, false),
        (Language::Svelte, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_sorted_unique_and_valid() {
        let ids = list_ids();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids, sorted);
        for (id, validation) in validate_registry() {
            assert!(validation.is_ok(), "{id}: {validation}");
        }
        assert!(find("javascript").is_some());
        assert!(find("typescript").is_some());
        assert!(find("python").is_some());
        assert!(find("missing").is_none());
        assert!(spec_for("javascript").is_some());
    }
    #[test]
    #[cfg(feature = "outline")]
    fn language_enum_maps_to_registered_frontends_for_qualified_portfolio() {
        use crate::language::Language;
        let languages = [
            Language::C,
            Language::Cpp,
            Language::CSharp,
            Language::Go,
            Language::Java,
            Language::JavaScript,
            Language::Python,
            Language::Rust,
            Language::TypeScript,
            Language::Vue,
            Language::Svelte,
        ];
        for language in languages {
            let frontend = frontend_for_language(language);
            if cfg!(feature = "grammar-dev") {
                assert!(
                    frontend.is_some(),
                    "{language:?} missing qualified frontend"
                );
                let spec = frontend.unwrap().spec();
                assert!(spec.capabilities.full_syntax);
            } else {
                let expected = matches!(
                    language,
                    Language::JavaScript | Language::Python | Language::TypeScript
                );
                assert_eq!(frontend.is_some(), expected, "{language:?}");
            }
        }
    }

    #[test]
    fn owned_registry_validates_unique_sorted_frontends() {
        let mut registry = FrontendRegistry::builtins();
        let expected = if cfg!(feature = "grammar-dev") {
            vec![
                "c-generated",
                "cpp-generated",
                "csharp-generated",
                "go-generated",
                "java-generated",
                "javascript",
                "javascript-generated",
                "python",
                "python-generated",
                "rust-generated",
                "svelte",
                "typescript",
                "vue",
            ]
        } else {
            vec!["javascript", "python", "typescript"]
        };
        assert_eq!(registry.ids(), expected);
        assert!(registry.find("javascript").is_some());
        assert!(registry.register(find("javascript").unwrap()).is_err());
        let mut empty = FrontendRegistry::default();
        assert!(empty.register(find("python").unwrap()).is_ok());
        assert!(empty.register(find("python").unwrap()).is_err());
    }
}
