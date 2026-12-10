//! Verification of a created policy file: where the open handle really is, and removal of
//! the file when a check fails.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Why one policy file could not be made. The file of a failed attempt is already handled.
pub(crate) enum Failure {
    /// An I/O problem.
    Io { detail: String },
    /// The new file is outside the workspace.
    Escape,
}

/// Where the kernel says the open `file` is now. This follows the handle, not a pathname.
pub(crate) fn kernel_path(file: &File) -> io::Result<PathBuf> {
    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

/// A file this call made and checked. It holds no open handle, so a batch needs one descriptor
/// at a time. `relative` is the verified kernel path of the file below the workspace root.
pub(crate) struct Created {
    relative: PathBuf,
    dev: u64,
    ino: u64,
}

/// Removes `path` only while it still names the file with this `dev` and `ino`.
fn remove_same(path: &Path, dev: u64, ino: u64) {
    if let Ok(seen) = fs::symlink_metadata(path) {
        if seen.dev() == dev && seen.ino() == ino {
            let _ = fs::remove_file(path);
        }
    }
}

/// Removes the files in `created`, each only while its path below `root` names the same file.
/// It never deletes anything else.
pub(crate) fn roll_back(root: &Path, created: &[Created]) {
    for file in created {
        remove_same(&root.join(&file.relative), file.dev, file.ino);
    }
}

/// Looks up where the kernel says an open file is. A test replaces it to model a system
/// without procfs.
pub(crate) type Lookup<'a> = &'a dyn Fn(&File) -> io::Result<PathBuf>;

/// The path of the open `file` and the root that path must lie below.
///
/// The kernel path is used when it can be read. If it cannot be read (for example in a mount
/// namespace without `/proc`), the canonical form of `target` is used instead. That path counts
/// only while it still names the open file, which is checked by device and inode. It is then
/// compared with the canonical root. The race that remains here is an accepted risk (decision in
/// issue #16).
fn locate(
    root: &Path,
    target: &Path,
    file: &File,
    held: &fs::Metadata,
    lookup: Lookup<'_>,
) -> io::Result<(PathBuf, PathBuf)> {
    if let Ok(real) = lookup(file) {
        return Ok((real, root.to_path_buf()));
    }
    let real = fs::canonicalize(target)?;
    let seen = fs::symlink_metadata(&real)?;
    if seen.dev() != held.dev() || seen.ino() != held.ino() {
        return Err(io::Error::other("path no longer names the created file"));
    }
    Ok((real, fs::canonicalize(root)?))
}

/// Creates `target` and checks where the open handle really is, before any content goes in.
///
/// The directory check in `resolve_policies_dir` runs before this call, so a directory
/// component could change in between. The check here reads the kernel path of the handle that
/// `create_new` returned. That handle is the file that gets written, so the check cannot name a
/// different file. The handle is closed when this function returns. Without a readable kernel
/// path, `locate` falls back to the canonical path of the file.
///
/// A file outside `root` is not written. It is empty and this call just made it, so it is
/// removed through its verified path, and only while that path still names the handle. Any
/// other failed check removes the file this call made, too.
pub(crate) fn create_checked(
    root: &Path,
    target: &Path,
    text: &str,
    lookup: Lookup<'_>,
) -> Result<Created, Failure> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(|e| Failure::Io {
            detail: match e.kind() {
                ErrorKind::AlreadyExists => "policy file already exists".to_string(),
                _ => format!("cannot create policy file: {e}"),
            },
        })?;
    let verify_failed = |e: io::Error| Failure::Io {
        detail: format!("cannot verify policy file: {e}"),
    };
    let held = match file.metadata() {
        Ok(held) => held,
        Err(e) => {
            // No inode to compare. This call just made `target` with `create_new`.
            let _ = fs::remove_file(target);
            return Err(verify_failed(e));
        }
    };
    let (dev, ino) = (held.dev(), held.ino());
    let (real, base) = match locate(root, target, &file, &held, lookup) {
        Ok(found) => found,
        Err(e) => {
            remove_same(target, dev, ino);
            return Err(verify_failed(e));
        }
    };
    // Accepted risk (decision in issue #16): a directory swap between this check and the write
    // or a later removal is a known TOCTOU window. It is not hardened further.
    let Ok(relative) = real.strip_prefix(&base) else {
        remove_same(&real, dev, ino);
        return Err(Failure::Escape);
    };
    let created = Created {
        relative: relative.to_path_buf(),
        dev,
        ino,
    };
    if let Err(e) = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
    {
        remove_same(&real, dev, ino);
        return Err(Failure::Io {
            detail: format!("cannot write policy file: {e}"),
        });
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{E_IO, E_WORKSPACE_ESCAPE};
    use crate::policy::tests::{at, back, ids, names, temp_dir};
    use crate::policy::{init_policies_using, init_policies_with};

    /// A workspace `ws` next to an `out` directory that is not part of it.
    #[cfg(unix)]
    fn swap_setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = temp_dir(name);
        let (ws, out) = (base.join("ws"), base.join("out"));
        fs::create_dir_all(ws.join("policies")).expect("dirs");
        fs::create_dir_all(&out).expect("dirs");
        (base, ws, out)
    }

    /// REQ-0009: a directory swapped for an escaping link after the containment check is caught
    /// from the kernel path of the opened handle. The run fails before it writes, and it removes
    /// the empty file `create_new` just made, so no file stays in `out`.
    #[cfg(unix)]
    #[test]
    fn req_0009_directory_swapped_before_create_is_workspace_escape() {
        let (base, ws, out) = swap_setup("swap-first");
        let policies = ws.join("policies");
        let dir = at(&ws, &policies, "policies");
        let error = init_policies_with(&dir, &ids(2), Some("T"), None, |index| {
            if index == 0 {
                fs::remove_dir(&policies).expect("remove");
                std::os::unix::fs::symlink(&out, &policies).expect("link");
            }
        })
        .expect_err("must fail");
        assert_eq!(error.code, E_WORKSPACE_ESCAPE);
        assert_eq!(
            error.file.as_deref(),
            Some("policies/0000000000000001.toml")
        );
        assert_eq!(
            error.message,
            "policy file resolves outside the workspace for Tracewerk ID 0000000000000001 (\"T\")"
        );
        assert!(names(&out).is_empty(), "{:?}", names(&out));
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0009: a swap in the middle of a batch stops the run. The run removes the empty file
    /// it just made in `out`. The rollback finds the earlier file by its workspace-relative
    /// path, and that path now leads to the unrelated outside file with another inode, so both
    /// outside files stay as they are.
    #[cfg(unix)]
    #[test]
    fn req_0009_directory_swapped_mid_batch_keeps_outside_files() {
        let (base, ws, out) = swap_setup("swap-later");
        fs::write(out.join("0000000000000001.toml"), "# Other\n").expect("write");
        let policies = ws.join("policies");
        let dir = at(&ws, &policies, "policies");
        let moved = ws.join("moved");
        let error = init_policies_with(&dir, &ids(2), None, None, |index| {
            if index == 1 {
                fs::rename(&policies, &moved).expect("rename");
                std::os::unix::fs::symlink(&out, &policies).expect("link");
            }
        })
        .expect_err("must fail");
        assert_eq!(error.code, E_WORKSPACE_ESCAPE);
        assert_eq!(
            error.file.as_deref(),
            Some("policies/0000000000000002.toml")
        );
        assert_eq!(names(&ws), ["moved", "policies"]);
        assert!(fs::symlink_metadata(&policies).expect("link").is_symlink());
        // Outside: only the unrelated file is left, intact. The empty file for the second ID is gone.
        assert_eq!(names(&out), ["0000000000000001.toml"]);
        assert_eq!(
            fs::read(out.join("0000000000000001.toml")).expect("read"),
            b"# Other\n"
        );
        fs::remove_dir_all(&base).expect("cleanup");
    }

    fn no_procfs(_: &File) -> io::Result<PathBuf> {
        Err(io::Error::from(ErrorKind::NotFound))
    }

    /// REQ-0009: without a readable `/proc/self/fd/<fd>`, the canonical path check passes for a
    /// file inside the workspace, and the files are written.
    #[test]
    fn req_0009_fallback_succeeds_when_procfs_lookup_is_unavailable() {
        let dir = temp_dir("no-procfs");
        let target = dir.join("p");
        let paths = init_policies_using(
            &at(&dir, &target, "p"),
            &ids(3),
            Some("T"),
            None,
            |_| {},
            &no_procfs,
        )
        .expect("create");
        assert_eq!(paths.len(), 3);
        assert_eq!(names(&target).len(), 3);
        let text = fs::read_to_string(&paths[2]).expect("read");
        assert_eq!(back(&text).title.as_deref(), Some("T"));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009: any lookup error selects the fallback, not only `NotFound`.
    #[test]
    fn req_0009_fallback_covers_other_lookup_errors() {
        let dir = temp_dir("lookup-denied");
        let denied = |_: &File| Err(io::Error::from(ErrorKind::PermissionDenied));
        let paths = init_policies_using(&at(&dir, &dir, "p"), &ids(1), None, None, |_| {}, &denied)
            .expect("create");
        assert_eq!(paths.len(), 1);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009: the fallback still finds an escape, fails with `E_WORKSPACE_ESCAPE`, and
    /// removes the file it made outside the workspace.
    #[cfg(unix)]
    #[test]
    fn req_0009_fallback_detects_escape_and_removes_the_file() {
        let (base, ws, out) = swap_setup("fallback-swap");
        let policies = ws.join("policies");
        let dir = at(&ws, &policies, "policies");
        let error = init_policies_using(
            &dir,
            &ids(2),
            None,
            None,
            |index| {
                if index == 0 {
                    fs::remove_dir(&policies).expect("remove");
                    std::os::unix::fs::symlink(&out, &policies).expect("link");
                }
            },
            &no_procfs,
        )
        .expect_err("must fail");
        assert_eq!(error.code, E_WORKSPACE_ESCAPE);
        assert!(names(&out).is_empty(), "{:?}", names(&out));
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0009: a failed verification leaves no file behind. Here the workspace root cannot be
    /// canonicalized, so the fallback fails after `create_new` made the file.
    #[test]
    fn req_0009_verification_failure_removes_the_created_file() {
        let dir = temp_dir("verify-fails");
        let gone = dir.join("gone");
        let target = dir.join("p");
        let error = init_policies_using(
            &at(&gone, &target, "p"),
            &ids(2),
            None,
            None,
            |_| {},
            &no_procfs,
        )
        .expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert!(
            error.message.starts_with("cannot verify policy file"),
            "{}",
            error.message
        );
        assert!(names(&target).is_empty(), "{:?}", names(&target));
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
