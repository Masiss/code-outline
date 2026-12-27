//! Adaptive per-file declaration representation: compact 15-byte records for
//! bounded files and a 24-byte wide fallback preserving the original limits.

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::outline::Declaration;

const RANGE_LIMIT: u32 = 1 << 23;
const SCOPE_LIMIT: u32 = 1 << 18;
const SCOPE_NONE: u32 = SCOPE_LIMIT - 1;

const COMPACT_RANGE_LIMIT: u32 = 1 << 16;
const COMPACT_NAME_LIMIT: u32 = 1 << 16;
const COMPACT_NAME_LEN: usize = u8::MAX as usize;
const COMPACT_SCOPE_LIMIT: u32 = 1 << 12;
const COMPACT_SCOPE_NONE: u32 = COMPACT_SCOPE_LIMIT - 1;

const WIDE_WORDS: usize = 6;
const OFF_DECL_START: u32 = 0;
const OFF_DECL_END: u32 = 23;
const OFF_SIG_START: u32 = 46;
const OFF_SIG_END: u32 = 69;
const OFF_NAME: u32 = 92;
const OFF_NAME_LEN: u32 = 115;
const OFF_KIND: u32 = 131;
const OFF_PARENT: u32 = 134;
const OFF_OWN: u32 = 152;

const C_DECL_START: u32 = 0;
const C_DECL_END: u32 = 16;
const C_SIG_START: u32 = 32;
const C_SIG_END: u32 = 48;
const C_NAME: u32 = 64;
const C_NAME_LEN: u32 = 80;
const C_KIND: u32 = 88;
const C_PARENT: u32 = 91;
const C_OWN: u32 = 103;
const TINY_RANGE_LIMIT: u32 = 1 << 14;
const TINY_NAME_OFFSET_LIMIT: u32 = 1 << 11;
const TINY_NAME_LEN_LIMIT: usize = 1 << 4;
const TINY_SCOPE_LIMIT: u32 = 1 << 7;
const TINY_SCOPE_NONE: u32 = TINY_SCOPE_LIMIT - 1;
const T_DECL_START: u32 = 0;
const T_DECL_END: u32 = 14;
const T_SIG_START: u32 = 28;
const T_SIG_END: u32 = 42;
const T_NAME: u32 = 56;
const T_NAME_LEN: u32 = 67;
const T_KIND: u32 = 71;
const T_PARENT: u32 = 74;
const T_OWN: u32 = 81;

fn put_bits<const N: usize>(words: &mut [u32; N], offset: u32, width: u32, value: u32) {
    let mut offset = offset;
    let mut width = width;
    let mut value = u64::from(value);
    while width > 0 {
        let word = (offset / 32) as usize;
        let shift = offset % 32;
        let take = width.min(32 - shift);
        let mask = (1u64 << take) - 1;
        words[word] |= ((value & mask) as u32) << shift;
        value >>= take;
        offset += take;
        width -= take;
    }
}

fn get_bits<const N: usize>(words: &[u32; N], offset: u32, width: u32) -> u32 {
    let mut offset = offset;
    let mut width = width;
    let mut value = 0u64;
    let mut written = 0u32;
    while width > 0 {
        let word = (offset / 32) as usize;
        let shift = offset % 32;
        let take = width.min(32 - shift);
        let mask = (1u64 << take) - 1;
        value |= u64::from((words[word] >> shift) & (mask as u32)) << written;
        written += take;
        offset += take;
        width -= take;
    }
    value as u32
}

fn put_bits_bytes<const N: usize>(bytes: &mut [u8; N], offset: u32, width: u32, value: u32) {
    let mut offset = offset;
    let mut width = width;
    let mut value = u64::from(value);
    while width > 0 {
        let byte = (offset / 8) as usize;
        let shift = offset % 8;
        let take = width.min(8 - shift);
        let mask = (1u64 << take) - 1;
        bytes[byte] |= ((value & mask) as u8) << shift;
        value >>= take;
        offset += take;
        width -= take;
    }
}

