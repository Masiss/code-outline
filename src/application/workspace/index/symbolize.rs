use super::super::types::{IndexLimits, IndexRejection};
use super::storage::Symbols;
use super::symbols::{CompactDeclaration, TinyDeclaration, WideDeclaration};

pub(super) fn build_symbols(
    source: &str,
    parsed: &crate::outline::ParseResult,
    limits: IndexLimits,
) -> Result<(Symbols, Box<str>), IndexRejection> {
    let mut name_arena = String::with_capacity(source.len() / 4);
    let mut tiny_fits = true;
    let mut compact_fits = true;
    let mut wide_fits = true;
    for declaration in &parsed.declarations {
        let name = declaration
            .name
            .text(source)
            .ok_or(IndexRejection::ParseFailure)?;
        if name.len() > limits.max_name_bytes {
            return Err(IndexRejection::NameLimit);
        }
        let name_offset = u32::try_from(name_arena.len()).map_err(|_| IndexRejection::NameLimit)?;
        if tiny_fits && !TinyDeclaration::fits(*declaration, name_offset, name.len()) {
            tiny_fits = false;
        }
        if compact_fits && !CompactDeclaration::fits(*declaration, name_offset, name.len()) {
            compact_fits = false;
        }
        if wide_fits && !WideDeclaration::fits(*declaration, name_offset, name.len()) {
            wide_fits = false;
        }
        name_arena.push_str(name);
    }
    if tiny_fits {
        let mut items = Vec::with_capacity(parsed.declarations.len());
        let mut name_offset = 0u32;
        for declaration in &parsed.declarations {
            let name = declaration
                .name
                .text(source)
                .ok_or(IndexRejection::ParseFailure)?;
            items.push(
                TinyDeclaration::new(*declaration, name_offset, name.len())
                    .ok_or(IndexRejection::DeclarationLimit)?,
            );
            name_offset = name_offset
                .checked_add(u32::try_from(name.len()).map_err(|_| IndexRejection::NameLimit)?)
                .ok_or(IndexRejection::NameLimit)?;
        }
        return Ok((
            Symbols::Tiny(items.into_boxed_slice()),
            name_arena.into_boxed_str(),
        ));
    }
    if compact_fits {
        let mut items = Vec::with_capacity(parsed.declarations.len());
        let mut name_offset = 0u32;
        for declaration in &parsed.declarations {
            let name = declaration
                .name
                .text(source)
                .ok_or(IndexRejection::ParseFailure)?;
            items.push(
                CompactDeclaration::new(*declaration, name_offset, name.len())
                    .ok_or(IndexRejection::DeclarationLimit)?,
            );
            name_offset = name_offset
                .checked_add(u32::try_from(name.len()).map_err(|_| IndexRejection::NameLimit)?)
                .ok_or(IndexRejection::NameLimit)?;
        }
        return Ok((
            Symbols::Compact(items.into_boxed_slice()),
            name_arena.into_boxed_str(),
        ));
    }
    if !wide_fits {
        return Err(IndexRejection::DeclarationLimit);
    }
    let mut items = Vec::with_capacity(parsed.declarations.len());
    let mut name_offset = 0u32;
    for declaration in &parsed.declarations {
        let name = declaration
            .name
            .text(source)
            .ok_or(IndexRejection::ParseFailure)?;
        items.push(
            WideDeclaration::new(*declaration, name_offset, name.len())
                .ok_or(IndexRejection::DeclarationLimit)?,
        );
        name_offset = name_offset
            .checked_add(u32::try_from(name.len()).map_err(|_| IndexRejection::NameLimit)?)
            .ok_or(IndexRejection::NameLimit)?;
    }
    Ok((
        Symbols::Wide(items.into_boxed_slice()),
        name_arena.into_boxed_str(),
    ))
}
