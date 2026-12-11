//! Source root file selection inside the workspace boundary.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use globset::{Glob, GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
use walkdir::{DirEntry, WalkDir};

use crate::error::{Diagnostic, E_IO, E_SYMLINK_LOOP, E_WORKSPACE_ESCAPE};
use crate::manifest::SourceRoot;

/// `ErrorKind::FilesystemLoop` is not stable at MSRV 1.85, so compare the raw OS code.
#[cfg(target_os = "linux")]
const ELOOP: i32 = 40;
#[cfg(not(target_os = "linux"))]
const ELOOP: i32 = 62;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedFile {
    /// Workspace-relative path with `/` separators.
    pub relative: String,
    pub absolute: PathBuf,
    /// Canonical workspace root the file must stay inside.
    pub workspace: PathBuf,
}

#[derive(Debug, Default)]
pub struct Selection {
    pub files: Vec<SelectedFile>,
    pub errors: Vec<Diagnostic>,
}

impl SelectedFile {
    /// Opens the file and checks the opened handle, not the path, stays inside the workspace.
    ///
    /// Selection ran earlier, so the path may have been swapped for a symlink since then.
    pub fn open(&self) -> Result<fs::File, Diagnostic> {
        let fail = |e: &io::Error| {
            if is_loop(e) {
                symlink_loop(&self.relative)
            } else {
                io_error(&self.relative, "read file", e)
            }
        };
        let file = open_no_block(&self.absolute).map_err(|e| fail(&e))?;
        // Only a regular file may be read. A FIFO, socket or device can block a read forever.
        // The check uses the open handle, so it also covers a symlink to such a file.
        let regular = file.metadata().map_err(|e| fail(&e))?.is_file();
        if !regular {
            let message = "not a regular file";
            return Err(Diagnostic::error(E_IO, Some(&self.relative), None, message));
        }
        let resolved = opened_path(&file, &self.absolute).map_err(|e| fail(&e))?;
        if resolved.starts_with(&self.workspace) {
            Ok(file)
        } else {
            Err(escape(&self.relative))
        }
    }
}

/// `O_NONBLOCK` per Linux architecture. The `libc` crate is not a direct dependency.
#[cfg(any(target_os = "linux", target_os = "android"))]
const O_NONBLOCK: i32 = if cfg!(any(target_arch = "mips", target_arch = "mips64")) {
    0x80
} else if cfg!(any(target_arch = "sparc", target_arch = "sparc64")) {
    0x4000
} else {
    0o4000
};
#[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
const O_NONBLOCK: i32 = 0x4;

/// Opens `path` for reading without ever blocking in `open`. Opening a FIFO read-only with
/// `O_NONBLOCK` returns at once, and reads of a regular file ignore the flag.
#[cfg(unix)]
fn open_no_block(path: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
}

#[cfg(not(unix))]
fn open_no_block(path: &Path) -> io::Result<fs::File> {
    fs::File::open(path)
}

/// Where the open handle really points. Linux reads it from the handle, so a later swap of
/// the path cannot change the answer. Other systems fall back to resolving the path.
#[cfg(target_os = "linux")]
fn opened_path(file: &fs::File, _path: &Path) -> io::Result<PathBuf> {
    use std::os::fd::AsRawFd;
    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

#[cfg(not(target_os = "linux"))]
fn opened_path(_file: &fs::File, path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

struct Globs {
    include: GlobSet,
    exclude: GlobSet,
    /// One matcher per exclude pattern that names a whole directory subtree.
    subtree: Vec<GlobMatcher>,
}

impl Globs {
    /// Matches the native path, so raw bytes are kept and never go through a lossy conversion.
    fn matches(&self, relative_to_root: &Path) -> bool {
        self.include.is_match(relative_to_root) && !self.exclude.is_match(relative_to_root)
    }
}

/// `path` below `base`, or the empty path when it is not below `base`.
fn under<'a>(path: &'a Path, base: &Path) -> &'a Path {
    path.strip_prefix(base).unwrap_or(Path::new(""))
}

/// Path with `/` separators. `None` when any component is not valid UTF-8.
fn slash_utf8(path: &Path) -> Option<String> {
    let parts: Option<Vec<_>> = path.components().map(|c| c.as_os_str().to_str()).collect();
    parts.map(|parts| parts.join("/"))
}