fn get_bits_bytes<const N: usize>(bytes: &[u8; N], offset: u32, width: u32) -> u32 {
    let mut offset = offset;
    let mut width = width;
    let mut value = 0u64;
    let mut written = 0u32;
    while width > 0 {
        let byte = (offset / 8) as usize;
        let shift = offset % 8;
        let take = width.min(8 - shift);
        let mask = (1u64 << take) - 1;
        value |= u64::from((bytes[byte] >> shift) & (mask as u8)) << written;
        written += take;
        offset += take;
        width -= take;
    }
    value as u32
}

fn encode_kind(kind: AppSymbolKind) -> u32 {
    match kind {
        AppSymbolKind::Module => 0,
        AppSymbolKind::Class => 1,
        AppSymbolKind::Interface => 2,
        AppSymbolKind::Enum => 3,
        AppSymbolKind::Function => 4,
        AppSymbolKind::Value => 5,
        AppSymbolKind::Alias => 6,
    }
}

fn decode_kind(value: u32) -> AppSymbolKind {
    match value {
        0 => AppSymbolKind::Module,
        1 => AppSymbolKind::Class,
        2 => AppSymbolKind::Interface,
        3 => AppSymbolKind::Enum,
        4 => AppSymbolKind::Function,
        5 => AppSymbolKind::Value,
        _ => AppSymbolKind::Alias,
    }
}

fn scope_indices(declaration: Declaration) -> Option<(u32, u32)> {
    let parent = match declaration.parent_scope {
        Some(scope) if scope.index() < SCOPE_NONE => scope.index(),
        Some(_) => return None,
        None => SCOPE_NONE,
    };
    let own = match declaration.own_scope {
        Some(scope) if scope.index() < SCOPE_NONE => scope.index(),
        Some(_) => return None,
        None => SCOPE_NONE,
    };
    Some((parent, own))
}

fn compact_scope_indices(declaration: Declaration) -> Option<(u32, u32)> {
    let parent = match declaration.parent_scope {
        Some(scope) if scope.index() < COMPACT_SCOPE_NONE => scope.index(),
        Some(_) => return None,
        None => COMPACT_SCOPE_NONE,
    };
    let own = match declaration.own_scope {
        Some(scope) if scope.index() < COMPACT_SCOPE_NONE => scope.index(),
        Some(_) => return None,
        None => COMPACT_SCOPE_NONE,
    };
    Some((parent, own))
}

