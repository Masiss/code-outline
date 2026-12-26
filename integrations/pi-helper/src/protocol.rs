use std::path::Path;

use code_outline::application::SessionBackend;
use code_outline::engine::source::Edit;
use serde_json::{Value, json};

pub const PROTOCOL_VERSION: u64 = 1;
pub const MAX_REQUEST_BYTES: usize = 512 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
pub(super) const MAX_PATHS_PER_REQUEST: usize = 1024;
pub(super) const MAX_FILES: usize = 256;
pub(super) const MAX_SOURCE_BYTES: usize = 1024 * 1024;
pub(super) const MAX_BATCH_SOURCE_BYTES: usize = 16 * 1024 * 1024;
pub(super) const MAX_ITEMS: usize = 32;
pub(super) const DEFAULT_SOURCE_WINDOW: usize = 3_072;
pub(super) const MAX_SOURCE_WINDOW: usize = 4_096;
pub(super) const SCALE_MAX_PATHS_PER_REQUEST: usize = 4_096;
pub(super) const SCALE_MAX_FILES: usize = 50_000;
pub(super) const SCALE_MAX_SOURCE_BYTES: usize = 5 * 1024 * 1024;
pub(super) const MAX_LIVE_DOCUMENTS: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct ServiceError {
    pub(super) code: &'static str,
    pub(super) message: &'static str,
}

impl ServiceError {
    pub(super) const fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, message }
    }
}

pub(super) fn success(id: Value, result: Value) -> Value {
    json!({ "protocol": PROTOCOL_VERSION, "id": id, "ok": true, "result": result })
}

pub(super) fn failure(id: Value, code: &'static str, message: &'static str) -> Value {
    json!({ "protocol": PROTOCOL_VERSION, "id": id, "ok": false, "error": { "code": code, "message": message } })
}

pub(super) fn valid_id(id: &Value) -> bool {
    id.as_u64().is_some()
        || id
            .as_str()
            .is_some_and(|value| !value.is_empty() && value.len() <= 64)
}

pub(super) fn required_path(request: &Value) -> Result<&str, ServiceError> {
    let path = request
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| ServiceError::new("invalid_request", "relative path is required"))?;
    validate_relative(path)
}

pub(super) fn validate_relative(path: &str) -> Result<&str, ServiceError> {
    code_outline::application::WorkspacePath::new(path.to_owned())
        .map(|_| path)
        .map_err(|_| {
            ServiceError::new(
                "invalid_path",
                "path is not a normalized relative workspace path",
            )
        })
}

pub(super) fn string_array(
    request: &Value,
    field: &str,
    max: usize,
) -> Result<Vec<String>, ServiceError> {
    let Some(value) = request.get(field) else {
        return Ok(Vec::new());
    };
    let array = value
        .as_array()
        .ok_or_else(|| ServiceError::new("invalid_request", "path list must be an array"))?;
    if array.len() > max {
        return Err(ServiceError::new(
            "request_too_large",
            "path list exceeds the request bound",
        ));
    }
    array
        .iter()
        .map(|value| {
            let path = value.as_str().ok_or_else(|| {
                ServiceError::new("invalid_request", "path list contains a non-string")
            })?;
            validate_relative(path).map(str::to_owned)
        })
        .collect()
}

pub(super) fn excluded_component(part: &str, is_file: bool) -> bool {
    let lower = part.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        ".git"
            | ".cache"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".ruff_cache"
            | ".gradle"
            | ".venv"
            | "venv"
            | ".tox"
            | "__pycache__"
            | "target"
            | "node_modules"
            | "bower_components"
            | "vendor"
            | "site-packages"
            | "pods"
            | "deriveddata"
            | ".next"
            | ".nuxt"
            | ".turbo"
            | ".svelte-kit"
            | ".angular"
            | "dist"
            | "build"
            | "coverage"
            | ".aws"
            | ".ssh"
    ) {
        return true;
    }
    if !is_file {
        return false;
    }
    lower.starts_with(".env")
        || matches!(
            lower.as_str(),
            ".npmrc" | ".pypirc" | ".netrc" | "id_rsa" | "id_ed25519"
        )
        || lower.contains("credential")
        || lower.contains("secret")
        || matches!(
            Path::new(&lower).extension().and_then(|ext| ext.to_str()),
            Some("pem" | "key" | "p12" | "pfx" | "crt" | "kdb")
        )
}

pub(super) fn line_at(source: &str, byte: usize) -> usize {
    let byte = byte.min(source.len());
    1 + source.as_bytes()[..byte]
        .iter()
        .filter(|value| **value == b'\n')
        .count()
}

