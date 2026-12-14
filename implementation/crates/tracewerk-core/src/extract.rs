//! Runs the built-in adapters over the manifest sources of one workspace.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;

use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuilder};

use crate::adapters::junit::extract_junit;
use crate::adapters::markdown::extract_markdown_with_diagnostics;
use crate::adapters::text::extract_text;
use crate::adapters::yaml::extract_yaml;
use crate::adapters::{DeclaredField, Extraction};
use crate::error::{Diagnostic, E_IO, E_LONE_CR, E_MALFORMED_TOKEN, E_UTF8, Level, W_JUNIT_EMPTY};
use crate::intermediate::IntermediateFile;
use crate::manifest::{Manifest, SourceKind, SourceRoot};
use crate::model::{Requirement, Warning};
use crate::policy::{LoadedPolicy, PolicyOrigin, label, merge_policies, parse_policy};
use crate::policy_dir::resolve_policies_dir;
use crate::tokens::is_tracewerk_id;
use crate::walker::{SelectedFile, root_is_missing, select_files, validate_globs};

/// Stable OS identity of an opened file, so two names for one file compare equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    device: u64,
    inode: u64,
}

impl FileIdentity {
    /// Reads the identity from the open handle. `None` when the system cannot tell.
    pub fn of(file: &std::fs::File) -> Option<Self> {
        Self::from_metadata(&file.metadata().ok()?)
    }

    #[cfg(unix)]
    pub fn from_metadata(meta: &std::fs::Metadata) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        Some(FileIdentity {
            device: meta.dev(),
            inode: meta.ino(),
        })
    }

    #[cfg(not(unix))]
    pub fn from_metadata(_meta: &std::fs::Metadata) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractOutcome {
    /// `None` when any input error (exit 2) occurred.
    pub intermediate: Option<IntermediateFile>,
    /// Sorted canonically: input errors or one violation per malformed token, then warnings.
    pub diagnostics: Vec<Diagnostic>,
    pub exit_code: u8,
    /// Policy files whose ID has no requirement, sorted. Empty on exit 2.
    pub orphan_policies: Vec<PolicyOrigin>,
    /// On exit 2 only: the requirements that were read and merged before the errors, without
    /// those whose policy file failed to load (that file may hold the missing fields). Empty
    /// otherwise. `check` uses it to report `E_MISSING_RATIONALE` next to the input errors.
    pub readable_requirements: Vec<Requirement>,
    /// Identity of every matched source file, taken from the handle that was read.
    /// `None` marks a file whose identity is unknown.
    pub source_identities: Vec<Option<FileIdentity>>,
    /// Source kind recorded for each matched relative file path.
    pub source_kinds: BTreeMap<String, SourceKind>,
}

/// Reads one file and returns its text with the identity of the handle that was read.
fn read_text(file: &SelectedFile) -> Result<(String, Option<FileIdentity>), Diagnostic> {
    let mut bytes = Vec::new();
    let mut handle = file.open()?;
    let identity = FileIdentity::of(&handle);
    handle.read_to_end(&mut bytes).map_err(|e| {
        Diagnostic::error(
            E_IO,
            Some(&file.relative),
            None,
            format!("cannot read file: {e}"),
        )
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Diagnostic::error(
            E_UTF8,
            Some(&file.relative),
            None,
            "file is not valid UTF-8",
        )
    })?;
    match lone_cr_line(&text) {
        Some(line) => {
            let message = "lone CR line ending";
            Err(Diagnostic::error(
                E_LONE_CR,
                Some(&file.relative),
                Some(line),
                message,
            ))
        }
        None => Ok((text, identity)),
    }
}

/// 1-based line of the first `\r` that is not followed by `\n`, also at end of file.
pub(crate) fn lone_cr_line(text: &str) -> Option<u32> {
    let bytes = text.as_bytes();
    let lone = |(i, &b): (usize, &u8)| b == b'\r' && bytes.get(i + 1) != Some(&b'\n');
    let at = bytes.iter().enumerate().position(lone)?;
    let line = bytes[..at].iter().filter(|&&b| b == b'\n').count() + 1;
    Some(u32::try_from(line).unwrap_or(u32::MAX))
}

/// Parses the content without a workspace or source path.
fn run_adapter(kind: SourceKind, content: &str) -> (Extraction, Vec<Diagnostic>) {
    let result = match kind {
        SourceKind::Markdown => return extract_markdown_with_diagnostics("", content),
        SourceKind::Yaml => extract_yaml("", content),
        SourceKind::Text => return (extract_text("", content), Vec::new()),
        SourceKind::Junit => extract_junit("", content),
    };
    match result {
        Ok(records) => (records, Vec::new()),
        Err(errors) => (Extraction::default(), errors),
    }
}

struct ScannedFile {
    identity: Option<FileIdentity>,
    records: Extraction,
    errors: Vec<Diagnostic>,
    warning: Option<Diagnostic>,
}

