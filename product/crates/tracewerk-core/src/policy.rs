//! Policy file creation for `tracewerk id --init-policy`.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Diagnostic, E_IO, E_WORKSPACE_ESCAPE};
use crate::policy_dir::ResolvedDir;

#[derive(Serialize)]
struct PolicyFile<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
}

/// TOML text with the given `title` and `note`. Absent values are left out.
pub fn render_policy(title: Option<&str>, note: Option<&str>) -> String {
    toml::to_string(&PolicyFile { title, note }).unwrap_or_default()
}

pub fn policy_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.toml"))
}

/// The name shown for a file in `shown_dir`. `.` is the workspace root, so it adds no prefix.
fn label(shown_dir: &str, name: &str) -> String {
    match shown_dir {
        "." | "" => name.to_string(),
        dir => format!("{}/{name}", dir.trim_end_matches('/')),
    }
}

/// The ID text of a message: the ID, then `("<title>")` when a title is defined.
fn subject(id: &str, title: Option<&str>) -> String {
    match title {
        Some(title) => format!("Tracewerk ID {id} (\"{title}\")"),
        None => format!("Tracewerk ID {id}"),
    }
}

fn io_error(file: &str, subject: Option<&str>, detail: &str) -> Diagnostic {
    let message = match subject {
        Some(subject) => format!("{detail} for {subject}"),
        None => detail.to_string(),
    };
    Diagnostic::error(E_IO, Some(file), None, message)
}

/// Why one policy file could not be made.
enum Failure {
    /// An I/O problem. `cleanup` is the file this attempt created, if any.
    Io {
        detail: String,
        cleanup: Option<PathBuf>,
    },
    /// The new file resolves outside the workspace. `cleanup` is where it really is.
    Escape { cleanup: PathBuf },
}

/// Creates `target` and checks where it really is, before any content goes in.
///
/// The directory check in `resolve_policies_dir` runs before this call, so a directory
/// component could change in between. This function resolves the created file again and
/// accepts it only below `root`. It returns that resolved path.
fn create_checked(root: &Path, target: &Path, text: &str) -> Result<PathBuf, Failure> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(|e| Failure::Io {
            detail: match e.kind() {
                ErrorKind::AlreadyExists => "policy file already exists".to_string(),
                _ => format!("cannot create policy file: {e}"),
            },
            cleanup: None,
        })?;
    let real = fs::canonicalize(target).map_err(|e| Failure::Io {
        detail: format!("cannot verify policy file: {e}"),
        cleanup: Some(target.to_path_buf()),
    })?;
    if !real.starts_with(root) {
        return Err(Failure::Escape { cleanup: real });
    }
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| Failure::Io {
            detail: format!("cannot write policy file: {e}"),
            cleanup: Some(real.clone()),
        })?;
    Ok(real)
}

/// Removes `path` only while it still resolves below `root`, so a directory that was swapped
/// for a link after the file was made cannot make a rollback delete a file outside.
fn remove_inside(root: &Path, path: &Path) {
    if let Ok(real) = fs::canonicalize(path)
        && real.starts_with(root)
    {
        let _ = fs::remove_file(real);
    }
}

/// Creates one new `<ID>.toml` per ID in `dir.path`, all or nothing.
///
/// An existing target is never overwritten. Any existing target is reported before the
/// first change. A failure after that removes the files this call created.
///
/// Each created file is resolved again and must lie below `dir.root`. A file that does not is
/// removed and reported as `E_WORKSPACE_ESCAPE`.
///
/// `dir.relative` is the workspace-relative form of `dir.path`. Diagnostics use it, so they
/// never carry an absolute path. A defined `title` is named in every message about an ID.
pub fn init_policies(
    dir: &ResolvedDir,
    ids: &[String],
    title: Option<&str>,
    note: Option<&str>,
) -> Result<Vec<PathBuf>, Diagnostic> {
    init_policies_with(dir, ids, title, note, |_| {})
}

