//! Bounded versioned out-of-tree generated-package loader (Grammar-dev).
//!
//! A package root is a directory of child package directories. Each package
//! directory contains `package.meta`, `grammar.gr`, `package.pkg` and an
//! optional `queries.txt` (`<name>\t<query text>` per line). The loader
//! validates the versioned metadata, grammar, package manifest and query text
//! at discovery, then builds immutable parser artifacts lazily only for
//! packages that are actually used. No arbitrary code ABI or runtime download
//! is involved; loaded packages are immutable data snapshots and can be
//! re-discovered after updating files in the same engine binary.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;

use crate::engine::frontend::Frontend;
use crate::engine::grammar::Grammar;
use crate::engine::grammar::codegen::resolve_package;
use crate::engine::grammar::lr::{TableAlgorithm, build_table};
use crate::engine::grammar::package::AutomaticSemicolonSpec;
use crate::engine::grammar::parse_grammar_annotated;
use crate::engine::grammar::semantics::{build_package_artifacts, build_package_spec};
use crate::engine::query_text::CompiledQuery;
use crate::engine::registry;
use crate::engine::schema::{LanguageSpec, validate_spec};

mod format;
mod frontend;
mod static_data;
pub use format::validate_package_metadata;
use format::{PackageMeta, parse_meta, valid_identifier};
use frontend::PackageFrontend;
use static_data::{OwnedPackageData, package_data};

pub const PACKAGE_FORMAT_VERSION: u32 = 1;
pub const PACKAGE_META_FILE: &str = "package.meta";
pub const PACKAGE_GRAMMAR_FILE: &str = "grammar.gr";
pub const PACKAGE_MANIFEST_FILE: &str = "package.pkg";
pub const PACKAGE_QUERIES_FILE: &str = "queries.txt";

/// Bounded loader limits. Package data beyond these limits is rejected
/// deterministically without affecting sibling packages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackageLoadLimits {
    /// Maximum number of package directories validated. If more candidates
    /// exist, the first paths in sorted order are validated and one overflow
    /// error is returned.
    pub max_packages: usize,
    pub max_metadata_bytes: usize,
    pub max_grammar_bytes: usize,
    pub max_manifest_bytes: usize,
    pub max_queries_bytes: usize,
    pub max_queries: usize,
}

impl Default for PackageLoadLimits {
    fn default() -> Self {
        Self {
            max_packages: 64,
            max_metadata_bytes: 4 * 1024,
            max_grammar_bytes: 1024 * 1024,
            max_manifest_bytes: 1024 * 1024,
            max_queries_bytes: 256 * 1024,
            max_queries: 64,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageLoadError {
    pub package: String,
    pub message: String,
}

impl PackageLoadError {
    fn new(package: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            package: package.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for PackageLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.package, self.message)
    }
}

impl std::error::Error for PackageLoadError {}

#[derive(Clone, Debug)]
pub struct PackageQuery {
    name: String,
    source: String,
    compiled: CompiledQuery,
}

impl PackageQuery {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub const fn compiled(&self) -> &CompiledQuery {
        &self.compiled
    }
}

struct ValidatedPackage {
    meta: PackageMeta,
    base: &'static dyn Frontend,
    spec: &'static LanguageSpec,
    grammar: Grammar,
    package: OwnedPackageData,
    automatic_semicolon: Option<AutomaticSemicolonSpec>,
    algorithm: TableAlgorithm,
    queries: Vec<PackageQuery>,
    compiled: OnceLock<Result<PackageFrontend, String>>,
}

impl ValidatedPackage {
    fn compile(&self) -> Result<&PackageFrontend, String> {
        self.compiled
            .get_or_init(|| self.compile_once())
            .as_ref()
            .map_err(Clone::clone)
    }

    fn compile_once(&self) -> Result<PackageFrontend, String> {
        let table = build_table(&self.grammar, self.algorithm)
            .map_err(|diagnostics| format_package_diagnostics(&diagnostics))?;
        let terminal_names: Vec<&str> = self.grammar.terminals.iter().map(String::as_str).collect();
        let grammar_meta = crate::engine::grammar::GrammarMetadata {
            name: &self.grammar.name,
            version: self.grammar.version,
            start: self.grammar.start,
            production_count: self.grammar.productions.len(),
            grammar_digest: self.grammar.grammar_digest,
            terminals: &terminal_names,
        };
        let artifacts = build_package_artifacts(
            self.base.spec(),
            &grammar_meta,
            table,
            &self.package,
            self.automatic_semicolon,
        );
        Ok(PackageFrontend::new(artifacts, self.base))
    }
}

pub struct PackageEntry {
    inner: ValidatedPackage,
}

impl PackageEntry {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.inner.meta.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.inner.meta.name
    }

    #[must_use]
    pub fn base_id(&self) -> &str {
        &self.inner.meta.base
    }

    #[must_use]
    pub const fn format_version(&self) -> u32 {
        PACKAGE_FORMAT_VERSION
    }

    #[must_use]
    pub const fn data_version(&self) -> u32 {
        self.inner.meta.data_version
    }

    #[must_use]
    pub const fn spec(&self) -> &'static LanguageSpec {
        self.inner.spec
    }