/// Text for a diagnostic. Bytes that are not valid UTF-8 show as `\xNN`, so two different
/// invalid names never look the same and never look like a name with U+FFFD.
fn display_path(path: &Path) -> String {
    if let Some(text) = slash_utf8(path) {
        return text;
    }
    let parts: Vec<String> = path
        .components()
        .map(|c| {
            let mut text = String::new();
            for chunk in c.as_os_str().as_encoded_bytes().utf8_chunks() {
                text.push_str(chunk.valid());
                for byte in chunk.invalid() {
                    text.push_str(&format!("\\x{byte:02X}"));
                }
            }
            text
        })
        .collect();
    parts.join("/")
}

fn not_utf8(path: &Path) -> Diagnostic {
    let message =
        "path is not valid UTF-8, so it cannot be reported (invalid bytes shown as \\xNN)";
    Diagnostic::error(E_IO, Some(&display_path(path)), None, message)
}

fn bad_glob(source: &SourceRoot, pattern: &str, e: &globset::Error) -> Diagnostic {
    let message = format!(
        "source \"{}\" has invalid glob \"{pattern}\": {e}",
        source.name
    );
    Diagnostic::error(
        crate::error::E_MANIFEST,
        Some("tracewerk.toml"),
        None,
        message,
    )
}

fn build_glob(source: &SourceRoot, pattern: &str) -> Result<Glob, Diagnostic> {
    let builder = GlobBuilder::new(pattern).literal_separator(true).build();
    builder.map_err(|e| bad_glob(source, pattern, &e))
}

fn build_set(source: &SourceRoot, patterns: &[String]) -> Result<GlobSet, Diagnostic> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(build_glob(source, pattern)?);
    }
    builder.build().map_err(|e| bad_glob(source, "", &e))
}

/// Matchers for exclude patterns that cover a whole directory subtree. Only `**` and
/// `<prefix>/**` match files at any depth below a directory. Single-segment patterns such as
/// `*`, `locked` or `locked/*` do not exclude deeper files, so they are not subtree patterns.
fn build_subtree_matchers(
    source: &SourceRoot,
    patterns: &[String],
) -> Result<Vec<GlobMatcher>, Diagnostic> {
    let mut matchers = Vec::new();
    for pattern in patterns {
        let prefix = pattern.strip_suffix("/**").filter(|dir| !dir.is_empty());
        if pattern != "**" && prefix.is_none() {
            continue;
        }
        // The full pattern covers directories below the prefix. The prefix covers the directory.
        matchers.push(build_glob(source, pattern)?.compile_matcher());
        if let Some(dir) = prefix {
            matchers.push(build_glob(source, dir)?.compile_matcher());
        }
    }
    Ok(matchers)
}

fn build_globs(source: &SourceRoot) -> Result<Globs, Diagnostic> {
    Ok(Globs {
        include: build_set(source, &source.include)?,
        exclude: build_set(source, &source.exclude)?,
        subtree: build_subtree_matchers(source, &source.exclude)?,
    })
}

fn io_error(file: &str, what: &str, error: &io::Error) -> Diagnostic {
    Diagnostic::error(E_IO, Some(file), None, format!("cannot {what}: {error}"))
}

fn escape(file: &str) -> Diagnostic {
    let message = "path resolves outside the workspace";
    Diagnostic::error(E_WORKSPACE_ESCAPE, Some(file), None, message)
}

fn symlink_loop(file: &str) -> Diagnostic {
    Diagnostic::error(E_SYMLINK_LOOP, Some(file), None, "symlink loop detected")
}

fn is_loop(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ELOOP)
}

/// Resolves the root and checks that it stays inside the workspace.
fn resolve_root(workspace: &Path, source: &SourceRoot) -> Result<(PathBuf, PathBuf), Diagnostic> {
    let ws = fs::canonicalize(workspace)
        .map_err(|e| io_error(&display_path(workspace), "resolve workspace", &e))?;
    let root = fs::canonicalize(ws.join(&source.root)).map_err(|e| {
        if is_loop(&e) {
            symlink_loop(&source.root)
        } else {
            io_error(&source.root, "resolve source root", &e)
        }
    })?;
    if !root.starts_with(&ws) {
        return Err(escape(&source.root));
    }
    if !root.is_dir() {
        let message = "source root is not a directory";
        return Err(Diagnostic::error(E_IO, Some(&source.root), None, message));
    }
    Ok((ws, root))
}

/// Checks the glob syntax of `source` without touching the file system.
pub fn validate_globs(source: &SourceRoot) -> Result<(), Diagnostic> {
    build_globs(source).map(|_| ())
}

