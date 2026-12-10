//! Ticket tests for `tracewerk id --init-policy`: policy directory containment, diagnostics
//! without absolute paths, the policy file note, and an existing policy file. Binary tests run
//! the real `tracewerk`. In-process tests call `run_with` with an injected clock.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::Parser;
use tracewerk_cli::commands::id::run_with;
use tracewerk_cli::{Cli, Command as CliCommand};
use tracewerk_core::error::Diagnostic;
use tracewerk_core::id::EPOCH_2020_UNIX;

/// A temp directory holding a `workspace` and a sibling `outside` directory.
struct Sandbox {
    base: PathBuf,
    workspace: PathBuf,
    outside: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let base = std::env::temp_dir().join(format!(
            "tracewerk-id-cli-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&base);
        let workspace = base.join("workspace");
        let outside = base.join("outside");
        fs::create_dir_all(&workspace).expect("create workspace");
        fs::create_dir_all(&outside).expect("create outside");
        Sandbox {
            base,
            workspace,
            outside,
        }
    }

    fn manifest(&self, policies_dir: &str) {
        let text = format!("policies_dir = {policies_dir:?}\n");
        fs::write(self.workspace.join("tracewerk.toml"), text).expect("write manifest");
    }

    fn id(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&self.workspace)
            .arg("id")
            .args(args)
            .output()
            .expect("run tracewerk")
    }

    /// Runs with `--manifest tracewerk.toml --init-policy`.
    fn init_policy(&self, extra: &[&str]) -> Output {
        let mut args = vec!["--manifest", "tracewerk.toml", "--init-policy"];
        args.extend_from_slice(extra);
        self.id(&args)
    }

