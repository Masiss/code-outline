//! Metadata validation for bounded out-of-tree packages.

use std::collections::BTreeMap;

use super::PACKAGE_FORMAT_VERSION;
use crate::engine::grammar::lr::TableAlgorithm;

#[derive(Clone, Debug)]
pub(super) struct PackageMeta {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) base: String,
    pub(super) data_version: u32,
    pub(super) algorithm: TableAlgorithm,
}

pub(super) fn parse_meta(source: &str) -> Result<PackageMeta, String> {
    let mut fields = BTreeMap::new();
    for (line_index, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!(
                "package.meta: line {} is not 'key = value'",
                line_index + 1
            ));
        };
        let key = key.trim();
        let value = value.trim();
        if fields.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(format!("package.meta: duplicate key '{key}'"));
        }
    }
    for key in fields.keys() {
        if !matches!(
            key.as_str(),
            "format" | "data-version" | "id" | "name" | "base" | "algorithm"
        ) {
            return Err(format!("package.meta: unknown key '{key}'"));
        }
    }
    let format = required_field(&fields, "format")?
        .parse::<u32>()
        .map_err(|_| "package.meta: invalid format version".to_owned())?;
    if format != PACKAGE_FORMAT_VERSION {
        return Err(format!(
            "package.meta: unsupported package format version {format} (expected {PACKAGE_FORMAT_VERSION})"
        ));
    }
    let data_version = required_field(&fields, "data-version")?
        .parse::<u32>()
        .map_err(|_| "package.meta: invalid data-version".to_owned())?;
    if data_version == 0 {
        return Err("package.meta: data-version must be >= 1".to_owned());
    }
    let id = required_field(&fields, "id")?.to_owned();
    if !valid_identifier(&id) || id.len() > 64 {
        return Err(format!("package.meta: invalid package id '{id}'"));
    }
    let name = required_field(&fields, "name")?.to_owned();
    if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        return Err("package.meta: invalid package name".to_owned());
    }
    let base = required_field(&fields, "base")?.to_owned();
    if base.is_empty() || base.len() > 64 {
        return Err("package.meta: invalid base frontend id".to_owned());
    }
    let algorithm = match fields.get("algorithm").map(String::as_str) {
        None | Some("lalr1") => TableAlgorithm::Lalr1,
        Some("canonical_lr1") => TableAlgorithm::CanonicalLr1,
        Some(other) => return Err(format!("package.meta: unknown algorithm '{other}'")),
    };
    Ok(PackageMeta {
        id,
        name,
        base,
        data_version,
        algorithm,
    })
}

fn required_field<'a>(fields: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    fields
        .get(key)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("package.meta: missing '{key}'"))
}

pub(super) fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}

/// Validate package metadata source without touching the filesystem.
pub fn validate_package_metadata(source: &str) -> Result<(String, String, String, u32), String> {
    let meta = parse_meta(source)?;
    Ok((meta.id, meta.name, meta.base, meta.data_version))
}
