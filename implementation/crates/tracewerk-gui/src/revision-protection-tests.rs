//! REQ-0076, REQ-0070: copy protection for missing/ambiguous/unsupported sources,
//! clipboard retry invalidation, session-only zero-write verification, and ID collision/preservation.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use tempfile::TempDir;
use tracewerk_core::{GeneratedId, LinkRole};

use super::draft_tests::{copy_dir_all, workspace_digests};
use super::revision_state_tests::{FakeClipboard, temp_market_bell};
use super::*;

struct SequenceIdGenerator {
    ids: Vec<String>,
}

impl IdGenerator for SequenceIdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String> {
        let id = self.ids.remove(0);
        Ok(GeneratedId {
            role,
            id: id.clone(),
            token: format!("TW:DEF:{id}"),
        })
    }
}

struct FailingClipboard;

impl Clipboard for FailingClipboard {
    fn write(&mut self, _text: &str) -> Result<(), String> {
        Err("clipboard unavailable".to_string())
    }
}

fn workspace_mtimes(root: &Path) -> BTreeMap<PathBuf, SystemTime> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, SystemTime>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if entry.file_type().expect("file type").is_dir() {
                walk(base, &path, out);
            } else {
                let mtime = entry
                    .metadata()
                    .expect("metadata")
                    .modified()
                    .expect("mtime");
                let rel = path
                    .strip_prefix(base)
                    .expect("relative path")
                    .to_path_buf();
                out.insert(rel, mtime);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn run_session_only_sequence(manifest: &Path) {
    let mut model = ViewModel::open(manifest);
    let mut clipboard = FakeClipboard::new();

    // 5 New ID actions with 10 edits (title + description each)
    for i in 0..5 {
        model.new_id().expect("new id");
        model.set_draft_title(&format!("Draft {i}"));
        model.set_draft_description(&format!("Desc {i}"));
    }
    // 2 copies and 1 reload
    model.copy_id_with(&mut clipboard).expect("copy id");
    model
        .copy_definition_with(&mut clipboard)
        .expect("copy def");
    model.reload();
}

fn is_write_syscall(line: &str) -> bool {
    let write_ops = [
        "creat(",
        "truncate(",
        "ftruncate(",
        "rename(",
        "renameat(",
        "renameat2(",
        "unlink(",
        "unlinkat(",
        "mkdir(",
        "mkdirat(",
        "rmdir(",
        "link(",
        "linkat(",
        "symlink(",
        "symlinkat(",
    ];
    if write_ops.iter().any(|op| line.contains(op)) {
        return true;
    }
    if line.contains("open(") || line.contains("openat(") || line.contains("openat2(") {
        return ["O_WRONLY", "O_RDWR", "O_CREAT", "O_TRUNC", "O_APPEND"]
            .iter()
            .any(|flag| line.contains(flag));
    }
    false
}

fn quoted_paths_in_strace_line(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else {
            break;
        };
        out.push(&after[..end]);
        rest = &after[end + 1..];
    }
    out
}

#[test]
fn req_0076_missing_ambiguous_and_unsupported_block_copy_and_keep_draft() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join("specs")).expect("specs");
    fs::create_dir_all(root.join("notes")).expect("notes");
    fs::write(
        root.join("tracewerk.toml"),
        r#"
[[sources]]
name = "md"
kind = "markdown"
root = "specs"
include = ["**/*.md"]

[[sources]]
name = "txt"
kind = "text"
root = "notes"
include = ["**/*.txt"]
"#,
    )
    .expect("manifest");
    fs::write(
        root.join("specs/reqs.md"),
        "# TW:DEF:A000000000000001 Req One\n\nBody one.\n",
    )
    .expect("reqs.md");

    let manifest = root.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.select("A000000000000001");
    model.revise_selected().expect("revise");
    model.set_draft_title("Kept draft title");

    let mut clipboard = FakeClipboard::new();

    // 1. Missing
    fs::write(root.join("specs/reqs.md"), "# Empty\n").expect("remove req");
    model.reload();
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Missing)
    );
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Kept draft title");

    // 2. Ambiguous (duplicate ID)
    fs::write(
        root.join("specs/reqs.md"),
        "# TW:DEF:A000000000000001 First\n\n# TW:DEF:A000000000000001 Second\n",
    )
    .expect("dup req");
    model.reload();
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Kept draft title");

    // 3. Unsupported (text source)
    fs::write(root.join("specs/reqs.md"), "").expect("clear md");
    fs::write(
        root.join("notes/reqs.txt"),
        "TW:DEF:A000000000000001 Text req\n",
    )
    .expect("text req");
    model.reload();
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Kept draft title");
}

#[test]
fn req_0076_unsupported_source_blocks_copy_immediately_on_revise_before_reload() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join("notes")).expect("notes");
    fs::write(
        root.join("tracewerk.toml"),
        r#"
[[sources]]
name = "txt"
kind = "text"
root = "notes"
include = ["**/*.txt"]
"#,
    )
    .expect("manifest");
    fs::write(
        root.join("notes/reqs.txt"),
        "TW:DEF:A000000000000001 Text req\n",
    )
    .expect("text req");

    let mut model = ViewModel::open(&root.join("tracewerk.toml"));
    model.select("A000000000000001");
    model.revise_selected().expect("revise");
    model.set_draft_title("Edited text req");

    let mut clipboard = FakeClipboard::new();
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(!model.can_copy_definition());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Edited text req");
}

