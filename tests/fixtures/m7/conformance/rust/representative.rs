#![allow(dead_code)]
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Store<K, V> {
    values: HashMap<K, V>,
    limit: usize,
}

pub trait Lookup<K, V> {
    fn get(&self, key: &K) -> Option<&V>;
}

impl<K: Eq + std::hash::Hash, V> Lookup<K, V> for Store<K, V> {
    fn get(&self, key: &K) -> Option<&V> {
        if self.limit == 0 { return None; }
        self.values.get(key)
    }
}

pub enum LoadError<T> {
    Missing,
    Invalid { code: T },
}

pub async fn load<'a, K, V>(store: &'a Store<K, V>, key: &K, limit: usize) -> Result<&'a V, LoadError<usize>> {
    match store.get(key) {
        Some(value) if limit > 0 => Ok(value),
        Some(_) => Err(LoadError::Invalid { code: limit }),
        None => Err(LoadError::Missing),
    }
}

mod nested {
    pub const LIMIT: usize = 32;
    pub fn visible() -> bool { LIMIT > 0 }
}
