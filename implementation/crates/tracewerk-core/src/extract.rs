//! Runs the built-in adapters over the manifest sources of one workspace.

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;

use crate::adapters::markdown::extract_markdown;
use crate::adapters::text::extract_text;
use crate::adapters::yaml::extract_yaml;
use crate::adapters::{DeclaredField, Extraction};
use crate::error::{Diagnostic, E_IO, E_LONE_CR, E_MALFORMED_TOKEN, E_UTF8};
use crate::intermediate::IntermediateFile;
use crate::manifest::{Manifest, SourceKind};
use crate::policy::{LoadedPolicy, label, merge_policies, parse_policy};
use crate::policy_dir::resolve_policies_dir;
use crate::tokens::is_tracewerk_id;
use crate::walker::{SelectedFile, select_files};

/// Stable OS identity of an opened file, so two names for one file compare equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    device: u64,
    inode: u64,
}

impl FileIdentity {
    /// Reads the identity from the open handle. `None` when the system cannot tell.
    #[cfg(unix)]
    pub fn of(file: &std::fs::File) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata().ok()?;
        Some(FileIdentity {
            device: meta.dev(),
            inode: meta.ino(),
        })
    }

    #[cfg(not(unix))]
    pub fn of(_file: &std::fs::File) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractOutcome {
    /// `None` when any input error (exit 2) occurred.
    pub intermediate: Option<IntermediateFile>,
    /// Sorted canonically: input errors, or one violation per malformed token.
    pub diagnostics: Vec<Diagnostic>,
    pub exit_code: u8,
    /// Identity of every matched source file, taken from the handle that was read.
    /// `None` marks a file whose identity is unknown.
    pub source_identities: Vec<Option<FileIdentity>>,
}

/// Reads one file and returns its text with the identity of the handle that was read.
fn read_text(
    file: &crate::walker::SelectedFile,
) -> Result<(String, Option<FileIdentity>), Diagnostic> {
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
fn lone_cr_line(text: &str) -> Option<u32> {
    let bytes = text.as_bytes();
    let lone = |(i, &b): (usize, &u8)| b == b'\r' && bytes.get(i + 1) != Some(&b'\n');
    let at = bytes.iter().enumerate().position(lone)?;
    let line = bytes[..at].iter().filter(|&&b| b == b'\n').count() + 1;
    Some(u32::try_from(line).unwrap_or(u32::MAX))
}

/// Runs the adapter of `kind`. `junit` sources are not read yet.
fn run_adapter(
    kind: SourceKind,
    relative: &str,
    content: &str,
) -> Result<Extraction, Vec<Diagnostic>> {
    match kind {
        SourceKind::Markdown => extract_markdown(relative, content),
        SourceKind::Yaml => extract_yaml(relative, content),
        SourceKind::Text | SourceKind::Junit => Ok(extract_text(relative, content)),
    }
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
) -> (Vec<LoadedPolicy>, Vec<Diagnostic>) {
    let dir = match resolve_policies_dir(workspace, &manifest.policies_dir) {
        Ok(dir) => dir,
        Err(error) => return (Vec::new(), vec![error]),
    };
    let entries = match fs::read_dir(&dir.path) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return (Vec::new(), Vec::new()),
        Err(e) => {
            let message = format!("cannot read policies directory: {e}");
            let error = Diagnostic::error(E_IO, Some(&dir.relative), None, message);
            return (Vec::new(), vec![error]);
        }
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| !is_directory(&entry.path()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.strip_suffix(".toml").is_some_and(is_tracewerk_id))
        .collect();
    names.sort();
    let (mut policies, mut errors) = (Vec::new(), Vec::new());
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
        match result {
            Ok(fields) => policies.push(LoadedPolicy {
                id: name.trim_end_matches(".toml").to_string(),
                file: file.relative,
                fields,
            }),
            Err(found) => errors.extend(found),
        }
    }
    (policies, errors)
}

/// Runs the Markdown, YAML and text adapters, then merges the policy files.
/// `junit` sources are skipped.
pub fn extract_workspace(workspace: &Path, manifest: &Manifest) -> ExtractOutcome {
    let mut intermediate = IntermediateFile::new();
    let mut errors = Vec::new();
    let mut source_identities = Vec::new();
    let mut declared: BTreeSet<(usize, DeclaredField)> = BTreeSet::new();
    for source in manifest
        .sources
        .iter()
        .filter(|s| s.kind != SourceKind::Junit)
    {
        let selection = select_files(workspace, source);
        errors.extend(selection.errors);
        for file in &selection.files {
            match read_text(file) {
                Ok((content, identity)) => {
                    source_identities.push(identity);
                    match run_adapter(source.kind, &file.relative, &content) {
                        Ok(extraction) => {
                            // Re-index into the requirements of all sources together.
                            let base = intermediate.requirements.len();
                            declared.extend(
                                extraction
                                    .declared
                                    .iter()
                                    .map(|&(i, field)| (base + i, field)),
                            );
                            intermediate.absorb(extraction);
                        }
                        Err(found) => errors.extend(found),
                    }
                }
                Err(error) => errors.push(error),
            }
        }
    }
    let (policies, policy_errors) = load_policies(workspace, manifest, &mut source_identities);
    errors.extend(policy_errors);
    errors.extend(merge_policies(
        &mut intermediate.requirements,
        &policies,
        &declared,
    ));
    if !errors.is_empty() {
        errors.sort();
        let diagnostics = errors;
        return ExtractOutcome {
            intermediate: None,
            diagnostics,
            exit_code: 2,
            source_identities,
        };
    }
    intermediate.canonicalize();
    let diagnostics: Vec<Diagnostic> = intermediate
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
    ExtractOutcome {
        intermediate: Some(intermediate),
        diagnostics,
        exit_code,
        source_identities,
    }
}
