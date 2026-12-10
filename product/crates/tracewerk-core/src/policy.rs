//! Policy file creation for `tracewerk id --init-policy`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::adapters::{DeclaredField, normalize_lf};
use crate::error::{Diagnostic, E_IO, E_LONE_CR, E_PARSE, E_POLICY_CONFLICT, E_WORKSPACE_ESCAPE};
use crate::model::Requirement;
use crate::policy_dir::ResolvedDir;
use crate::policy_verify::{Created, Failure, Lookup, create_checked, kernel_path, roll_back};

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
pub(crate) fn label(shown_dir: &str, name: &str) -> String {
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

/// Creates one new `<ID>.toml` per ID in `dir.path`, all or nothing.
///
/// An existing target is never overwritten. Any existing target is reported before the
/// first change. A failure after that removes the files this call created.
///
/// The kernel path of each created file handle must lie below `dir.root`. If the kernel path is
/// not readable, the canonical path must name the same file and lie below the canonical root.
/// A file that does not is not written. The empty file just made is removed, and the run fails with
/// `E_WORKSPACE_ESCAPE`. Each file is closed right after it is written and checked. Rollback
/// removes a created file by its verified workspace-relative path, and only while the path still
/// has the device and inode of that file.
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
pub(crate) fn init_policies_with(
    dir: &ResolvedDir,
    ids: &[String],
    title: Option<&str>,
    note: Option<&str>,
    before_create: impl FnMut(usize),
) -> Result<Vec<PathBuf>, Diagnostic> {
    init_policies_using(dir, ids, title, note, before_create, &kernel_path)
}

/// `init_policies_with` and a second seam. `lookup` finds the kernel path of an open file, so a
/// test can model a system without procfs.
pub(crate) fn init_policies_using(
    dir: &ResolvedDir,
    ids: &[String],
    title: Option<&str>,
    note: Option<&str>,
    mut before_create: impl FnMut(usize),
    lookup: Lookup<'_>,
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
    let mut created: Vec<Created> = Vec::new();
    for (index, (id, target)) in ids.iter().zip(&targets).enumerate() {
        before_create(index);
        match create_checked(&dir.root, target, &text, lookup) {
            Ok(file) => created.push(file),
            Err(failure) => {
                roll_back(&dir.root, &created);
                let subject = subject(id, title);
                return Err(match failure {
                    Failure::Io { detail } => io_error(&shown(id), Some(&subject), &detail),
                    Failure::Escape => {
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

/// Fields of one `<HEX16>.toml` policy file. An absent or empty value is unset.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyFields {
    pub title: Option<String>,
    pub note: Option<String>,
    pub status: Option<String>,
    pub rationale: Option<String>,
    pub coverage: Option<String>,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
}

/// A parsed policy file with the ID from its file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedPolicy {
    pub id: String,
    /// Workspace-relative path, used in diagnostics.
    pub file: String,
    pub fields: PolicyFields,
}

/// 1-based line of a byte offset.
fn line_at(text: &str, offset: usize) -> u32 {
    let before = &text.as_bytes()[..offset.min(text.len())];
    let newlines = before.iter().filter(|&&b| b == b'\n').count();
    u32::try_from(newlines + 1).unwrap_or(u32::MAX)
}

/// Parses policy TOML. Syntax errors, wrong types, unknown keys and invalid `status` or
/// `coverage` values are `E_PARSE`. `file` only labels diagnostics.
///
/// A `note` follows the newline rule of source notes: `\r\n` becomes `\n`, and a lone `\r` is
/// `E_LONE_CR`.
pub fn parse_policy(text: &str, file: &str) -> Result<PolicyFields, Diagnostic> {
    let mut fields: PolicyFields = toml::from_str(text).map_err(|e| {
        let line = e.span().map(|span| line_at(text, span.start));
        let flat = e.message().split_whitespace().collect::<Vec<_>>().join(" ");
        Diagnostic::error(
            E_PARSE,
            Some(file),
            line,
            format!("invalid policy file: {flat}"),
        )
    })?;
    if let Some(note) = fields.note.as_mut() {
        *note = normalize_lf(note).map_err(|_| {
            Diagnostic::error(E_LONE_CR, Some(file), None, "lone CR line ending in note")
        })?;
    }
    let checks = [
        (
            "status",
            &fields.status,
            &["active", "deprecated", "waived"][..],
        ),
        ("coverage", &fields.coverage, &["all", "any"][..]),
    ];
    for (name, value, allowed) in checks {
        if let Some(value) = value.as_deref().filter(|v| !v.is_empty()) {
            if !allowed.contains(&value) {
                let message = format!(
                    "invalid policy file: {name} \"{value}\" (expected {})",
                    allowed.join(", ")
                );
                return Err(Diagnostic::error(E_PARSE, Some(file), None, message));
            }
        }
    }
    Ok(fields)
}

struct Merge<'a> {
    policy: &'a LoadedPolicy,
    source_file: &'a str,
    source_line: u32,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Merge<'_> {
    fn conflict(&mut self, field: &str, source: &str, policy: &str) {
        let message = format!(
            "Tracewerk ID {} has conflicting {field}: \"{source}\" in {}:{} and \"{policy}\" in the policy file",
            self.policy.id, self.source_file, self.source_line
        );
        self.diagnostics.push(Diagnostic::error(
            E_POLICY_CONFLICT,
            Some(&self.policy.file),
            None,
            message,
        ));
    }

    /// Fills `target` from `policy` when the source left it unset. `declared` is `Some` for the
    /// fields with a default, and says whether the source wrote the field itself.
    fn text(
        &mut self,
        field: &str,
        target: &mut String,
        declared: Option<bool>,
        policy: &Option<String>,
    ) {
        let Some(value) = policy.as_deref().filter(|v| !v.is_empty()) else {
            return;
        };
        if !declared.unwrap_or(!target.is_empty()) {
            *target = value.to_string();
        } else if target != value {
            self.conflict(field, target, value);
        }
    }
}

/// Merges each policy onto the requirement with the same ID, in place.
///
/// An empty policy value is unset. A source value that is unset (or empty) takes the policy value.
/// `declared` lists the `status` and `coverage` the source wrote itself, as `(index into
/// requirements, field)`, because their defaults are not values. Equal values pass. Different non-empty values are `E_POLICY_CONFLICT`.
/// Attributes merge key by key. Policies with no requirement are not touched here.
pub fn merge_policies(
    requirements: &mut [Requirement],
    policies: &[LoadedPolicy],
    declared: &BTreeSet<(usize, DeclaredField)>,
) -> Vec<Diagnostic> {
    let by_id: BTreeMap<&str, &LoadedPolicy> =
        policies.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut diagnostics = Vec::new();
    for (index, requirement) in requirements.iter_mut().enumerate() {
        let Some(&policy) = by_id.get(requirement.id.as_str()) else {
            continue;
        };
        let has = |field| declared.contains(&(index, field));
        let (status_set, coverage_set) = (has(DeclaredField::Status), has(DeclaredField::Coverage));
        let fields = &policy.fields;
        let mut merge = Merge {
            policy,
            source_file: &requirement.file,
            source_line: requirement.line,
            diagnostics: &mut diagnostics,
        };
        merge.text("title", &mut requirement.title, None, &fields.title);
        merge.text(
            "status",
            &mut requirement.status,
            Some(status_set),
            &fields.status,
        );
        merge.text(
            "rationale",
            &mut requirement.rationale,
            None,
            &fields.rationale,
        );
        let rule = &mut requirement.coverage_rule;
        merge.text("coverage", rule, Some(coverage_set), &fields.coverage);
        merge.text("note", &mut requirement.note, None, &fields.note);
        for (key, value) in fields.attributes.iter().filter(|(_, v)| !v.is_empty()) {
            match requirement.attributes.get_mut(key) {
                Some(current) if !current.is_empty() => {
                    if current != value {
                        merge.conflict(&format!("attributes.{key}"), current, value);
                    }
                }
                Some(current) => current.clone_from(value),
                None => {
                    requirement.attributes.insert(key.clone(), value.clone());
                }
            }
        }
    }
    diagnostics
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tracewerk-policy-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        fs::canonicalize(&dir).expect("canonical")
    }

    /// `path` as a resolved policies directory of the workspace `root`.
    pub(crate) fn at(root: &Path, path: &Path, relative: &str) -> ResolvedDir {
        ResolvedDir {
            root: root.to_path_buf(),
            path: path.to_path_buf(),
            relative: relative.to_string(),
        }
    }

    pub(crate) fn ids(count: usize) -> Vec<String> {
        (1..=count).map(|n| format!("{n:016X}")).collect()
    }

    pub(crate) fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<_> = fs::read_dir(dir)
            .expect("list")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    #[derive(serde::Deserialize, Debug, PartialEq)]
    pub(crate) struct Back {
        pub(crate) title: Option<String>,
        pub(crate) note: Option<String>,
    }

    pub(crate) fn back(text: &str) -> Back {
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

    /// Number of open handles of `dir` or of files below it, read from `/proc/self/fd`.
    #[cfg(target_os = "linux")]
    fn open_handles_below(dir: &Path) -> usize {
        fs::read_dir("/proc/self/fd")
            .expect("list fds")
            .filter_map(|entry| fs::read_link(entry.ok()?.path()).ok())
            .filter(|target| target.starts_with(dir))
            .count()
    }

    /// REQ-0009: the batch closes each file after it is written and checked. No policy file
    /// handle is open when the next file is created, so a batch of any size needs one
    /// descriptor at a time. `--count 100` must pass under a soft limit of 64 open files.
    #[cfg(target_os = "linux")]
    #[test]
    fn req_0009_batch_of_100_keeps_no_policy_file_handle_open() {
        let dir = temp_dir("many");
        let target = dir.join("p");
        let mut open = Vec::new();
        let paths = init_policies_with(&at(&dir, &target, "p"), &ids(100), None, Some("N"), |_| {
            open.push(open_handles_below(&dir));
        })
        .expect("create");
        assert_eq!(paths.len(), 100);
        assert_eq!(open.len(), 100);
        assert!(open.iter().all(|&count| count == 0), "{open:?}");
        assert_eq!(names(&target).len(), 100);
        assert_eq!(open_handles_below(&dir), 0);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0009: a failure late in a large batch removes every file made before it.
    #[test]
    fn req_0009_rollback_of_a_large_batch_removes_all_created_files() {
        let dir = temp_dir("many-rollback");
        let mut batch = ids(100);
        batch.push(batch[0].clone());
        let error = init_policies(&at(&dir, &dir, "p"), &batch, None, None).expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert!(names(&dir).is_empty(), "{:?}", names(&dir));
        fs::remove_dir_all(&dir).expect("cleanup");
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
