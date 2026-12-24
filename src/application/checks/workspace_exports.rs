//! Incremental same-directory exported-symbol index for workspace checks.
//! Avoids handing every same-directory workspace file to check rules while
//! preserving unique-symbol MissingImport discovery.

use std::collections::BTreeMap;

use crate::application::relationship::RelationshipSnapshot;
use crate::application::types::ByteRange;

#[derive(Clone, Debug)]
struct FileExports {
    directory: String,
    hash: u64,
    entries: Vec<(String, ByteRange)>,
}

#[derive(Default)]
pub(crate) struct WorkspaceExports {
    entries: BTreeMap<String, Vec<(String, ByteRange)>>,
    files: BTreeMap<String, FileExports>,
    directories: BTreeMap<String, u64>,
}

fn parent_directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn hash_file_exports(entries: &[(String, ByteRange)]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (name, range) in entries {
        for byte in name.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= u64::from(range.start);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        hash ^= u64::from(range.end);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn snapshot_exports(snapshot: &RelationshipSnapshot) -> Vec<(String, ByteRange)> {
    if snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for declaration in &snapshot.declarations {
        if declaration.exported {
            entries.push((declaration.name.clone(), declaration.name_range));
        }
    }
    for export in &snapshot.exports {
        if export.exported_name == "*"
            || export.exported_name == "default"
            || export.exported_name.starts_with(['#', '@'])
        {
            continue;
        }
        entries.push((
            export.exported_name.clone(),
            export.name_range.unwrap_or(export.range),
        ));
    }
    entries
}

impl WorkspaceExports {
    pub(crate) fn replace(&mut self, path: &str, snapshot: &RelationshipSnapshot) {
        self.remove(path);
        let entries = snapshot_exports(snapshot);
        let directory = parent_directory(path).to_owned();
        let hash = hash_file_exports(&entries);
        let mut directory_hash = self.directories.get(&directory).copied().unwrap_or(0);
        directory_hash ^= hash;
        if directory_hash == 0 {
            self.directories.remove(&directory);
        } else {
            self.directories.insert(directory.clone(), directory_hash);
        }
        for (name, range) in &entries {
            let locations = self.entries.entry(name.clone()).or_default();
            locations.retain(|(location, _)| location != path);
            locations.push((path.to_owned(), *range));
        }
        self.files.insert(
            path.to_owned(),
            FileExports {
                directory,
                hash,
                entries,
            },
        );
    }

    pub(crate) fn remove(&mut self, path: &str) {
        let Some(file) = self.files.remove(path) else {
            return;
        };
        let mut directory_hash = self.directories.get(&file.directory).copied().unwrap_or(0);
        directory_hash ^= file.hash;
        if directory_hash == 0 {
            self.directories.remove(&file.directory);
        } else {
            self.directories.insert(file.directory, directory_hash);
        }
        for (name, _) in &file.entries {
            if let Some(locations) = self.entries.get_mut(name) {
                locations.retain(|(location, _)| location != path);
                if locations.is_empty() {
                    self.entries.remove(name);
                }
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.files.clear();
        self.directories.clear();
    }

    pub(crate) fn directory_fingerprint(&self, path: &str) -> u64 {
        self.directories
            .get(parent_directory(path))
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn same_directory_entries(
        &self,
        path: &str,
        name: &str,
    ) -> Vec<(String, ByteRange)> {
        let directory = parent_directory(path);
        self.entries
            .get(name)
            .map(|locations| {
                locations
                    .iter()
                    .filter(|(candidate, _)| {
                        candidate != path && parent_directory(candidate) == directory
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}
