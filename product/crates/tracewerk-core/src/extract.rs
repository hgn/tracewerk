//! Runs the built-in adapters over the manifest sources of one workspace.

use std::io::Read;
use std::path::Path;

use crate::adapters::text::extract_text;
use crate::error::{Diagnostic, E_IO, E_LONE_CR, E_MALFORMED_TOKEN, E_UTF8};
use crate::intermediate::IntermediateFile;
use crate::manifest::{Manifest, SourceKind};
use crate::walker::select_files;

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

/// Only `text` sources are supported so far. Other kinds are skipped.
pub fn extract_workspace(workspace: &Path, manifest: &Manifest) -> ExtractOutcome {
    let mut intermediate = IntermediateFile::new();
    let mut errors = Vec::new();
    let mut source_identities = Vec::new();
    for source in manifest
        .sources
        .iter()
        .filter(|s| s.kind == SourceKind::Text)
    {
        let selection = select_files(workspace, source);
        errors.extend(selection.errors);
        for file in &selection.files {
            match read_text(file) {
                Ok((content, identity)) => {
                    source_identities.push(identity);
                    intermediate.absorb(extract_text(&file.relative, &content));
                }
                Err(error) => errors.push(error),
            }
        }
    }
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