    #[must_use]
    pub fn queries(&self) -> &[PackageQuery] {
        &self.inner.queries
    }

    #[must_use]
    pub fn is_compiled(&self) -> bool {
        self.inner.compiled.get().is_some()
    }

    /// Build (once) and return the immutable package frontend.
    pub fn frontend(&self) -> Result<&dyn Frontend, PackageLoadError> {
        self.inner
            .compile()
            .map(|frontend| frontend as &dyn Frontend)
            .map_err(|message| PackageLoadError::new(self.id().to_owned(), message))
    }
}

pub struct PackageRegistry {
    packages: Vec<PackageEntry>,
    errors: Vec<PackageLoadError>,
}

impl PackageRegistry {
    /// Discover and validate packages under an explicit package root.
    #[must_use]
    pub fn discover(root: &Path) -> Self {
        Self::discover_with_limits(root, PackageLoadLimits::default())
    }

    #[must_use]
    pub fn discover_with_limits(root: &Path, limits: PackageLoadLimits) -> Self {
        let mut packages = Vec::new();
        let mut errors = Vec::new();
        let entries = match std::fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) => {
                errors.push(PackageLoadError::new(
                    root.display().to_string(),
                    format!("package root unreadable: {error}"),
                ));
                return Self { packages, errors };
            }
        };
        let mut directories = BTreeSet::new();
        let mut package_limit_exceeded = false;
        for entry in entries.filter_map(Result::ok) {
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let directory = entry.path();
            if !directory.join(PACKAGE_META_FILE).is_file() {
                continue;
            }
            directories.insert(directory);
            if directories.len() > limits.max_packages {
                directories.pop_last();
                package_limit_exceeded = true;
            }
        }
        let mut seen_ids = BTreeSet::new();
        for directory in directories {
            match load_package(&directory, &limits) {
                Ok(entry) => {
                    let id = entry.id().to_owned();
                    if registry::find(&id).is_some() {
                        errors.push(PackageLoadError::new(
                            id,
                            "package id conflicts with a built-in frontend",
                        ));
                    } else if !seen_ids.insert(id.clone()) {
                        errors.push(PackageLoadError::new(
                            id,
                            "duplicate package id in package root",
                        ));
                    } else {
                        packages.push(entry);
                    }
                }
                Err(error) => errors.push(error),
            }
        }
        if package_limit_exceeded {
            errors.push(PackageLoadError::new(
                root.display().to_string(),
                format!("package limit {} exceeded", limits.max_packages),
            ));
        }
        packages.sort_by(|left, right| left.id().cmp(right.id()));
        Self { packages, errors }
    }

    #[must_use]
    pub fn packages(&self) -> &[PackageEntry] {
        &self.packages
    }

    #[must_use]
    pub fn errors(&self) -> &[PackageLoadError] {
        &self.errors
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&PackageEntry> {
        self.packages.iter().find(|entry| entry.id() == id)
    }
}

