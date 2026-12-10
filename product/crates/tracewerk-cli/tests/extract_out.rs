//! Ticket tests for `tracewerk extract --out` protecting source files. Runs the real binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const SOURCE: &str = "TW:DEF:A000000000000001\n";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-cli-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).expect("create dirs");
        fs::write(root.join("src/a.txt"), SOURCE).expect("write source");
        let manifest = "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = \"src\"\n\
                        include = [\"**/*.txt\"]\n";
        fs::write(root.join("tracewerk.toml"), manifest).expect("write manifest");
        Workspace { root }
    }

    fn extract(&self, out: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&self.root)
            .args(["extract", "--out"])
            .arg(out)
            .output()
            .expect("run tracewerk")
    }

    fn assert_rejected(&self, out: &Path) {
        let output = self.extract(out);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert!(stderr.contains("ERROR: E_IO:"), "{stderr}");
        assert_eq!(
            fs::read_to_string(self.root.join("src/a.txt")).expect("read"),
            SOURCE
        );
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// REQ-0003
#[test]
fn req_0003_out_naming_matched_source_file_is_rejected() {
    Workspace::new().assert_rejected(Path::new("src/a.txt"));
}

/// REQ-0003
#[test]
fn req_0003_out_naming_source_through_symlink_is_rejected() {
    let ws = Workspace::new();
    std::os::unix::fs::symlink("src/a.txt", ws.root.join("alias.json")).expect("symlink");
    ws.assert_rejected(Path::new("alias.json"));
    assert!(
        fs::symlink_metadata(ws.root.join("alias.json"))
            .expect("meta")
            .is_symlink()
    );
}

/// REQ-0003
#[test]
fn req_0003_out_naming_source_through_hard_link_is_rejected() {
    let ws = Workspace::new();
    fs::hard_link(ws.root.join("src/a.txt"), ws.root.join("hard.json")).expect("hard link");
    ws.assert_rejected(Path::new("hard.json"));
}

/// REQ-0003
#[test]
fn req_0003_out_naming_source_that_is_itself_a_symlink_is_rejected() {
    let ws = Workspace::new();
    fs::write(ws.root.join("real.txt"), SOURCE).expect("write");
    std::os::unix::fs::symlink("../real.txt", ws.root.join("src/b.txt")).expect("symlink");
    let output = ws.extract(Path::new("real.txt"));
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(ws.root.join("real.txt")).expect("read"),
        SOURCE
    );
}

/// REQ-0003
#[test]
fn req_0003_out_naming_source_root_is_rejected() {
    Workspace::new().assert_rejected(Path::new("src"));
}

/// REQ-0003
#[test]
fn req_0003_out_to_unrelated_file_still_works() {
    let ws = Workspace::new();
    let output = ws.extract(Path::new("out.json"));
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = fs::read_to_string(ws.root.join("out.json")).expect("out");
    assert!(json.contains("\"schema_version\": 1"));
    assert_eq!(
        fs::read_to_string(ws.root.join("src/a.txt")).expect("read"),
        SOURCE
    );
}

/// REQ-0003: a dangling link stays a link and the output lands at its target.
#[test]
fn req_0003_out_through_dangling_symlink_keeps_link_and_writes_target() {
    let ws = Workspace::new();
    fs::create_dir(ws.root.join("dist")).expect("dir");
    std::os::unix::fs::symlink("dist/out.json", ws.root.join("link.json")).expect("symlink");
    let output = ws.extract(Path::new("link.json"));
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let meta = fs::symlink_metadata(ws.root.join("link.json")).expect("meta");
    assert!(meta.is_symlink(), "the link must stay a link");
    let json = fs::read_to_string(ws.root.join("dist/out.json")).expect("target");
    assert!(json.contains("\"schema_version\": 1"));
}
