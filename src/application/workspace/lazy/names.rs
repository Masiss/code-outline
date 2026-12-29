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
pub(super) struct FrontNamesBuilder {
    data: Vec<u8>,
    offsets: Vec<usize>,
    previous: Vec<u8>,
    count: usize,
}

impl FrontNamesBuilder {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            data: Vec::new(),
            offsets: Vec::with_capacity(capacity + 1),
            previous: Vec::new(),
            count: 0,
        }
    }

    pub(super) fn push(&mut self, name: &[u8]) {
        self.offsets.push(self.data.len());
        let prefix = if self.count.is_multiple_of(BLOCK) {
            0
        } else {
            self.previous
                .iter()
                .zip(name)
                .take_while(|(a, b)| a == b)
                .count()
                .min(255)
        };
        self.data.push(prefix as u8);
        self.data.extend_from_slice(&name[prefix..]);
        self.previous.clear();
        self.previous.extend_from_slice(name);
        self.count += 1;
    }

    pub(super) fn finish(mut self) -> FrontNames {
        self.offsets.push(self.data.len());
        let offsets = if self.offsets.last().copied().unwrap_or(0) <= usize::from(u16::MAX) {
            Offsets::Small(
                self.offsets
                    .into_iter()
                    .map(|value| value as u16)
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            )
        } else {
            Offsets::Large(
                self.offsets
                    .into_iter()
                    .map(|value| value as u32)
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            )
        };
        FrontNames {
            data: self.data.into_boxed_slice(),
            offsets,
        }
    }
}

impl FrontNames {
    pub(super) fn build(sorted: &[&str]) -> Option<Self> {
        let mut builder = FrontNamesBuilder::new(sorted.len());
        for name in sorted {
            builder.push(name.as_bytes());
        }
        Some(builder.finish())
    }

    pub(super) fn for_each_name(&self, mut visit: impl FnMut(&[u8])) {
        let mut scratch = Vec::new();
        let count = self.count();
        for id in 0..count {
            let begin = self.offsets.get(id);
            let end = self.offsets.get(id + 1);
            let prefix = usize::from(self.data[begin]);
            if id.is_multiple_of(BLOCK) {
                scratch.clear();
            } else {
                scratch.truncate(prefix.min(scratch.len()));
            }
            scratch.extend_from_slice(&self.data[begin + 1..end]);
            visit(&scratch);
        }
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
    pub(super) fn find_name(&self, name: &str) -> Option<usize> {
        let mut found = None;
        let mut index = 0usize;
        self.for_each_name(|candidate| {
            if found.is_none() && candidate == name.as_bytes() {
                found = Some(index);
            }
            index += 1;
        });
        found
    }
    pub(super) fn name_id_map(&self, new: &FrontNames) -> Vec<Option<u32>> {
        let mut map = vec![None; self.count()];
        let mut left = 0usize;
        let mut right = 0usize;
        let mut left_buf = Vec::new();
        let mut right_buf = Vec::new();
        while left < self.count() && right < new.count() {
            self.decode(left, &mut left_buf);
            new.decode(right, &mut right_buf);
            match left_buf.cmp(&right_buf) {
                std::cmp::Ordering::Less => left += 1,
                std::cmp::Ordering::Greater => right += 1,
                std::cmp::Ordering::Equal => {
                    map[left] = Some(right as u32);
                    left += 1;
                    right += 1;
                }
            }
        }
        map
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
