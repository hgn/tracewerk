//! Regression tests for Stage-2 review finding F12: globs match raw path bytes.

#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::error::E_IO;
use tracewerk_core::extract::extract_workspace;
use tracewerk_core::manifest::{Manifest, parse_manifest};
use tracewerk_core::walker::select_files;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("tracewerk-utf8-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).expect("create workspace");
        TempDir(root)
    }

    fn write_bytes(&self, name: &[u8], content: &str) -> std::io::Result<()> {
        let path = self.0.join("src").join(OsStr::from_bytes(name));
        fs::write(path, content)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn manifest(include: &str) -> Manifest {
    let text = format!(
        "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = \"src\"\ninclude = [{include:?}]\n"
    );
    parse_manifest(&text, "tracewerk.toml").expect("valid manifest")
}

/// Literal U+FFFD name and a name with the invalid byte 0xFF.
/// Linux accepts both names, so a refusal is a test failure.
fn setup() -> TempDir {
    let temp = TempDir::new();
    temp.write_bytes("a\u{fffd}.txt".as_bytes(), "TW:DEF:A000000000000001\n")
        .expect("this file system must accept a file name with a literal U+FFFD");
    temp.write_bytes(b"a\xff.txt", "TW:DEF:A000000000000002\n")
        .expect("this file system must accept a file name with the invalid UTF-8 byte 0xFF");
    temp
}

/// REQ-0005, REQ-0003 (F12): a literal U+FFFD in a glob never matches an invalid UTF-8 name.
#[test]
fn req_0005_literal_replacement_char_glob_does_not_match_invalid_utf8_name() {
    let temp = setup();
    let selection = select_files(&temp.0, &manifest("a\u{fffd}.txt").sources[0]);
    let names: Vec<_> = selection
        .files
        .iter()
        .map(|f| f.relative.as_str())
        .collect();
    assert_eq!(names, ["src/a\u{fffd}.txt"]);
    assert!(selection.errors.is_empty(), "{:?}", selection.errors);
}

/// REQ-0005, REQ-0003 (F12): a selected invalid UTF-8 name is `E_IO`, not a silent collision.
#[test]
fn req_0005_selected_invalid_utf8_name_is_e_io_without_collision() {
    let temp = setup();
    let selection = select_files(&temp.0, &manifest("*.txt").sources[0]);
    let names: Vec<_> = selection
        .files
        .iter()
        .map(|f| f.relative.as_str())
        .collect();
    assert_eq!(names, ["src/a\u{fffd}.txt"]);
    assert_eq!(selection.errors.len(), 1, "{:?}", selection.errors);
    let error = &selection.errors[0];
    assert_eq!(error.code, E_IO);
    assert_eq!(error.file.as_deref(), Some("src/a\\xFF.txt"));
    assert!(
        error.message.contains("not valid UTF-8"),
        "{}",
        error.message
    );

    let outcome = extract_workspace(&temp.0, &manifest("*.txt"));
    assert_eq!(outcome.exit_code, 2);
    assert!(outcome.intermediate.is_none());
    assert!(outcome.diagnostics.iter().any(|d| d.code == E_IO));
}
