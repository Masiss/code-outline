//! Name tables, hashing, and declaration chain helpers for the lazy workspace index.

use super::super::types::WorkspacePath;

const BLOCK: usize = 16;
use crate::language::Language;
use crate::outline::ParseResult;

enum Offsets {
    Small(Box<[u16]>),
    Large(Box<[u32]>),
}
impl Offsets {
    fn get(&self, index: usize) -> usize {
        match self {
            Self::Small(values) => values[index] as usize,
            Self::Large(values) => values[index] as usize,
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Small(values) => values.len(),
            Self::Large(values) => values.len(),
        }
    }
    pub(super) fn bytes(&self) -> usize {
        match self {
            Self::Small(values) => values.len() * 2,
            Self::Large(values) => values.len() * 4,
        }
    }
}

pub(super) struct FrontNames {
    data: Box<[u8]>,
    offsets: Offsets,
}
impl FrontNames {
    pub(super) fn build(sorted: &[String]) -> Option<Self> {
        let mut data = Vec::new();
        let mut offsets = Vec::with_capacity(sorted.len() + 1);
        for (index, name) in sorted.iter().enumerate() {
            offsets.push(data.len());
            let prefix = if index % BLOCK == 0 {
                0
            } else {
                let previous = sorted[index - 1].as_bytes();
                let current = name.as_bytes();
                previous
                    .iter()
                    .zip(current)
                    .take_while(|(a, b)| a == b)
                    .count()
                    .min(255)
            };
            data.push(prefix as u8);
            data.extend_from_slice(&name.as_bytes()[prefix..]);
        }
        offsets.push(data.len());
        let offsets = if offsets.last().copied().unwrap_or(0) <= usize::from(u16::MAX) {
            Offsets::Small(
                offsets
                    .into_iter()
                    .map(|value| value as u16)
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            )
        } else {
            Offsets::Large(
                offsets
                    .into_iter()
                    .map(|value| value as u32)
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            )
        };
        Some(Self {
            data: data.into_boxed_slice(),
            offsets,
        })
    }
    pub(super) fn decode(&self, id: usize, out: &mut Vec<u8>) {
        out.clear();
        let start = id - id % BLOCK;
        for index in start..=id {
            let begin = self.offsets.get(index);
            let end = self.offsets.get(index + 1);
            let prefix = self.data[begin] as usize;
            out.truncate(prefix.min(out.len()));
            out.extend_from_slice(&self.data[begin + 1..end]);
        }
    }
    pub(super) fn count(&self) -> usize {
        self.offsets.len() - 1
    }
    pub(super) fn bytes(&self) -> usize {
        self.data.len() + self.offsets.bytes()
    }
}

pub(super) fn hash_name(name: &str) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in name.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    ((hash ^ (hash >> 32)) & u64::from(u32::MAX)) as u32
}
pub(super) fn path_hash(path: &str) -> u32 {
    let hash = hash_name(path);
    if hash == 0 { 1 } else { hash }
}
pub(super) fn hash_qualifier(last: &str, qualifier: &[String]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mix = |hash: &mut u64, bytes: &[u8]| {
        for byte in bytes {
            *hash ^= u64::from(*byte);
            *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        *hash ^= 0xff;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for segment in qualifier {
        mix(&mut hash, segment.as_bytes());
    }
    mix(&mut hash, last.as_bytes());
    hash
}
pub(super) fn supports_separator(language: Language, separator: &str) -> bool {
    match separator {
        "::" => matches!(language, Language::Rust | Language::Cpp),
        "." => matches!(
            language,
            Language::Python
                | Language::JavaScript
                | Language::TypeScript
                | Language::Java
                | Language::CSharp
        ),
        _ => false,
    }
}
pub(super) fn chain_names(parsed: &ParseResult, source: &str, index: usize) -> Vec<String> {
    let mut chain = Vec::new();
    let mut parent = parsed
        .declarations
        .get(index)
        .and_then(|item| item.parent_scope);
    while let Some(scope) = parent {
        let Some(declaration) = parsed.declarations.get(scope.index() as usize) else {
            break;
        };
        let Some(name) = declaration.name.text(source) else {
            break;
        };
        chain.push(name.to_owned());
        parent = declaration.parent_scope;
    }
    chain.reverse();
    chain
}
pub(super) fn candidate_path(path: &str) -> Option<WorkspacePath> {
    WorkspacePath::new(path).ok()
}