fn scan_file(kind: SourceKind, file: &SelectedFile) -> Result<ScannedFile, Diagnostic> {
    let (content, identity) = read_text(file)?;
    let (mut records, mut errors) = run_adapter(kind, &content);
    let paths = records
        .requirements
        .iter_mut()
        .map(|record| &mut record.file)
        .chain(records.links.iter_mut().map(|record| &mut record.file))
        .chain(
            records
                .malformed_tokens
                .iter_mut()
                .map(|record| &mut record.file),
        )
        .chain(
            records
                .test_results
                .iter_mut()
                .map(|record| &mut record.file),
        )
        .chain(errors.iter_mut().filter_map(|error| error.file.as_mut()));
    for path in paths {
        path.clone_from(&file.relative);
    }
    let warning =
        (kind == SourceKind::Junit && errors.is_empty() && records.test_results.is_empty())
            .then(|| junit_empty(&file.relative, "JUnit report contains zero testcases"));
    Ok(ScannedFile {
        identity,
        records,
        errors,
        warning,
    })
}

pub(crate) fn scan_pool(workers: Option<usize>) -> Result<ThreadPool, Diagnostic> {
    let count = match workers {
        None | Some(0) => std::thread::available_parallelism().map_or(1, |count| count.get()),
        Some(count) => count,
    };
    if count > rayon::max_num_threads() {
        return Err(Diagnostic::error(
            E_IO,
            None,
            None,
            "scan worker count exceeds Rayon limit",
        ));
    }
    ThreadPoolBuilder::new()
        .num_threads(count)
        .build()
        .map_err(|error| {
            Diagnostic::error(
                E_IO,
                None,
                None,
                format!("cannot create scan worker pool: {error}"),
            )
        })
}