fn tiny_scope_indices(declaration: Declaration) -> Option<(u32, u32)> {
    let parent = match declaration.parent_scope {
        Some(scope) if scope.index() < TINY_SCOPE_NONE => scope.index(),
        Some(_) => return None,
        None => TINY_SCOPE_NONE,
    };
    let own = match declaration.own_scope {
        Some(scope) if scope.index() < TINY_SCOPE_NONE => scope.index(),
        Some(_) => return None,
        None => TINY_SCOPE_NONE,
    };
    Some((parent, own))
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TinyDeclaration {
    bytes: [u8; 11],
}

impl TinyDeclaration {
    pub(super) fn fits(declaration: Declaration, name_offset: u32, name_len: usize) -> bool {
        if name_offset >= TINY_NAME_OFFSET_LIMIT || name_len >= TINY_NAME_LEN_LIMIT {
            return false;
        }
        [
            declaration.range.start(),
            declaration.range.end(),
            declaration.signature.start(),
            declaration.signature.end(),
        ]
        .into_iter()
        .all(|value| value < TINY_RANGE_LIMIT)
            && tiny_scope_indices(declaration).is_some()
    }

    pub(super) fn new(declaration: Declaration, name_offset: u32, name_len: usize) -> Option<Self> {
        if !Self::fits(declaration, name_offset, name_len) {
            return None;
        }
        let (parent, own) = tiny_scope_indices(declaration)?;
        let mut bytes = [0u8; 11];
        put_bits_bytes(&mut bytes, T_DECL_START, 14, declaration.range.start());
        put_bits_bytes(&mut bytes, T_DECL_END, 14, declaration.range.end());
        put_bits_bytes(&mut bytes, T_SIG_START, 14, declaration.signature.start());
        put_bits_bytes(&mut bytes, T_SIG_END, 14, declaration.signature.end());
        put_bits_bytes(&mut bytes, T_NAME, 11, name_offset);
        put_bits_bytes(&mut bytes, T_NAME_LEN, 4, name_len as u32);
        put_bits_bytes(&mut bytes, T_KIND, 3, encode_kind(declaration.kind.into()));
        put_bits_bytes(&mut bytes, T_PARENT, 7, parent);
        put_bits_bytes(&mut bytes, T_OWN, 7, own);
        Some(Self { bytes })
    }

    fn declaration_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits_bytes(&self.bytes, T_DECL_START, 14),
            end: get_bits_bytes(&self.bytes, T_DECL_END, 14),
        }
    }

    fn signature_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits_bytes(&self.bytes, T_SIG_START, 14),
            end: get_bits_bytes(&self.bytes, T_SIG_END, 14),
        }
    }

    fn parent_scope_index(&self) -> Option<u32> {
        let value = get_bits_bytes(&self.bytes, T_PARENT, 7);
        (value != TINY_SCOPE_NONE).then_some(value)
    }

    fn own_scope_index(&self) -> Option<u32> {
        let value = get_bits_bytes(&self.bytes, T_OWN, 7);
        (value != TINY_SCOPE_NONE).then_some(value)
    }

    fn name_offset(&self) -> u32 {
        get_bits_bytes(&self.bytes, T_NAME, 11)
    }

    fn name_len(&self) -> u16 {
        get_bits_bytes(&self.bytes, T_NAME_LEN, 4) as u16
    }

    fn kind(&self) -> AppSymbolKind {
        decode_kind(get_bits_bytes(&self.bytes, T_KIND, 3))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct WideDeclaration {
    words: [u32; WIDE_WORDS],
}

impl WideDeclaration {
    pub(super) fn fits(declaration: Declaration, name_offset: u32, name_len: usize) -> bool {
        [
            declaration.range.start(),
            declaration.range.end(),
            declaration.signature.start(),
            declaration.signature.end(),
            name_offset,
        ]
        .into_iter()
        .all(|value| value < RANGE_LIMIT)
            && u32::try_from(name_len).is_ok_and(|len| len <= u32::from(u16::MAX))
            && scope_indices(declaration).is_some()
    }

    pub(super) fn new(declaration: Declaration, name_offset: u32, name_len: usize) -> Option<Self> {
        let decl_start = declaration.range.start();
        let decl_end = declaration.range.end();
        let sig_start = declaration.signature.start();
        let sig_end = declaration.signature.end();
        if [decl_start, decl_end, sig_start, sig_end, name_offset]
            .into_iter()
            .any(|value| value >= RANGE_LIMIT)
        {
            return None;
        }
        let name_len = u32::try_from(name_len).ok()?;
        if name_len > u32::from(u16::MAX) {
            return None;
        }
        let (parent, own) = scope_indices(declaration)?;
        let mut words = [0u32; WIDE_WORDS];
        put_bits(&mut words, OFF_DECL_START, 23, declaration.range.start());
        put_bits(&mut words, OFF_DECL_END, 23, declaration.range.end());
        put_bits(&mut words, OFF_SIG_START, 23, declaration.signature.start());
        put_bits(&mut words, OFF_SIG_END, 23, declaration.signature.end());
        put_bits(&mut words, OFF_NAME, 23, name_offset);
        put_bits(&mut words, OFF_NAME_LEN, 16, name_len);
        put_bits(
            &mut words,
            OFF_KIND,
            3,
            encode_kind(declaration.kind.into()),
        );
        put_bits(&mut words, OFF_PARENT, 18, parent);
        put_bits(&mut words, OFF_OWN, 18, own);
        Some(Self { words })
    }

    fn declaration_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits(&self.words, OFF_DECL_START, 23),
            end: get_bits(&self.words, OFF_DECL_END, 23),
        }
    }

    fn signature_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits(&self.words, OFF_SIG_START, 23),
            end: get_bits(&self.words, OFF_SIG_END, 23),
        }
    }

    fn parent_scope_index(&self) -> Option<u32> {
        let value = get_bits(&self.words, OFF_PARENT, 18);
        (value != SCOPE_NONE).then_some(value)
    }

    fn own_scope_index(&self) -> Option<u32> {
        let value = get_bits(&self.words, OFF_OWN, 18);
        (value != SCOPE_NONE).then_some(value)
    }

    fn name_offset(&self) -> u32 {
        get_bits(&self.words, OFF_NAME, 23)
    }

    fn name_len(&self) -> u16 {
        get_bits(&self.words, OFF_NAME_LEN, 16) as u16
    }

    fn kind(&self) -> AppSymbolKind {
        decode_kind(get_bits(&self.words, OFF_KIND, 3))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CompactDeclaration {
    bytes: [u8; 15],
}

impl CompactDeclaration {
    pub(super) fn fits(declaration: Declaration, name_offset: u32, name_len: usize) -> bool {
        if name_offset >= COMPACT_NAME_LIMIT || name_len > COMPACT_NAME_LEN {
            return false;
        }
        [
            declaration.range.start(),
            declaration.range.end(),
            declaration.signature.start(),
            declaration.signature.end(),
        ]
        .into_iter()
        .all(|value| value < COMPACT_RANGE_LIMIT)
            && compact_scope_indices(declaration).is_some()
    }

    pub(super) fn new(declaration: Declaration, name_offset: u32, name_len: usize) -> Option<Self> {
        if !Self::fits(declaration, name_offset, name_len) {
            return None;
        }
        let (parent, own) = compact_scope_indices(declaration)?;
        let mut bytes = [0u8; 15];
        put_bits_bytes(&mut bytes, C_DECL_START, 16, declaration.range.start());
        put_bits_bytes(&mut bytes, C_DECL_END, 16, declaration.range.end());
        put_bits_bytes(&mut bytes, C_SIG_START, 16, declaration.signature.start());
        put_bits_bytes(&mut bytes, C_SIG_END, 16, declaration.signature.end());
        put_bits_bytes(&mut bytes, C_NAME, 16, name_offset);
        put_bits_bytes(&mut bytes, C_NAME_LEN, 8, name_len as u32);
        put_bits_bytes(&mut bytes, C_KIND, 3, encode_kind(declaration.kind.into()));
        put_bits_bytes(&mut bytes, C_PARENT, 12, parent);
        put_bits_bytes(&mut bytes, C_OWN, 12, own);
        Some(Self { bytes })
    }

    fn declaration_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits_bytes(&self.bytes, C_DECL_START, 16),
            end: get_bits_bytes(&self.bytes, C_DECL_END, 16),
        }
    }

    fn signature_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits_bytes(&self.bytes, C_SIG_START, 16),
            end: get_bits_bytes(&self.bytes, C_SIG_END, 16),
        }
    }

    fn parent_scope_index(&self) -> Option<u32> {
        let value = get_bits_bytes(&self.bytes, C_PARENT, 12);
        (value != COMPACT_SCOPE_NONE).then_some(value)
    }

    fn own_scope_index(&self) -> Option<u32> {
        let value = get_bits_bytes(&self.bytes, C_OWN, 12);
        (value != COMPACT_SCOPE_NONE).then_some(value)
    }

    fn name_offset(&self) -> u32 {
        get_bits_bytes(&self.bytes, C_NAME, 16)
    }

    fn name_len(&self) -> u16 {
        get_bits_bytes(&self.bytes, C_NAME_LEN, 8) as u16
    }

    fn kind(&self) -> AppSymbolKind {
        decode_kind(get_bits_bytes(&self.bytes, C_KIND, 3))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum SymbolRef<'a> {
    Tiny(&'a TinyDeclaration),
    Compact(&'a CompactDeclaration),
    Wide(&'a WideDeclaration),
}

impl<'a> SymbolRef<'a> {
    pub(super) fn declaration_range(self) -> ByteRange {
        match self {
            Self::Tiny(symbol) => symbol.declaration_range(),
            Self::Compact(symbol) => symbol.declaration_range(),
            Self::Wide(symbol) => symbol.declaration_range(),
        }
    }

    pub(super) fn signature_range(self) -> ByteRange {
        match self {
            Self::Tiny(symbol) => symbol.signature_range(),
            Self::Compact(symbol) => symbol.signature_range(),
            Self::Wide(symbol) => symbol.signature_range(),
        }
    }

    pub(super) fn parent_scope_index(self) -> Option<u32> {
        match self {
            Self::Tiny(symbol) => symbol.parent_scope_index(),
            Self::Compact(symbol) => symbol.parent_scope_index(),
            Self::Wide(symbol) => symbol.parent_scope_index(),
        }
    }

    pub(super) fn own_scope_index(self) -> Option<u32> {
        match self {
            Self::Tiny(symbol) => symbol.own_scope_index(),
            Self::Compact(symbol) => symbol.own_scope_index(),
            Self::Wide(symbol) => symbol.own_scope_index(),
        }
    }

    pub(super) fn name_offset(self) -> u32 {
        match self {
            Self::Tiny(symbol) => symbol.name_offset(),
            Self::Compact(symbol) => symbol.name_offset(),
            Self::Wide(symbol) => symbol.name_offset(),
        }
    }

    pub(super) fn name_len(self) -> u16 {
        match self {
            Self::Tiny(symbol) => symbol.name_len(),
            Self::Compact(symbol) => symbol.name_len(),
            Self::Wide(symbol) => symbol.name_len(),
        }
    }

    pub(super) fn kind(self) -> AppSymbolKind {
        match self {
            Self::Tiny(symbol) => symbol.kind(),
            Self::Compact(symbol) => symbol.kind(),
            Self::Wide(symbol) => symbol.kind(),
        }
    }

    pub(super) fn name(self, arena: &str) -> &str {
        let start = self.name_offset() as usize;
        let end = start.saturating_add(self.name_len() as usize);
        arena.get(start..end).unwrap_or("")
    }
}

#[derive(Clone, Debug)]
pub(super) enum Symbols {
    Tiny(Box<[TinyDeclaration]>),
    Compact(Box<[CompactDeclaration]>),
    Wide(Box<[WideDeclaration]>),
}

pub(super) enum SymbolIter<'a> {
    Tiny(std::slice::Iter<'a, TinyDeclaration>),
    Compact(std::slice::Iter<'a, CompactDeclaration>),
    Wide(std::slice::Iter<'a, WideDeclaration>),
}

impl<'a> Iterator for SymbolIter<'a> {
    type Item = SymbolRef<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Tiny(iter) => iter.next().map(SymbolRef::Tiny),
            Self::Compact(iter) => iter.next().map(SymbolRef::Compact),
            Self::Wide(iter) => iter.next().map(SymbolRef::Wide),
        }
    }
}

impl Symbols {
    pub(super) fn empty() -> Self {
        Self::Tiny(Box::new([]))
    }

    pub(super) fn len(&self) -> usize {
        match self {
            Self::Tiny(symbols) => symbols.len(),
            Self::Compact(symbols) => symbols.len(),
            Self::Wide(symbols) => symbols.len(),
        }
    }

    pub(super) fn byte_capacity(&self) -> usize {
        match self {
            Self::Tiny(symbols) => symbols.len() * std::mem::size_of::<TinyDeclaration>(),
            Self::Compact(symbols) => symbols.len() * std::mem::size_of::<CompactDeclaration>(),
            Self::Wide(symbols) => symbols.len() * std::mem::size_of::<WideDeclaration>(),
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<SymbolRef<'_>> {
        match self {
            Self::Tiny(symbols) => symbols.get(index).map(SymbolRef::Tiny),
            Self::Compact(symbols) => symbols.get(index).map(SymbolRef::Compact),
            Self::Wide(symbols) => symbols.get(index).map(SymbolRef::Wide),
        }
    }

    pub(super) fn iter(&self) -> SymbolIter<'_> {
        match self {
            Self::Tiny(symbols) => SymbolIter::Tiny(symbols.iter()),
            Self::Compact(symbols) => SymbolIter::Compact(symbols.iter()),
            Self::Wide(symbols) => SymbolIter::Wide(symbols.iter()),
        }
    }
}

impl<'a> IntoIterator for &'a Symbols {
    type Item = SymbolRef<'a>;
    type IntoIter = SymbolIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
