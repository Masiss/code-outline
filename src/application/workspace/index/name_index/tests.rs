use super::*;
use std::collections::HashMap;

fn resolver(refs: &HashMap<(u32, u32), u32>) -> impl Fn(IndexRef) -> u32 + '_ {
    move |reference| {
        refs.get(&(reference.file_id, reference.symbol_index))
            .copied()
            .unwrap_or(0)
    }
}

#[test]
fn high_file_ids_and_wide_references_round_trip_and_remove() {
    let mut hashes = HashMap::new();
    let refs = [
        (40000, 1, 101u32),
        (40000, 2, 101u32),
        (70000, 3, 202u32),
        (65535, 65534, 77u32),
        (5, 70000, 303u32),
    ];
    for &(file_id, symbol_index, hash) in &refs {
        hashes.insert((file_id, symbol_index), hash);
    }
    let resolve = resolver(&hashes);
    let mut index = NameIndex::new();
    for &(file_id, symbol_index, hash) in &refs {
        index.push(
            hash,
            IndexRef {
                file_id,
                symbol_index,
            },
            &resolve,
        );
    }
    for &(_, _, hash) in &refs {
        let mut found = Vec::new();
        index.copy_refs(hash, &mut found, &resolve);
        assert!(!found.is_empty(), "hash {hash} must remain indexed");
    }
    assert_eq!(index.len(101, &resolve), 2);
    assert_eq!(index.len(202, &resolve), 1);
    index.remove_file(101, 40000, &resolve);
    assert_eq!(index.len(101, &resolve), 0);
    assert!(index.remove_file(202, 70000, &resolve));
    assert_eq!(index.len(202, &resolve), 0);
    assert!(index.remove_file(303, 5, &resolve));
    assert_eq!(index.len(303, &resolve), 0);
    assert_eq!(index.len(77, &resolve), 1);
}
