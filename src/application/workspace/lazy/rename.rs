//! Incremental lazy-index updates for a single top-level declaration rename.

use crate::language::Language;

use super::super::types::{FileRevision, IndexOutcome, WorkspaceError};
use super::HashRef;
use super::SourceBackedWorkspaceIndex;
use super::WideRef;
use super::names::{FrontNames, FrontNamesBuilder, hash_name};
use super::{LDeclaration, LFile};
use crate::outline::ParseResult;

pub(super) enum NameDelta {
    Unchanged,
    Rename {
        old_name: String,
        new_name: String,
        remove_old: bool,
        insert_new: bool,
    },
}

pub(super) fn classify_name_delta(
    before_source: &str,
    before_parsed: &ParseResult,
    source: &str,
    parsed: &ParseResult,
) -> Option<NameDelta> {
    if before_parsed.declarations.len() != parsed.declarations.len() {
        return None;
    }
    let mut changed: Option<(&str, &str)> = None;
    let mut nested = false;
    for (old, new) in before_parsed.declarations.iter().zip(&parsed.declarations) {
        if old.parent_scope != new.parent_scope {
            return None;
        }
        nested |= old.parent_scope.is_some();
        let left = old.name.text(before_source)?;
        let right = new.name.text(source)?;
        if left != right {
            if changed.is_some() {
                return None;
            }
            changed = Some((left, right));
        }
    }
    let Some((old_name, new_name)) = changed else {
        return Some(NameDelta::Unchanged);
    };
    if nested {
        return None;
    }
    let mut old_count = 0usize;
    let mut new_count = 0usize;
    for declaration in &before_parsed.declarations {
        let name = declaration.name.text(before_source)?;
        if name == old_name {
            old_count += 1;
        }
        if name == new_name {
            new_count += 1;
        }
    }
    if old_count == 0 {
        return None;
    }
    Some(NameDelta::Rename {
        old_name: old_name.to_owned(),
        new_name: new_name.to_owned(),
        remove_old: old_count == 1,
        insert_new: new_count == 0,
    })
}

struct RenameEmitter {
    builder: FrontNamesBuilder,
    refs: Vec<HashRef>,
    wide_refs: Vec<WideRef>,
    wide: bool,
    id: u32,
    next_nid: u32,
}

impl RenameEmitter {
    fn push(&mut self, name: &[u8]) -> Option<()> {
        let text = std::str::from_utf8(name).ok()?;
        let hash = hash_name(text);
        let nid = self.next_nid;
        self.next_nid = nid.checked_add(1)?;
        if self.wide {
            self.wide_refs.push(WideRef {
                hash,
                file_id: self.id,
                name_id: nid,
            });
        } else {
            if nid > u32::from(u16::MAX) {
                return None;
            }
            self.refs.push(HashRef {
                hash,
                packed: (self.id << 16) | nid,
            });
        }
        self.builder.push(name);
        Some(())
    }
}

fn build_renamed_front(
    old_front: &FrontNames,
    id: u32,
    old_name: &str,
    new_name: &str,
    remove_old: bool,
    insert_new: bool,
) -> Option<(FrontNames, Vec<HashRef>, Vec<WideRef>)> {
    let new_count = old_front
        .count()
        .checked_add(usize::from(insert_new))?
        .checked_sub(usize::from(remove_old))?;
    let wide = new_count > usize::from(u16::MAX);
    let mut emitter = RenameEmitter {
        builder: FrontNamesBuilder::new(new_count),
        refs: Vec::new(),
        wide_refs: Vec::new(),
        wide,
        id,
        next_nid: 0,
    };
    let old_bytes = old_name.as_bytes();
    let new_bytes = new_name.as_bytes();
    let mut pending = insert_new.then_some(new_bytes);
    let mut removed = !remove_old;
    let mut ok = true;
    old_front.for_each_name(|name| {
        if !ok {
            return;
        }
        if remove_old && name == old_bytes {
            removed = true;
            return;
        }
        if let Some(pending_name) = pending {
            if pending_name < name {
                if emitter.push(pending_name).is_none() {
                    ok = false;
                    return;
                }
                pending = None;
            } else if pending_name == name {
                ok = false;
                return;
            }
        }
        if emitter.push(name).is_none() {
            ok = false;
        }
    });
    if !ok || !removed {
        return None;
    }
    if let Some(pending_name) = pending {
        emitter.push(pending_name)?;
    }
    if usize::try_from(emitter.next_nid).ok()? != new_count {
        return None;
    }
    Some((emitter.builder.finish(), emitter.refs, emitter.wide_refs))
}

