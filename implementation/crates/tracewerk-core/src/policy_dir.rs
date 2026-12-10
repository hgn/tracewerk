//! Containment check for the policy directory of `tracewerk id --init-policy`.

use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use crate::error::{Diagnostic, E_IO, E_SYMLINK_LOOP, E_WORKSPACE_ESCAPE};

/// `ErrorKind::FilesystemLoop` is not stable at MSRV 1.85, so compare the raw OS code.
#[cfg(target_os = "linux")]
const ELOOP: i32 = 40;
#[cfg(not(target_os = "linux"))]
const ELOOP: i32 = 62;

/// `\` separates path components on Windows only. On Unix it is part of a file name, so a
/// diagnostic keeps it.
fn display_separators(text: &str) -> String {
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.to_string()
    }
}

/// The path to show in a diagnostic: never absolute, so output does not depend on the checkout.
///
/// A relative `policies_dir` is shown as given. An absolute one is shown relative to the
/// workspace root when it lies inside, and is left out when it does not.
fn shown(workspace: &Path, root: Option<&Path>, policies_dir: &str) -> Option<String> {
    let path = Path::new(policies_dir);
    if !path.has_root() && !matches!(path.components().next(), Some(Component::Prefix(_))) {
        return Some(display_separators(policies_dir));
    }
    let relative = [Some(workspace), root]
        .into_iter()
        .flatten()
        .find_map(|base| path.strip_prefix(base).ok())?;
    let text = display_separators(&relative.to_string_lossy());
    Some(if text.is_empty() {
        ".".to_string()
    } else {
        text
    })
}

fn escape(file: Option<&str>) -> Diagnostic {
    Diagnostic::error(
        E_WORKSPACE_ESCAPE,
        file,
        None,
        "policies_dir resolves outside the workspace",
    )
}

fn failure(file: Option<&str>, error: &io::Error) -> Diagnostic {
    if error.raw_os_error() == Some(ELOOP) {
        return Diagnostic::error(E_SYMLINK_LOOP, file, None, "symlink loop detected");
    }
    let message = format!("cannot resolve policies_dir: {error}");
    Diagnostic::error(E_IO, file, None, message)
}

/// The policy directory after resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDir {
    /// Canonical workspace root. Every file created in `path` must stay below it.
    pub root: PathBuf,
    /// Absolute directory to create files in.
    pub path: PathBuf,
    /// The same directory relative to the workspace, with `/` separators. `.` is the workspace.
    pub relative: String,
}