fn load_package(
    directory: &Path,
    limits: &PackageLoadLimits,
) -> Result<PackageEntry, PackageLoadError> {
    let label = directory
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| directory.display().to_string());
    let meta_source = read_limited(directory, PACKAGE_META_FILE, limits.max_metadata_bytes)
        .map_err(|message| PackageLoadError::new(label.clone(), message))?;
    let meta = parse_meta(&meta_source)
        .map_err(|message| PackageLoadError::new(label.clone(), message))?;
    let base = registry::find(&meta.base).ok_or_else(|| {
        PackageLoadError::new(
            label.clone(),
            format!("unknown base frontend '{}'", meta.base),
        )
    })?;
    let base_spec = base.spec();
    if validate_spec(base_spec).into_result().is_err() {
        return Err(PackageLoadError::new(
            label,
            format!("base frontend '{}' has an invalid spec", meta.base),
        ));
    }
    let grammar_source = read_limited(directory, PACKAGE_GRAMMAR_FILE, limits.max_grammar_bytes)
        .map_err(|message| PackageLoadError::new(label.clone(), message))?;
    let (grammar, annotations) =
        parse_grammar_annotated(&grammar_source).map_err(|diagnostics: Vec<_>| {
            PackageLoadError::new(
                label.clone(),
                format!("grammar: {}", format_package_diagnostics(&diagnostics)),
            )
        })?;
    let manifest_source = read_limited(directory, PACKAGE_MANIFEST_FILE, limits.max_manifest_bytes)
        .map_err(|message| PackageLoadError::new(label.clone(), message))?;
    let resolved = resolve_package(&manifest_source, &grammar, &annotations, base_spec).map_err(
        |diagnostics: Vec<String>| {
            PackageLoadError::new(
                label.clone(),
                format!("package manifest: {}", diagnostics.join("; ")),
            )
        },
    )?;
    if resolved.id != meta.id {
        return Err(PackageLoadError::new(
            label,
            format!(
                "package.meta id '{}' does not match manifest package-id '{}'",
                meta.id, resolved.id
            ),
        ));
    }
    let (package, automatic_semicolon) = package_data(resolved);
    let spec = build_package_spec(base_spec, &package);
    validate_spec(spec)
        .into_result()
        .map_err(|errors| PackageLoadError::new(label.clone(), format!("schema: {errors:?}")))?;
    let queries = load_queries(directory, spec, limits)
        .map_err(|message| PackageLoadError::new(label.clone(), message))?;
    let algorithm = meta.algorithm;
    Ok(PackageEntry {
        inner: ValidatedPackage {
            meta,
            base,
            spec,
            grammar,
            package,
            automatic_semicolon,
            algorithm,
            queries,
            compiled: OnceLock::new(),
        },
    })
}

fn load_queries(
    directory: &Path,
    spec: &'static LanguageSpec,
    limits: &PackageLoadLimits,
) -> Result<Vec<PackageQuery>, String> {
    let path = directory.join(PACKAGE_QUERIES_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let source = read_limited(directory, PACKAGE_QUERIES_FILE, limits.max_queries_bytes)?;
    let mut queries = Vec::new();
    let mut names = BTreeSet::new();
    for (line_index, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, query)) = line.split_once('\t') else {
            return Err(format!(
                "queries: line {} must be '<name>\\t<query text>'",
                line_index + 1
            ));
        };
        let name = name.trim();
        let query = query.trim();
        if !valid_identifier(name) {
            return Err(format!(
                "queries: line {} has invalid query name '{name}'",
                line_index + 1
            ));
        }
        if !names.insert(name.to_owned()) {
            return Err(format!("queries: duplicate query name '{name}'"));
        }
        if queries.len() >= limits.max_queries {
            return Err(format!("queries: limit {} exceeded", limits.max_queries));
        }
        let compiled = CompiledQuery::compile(spec, query)
            .map_err(|error| format!("queries: line {} ('{name}'): {error:?}", line_index + 1))?;
        queries.push(PackageQuery {
            name: name.to_owned(),
            source: query.to_owned(),
            compiled,
        });
    }
    Ok(queries)
}

fn read_limited(directory: &Path, file: &str, limit: usize) -> Result<String, String> {
    let path = directory.join(file);
    let metadata = std::fs::symlink_metadata(&path).map_err(|error| format!("{file}: {error}"))?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err(format!("{file}: expected a regular file"));
    }
    let length = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
    if length > limit {
        return Err(format!("{file}: {length} bytes exceeds limit {limit}"));
    }
    let bytes = std::fs::read(&path).map_err(|error| format!("{file}: {error}"))?;
    if bytes.len() > limit {
        return Err(format!(
            "{file}: {} bytes exceeds limit {limit}",
            bytes.len()
        ));
    }
    String::from_utf8(bytes).map_err(|_| format!("{file}: not valid UTF-8"))
}

fn format_package_diagnostics(diagnostics: &[crate::engine::grammar::GrammarDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            if diagnostic.line == 0 {
                diagnostic.message.clone()
            } else {
                format!("line {}: {}", diagnostic.line, diagnostic.message)
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}