pub(super) fn line_range_json(source: &str, start: usize, end: usize) -> Value {
    let end = end.min(source.len());
    let start_line = line_at(source, start);
    let end_line = if end > start {
        line_at(source, end - 1)
    } else {
        start_line
    };
    json!({ "start": start_line, "end": end_line })
}

/// Return a UTF-8-safe bounded source window with explicit truncation and continuation.
pub(super) fn source_window(
    source: &str,
    requested_start: usize,
    requested_end: usize,
    max_bytes: usize,
) -> Option<Value> {
    if requested_start > requested_end || requested_end > source.len() {
        return None;
    }
    let mut start = requested_start;
    while start < source.len() && !source.is_char_boundary(start) {
        start += 1;
    }
    let mut end = requested_end.min(source.len());
    while end > start && !source.is_char_boundary(end) {
        end -= 1;
    }
    if start > end {
        return None;
    }
    let mut truncated = false;
    if end.saturating_sub(start) > max_bytes {
        end = start.saturating_add(max_bytes);
        while end > start && !source.is_char_boundary(end) {
            end -= 1;
        }
        truncated = true;
    }
    Some(json!({
        "range": { "start": start, "end": end },
        "line_range": line_range_json(source, start, end),
        "text": &source[start..end],
        "truncated": truncated,
        "next_offset": if truncated { Some(end) } else { None },
    }))
}

pub(super) fn compact_snapshot(snapshot: code_outline::application::ApplicationSnapshot) -> Value {
    let opaque_count = snapshot.opaque_regions.len();
    let opaque_regions: Vec<_> = snapshot
        .opaque_regions
        .into_iter()
        .take(MAX_ITEMS)
        .map(|region| json!({ "range": region.range, "reason": region.reason }))
        .collect();
    json!({
        "document_id": snapshot.document_id.0,
        "revision": snapshot.revision.0,
        "observed_revision": snapshot.observed_revision.0,
        "language_id": snapshot.language_id,
        "source_bytes": snapshot.source_bytes,
        "observed_source_bytes": snapshot.observed_source_bytes,
        "observed_is_current": snapshot.observed_is_current,
        "backend": match snapshot.backend {
            SessionBackend::IncrementalCore => "incremental_core",
            SessionBackend::LegacyOutline => "outline_only",
        },
        "status": serde_json::to_value(snapshot.status).unwrap_or(Value::Null),
        "diagnostics": snapshot.diagnostics,
        "opaque_regions": opaque_regions,
        "opaque_regions_truncated": opaque_count > MAX_ITEMS,
        "work": snapshot.work,
    })
}

pub(super) fn minimal_edit(before: &str, after: &str) -> Result<Edit, ServiceError> {
    if before.len() > u32::MAX as usize || after.len() > u32::MAX as usize {
        return Err(ServiceError::new(
            "source_limit",
            "source range exceeds the edit protocol",
        ));
    }
    let left_bytes = before.as_bytes();
    let right_bytes = after.as_bytes();
    let common = left_bytes.len().min(right_bytes.len());
    let mut prefix = 0usize;
    while prefix + 8 <= common
        && left_bytes[prefix..prefix + 8] == right_bytes[prefix..prefix + 8]
    {
        prefix += 8;
    }
    while prefix < common && left_bytes[prefix] == right_bytes[prefix] {
        prefix += 1;
    }
    while prefix > 0 && (!before.is_char_boundary(prefix) || !after.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let max_suffix = common.saturating_sub(prefix);
    let mut suffix = 0usize;
    while suffix + 8 <= max_suffix
        && left_bytes[left_bytes.len() - suffix - 8..left_bytes.len() - suffix]
            == right_bytes[right_bytes.len() - suffix - 8..right_bytes.len() - suffix]
    {
        suffix += 8;
    }
    while suffix < max_suffix
        && left_bytes[left_bytes.len() - 1 - suffix]
            == right_bytes[right_bytes.len() - 1 - suffix]
    {
        suffix += 1;
    }
    while suffix > 0
        && (!before.is_char_boundary(before.len() - suffix)
            || !after.is_char_boundary(after.len() - suffix))
    {
        suffix -= 1;
    }
    let old_end = before.len() - suffix;
    let new_end = after.len() - suffix;
    let start = u32::try_from(prefix)
        .map_err(|_| ServiceError::new("source_limit", "edit range overflow"))?;
    let end = u32::try_from(old_end)
        .map_err(|_| ServiceError::new("source_limit", "edit range overflow"))?;
    Ok(Edit::new(start, end, after[prefix..new_end].to_owned()))
}
