use super::super::types::{IndexLimits, IndexRejection};
use super::storage::Symbols;
use super::symbols::{CompactDeclaration, TinyDeclaration, WideDeclaration};

pub(super) fn build_symbols(
    source: &str,
    parsed: &crate::outline::ParseResult,
    limits: IndexLimits,
) -> Result<(Symbols, Box<str>), IndexRejection> {
    let arena_capacity: usize = parsed
        .declarations
        .iter()
        .filter_map(|declaration| declaration.name.text(source))
        .map(str::len)
        .sum();
    let mut name_arena = String::with_capacity(arena_capacity);
    let mut tiny_fits = true;
    let mut compact_fits = true;
    for declaration in &parsed.declarations {
        let Some(name) = declaration.name.text(source) else {
            return Err(IndexRejection::ParseFailure);
        };
        if name.len() > limits.max_name_bytes {
            return Err(IndexRejection::NameLimit);
        }
        let Ok(name_offset) = u32::try_from(name_arena.len()) else {
            return Err(IndexRejection::NameLimit);
        };
        if tiny_fits && !TinyDeclaration::fits(*declaration, name_offset, name.len()) {
            tiny_fits = false;
        }
        if compact_fits && !CompactDeclaration::fits(*declaration, name_offset, name.len()) {
            compact_fits = false;
        }
        if !WideDeclaration::fits(*declaration, name_offset, name.len()) {
            return Err(IndexRejection::DeclarationLimit);
        }
        name_arena.push_str(name);
    }
    let symbols = if tiny_fits {
        let mut items = Vec::with_capacity(parsed.declarations.len());
        let mut name_offset = 0u32;
        for declaration in &parsed.declarations {
            let name = declaration
                .name
                .text(source)
                .ok_or(IndexRejection::ParseFailure)?;
            let offset = name_offset;
            items.push(
                TinyDeclaration::new(*declaration, offset, name.len())
                    .ok_or(IndexRejection::DeclarationLimit)?,
            );
            name_offset = name_offset
                .checked_add(u32::try_from(name.len()).map_err(|_| IndexRejection::NameLimit)?)
                .ok_or(IndexRejection::NameLimit)?;
        }
        Symbols::Tiny(items.into_boxed_slice())
    } else if compact_fits {
        let mut items = Vec::with_capacity(parsed.declarations.len());
        let mut name_offset = 0u32;
        for declaration in &parsed.declarations {
            let name = declaration
                .name
                .text(source)
                .ok_or(IndexRejection::ParseFailure)?;
            let offset = name_offset;
            items.push(
                CompactDeclaration::new(*declaration, offset, name.len())
                    .ok_or(IndexRejection::DeclarationLimit)?,
            );
            name_offset = name_offset
                .checked_add(u32::try_from(name.len()).map_err(|_| IndexRejection::NameLimit)?)
                .ok_or(IndexRejection::NameLimit)?;
        }
        Symbols::Compact(items.into_boxed_slice())
    } else {
        let mut items = Vec::with_capacity(parsed.declarations.len());
        let mut name_offset = 0u32;
        for declaration in &parsed.declarations {
            let name = declaration
                .name
                .text(source)
                .ok_or(IndexRejection::ParseFailure)?;
            let offset = name_offset;
            items.push(
                WideDeclaration::new(*declaration, offset, name.len())
                    .ok_or(IndexRejection::DeclarationLimit)?,
            );
            name_offset = name_offset
                .checked_add(u32::try_from(name.len()).map_err(|_| IndexRejection::NameLimit)?)
                .ok_or(IndexRejection::NameLimit)?;
        }
        Symbols::Wide(items.into_boxed_slice())
    };
    Ok((symbols, name_arena.into_boxed_str()))
}