/// `true` only when the metadata lookup works and says directory. An entry whose lookup fails
/// (symlink loop, dangling link) or that is not a regular file (FIFO, socket) stays a candidate,
/// so `SelectedFile::open` can report it. A policy-named entry is never dropped silently.
fn is_directory(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// Reads and parses every `<HEX16>.toml` directly inside `policies_dir`, in name order.
///
/// A missing directory means no policies. Each file gets the checks of a source file, so a
/// symlink out of the workspace, bad UTF-8 or a lone CR is an error too.
fn load_policies(
    workspace: &Path,
    manifest: &Manifest,
    identities: &mut Vec<Option<FileIdentity>>,
) -> PolicyLoad {
    let mut load = PolicyLoad::default();
    let dir = match resolve_policies_dir(workspace, &manifest.policies_dir) {
        Ok(dir) => dir,
        Err(error) => {
            load.errors.push(error);
            return load;
        }
    };
    let entries = match fs::read_dir(&dir.path) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return load,
        Err(e) => {
            let message = format!("cannot read policies directory: {e}");
            load.errors
                .push(Diagnostic::error(E_IO, Some(&dir.relative), None, message));
            return load;
        }
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| !is_directory(&entry.path()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.strip_suffix(".toml").is_some_and(is_tracewerk_id))
        .collect();
    names.sort();
    for name in names {
        let file = SelectedFile {
            relative: label(&dir.relative, &name),
            absolute: dir.path.join(&name),
            workspace: dir.root.clone(),
        };
        let result = read_text(&file)
            .map_err(|error| vec![error])
            .and_then(|(text, identity)| {
                identities.push(identity);
                parse_policy(&text, &file.relative)
            });
        let id = name.trim_end_matches(".toml").to_string();
        match result {
            Ok(fields) => load.policies.push(LoadedPolicy {
                id,
                file: file.relative,
                fields,
            }),
            Err(found) => {
                load.failed_ids.insert(id);
                load.errors.extend(found);
            }
        }
    }
    load
}

/// Result of reading the policy files.
#[derive(Default)]
struct PolicyLoad {
    policies: Vec<LoadedPolicy>,
    errors: Vec<Diagnostic>,
    /// IDs of the policy files that could not be read or parsed.
    failed_ids: BTreeSet<String>,
}

fn junit_empty(file: &str, message: &str) -> Diagnostic {
    Diagnostic::warning(W_JUNIT_EMPTY, Some(file), None, message)
}

#[derive(Default)]
struct ScannedSource {
    files: Vec<Result<ScannedFile, Diagnostic>>,
    source_kinds: Vec<(String, SourceKind)>,
    errors: Vec<Diagnostic>,
    warnings: Vec<Diagnostic>,
}

fn scan_source(workspace: &Path, source: &SourceRoot) -> ScannedSource {
    let mut scanned = ScannedSource::default();
    let is_junit = source.kind == SourceKind::Junit;
    if is_junit && root_is_missing(workspace, source) {
        // A missing root skips the walk, so the globs are checked here.
        match validate_globs(source) {
            Ok(()) => scanned.warnings.push(junit_empty(
                &source.root,
                "junit source root does not exist",
            )),
            Err(error) => scanned.errors.push(error),
        }
        return scanned;
    }
    let selection = select_files(workspace, source);
    if is_junit && selection.files.is_empty() && selection.errors.is_empty() {
        scanned.warnings.push(junit_empty(
            &source.root,
            "junit include globs match zero files",
        ));
    }
    scanned.errors = selection.errors;
    scanned.source_kinds = selection
        .files
        .iter()
        .map(|file| (file.relative.clone(), source.kind))
        .collect();
    scanned.files = selection
        .files
        .into_par_iter()
        .map(|file| scan_file(source.kind, &file))
        .collect();
    scanned
}

/// Runs the Markdown, YAML, text and JUnit adapters, then merges the policy files.
///
/// A `junit` source with a missing root, zero matched files or a report with zero testcases
/// gives a `W_JUNIT_EMPTY` warning. A warning never changes the exit code.
pub fn extract_workspace(workspace: &Path, manifest: &Manifest) -> ExtractOutcome {
    extract_workspace_with_workers(workspace, manifest, None)
}

/// Extracts with the requested number of scan workers. Zero or absent uses all available cores.
pub fn extract_workspace_with_workers(
    workspace: &Path,
    manifest: &Manifest,
    workers: Option<usize>,
) -> ExtractOutcome {
    match scan_pool(workers) {
        Ok(pool) => extract_workspace_in_pool(workspace, manifest, &pool),
        Err(error) => ExtractOutcome {
            intermediate: None,
            diagnostics: vec![error],
            exit_code: 2,
            orphan_policies: Vec::new(),
            readable_requirements: Vec::new(),
            source_identities: Vec::new(),
            source_kinds: BTreeMap::new(),
        },
    }
}

pub(crate) fn extract_workspace_in_pool(
    workspace: &Path,
    manifest: &Manifest,
    pool: &ThreadPool,
) -> ExtractOutcome {
    let mut intermediate = IntermediateFile::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut source_identities = Vec::new();
    let mut source_kinds = BTreeMap::new();
    let mut declared: BTreeSet<(usize, DeclaredField)> = BTreeSet::new();
    let sources: Vec<_> = pool.install(|| {
        manifest
            .sources
            .par_iter()
            .map(|source| scan_source(workspace, source))
            .collect()
    });
    // Both indexed collections retain manifest and walker order.
    for source in sources {
        errors.extend(source.errors);
        warnings.extend(source.warnings);
        for (relative, kind) in source.source_kinds {
            source_kinds.insert(relative, kind);
        }
        for result in source.files {
            let ScannedFile {
                identity,
                records,
                errors: file_errors,
                warning,
            } = match result {
                Ok(scanned) => scanned,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            source_identities.push(identity);
            warnings.extend(warning);
            errors.extend(file_errors);
            // Re-index into the requirements of all sources together.
            let base = intermediate.requirements.len();
            declared.extend(records.declared.iter().map(|&(i, field)| (base + i, field)));
            intermediate.absorb(records);
        }
    }
    warnings.sort();
    warnings.dedup();
    let PolicyLoad {
        policies,
        errors: policy_errors,
        failed_ids,
    } = load_policies(workspace, manifest, &mut source_identities);
    errors.extend(policy_errors);
    errors.extend(merge_policies(
        &mut intermediate.requirements,
        &policies,
        &declared,
    ));
    if !errors.is_empty() {
        errors.sort();
        let diagnostics = [errors, warnings].concat();
        let mut readable_requirements = intermediate.requirements;
        readable_requirements.retain(|r| !failed_ids.contains(&r.id));
        return ExtractOutcome {
            intermediate: None,
            diagnostics,
            exit_code: 2,
            orphan_policies: Vec::new(),
            readable_requirements,
            source_identities,
            source_kinds: BTreeMap::new(),
        };
    }
    let mut orphan_policies = Vec::new();
    if !policies.is_empty() {
        let defined: BTreeSet<&str> = intermediate
            .requirements
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        orphan_policies.extend(
            policies
                .into_iter()
                .filter(|p| !defined.contains(p.id.as_str()))
                .map(|p| PolicyOrigin {
                    id: p.id,
                    file: p.file,
                }),
        );
        orphan_policies.sort();
    }
    intermediate.warnings = warnings.iter().map(to_warning).collect();
    intermediate.canonicalize_with_pool(Some(pool));
    let mut diagnostics: Vec<Diagnostic> = intermediate
        .malformed_tokens
        .iter()
        .map(|token| {
            let message = format!("malformed trace token \"{}\"", token.raw);
            Diagnostic::error(
                E_MALFORMED_TOKEN,
                Some(&token.file),
                Some(token.line),
                message,
            )
        })
        .collect();
    let exit_code = u8::from(!diagnostics.is_empty());
    diagnostics.extend(warnings);
    ExtractOutcome {
        intermediate: Some(intermediate),
        diagnostics,
        exit_code,
        orphan_policies,
        readable_requirements: Vec::new(),
        source_identities,
        source_kinds,
    }
}

fn to_warning(diagnostic: &Diagnostic) -> Warning {
    debug_assert_eq!(diagnostic.level, Level::Warning);
    Warning {
        code: diagnostic.code.to_string(),
        file: diagnostic.file.clone().unwrap_or_default(),
        message: diagnostic.message.clone(),
    }
}

#[cfg(test)]
mod tests;