impl SourceBackedWorkspaceIndex {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_single_rename(
        &mut self,
        id: u32,
        language: Language,
        identity: u128,
        revision: u64,
        parsed: &ParseResult,
        source: &str,
        old_name: &str,
        new_name: &str,
        remove_old: bool,
        insert_new: bool,
        coverage_uncertain: bool,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        if new_name.len() > self.limits.max_name_bytes {
            return Ok(None);
        }
        let Some((new_front, new_refs, new_wide)) = ({
            let Some(Some(file)) = self.files.get(id as usize) else {
                return Ok(None);
            };
            build_renamed_front(&file.names, id, old_name, new_name, remove_old, insert_new)
        }) else {
            return Ok(None);
        };
        let Some(new_declarations) = (|| -> Option<Box<[LDeclaration]>> {
            let file = self.files.get(id as usize)?.as_ref()?;
            let new_named_id = new_front.find_name(new_name)?;
            let id_map = file.names.name_id_map(&new_front);
            let mut declarations = Vec::with_capacity(parsed.declarations.len());
            for (index, declaration) in parsed.declarations.iter().enumerate() {
                let name = declaration.name.text(source)?;
                let name_id = if name == new_name {
                    new_named_id
                } else {
                    let old = file.declarations.get(index)?;
                    id_map.get(old.name_id as usize).copied().flatten()? as usize
                };
                if name_id >= new_front.count() {
                    return None;
                }
                declarations.push(LDeclaration {
                    kind: declaration.kind,
                    name_id: name_id as u32,
                    name: declaration.name,
                    range: declaration.range,
                    signature: declaration.signature,
                    parent_scope: declaration.parent_scope.map(|scope| scope.index()),
                    own_scope: declaration.own_scope.map(|scope| scope.index()),
                });
            }
            Some(declarations.into_boxed_slice())
        })() else {
            return Ok(None);
        };
        let old_file_bytes = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .map_or(0, LFile::bytes);
        let declarations_count = new_declarations.len();
        let new_file_bytes = new_front
            .bytes()
            .saturating_add(declarations_count.saturating_mul(std::mem::size_of::<LDeclaration>()));
        let projected = self
            .retained_bytes()
            .saturating_sub(old_file_bytes)
            .saturating_add(new_file_bytes);
        if projected > self.limits.max_retained_logical_bytes {
            return Ok(None);
        }
        self.cache_order.retain(|item| *item != id);
        if let Some(entry) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
        }
        if self.finalized {
            self.dirty_files.insert(id);
            self.purge_pending(id);
            self.pending_refs.extend(new_refs);
            self.pending_wide_refs.extend(new_wide);
        } else {
            self.remove_file_refs(id);
            self.refs.extend(new_refs);
            self.wide_refs.extend(new_wide);
        }
        if self.rejected.remove(&id).is_some() {
            self.rejected_files = self.rejected_files.saturating_sub(1);
        }
        let previous_uncertain = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .is_some_and(|file| file.coverage_uncertain);
        self.files[id as usize] = Some(LFile {
            language,
            revision,
            identity,
            names: new_front,
            declarations: new_declarations,
            declaration_count: declarations_count,
            coverage_uncertain,
        });
        self.uncertain_files = self
            .uncertain_files
            .saturating_sub(usize::from(previous_uncertain))
            .saturating_add(usize::from(coverage_uncertain));
        self.revision = self.revision.saturating_add(1);
        Ok(Some(IndexOutcome::Indexed {
            revision: FileRevision(revision),
            declarations: declarations_count,
        }))
    }
}
