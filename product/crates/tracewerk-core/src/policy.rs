//! Policy file creation for `tracewerk id --init-policy`.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Diagnostic, E_IO};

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

fn io_error(file: &str, id: Option<&str>, detail: &str) -> Diagnostic {
    let message = match id {
        Some(id) => format!("{detail} for Tracewerk ID {id}"),
        None => detail.to_string(),
    };
    Diagnostic::error(E_IO, Some(file), None, message)
}

/// Creates one new `<ID>.toml` per ID in `dir`, all or nothing.
///
/// An existing target is never overwritten. Any existing target is reported before the
/// first change. A failure after that removes the files this call created.
///
/// `dir` is where files go. `shown_dir` is the workspace-relative form of `dir`. Diagnostics
/// use it, so they never carry an absolute path.
pub fn init_policies(
    dir: &Path,
    shown_dir: &str,
    ids: &[String],
    title: Option<&str>,
    note: Option<&str>,
) -> Result<Vec<PathBuf>, Diagnostic> {
    let targets: Vec<PathBuf> = ids.iter().map(|id| policy_path(dir, id)).collect();
    let shown = |id: &str| label(shown_dir, &format!("{id}.toml"));
    for (id, target) in ids.iter().zip(&targets) {
        match fs::symlink_metadata(target) {
            Ok(_) => return Err(io_error(&shown(id), Some(id), "policy file already exists")),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                return Err(io_error(
                    &shown(id),
                    Some(id),
                    &format!("cannot inspect policy file: {e}"),
                ));
            }
        }
    }
    fs::create_dir_all(dir).map_err(|e| {
        let detail = format!("cannot create policies directory: {e}");
        io_error(shown_dir, None, &detail)
    })?;
    let text = render_policy(title, note);
    let mut created: Vec<&PathBuf> = Vec::new();
    for (id, target) in ids.iter().zip(&targets) {
        // `created` only holds files this call made, so a rollback never touches others.
        let outcome = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)
            .map_err(|e| match e.kind() {
                ErrorKind::AlreadyExists => "policy file already exists".to_string(),
                _ => format!("cannot create policy file: {e}"),
            })
            .and_then(|mut file| {
                created.push(target);
                file.write_all(text.as_bytes())
                    .and_then(|()| file.sync_all())
                    .map_err(|e| format!("cannot write policy file: {e}"))
            });
        if let Err(detail) = outcome {
            created.iter().for_each(|path| {
                let _ = fs::remove_file(path);
            });
            return Err(io_error(&shown(id), Some(id), &detail));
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
        dir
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
        let paths = init_policies(&target, "a/b", &ids, Some("T"), Some("N")).expect("create");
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
        let error = init_policies(&dir, "p", &ids(3), Some("T"), None).expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert!(
            error.message.contains("0000000000000002"),
            "{}",
            error.message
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
            let error = init_policies(&target, "p", &ids(1), None, None).expect_err("must fail");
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
        let error = init_policies(&blocked, "policy", &ids(2), None, None).expect_err("must fail");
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
        let error = init_policies(&dir, "p", &batch, None, None).expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert!(names(&dir).is_empty(), "{:?}", names(&dir));
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