    fn assert_escape(&self, output: &Output) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert!(stderr.starts_with("ERROR: E_WORKSPACE_ESCAPE:"), "{stderr}");
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
        assert!(output.stdout.is_empty(), "no ID on a failed run");
        assert_eq!(listing(&self.outside), Vec::<String>::new());
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Every path below `dir`, relative and sorted.
fn listing(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, found: &mut Vec<String>) {
        for entry in fs::read_dir(dir).expect("list") {
            let entry = entry.expect("entry");
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            found.push(name.clone());
            if entry.file_type().expect("type").is_dir() {
                walk(&entry.path(), &format!("{name}/"), found);
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, "", &mut found);
    found.sort();
    found
}

// ---- F1: policy directory containment (REQ-0009) ----

/// REQ-0009
#[test]
fn req_0009_absolute_policies_dir_is_rejected() {
    let sandbox = Sandbox::new();
    let target = sandbox.outside.join("policies");
    sandbox.manifest(&target.to_string_lossy());
    sandbox.assert_escape(&sandbox.init_policy(&[]));
}

/// REQ-0009: an absolute path is not relative, even when it names a spot inside the workspace.
#[test]
fn req_0009_absolute_policies_dir_inside_workspace_is_rejected() {
    let sandbox = Sandbox::new();
    sandbox.manifest(&sandbox.workspace.join("policies").to_string_lossy());
    let output = sandbox.init_policy(&[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.starts_with("ERROR: E_WORKSPACE_ESCAPE:"), "{stderr}");
    assert!(!sandbox.workspace.join("policies").exists());
}

/// REQ-0009
#[test]
fn req_0009_parent_traversal_is_rejected() {
    for dir in [
        "../outside/policies",
        "a/../../outside/policies",
        "../outside",
    ] {
        let sandbox = Sandbox::new();
        sandbox.manifest(dir);
        let output = sandbox.init_policy(&[]);
        sandbox.assert_escape(&output);
    }
}

/// REQ-0009: `..` that stays inside the workspace is still allowed.
#[test]
fn req_0009_parent_traversal_inside_workspace_is_allowed() {
    let sandbox = Sandbox::new();
    sandbox.manifest("a/../policies");
    let output = sandbox.init_policy(&[]);
    assert_eq!(output.status.code(), Some(0));
    let created = listing(&sandbox.workspace.join("policies"));
    assert_eq!(created.len(), 1, "{created:?}");
}

/// REQ-0009
#[test]
fn req_0009_escaping_intermediate_symlink_is_rejected() {
    let sandbox = Sandbox::new();
    std::os::unix::fs::symlink(&sandbox.outside, sandbox.workspace.join("link")).expect("link");
    sandbox.manifest("link/policies");
    sandbox.assert_escape(&sandbox.init_policy(&[]));
}

/// REQ-0009
#[test]
fn req_0009_policies_dir_that_is_an_escaping_symlink_is_rejected() {
    let sandbox = Sandbox::new();
    std::os::unix::fs::symlink(&sandbox.outside, sandbox.workspace.join("link")).expect("link");
    sandbox.manifest("link");
    sandbox.assert_escape(&sandbox.init_policy(&[]));
}

/// REQ-0009: `..` after a symlink resolves through the link, so it can leave the workspace.
#[test]
fn req_0009_parent_after_escaping_symlink_is_rejected() {
    let sandbox = Sandbox::new();
    fs::create_dir(sandbox.outside.join("deep")).expect("dir");
    std::os::unix::fs::symlink(sandbox.outside.join("deep"), sandbox.workspace.join("link"))
        .expect("link");
    sandbox.manifest("link/../policies");
    let output = sandbox.init_policy(&[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.starts_with("ERROR: E_WORKSPACE_ESCAPE:"), "{stderr}");
    assert!(!sandbox.outside.join("policies").exists());
}

/// REQ-0009: the default directory follows intermediate symlinks too.
#[test]
fn req_0009_default_dir_through_escaping_symlink_is_rejected() {
    let sandbox = Sandbox::new();
    std::os::unix::fs::symlink(&sandbox.outside, sandbox.workspace.join(".tracewerk"))
        .expect("link");
    sandbox.assert_escape(&sandbox.id(&["--init-policy"]));
}

/// REQ-0009: a link that stays inside the workspace is fine.
#[test]
fn req_0009_symlink_inside_workspace_is_allowed() {
    let sandbox = Sandbox::new();
    fs::create_dir(sandbox.workspace.join("real")).expect("dir");
    std::os::unix::fs::symlink("real", sandbox.workspace.join("link")).expect("link");
    sandbox.manifest("link/policies");
    let output = sandbox.init_policy(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(listing(&sandbox.workspace.join("real/policies")).len(), 1);
    assert_eq!(listing(&sandbox.outside), Vec::<String>::new());
}

/// REQ-0009: the default relative directory still works.
#[test]
fn req_0009_default_dir_is_created_inside_workspace() {
    let sandbox = Sandbox::new();
    let output = sandbox.id(&["--init-policy"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        listing(&sandbox.workspace.join(".tracewerk/policies")).len(),
        1
    );
}

// ---- F1 follow-up: diagnostics carry no absolute path (REQ-0034) ----

/// The text must not name the sandbox, its canonical form, or any absolute path.
fn assert_no_absolute_path(sandbox: &Sandbox, stderr: &str) {
    let canonical = fs::canonicalize(&sandbox.base).expect("canonical");
    for root in [sandbox.base.as_path(), canonical.as_path()] {
        let root = root.to_string_lossy();
        assert!(!stderr.contains(root.as_ref()), "{stderr}");
    }
    let temp = std::env::temp_dir();
    assert!(
        !stderr.contains(temp.to_string_lossy().as_ref()),
        "{stderr}"
    );
    for word in stderr.split_whitespace() {
        let word = word.trim_end_matches(':');
        assert!(!word.starts_with('/'), "absolute path {word:?} in {stderr}");
    }
}

/// REQ-0034: an escape found through a symlink names the policy path as the manifest gave it.
#[test]
fn req_0034_escape_message_has_the_manifest_path_and_no_absolute_path() {
    let sandbox = Sandbox::new();
    std::os::unix::fs::symlink(&sandbox.outside, sandbox.workspace.join("link")).expect("link");
    sandbox.manifest("link/policies");
    let output = sandbox.init_policy(&[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert_eq!(
        stderr,
        "ERROR: E_WORKSPACE_ESCAPE: link/policies: policies_dir resolves outside the workspace\n"
    );
    assert_no_absolute_path(&sandbox, &stderr);
}

/// REQ-0034: an absolute `policies_dir` is never echoed.
#[test]
fn req_0034_absolute_policies_dir_is_not_echoed() {
    let sandbox = Sandbox::new();
    sandbox.manifest(&sandbox.outside.join("policies").to_string_lossy());
    let output = sandbox.init_policy(&[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.starts_with("ERROR: E_WORKSPACE_ESCAPE:"), "{stderr}");
    assert_no_absolute_path(&sandbox, &stderr);
}

/// REQ-0034: an absolute path inside the workspace is reported relative to the workspace root.
#[test]
fn req_0034_absolute_policies_dir_inside_workspace_is_reported_relative() {
    let sandbox = Sandbox::new();
    sandbox.manifest(&sandbox.workspace.join("policies/sub").to_string_lossy());
    let output = sandbox.init_policy(&[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert_eq!(
        stderr,
        "ERROR: E_WORKSPACE_ESCAPE: policies/sub: policies_dir resolves outside the workspace\n"
    );
    assert_no_absolute_path(&sandbox, &stderr);
}

/// REQ-0034: the symlink loop message has the manifest path and no absolute path.
#[test]
fn req_0034_symlink_loop_message_has_no_absolute_path() {
    let sandbox = Sandbox::new();
    std::os::unix::fs::symlink("b", sandbox.workspace.join("a")).expect("link");
    std::os::unix::fs::symlink("a", sandbox.workspace.join("b")).expect("link");
    sandbox.manifest("a/policies");
    let output = sandbox.init_policy(&[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert_eq!(
        stderr,
        "ERROR: E_SYMLINK_LOOP: a/policies: symlink loop detected\n"
    );
    assert_no_absolute_path(&sandbox, &stderr);
}

/// REQ-0034: the same workspace at two checkout paths gives identical diagnostics.
#[test]
fn req_0034_diagnostics_are_identical_across_checkout_paths() {
    let mut seen = Vec::new();
    for absolute in [false, true] {
        let first = Sandbox::new();
        let second = Sandbox::new();
        for sandbox in [&first, &second] {
            if absolute {
                sandbox.manifest(&sandbox.outside.join("policies").to_string_lossy());
            } else {
                std::os::unix::fs::symlink(&sandbox.outside, sandbox.workspace.join("link"))
                    .expect("link");
                sandbox.manifest("link/policies");
            }
        }
        let (one, two) = (first.init_policy(&[]), second.init_policy(&[]));
        assert_eq!(one.stderr, two.stderr);
        assert_eq!(one.status.code(), two.status.code());
        seen.push(one.stderr);
    }
    assert!(seen.iter().all(|text| !text.is_empty()));
}

type Setup = fn(&Sandbox);

/// The failing cases that need only a workspace setup. Each one names its manifest.
fn failing_cases() -> Vec<(&'static str, Setup)> {
    vec![
        ("escape through a link", |sandbox| {
            std::os::unix::fs::symlink(&sandbox.outside, sandbox.workspace.join("link"))
                .expect("link");
            sandbox.manifest("link/policies");
        }),
        ("absolute policies_dir", |sandbox| {
            sandbox.manifest(&sandbox.workspace.join("policies").to_string_lossy());
        }),
        ("symlink loop", |sandbox| {
            std::os::unix::fs::symlink("b", sandbox.workspace.join("a")).expect("link");
            std::os::unix::fs::symlink("a", sandbox.workspace.join("b")).expect("link");
            sandbox.manifest("a/policies");
        }),
        ("invalid manifest", |sandbox| {
            fs::write(
                sandbox.workspace.join("tracewerk.toml"),
                "policies_dir = [\n",
            )
            .expect("write manifest");
        }),
        ("missing manifest", |_| {}),
    ]
}

/// REQ-0034: no `tracewerk id` diagnostic has an absolute path. The text does not change with
/// the checkout path or with the directory the command runs from.
#[test]
fn req_0034_id_diagnostics_have_no_absolute_path_across_directories() {
    for (name, setup) in failing_cases() {
        let mut texts = Vec::new();
        // The second run starts in a directory outside the workspace.
        for run_from_outside in [false, true] {
            let sandbox = Sandbox::new();
            setup(&sandbox);
            let manifest = sandbox.workspace.join("tracewerk.toml");
            let manifest = manifest.to_string_lossy();
            let cwd = if run_from_outside {
                &sandbox.outside
            } else {
                &sandbox.workspace
            };
            let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
                .current_dir(cwd)
                .args(["id", "--init-policy", "--manifest", &manifest])
                .output()
                .expect("run tracewerk");
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            assert_eq!(output.status.code(), Some(2), "{name}: {stderr}");
            assert!(stderr.starts_with("ERROR: E_"), "{name}: {stderr}");
            assert!(output.stdout.is_empty(), "{name}: no ID on a failed run");
            assert_no_absolute_path(&sandbox, &stderr);
            texts.push(stderr);
        }
        assert_eq!(texts[0], texts[1], "{name}");
    }
    // These two messages name an ID, so they run through `run_with` with a fixed clock.
    let fixed_clock_cases: [(&str, Setup, &str); 2] = [
        (
            "existing policy file",
            |sandbox| {
                sandbox.manifest("policies");
                let dir = sandbox.workspace.join("policies");
                fs::create_dir(&dir).expect("dir");
                fs::write(dir.join("0000000000000001.toml"), "# Keep this\n").expect("write");
            },
            "ERROR: E_IO: policies/0000000000000001.toml:",
        ),
        (
            "blocked policies directory",
            |sandbox| {
                fs::write(sandbox.workspace.join("policies"), "A file\n").expect("write");
                sandbox.manifest("policies");
            },
            "ERROR: E_IO: policies/0000000000000001.toml:",
        ),
    ];
    for (name, setup, start) in fixed_clock_cases {
        let mut texts = Vec::new();
        for _ in 0..2 {
            let sandbox = Sandbox::new();
            setup(&sandbox);
            let manifest = sandbox.workspace.join("tracewerk.toml");
            let manifest = manifest.to_string_lossy().into_owned();
            let run = run_at(
                &["--init-policy", "--manifest", &manifest],
                at(EPOCH_2020_UNIX),
                &[1],
            );
            assert_eq!(run.code, 2, "{name}: {}", run.stderr);
            assert_no_absolute_path(&sandbox, &run.stderr);
            texts.push(run.stderr);
        }
        assert_eq!(texts[0], texts[1], "{name}");
        assert!(texts[0].starts_with(start), "{name}: {}", texts[0]);
    }
}

/// REQ-0008, REQ-0009: the policy file holds the full note, stdout only the first line.
#[test]
fn req_0008_multi_line_note_is_written_in_full_to_the_policy_file() {
    for note in [
        "first\nsecond\nthird",
        "first\r\nsecond",
        "first\u{2028}second",
        "\nx",
    ] {
        let sandbox = Sandbox::new();
        sandbox.manifest("policies");
        let output = sandbox.init_policy(&["--count", "3", "--title", "T", "--note", note]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{note:?}: {stderr}");
        let stdout = String::from_utf8(output.stdout).expect("utf8");
        assert_eq!(stdout.lines().count(), 3, "{note:?}: {stdout:?}");
        let first = note.split(['\n', '\r', '\u{2028}']).next().expect("first");
        for line in stdout.lines() {
            assert!(line.ends_with(&format!(" # T | {first}")), "{line:?}");
            assert!(!line.contains("second"), "{line:?}");
        }
        let files = listing(&sandbox.workspace.join("policies"));
        assert_eq!(files.len(), 3, "{files:?}");
        for file in files {
            let text = fs::read_to_string(sandbox.workspace.join("policies").join(file))
                .expect("read policy");
            let table: toml::Table = text.parse().expect("valid toml");
            assert_eq!(table["title"].as_str(), Some("T"));
            assert_eq!(table["note"].as_str(), Some(note), "{text}");
        }
    }
}

// ---- in-process runs ----

fn parse(args: &[&str]) -> tracewerk_cli::commands::id::IdArgs {
    let mut argv = vec!["tracewerk", "id"];
    argv.extend_from_slice(args);
    match Cli::try_parse_from(argv).expect("valid arguments").command {
        CliCommand::Id(args) => args,
        CliCommand::Extract(_) => unreachable!("an id subcommand was parsed"),
    }
}

struct Run {
    code: u8,
    stdout: String,
    stderr: String,
}

fn run_at(args: &[&str], now: SystemTime, script: &[u64]) -> Run {
    let mut values = script.iter().copied();
    let entropy = move || -> Result<u64, Diagnostic> { Ok(values.next().unwrap_or(0)) };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = run_with(&parse(args), now, entropy, &mut stdout, &mut stderr);
    Run {
        code,
        stdout: String::from_utf8(stdout).expect("utf8"),
        stderr: String::from_utf8(stderr).expect("utf8"),
    }
}

fn at(unix_seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(unix_seconds)
}

// ---- F4: existing policy file (REQ-0009) ----

/// REQ-0009
#[test]
fn req_0009_existing_policy_file_exits_2_and_stays_unchanged() {
    let sandbox = Sandbox::new();
    sandbox.manifest("policies");
    let dir = sandbox.workspace.join("policies");
    fs::create_dir(&dir).expect("dir");
    // Hour 0 and entropy 2 make the second ID `0000000000000002`.
    let existing = dir.join("0000000000000002.toml");
    fs::write(&existing, "# Keep this\n").expect("write");
    let manifest = sandbox.workspace.join("tracewerk.toml");
    let manifest = manifest.to_string_lossy();
    let run = run_at(
        &[
            "--count",
            "3",
            "--init-policy",
            "--manifest",
            &manifest,
            "--title",
            "T",
        ],
        at(EPOCH_2020_UNIX),
        &[1, 2, 3],
    );
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(
        run.stdout.is_empty(),
        "no ID on a failed run: {:?}",
        run.stdout
    );
    // The file is named relative to the workspace, never as an absolute path.
    assert_eq!(
        run.stderr,
        "ERROR: E_IO: policies/0000000000000002.toml: policy file already exists for \
         Tracewerk ID 0000000000000002 (\"T\")\n"
    );
    assert_eq!(fs::read(&existing).expect("read"), b"# Keep this\n");
    assert_eq!(listing(&dir), ["0000000000000002.toml"]);
}