/// `true` when the root of `source` does not exist and its path stays inside the workspace.
///
/// A path with `..` components is allowed when it never leaves the workspace, such as
/// `artifacts/../reports`. An absolute root, a root that leaves the workspace and a root
/// that exists (also a dangling symlink) are not missing: `select_files` reports them.
pub fn root_is_missing(workspace: &Path, source: &SourceRoot) -> bool {
    let Ok(ws) = fs::canonicalize(workspace) else {
        return false;
    };
    let mut depth = 0usize;
    for part in Path::new(&source.root).components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::ParentDir => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return false,
            },
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    let full = ws.join(&source.root);
    if !fs::symlink_metadata(&full).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return false;
    }
    // The nearest existing ancestor must be inside the workspace, also after symlinks.
    full.ancestors()
        .skip(1)
        .find_map(|ancestor| fs::canonicalize(ancestor).ok())
        .is_some_and(|ancestor| ancestor.starts_with(&ws))
}

/// Checks one symlink entry. Returns false when the entry must not be used or entered.
fn symlink_is_safe(
    entry: &DirEntry,
    ws: &Path,
    relative: &str,
    errors: &mut Vec<Diagnostic>,
) -> bool {
    match fs::canonicalize(entry.path()) {
        Ok(target) if target.starts_with(ws) => true,
        Ok(_) => {
            errors.push(escape(relative));
            false
        }
        Err(e) if is_loop(&e) => {
            errors.push(symlink_loop(relative));
            false
        }
        Err(e) => {
            errors.push(io_error(relative, "resolve symlink", &e));
            false
        }
    }
}

/// An unreadable directory hides every file below it, so the file include glob must not
/// filter it out. Only a directory whose whole subtree is excluded may be ignored. An exclude
/// for some children, such as `locked/x`, leaves the rest of the directory unchecked.
fn needs_report(globs: &Globs, path: &Path, relative_to_root: &Path) -> bool {
    if !path.is_dir() {
        return globs.matches(relative_to_root);
    }
    relative_to_root.as_os_str().is_empty()
        || !globs.subtree.iter().any(|m| m.is_match(relative_to_root))
}

/// Selects the files of one source root. Never reads file content.
///
/// Symlinks are followed only when their final target stays inside the workspace.
pub fn select_files(workspace: &Path, source: &SourceRoot) -> Selection {
    let failed = |d| Selection {
        files: Vec::new(),
        errors: vec![d],
    };
    let globs = match build_globs(source) {
        Ok(globs) => globs,
        Err(d) => return failed(d),
    };
    let (ws, root) = match resolve_root(workspace, source) {
        Ok(found) => found,
        Err(d) => return failed(d),
    };
    let in_workspace = |path: &Path| display_path(under(path, &ws));
    let in_root = |path: &Path| under(path, &root).to_path_buf();

    let mut errors = Vec::new();
    let mut guard_errors = Vec::new();
    let walker = WalkDir::new(&root).follow_links(true).sort_by_file_name();
    let entries = walker.into_iter().filter_entry(|entry| {
        if !entry.path_is_symlink() {
            return true;
        }
        // A symlink to a file matters only when a glob selects it. A directory is always entered.
        let selected = entry.file_type().is_dir() || globs.matches(&in_root(entry.path()));
        !selected || symlink_is_safe(entry, &ws, &in_workspace(entry.path()), &mut guard_errors)
    });

    let mut files = Vec::new();
    for item in entries {
        match item {
            Ok(entry) if entry.file_type().is_file() && globs.matches(&in_root(entry.path())) => {
                // The output is JSON, so the path must be valid UTF-8. Never fall back to U+FFFD.
                match slash_utf8(under(entry.path(), &ws)) {
                    Some(relative) => files.push(SelectedFile {
                        relative,
                        absolute: entry.into_path(),
                        workspace: ws.clone(),
                    }),
                    None => errors.push(not_utf8(under(entry.path(), &ws))),
                }
            }
            Ok(_) => {}
            Err(error) => {
                let path = error.path().map(Path::to_path_buf).unwrap_or_default();
                let relative = in_workspace(&path);
                if error.loop_ancestor().is_some() || error.io_error().is_some_and(is_loop) {
                    if error.loop_ancestor().is_some() || globs.matches(&in_root(&path)) {
                        errors.push(symlink_loop(&relative));
                    }
                } else if needs_report(&globs, &path, &in_root(&path)) {
                    let io = error.io_error();
                    let detail = io.map_or_else(|| error.to_string(), ToString::to_string);
                    errors.push(Diagnostic::error(E_IO, Some(&relative), None, detail));
                }
            }
        }
    }
    errors.append(&mut guard_errors);
    errors.sort();
    files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Selection { files, errors }
}