/// `init_policies` with a seam. `before_create` gets the index of the next file just before
/// it is created, so a test can change the directory in the gap the final check covers.
fn init_policies_with(
    dir: &ResolvedDir,
    ids: &[String],
    title: Option<&str>,
    note: Option<&str>,
    mut before_create: impl FnMut(usize),
) -> Result<Vec<PathBuf>, Diagnostic> {
    let shown_dir = dir.relative.as_str();
    let targets: Vec<PathBuf> = ids.iter().map(|id| policy_path(&dir.path, id)).collect();
    let shown = |id: &str| label(shown_dir, &format!("{id}.toml"));
    for (id, target) in ids.iter().zip(&targets) {
        let subject = subject(id, title);
        match fs::symlink_metadata(target) {
            Ok(_) => {
                return Err(io_error(
                    &shown(id),
                    Some(&subject),
                    "policy file already exists",
                ));
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                let detail = format!("cannot inspect policy file: {e}");
                return Err(io_error(&shown(id), Some(&subject), &detail));
            }
        }
    }
    fs::create_dir_all(&dir.path).map_err(|e| {
        let detail = format!("cannot create policies directory: {e}");
        io_error(shown_dir, None, &detail)
    })?;
    let text = render_policy(title, note);
    // `created` only holds files this call made, so a rollback never touches others.
    let mut created: Vec<PathBuf> = Vec::new();
    for (index, (id, target)) in ids.iter().zip(&targets).enumerate() {
        before_create(index);
        match create_checked(&dir.root, target, &text) {
            Ok(real) => created.push(real),
            Err(failure) => {
                created
                    .iter()
                    .for_each(|path| remove_inside(&dir.root, path));
                let subject = subject(id, title);
                return Err(match failure {
                    Failure::Io { detail, cleanup } => {
                        if let Some(path) = cleanup {
                            let _ = fs::remove_file(path);
                        }
                        io_error(&shown(id), Some(&subject), &detail)
                    }
                    Failure::Escape { cleanup } => {
                        let _ = fs::remove_file(cleanup);
                        let message =
                            format!("policy file resolves outside the workspace for {subject}");
                        Diagnostic::error(E_WORKSPACE_ESCAPE, Some(&shown(id)), None, message)
                    }
                });
            }
        }
    }
    Ok(targets)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tracewerk-policy-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        fs::canonicalize(&dir).expect("canonical")
    }

    /// `path` as a resolved policies directory of the workspace `root`.
    fn at(root: &Path, path: &Path, relative: &str) -> ResolvedDir {
        ResolvedDir {
            root: root.to_path_buf(),
            path: path.to_path_buf(),
            relative: relative.to_string(),
        }
    }

    fn ids(count: usize) -> Vec<String> {
        (1..=count).map(|n| format!("{n:016X}")).collect()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<_> = fs::read_dir(dir)
            .expect("list")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    #[derive(serde::Deserialize, Debug, PartialEq)]
    struct Back {
        title: Option<String>,
        note: Option<String>,
    }

    fn back(text: &str) -> Back {
        toml::from_str(text).expect("valid toml")
    }

    /// REQ-0009
    #[test]
    fn req_0009_render_policy_escapes_and_omits() {
        let both = back(&render_policy(Some("Portée"), Some("Evidence \"A\"\nline")));
        assert_eq!(both.title.as_deref(), Some("Portée"));
        assert_eq!(both.note.as_deref(), Some("Evidence \"A\"\nline"));
        let note = render_policy(None, Some("Recorded"));
        assert!(!note.contains("title"), "{note}");
        assert_eq!(back(&note).note.as_deref(), Some("Recorded"));
        assert_eq!(
            back(&render_policy(Some(""), None)).title.as_deref(),
            Some("")
        );
        assert_eq!(render_policy(None, None), "");
    }

    /// REQ-0009
    #[test]
    fn req_0009_init_policies_creates_one_file_per_id() {
        let dir = temp_dir("create");
        let target = dir.join("a/b");
        let ids = ids(3);
        let paths =
            init_policies(&at(&dir, &target, "a/b"), &ids, Some("T"), Some("N")).expect("create");
        assert_eq!(paths.len(), 3);
        assert_eq!(
            names(&target),
            [
                "0000000000000001.toml",
                "0000000000000002.toml",
                "0000000000000003.toml"
            ]
        );
        let text = fs::read_to_string(&paths[1]).expect("read");
        assert_eq!(back(&text).title.as_deref(), Some("T"));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_existing_target_is_e_io_and_nothing_changes() {
        let dir = temp_dir("exists");
        fs::write(dir.join("0000000000000002.toml"), "# Keep this\n").expect("write");
        let error =
            init_policies(&at(&dir, &dir, "p"), &ids(3), Some("T"), None).expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert_eq!(
            error.message,
            "policy file already exists for Tracewerk ID 0000000000000002 (\"T\")"
        );
        assert_eq!(names(&dir), ["0000000000000002.toml"]);
        assert_eq!(
            fs::read(dir.join("0000000000000002.toml")).expect("read"),
            b"# Keep this\n"
        );
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_missing_directory_is_not_created_when_a_target_exists() {
        let dir = temp_dir("dangling");
        #[cfg(unix)]
        {
            let target = dir.join("policies");
            fs::create_dir(&target).expect("dir");
            std::os::unix::fs::symlink("nowhere", target.join("0000000000000001.toml"))
                .expect("link");
            let error =
                init_policies(&at(&dir, &target, "p"), &ids(1), None, None).expect_err("must fail");
            assert_eq!(error.code, E_IO);
            assert!(fs::symlink_metadata(target.join("0000000000000001.toml")).is_ok());
            assert!(!target.join("nowhere").exists());
        }
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_blocked_policies_dir_is_e_io() {
        let dir = temp_dir("blocked");
        let blocked = dir.join("policy");
        fs::write(&blocked, "Existing file\n").expect("write");
        let error = init_policies(&at(&dir, &blocked, "policy"), &ids(2), None, None)
            .expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert_eq!(fs::read(&blocked).expect("read"), b"Existing file\n");
        assert_eq!(names(&dir), ["policy"]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009
    #[test]
    fn req_0009_duplicate_id_in_one_call_rolls_back() {
        let dir = temp_dir("duplicate");
        let batch = vec![
            "0000000000000001".to_string(),
            "0000000000000001".to_string(),
        ];
        let error = init_policies(&at(&dir, &dir, "p"), &batch, None, None).expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert!(names(&dir).is_empty(), "{:?}", names(&dir));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009: the title is part of an ID-bearing message only when it is defined.
    #[test]
    fn req_0009_collision_message_names_the_title_only_when_defined() {
        let dir = temp_dir("untitled");
        fs::write(dir.join("0000000000000001.toml"), "# Keep this\n").expect("write");
        let error =
            init_policies(&at(&dir, &dir, "p"), &ids(1), None, Some("N")).expect_err("must fail");
        assert_eq!(
            error.message,
            "policy file already exists for Tracewerk ID 0000000000000001"
        );
        let error =
            init_policies(&at(&dir, &dir, "p"), &ids(1), Some(""), None).expect_err("must fail");
        assert!(error.message.ends_with(" (\"\")"), "{}", error.message);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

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
    /// when the created file is resolved again. The file is removed and the run fails.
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

    /// REQ-0009: a swap in the middle of a batch removes the escaped file, and the rollback does
    /// not delete an unrelated file outside that has the name of an earlier policy file.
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
        assert_eq!(names(&out), ["0000000000000001.toml"]);
        assert_eq!(
            fs::read(out.join("0000000000000001.toml")).expect("read"),
            b"# Other\n"
        );
        fs::remove_dir_all(&base).expect("cleanup");
    }

    /// REQ-0009: without a swap, the seam changes nothing.
    #[test]
    fn req_0009_files_inside_the_workspace_pass_the_final_check() {
        let dir = temp_dir("inside");
        let target = dir.join("p");
        let mut seen = Vec::new();
        let paths = init_policies_with(&at(&dir, &target, "p"), &ids(2), None, None, |i| {
            seen.push(i);
        })
        .expect("create");
        assert_eq!(seen, [0, 1]);
        assert_eq!(paths.len(), 2);
        assert_eq!(names(&target).len(), 2);
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