#[test]
fn req_0076_retry_copy_invalidated_when_reload_makes_revision_stale() {
    let (_dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    let req_id = model.requirements()[0].id.clone();
    model.select(&req_id);
    let source_rel = model
        .revise_selected()
        .expect("revise")
        .revision_base()
        .expect("base")
        .file
        .clone();
    model.set_draft_title("Edited before clipboard failure");

    let mut failing = FailingClipboard;
    assert!(model.copy_definition_with(&mut failing).is_err());
    assert!(model.can_retry_copy());

    // Change note on disk and reload -> retry payload must be invalidated
    let source_path = ws.join(&source_rel);
    let orig_text = fs::read_to_string(&source_path).expect("read");
    let marker = format!("TW:DEF:{req_id}");
    let req_start = orig_text.find(&marker).expect("find req");
    let note_offset = orig_text[req_start..].find("note: ").expect("find note");
    let mut updated = orig_text.clone();
    updated.insert_str(req_start + note_offset + "note: ".len(), "newer-note ");
    fs::write(&source_path, updated).expect("write");

    model.reload();
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Stale)
    );
    assert!(!model.can_retry_copy());
    let mut clipboard = FakeClipboard::new();
    assert!(model.retry_copy_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
}

#[test]
fn req_0070_session_only_zero_writes_collisions_and_revision_id_preserved() {
    if let Some(manifest) = std::env::var_os("TRACEWERK_STRACE_MANIFEST") {
        run_session_only_sequence(Path::new(&manifest));
        return;
    }

    let (dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let digests_before = workspace_digests(&ws);
    let mtimes_before = workspace_mtimes(&ws);

    // Trace file writes in a child process via strace
    let trace_path = dir.path().join("writes.strace");
    let exe = std::env::current_exe().expect("current exe");
    match Command::new("strace")
        .args([
            "-f",
            "-e",
            "trace=open,openat,openat2,creat,truncate,ftruncate,rename,renameat,renameat2,unlink,unlinkat,mkdir,mkdirat,rmdir,link,linkat,symlink,symlinkat",
            "-o",
        ])
        .arg(&trace_path)
        .arg(&exe)
        .args([
            "--exact",
            "model::revision_protection_tests::req_0070_session_only_zero_writes_collisions_and_revision_id_preserved",
            "--nocapture",
        ])
        .env("TRACEWERK_STRACE_MANIFEST", &manifest)
        // Under cargo-llvm-cov the child writes a coverage profile; keep it inside the tempdir.
        .env("LLVM_PROFILE_FILE", dir.path().join("child-%p.profraw"))
        .status()
    {
        Ok(status) => {
            assert!(status.success(), "strace child failed: {status}");

            let tempdir_canon = fs::canonicalize(dir.path()).expect("canonical tempdir");
            let trace_text = fs::read_to_string(&trace_path).expect("read strace log");
            for line in trace_text.lines() {
                // Failed calls (such as mkdir on an existing parent) change nothing.
                if !is_write_syscall(line) || line.contains(" = -1 ") {
                    continue;
                }
                let paths = quoted_paths_in_strace_line(line);
                for raw_path in paths {
                    let p = Path::new(raw_path);
                    let inside = p.starts_with(dir.path()) || p.starts_with(&tempdir_canon);
                    assert!(inside, "unexpected file write outside test tempdir: {line}");
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("skipping strace write-check: strace not found on PATH");
        }
        Err(err) => panic!("run strace: {err}"),
    }

    run_session_only_sequence(&manifest);

    assert_eq!(workspace_digests(&ws), digests_before);
    assert_eq!(workspace_mtimes(&ws), mtimes_before);

    let mut model = ViewModel::open(&manifest);
    let mut clipboard = FakeClipboard::new();
    for i in 0..5 {
        model.new_id().expect("new id");
        model.set_draft_title(&format!("Draft {i}"));
        model.set_draft_description(&format!("Desc {i}"));
    }
    model.copy_id_with(&mut clipboard).expect("copy id");
    model
        .copy_definition_with(&mut clipboard)
        .expect("copy def");
    model.reload();

    // Forced collision with workspace ID and open draft ID
    let ws_id = model.requirements()[0].id.clone();
    let open_draft_id = model.drafts()[0].id.clone();
    let fresh_id = "F000000000000099".to_string();
    let mut id_gen = SequenceIdGenerator {
        ids: vec![ws_id.clone(), open_draft_id.clone(), fresh_id.clone()],
    };
    let created_id = model
        .new_id_with(&mut id_gen)
        .expect("collision redraw")
        .id
        .clone();
    assert_eq!(created_id, fresh_id);
    assert!(!model.requirements().iter().any(|r| r.id == created_id));

    // Revision keeps its ID in all cases
    model.select(&ws_id);
    model.revise_selected().expect("revise");
    model.set_draft_title("Changed");
    model.reload();
    assert_eq!(model.active_draft().unwrap().id, ws_id);

    let existing_ids: BTreeSet<String> =
        model.requirements().iter().map(|r| r.id.clone()).collect();
    assert!(existing_ids.contains(&ws_id));
    let _ = copy_dir_all;
}
