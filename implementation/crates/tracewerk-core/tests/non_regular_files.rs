//! Regression: a FIFO, a socket or a symlink loop named like a policy file must never hang
//! extraction, and must never be skipped without a diagnostic.

#![cfg(unix)]

use std::fs;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tracewerk_core::extract::extract_workspace;
use tracewerk_core::manifest::parse_manifest;
use tracewerk_core::walker::SelectedFile;

const POLICY: &str = "A000000000000001";

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("tracewerk-nonreg-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("ws/.tracewerk/policies")).expect("create workspace");
        TempDir(root)
    }

    fn ws(&self) -> PathBuf {
        self.0.join("ws")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Creates a FIFO with the `mkfifo` tool. `false` when the tool is missing.
fn make_fifo(path: &Path) -> bool {
    Command::new("mkfifo")
        .arg(path)
        .status()
        .is_ok_and(|s| s.success())
}

/// Runs `job` on a thread. A hang fails the test instead of stalling the suite.
fn finishes<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(job());
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("call must not block")
}

fn selected(ws: &Path, relative: &str) -> SelectedFile {
    let ws = fs::canonicalize(ws).expect("canonical workspace");
    SelectedFile {
        relative: relative.to_string(),
        absolute: ws.join(relative),
        workspace: ws,
    }
}

/// The open of a socket fails by itself (`ENXIO`), so only the code is the same there.
fn assert_not_regular(file: SelectedFile, message: &str) {
    let error = finishes(move || file.open()).expect_err("non-regular file must be rejected");
    assert_eq!(error.code, "E_IO");
    assert!(error.message.contains(message), "{}", error.message);
}

#[test]
fn req_0005_fifo_policy_name_does_not_hang_extraction() {
    let temp = TempDir::new("extract");
    assert!(make_fifo(
        &temp.ws().join(format!(".tracewerk/policies/{POLICY}.toml"))
    ));
    let manifest = parse_manifest("", "tracewerk.toml").expect("manifest");
    let ws = temp.ws();
    let outcome = finishes(move || extract_workspace(&ws, &manifest));
    assert_ne!(outcome.exit_code, 0);
    assert!(
        outcome.diagnostics.iter().any(|d| d.code == "E_IO"),
        "{:?}",
        outcome.diagnostics
    );
}

#[test]
fn req_0005_policy_symlink_loop_is_reported_not_skipped() {
    let temp = TempDir::new("loop");
    let link = temp.ws().join(format!(".tracewerk/policies/{POLICY}.toml"));
    std::os::unix::fs::symlink(format!("{POLICY}.toml"), &link).expect("symlink");
    let manifest = parse_manifest("", "tracewerk.toml").expect("manifest");
    let ws = temp.ws();
    let outcome = finishes(move || extract_workspace(&ws, &manifest));
    assert_ne!(outcome.exit_code, 0);
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.code == "E_SYMLINK_LOOP"),
        "{:?}",
        outcome.diagnostics
    );
}

#[test]
fn req_0005_open_reports_fifo_as_not_a_regular_file() {
    let temp = TempDir::new("fifo");
    assert!(make_fifo(&temp.ws().join("pipe.txt")));
    assert_not_regular(selected(&temp.ws(), "pipe.txt"), "not a regular file");
}

#[test]
fn req_0005_open_reports_symlink_to_fifo_as_not_a_regular_file() {
    let temp = TempDir::new("link");
    assert!(make_fifo(&temp.ws().join("pipe.txt")));
    std::os::unix::fs::symlink("pipe.txt", temp.ws().join("link.txt")).expect("symlink");
    assert_not_regular(selected(&temp.ws(), "link.txt"), "not a regular file");
}

#[test]
fn req_0005_open_reports_socket_as_not_a_regular_file() {
    let temp = TempDir::new("socket");
    let _listener = UnixListener::bind(temp.ws().join("sock.txt")).expect("bind socket");
    assert_not_regular(selected(&temp.ws(), "sock.txt"), "cannot read file");
}

#[test]
fn req_0005_open_still_reads_regular_files() {
    let temp = TempDir::new("regular");
    fs::write(temp.ws().join("a.txt"), "x").expect("write");
    assert!(selected(&temp.ws(), "a.txt").open().is_ok());
}