/// Resolves `policies_dir` against `workspace` and returns the directory to create files in.
///
/// The path must be relative. Each component is resolved on disk in order, so a symlink or a
/// `..` that leaves the workspace is `E_WORKSPACE_ESCAPE`, wherever it sits in the path.
/// Components that do not exist yet are plain directories that the caller creates later.
///
/// Diagnostics name `policies_dir` as given, or relative to the workspace, never as an
/// absolute path. `ResolvedDir::relative` lets callers do the same for later messages.
pub fn resolve_policies_dir(
    workspace: &Path,
    policies_dir: &str,
) -> Result<ResolvedDir, Diagnostic> {
    let early = shown(workspace, None, policies_dir);
    let root = fs::canonicalize(workspace).map_err(|e| failure(early.as_deref(), &e))?;
    let file = shown(workspace, Some(&root), policies_dir);
    let file = file.as_deref();
    let mut existing = root.clone();
    // Components below `existing` that were not found on disk.
    let mut pending: Vec<OsString> = Vec::new();
    for component in Path::new(policies_dir).components() {
        match component {
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir => return Err(escape(file)),
            Component::ParentDir => {
                if pending.pop().is_none() {
                    existing.pop();
                    if !existing.starts_with(&root) {
                        return Err(escape(file));
                    }
                }
            }
            Component::Normal(name) => {
                if !pending.is_empty() {
                    pending.push(name.to_owned());
                    continue;
                }
                let next = existing.join(name);
                match fs::symlink_metadata(&next) {
                    Ok(_) => {
                        // A dangling link fails here, so it never counts as a plain name.
                        let resolved = fs::canonicalize(&next).map_err(|e| failure(file, &e))?;
                        if !resolved.starts_with(&root) {
                            return Err(escape(file));
                        }
                        existing = resolved;
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound => pending.push(name.to_owned()),
                    Err(e) => return Err(failure(file, &e)),
                }
            }
        }
    }
    let path = pending.iter().fold(existing, |path, name| path.join(name));
    let relative = path
        .strip_prefix(&root)
        .map(|inside| display_separators(&inside.to_string_lossy()))
        .unwrap_or_default();
    let relative = if relative.is_empty() {
        ".".to_string()
    } else {
        relative
    };
    Ok(ResolvedDir {
        root,
        path,
        relative,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tracewerk-pdir-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("ws")).expect("create dirs");
        fs::create_dir_all(dir.join("out")).expect("create dirs");
        fs::canonicalize(&dir).expect("canonical")
    }

    fn code(result: Result<ResolvedDir, Diagnostic>) -> &'static str {
        result.expect_err("must fail").code
    }

    /// REQ-0009
    #[test]
    fn req_0009_relative_names_resolve_inside_the_workspace() {
        let base = temp_dir("relative");
        let ws = base.join("ws");
        assert_eq!(
            resolve_policies_dir(&ws, ".tracewerk/policies")
                .expect("ok")
                .path,
            ws.join(".tracewerk/policies")
        );
        assert_eq!(
            resolve_policies_dir(&ws, "./a/./b").expect("ok").path,
            ws.join("a/b")
        );
        assert_eq!(
            resolve_policies_dir(&ws, "a/../b").expect("ok").path,
            ws.join("b")
        );
        assert_eq!(resolve_policies_dir(&ws, "").expect("ok").path, ws);
        let nested = resolve_policies_dir(&ws, "./a/../b/c").expect("ok");
        assert_eq!(nested.relative, "b/c");
        assert_eq!(resolve_policies_dir(&ws, "").expect("ok").relative, ".");
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_absolute_and_escaping_paths_are_rejected() {
        let base = temp_dir("reject");
        let ws = base.join("ws");
        let absolute = base.join("out").to_string_lossy().into_owned();
        for dir in [
            absolute.as_str(),
            "..",
            "../out",
            "a/../..",
            "a/b/../../../out",
        ] {
            assert_eq!(
                code(resolve_policies_dir(&ws, dir)),
                E_WORKSPACE_ESCAPE,
                "{dir}"
            );
        }
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_symlinks_are_checked_at_every_position() {
        let base = temp_dir("links");
        let ws = base.join("ws");
        std::os::unix::fs::symlink(base.join("out"), ws.join("link")).expect("link");
        std::os::unix::fs::symlink("link", ws.join("chain")).expect("link");
        std::os::unix::fs::symlink("ws/../out/missing", ws.join("dangling")).expect("link");
        for dir in ["link", "link/p", "chain/p", "link/../p", "dangling"] {
            let result = resolve_policies_dir(&ws, dir);
            assert!(result.is_err(), "{dir}");
        }
        assert_eq!(
            code(resolve_policies_dir(&ws, "link/p")),
            E_WORKSPACE_ESCAPE
        );
        assert_eq!(
            code(resolve_policies_dir(&ws, "chain/p")),
            E_WORKSPACE_ESCAPE
        );
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_symlink_loop_is_reported() {
        let base = temp_dir("loop");
        let ws = base.join("ws");
        std::os::unix::fs::symlink("b", ws.join("a")).expect("link");
        std::os::unix::fs::symlink("a", ws.join("b")).expect("link");
        assert_eq!(code(resolve_policies_dir(&ws, "a/p")), E_SYMLINK_LOOP);
        fs::remove_dir_all(&base).expect("cleanup");
    }

    fn file(result: Result<ResolvedDir, Diagnostic>) -> Option<String> {
        result.expect_err("must fail").file
    }

    /// REQ-0034
    #[test]
    fn req_0034_relative_policies_dir_is_shown_as_given() {
        let base = temp_dir("shown");
        let ws = base.join("ws");
        std::os::unix::fs::symlink(base.join("out"), ws.join("link")).expect("link");
        std::os::unix::fs::symlink("b", ws.join("a")).expect("link");
        std::os::unix::fs::symlink("a", ws.join("b")).expect("link");
        assert_eq!(
            file(resolve_policies_dir(&ws, "link/p")).as_deref(),
            Some("link/p")
        );
        assert_eq!(
            file(resolve_policies_dir(&ws, "../out")).as_deref(),
            Some("../out")
        );
        assert_eq!(
            file(resolve_policies_dir(&ws, "a/p")).as_deref(),
            Some("a/p")
        );
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0034
    #[test]
    fn req_0034_absolute_policies_dir_is_never_shown_as_absolute() {
        let base = temp_dir("absolute");
        let ws = base.join("ws");
        let outside = base.join("out/p").to_string_lossy().into_owned();
        assert_eq!(file(resolve_policies_dir(&ws, &outside)), None);
        let inside = ws.join("a/b").to_string_lossy().into_owned();
        assert_eq!(
            file(resolve_policies_dir(&ws, &inside)).as_deref(),
            Some("a/b")
        );
        let root = ws.to_string_lossy().into_owned();
        assert_eq!(file(resolve_policies_dir(&ws, &root)).as_deref(), Some("."));
        // A workspace given through a link still matches its canonical form.
        std::os::unix::fs::symlink(&ws, base.join("ws-link")).expect("link");
        let via_link = base.join("ws-link");
        assert_eq!(
            file(resolve_policies_dir(&via_link, &inside)).as_deref(),
            Some("a/b")
        );
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0034: a backslash is a legal Unix file name character, so diagnostics keep it.
    #[test]
    fn req_0034_backslash_in_a_unix_name_is_not_rewritten() {
        let base = temp_dir("backslash");
        // Plain names: on Unix a backslash is not a separator, so `join` must keep it.
        let (name, link, nested) = ("\\policies", "\\link", "a\\b");
        let ws = base.join("ws");
        let resolved = resolve_policies_dir(&ws, "\\policies").expect("ok");
        assert_eq!(resolved.path, ws.join(name));
        assert_eq!(resolved.relative, "\\policies");
        std::os::unix::fs::symlink(base.join("out"), ws.join(link)).expect("link");
        assert_eq!(
            file(resolve_policies_dir(&ws, "\\link/p")).as_deref(),
            Some("\\link/p")
        );
        let inside = ws.join(nested).to_string_lossy().into_owned();
        std::os::unix::fs::symlink(base.join("out"), ws.join(nested)).expect("link");
        assert_eq!(
            file(resolve_policies_dir(&ws, &inside)).as_deref(),
            Some("a\\b")
        );
        fs::remove_dir_all(&base).expect("cleanup");
    }
}
