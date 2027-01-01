//! One-shot verification helper over the engine-owned source identity.

pub use crate::engine::source::SourceIdentity;

/// A borrowed source text with its identity computed exactly once at
/// construction. APIs accepting `VerifiedSource` can reuse the same identity
/// across workspace, relationship and provenance owners without rehashing.
#[derive(Clone, Copy, Debug)]
pub struct VerifiedSource<'a> {
    source: &'a str,
    identity: SourceIdentity,
}

impl<'a> VerifiedSource<'a> {
    #[must_use]
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            identity: SourceIdentity::from_source(source),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.source
    }

    #[must_use]
    pub const fn identity(self) -> SourceIdentity {
        self.identity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_identity_is_deterministic_and_length_aware() {
        let first = SourceIdentity::from_source("fn main() {}\n");
        let second = SourceIdentity::from_source("fn main() {}\n");
        assert_eq!(first, second);
        assert_eq!(first.byte_len(), 13);
        assert_eq!(
            first.as_u128(),
            SourceIdentity::from_source("fn main() {}\n").as_u128()
        );
        assert_ne!(first.fingerprint(), 0);
        assert_ne!(first.as_u128() >> 64, 0);
        let changed = SourceIdentity::from_source("fn main() { } \n");
        assert_ne!(first.byte_len(), changed.byte_len());
        assert_ne!(first, changed);
    }

    #[test]
    fn verified_source_preserves_borrow_and_identity() {
        let text = String::from("pub fn value() -> i32 { 1 }\n");
        let verified = VerifiedSource::new(&text);
        assert_eq!(verified.as_str(), text.as_str());
        assert_eq!(verified.identity(), SourceIdentity::from_source(&text));
        let copy = verified;
        assert_eq!(copy.identity(), verified.identity());
        assert!(std::ptr::eq(copy.as_str(), verified.as_str()));
    }
}
