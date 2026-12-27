//! Canonical source-content identity and one-shot verification helper.

/// Cheap deterministic source-content identity (byte length + 64-bit mixing
/// hash) used as source-integrity evidence for bound parsed artifacts, index
/// caches and helper provenance. Not a cryptographic proof of byte identity.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SourceIdentity {
    hash: u64,
    len: u32,
}

impl SourceIdentity {
    #[must_use]
    pub fn from_source(source: &str) -> Self {
        let bytes = source.as_bytes();
        let mut hash = 0x9e37_79b9_7f4a_7c15_u64 ^ (bytes.len() as u64);
        let (chunks, remainder) = bytes.as_chunks::<8>();
        for chunk in chunks {
            hash ^= u64::from_le_bytes(*chunk);
            hash = hash.rotate_left(27).wrapping_mul(0x3c79_ac49_2ba7_b653);
        }
        for byte in remainder {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
        let hash = hash ^ (hash >> 33);
        Self {
            hash,
            len: u32::try_from(source.len()).unwrap_or(u32::MAX),
        }
    }

    #[must_use]
    pub const fn fingerprint(self) -> u64 {
        self.hash
    }

    #[must_use]
    pub const fn byte_len(self) -> u32 {
        self.len
    }

    /// Legacy packed form `(len << 64) | hash`, with a nonzero low word used by
    /// existing workspace/index identity fields.
    #[must_use]
    pub fn as_u128(self) -> u128 {
        (u128::from(self.len) << 64) | u128::from(self.hash | u64::from(self.hash == 0))
    }
}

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

pub(crate) fn source_content_identity(source: &str) -> u128 {
    SourceIdentity::from_source(source).as_u128()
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
        assert_eq!(first.as_u128(), source_content_identity("fn main() {}\n"));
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
