//! Ticket tests for `tracewerk id`: one stdout line per ID and the E_CLOCK exit path.
//! Binary tests run the real `tracewerk`. In-process tests call `run_with`, the entry point
//! `main` uses, with an injected clock. Policy directory tests are in `id_policy_cli.rs`.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::Parser;
use tracewerk_cli::commands::id::{exit_code, run_with};
use tracewerk_cli::{Cli, Command as CliCommand};
use tracewerk_core::error::{Diagnostic, E_CLI, E_CLOCK, E_IO};
use tracewerk_core::id::{EPOCH_2020_UNIX, EXIT_CODE_CLOCK, MAX_HOUR};

/// A temp directory holding a `workspace`.
struct Sandbox {
    base: PathBuf,
    workspace: PathBuf,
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
        fs::create_dir_all(&workspace).expect("create workspace");
        Sandbox { base, workspace }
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

// ---- F2: one stdout line per ID (REQ-0008) ----

const BREAKS: [&str; 7] = [
    "a\nb",
    "a\r\nb",
    "a\rb",
    "a\u{2028}b",
    "a\u{85}b",
    "a\x0Bb",
    "\n",
];

/// REQ-0008: a line break in `--title` is rejected as an invalid flag value.
#[test]
fn req_0008_line_breaks_in_title_are_rejected() {
    for text in BREAKS {
        for init in [false, true] {
            let sandbox = Sandbox::new();
            let mut args = vec!["--count", "3", "--title", text];
            if init {
                args.push("--init-policy");
            }
            let output = sandbox.id(&args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(2), "{text:?}: {stderr}");
            assert!(stderr.starts_with("ERROR: E_CLI:"), "{stderr}");
            assert_eq!(stderr.lines().count(), 1, "{stderr}");
            assert!(output.stdout.is_empty(), "{text:?}");
            assert_eq!(listing(&sandbox.workspace), Vec::<String>::new());
        }
    }
}

/// REQ-0008: a title with a line break is rejected even when the note is valid.
#[test]
fn req_0008_title_with_line_break_and_valid_note_is_rejected() {
    let sandbox = Sandbox::new();
    let output = sandbox.id(&["--title", "a\nb", "--note", "fine", "--init-policy"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(listing(&sandbox.workspace), Vec::<String>::new());
}

/// REQ-0008: the first line of a note goes to stdout, with one line per ID.
#[test]
fn req_0008_multi_line_note_prints_only_its_first_line() {
    let cases = [
        ("first\nsecond", "first"),
        ("first\r\nsecond", "first"),
        ("first\rsecond", "first"),
        ("first\u{2028}second", "first"),
        ("first\u{85}second", "first"),
        ("first\x0Bsecond", "first"),
        ("first\n", "first"),
        ("\nsecond", ""),
        ("\n", ""),
    ];
    for (note, first) in cases {
        for title in [None, Some("T")] {
            let sandbox = Sandbox::new();
            let mut args = vec!["--count", "3", "--role", "DEF", "--note", note];
            if let Some(title) = title {
                args.extend(["--title", title]);
            }
            let output = sandbox.id(&args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(0), "{note:?}: {stderr}");
            let stdout = String::from_utf8(output.stdout).expect("utf8");
            assert_eq!(stdout.matches('\n').count(), 3, "{note:?}: {stdout:?}");
            assert!(!stdout.contains('\r'), "{note:?}: {stdout:?}");
            for line in stdout.lines() {
                let (token, comment) = line.split_once(" # ").unwrap_or((line, ""));
                assert!(token.starts_with("TW:DEF:"), "{line:?}");
                let expected = match title {
                    Some(title) => format!("{title} | {first}"),
                    None => first.to_string(),
                };
                assert_eq!(comment, expected, "{line:?}");
            }
        }
    }
}

/// REQ-0008: valid text gives exactly one line per ID, including empty and non-ASCII text.
#[test]
fn req_0008_one_stdout_line_per_generated_id() {
    let sandbox = Sandbox::new();
    for (title, note) in [
        (Some("Entrée"), Some("tab\tkept")),
        (Some(""), None),
        (None, Some("a | b # c")),
        (Some("T"), Some("multi\nline\r\nnote")),
    ] {
        let mut args = vec!["--count", "4"];
        for (flag, value) in [("--title", title), ("--note", note)] {
            if let Some(value) = value {
                args.extend([flag, value]);
            }
        }
        let output = sandbox.id(&args);
        assert_eq!(output.status.code(), Some(0));
        let stdout = String::from_utf8(output.stdout).expect("utf8");
        assert_eq!(stdout.matches('\n').count(), 4, "{stdout:?}");
        assert!(stdout.ends_with('\n'));
        assert!(!stdout.contains('\r'));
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

// ---- F3: E_CLOCK through the real exit path (REQ-0007) ----

/// REQ-0007: the exit code `run_with` returns is the shared `EXIT_CODE_CLOCK` constant.
#[test]
fn req_0007_clock_before_2020_exits_with_the_clock_exit_code() {
    for now in [
        at(EPOCH_2020_UNIX - 1),
        at(0),
        UNIX_EPOCH - Duration::from_secs(1),
    ] {
        let run = run_at(&["--count", "2"], now, &[1, 2]);
        assert_eq!(run.code, EXIT_CODE_CLOCK, "{}", run.stderr);
        assert!(run.stderr.starts_with("ERROR: E_CLOCK: "), "{}", run.stderr);
        assert_eq!(run.stderr.lines().count(), 1, "{}", run.stderr);
        assert!(run.stdout.is_empty());
    }
}

/// REQ-0007
#[test]
fn req_0007_clock_past_20_bit_range_exits_with_the_clock_exit_code() {
    let last = EPOCH_2020_UNIX + MAX_HOUR * 3600;
    let run = run_at(&[], at(last), &[1]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout, "FFFFF00000000001\n");
    let run = run_at(&[], at(last + 3600), &[1]);
    assert_eq!(run.code, EXIT_CODE_CLOCK, "{}", run.stderr);
    assert!(run.stderr.starts_with("ERROR: E_CLOCK: "), "{}", run.stderr);
    assert!(run.stdout.is_empty());
}

/// REQ-0007: a clock error stops the run before any policy file is created.
#[test]
fn req_0007_clock_error_creates_no_policy_file() {
    let sandbox = Sandbox::new();
    sandbox.manifest("policies");
    let manifest = sandbox.workspace.join("tracewerk.toml");
    let manifest = manifest.to_string_lossy();
    let run = run_at(
        &["--init-policy", "--manifest", &manifest],
        at(EPOCH_2020_UNIX - 1),
        &[1],
    );
    assert_eq!(run.code, EXIT_CODE_CLOCK, "{}", run.stderr);
    assert!(!sandbox.workspace.join("policies").exists());
}

// ---- F5: the process exit status (REQ-0007) ----

/// REQ-0007: `main` returns what `main_code` returns. `E_CLOCK` and `E_IO` both map to 2.
#[test]
fn req_0007_diagnostic_codes_map_to_exit_status_2() {
    for code in [E_CLOCK, E_IO, E_CLI] {
        let diagnostic = Diagnostic::error(code, None, None, "message");
        assert_eq!(exit_code(&diagnostic), 2, "{code}");
    }
}

/// REQ-0007: a clock error and a success take the same path as `main`, up to the exit status.
#[test]
fn req_0007_run_with_returns_2_for_clock_and_io_and_0_for_success() {
    let run = run_at(&[], at(EPOCH_2020_UNIX - 1), &[1]);
    assert_eq!(
        (run.code, run.stderr.starts_with("ERROR: E_CLOCK: ")),
        (2, true)
    );
    let run = run_at(&[], at(EPOCH_2020_UNIX), &[1]);
    assert_eq!(
        (run.code, run.stderr.is_empty()),
        (0, true),
        "{}",
        run.stderr
    );
    // A failed stdout write is E_IO.
    struct Broken;
    impl std::io::Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("closed"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut stderr = Vec::new();
    let entropy = || -> Result<u64, Diagnostic> { Ok(1) };
    let code = run_with(
        &parse(&[]),
        at(EPOCH_2020_UNIX),
        entropy,
        &mut Broken,
        &mut stderr,
    );
    assert_eq!(code, 2);
    assert!(String::from_utf8_lossy(&stderr).starts_with("ERROR: E_IO: "));
}

/// REQ-0007: `main_code` is the function `main` wraps. A bad command line is `E_CLI`, exit 2.
#[test]
fn req_0007_main_code_returns_2_for_a_bad_command_line() {
    let mut stderr = Vec::new();
    let code = tracewerk_cli::main_code(["tracewerk", "id", "--count", "0"], &mut stderr);
    assert_eq!(code, 2);
    let text = String::from_utf8(stderr).expect("utf8");
    assert!(text.starts_with("ERROR: E_CLI: "), "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
}

/// REQ-0007: the real process exit status for the same three outcomes.
#[test]
fn req_0007_process_exit_status_for_success_io_and_usage() {
    let sandbox = Sandbox::new();
    let ok = sandbox.id(&[]);
    assert_eq!(ok.status.code(), Some(0));
    sandbox.manifest("policies");
    fs::write(sandbox.workspace.join("policies"), "A file\n").expect("write");
    let io = sandbox.id(&["--manifest", "tracewerk.toml", "--init-policy"]);
    assert_eq!(
        io.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&io.stderr)
    );
    assert!(String::from_utf8_lossy(&io.stderr).starts_with("ERROR: E_IO: "));
    let usage = sandbox.id(&["--count", "0"]);
    assert_eq!(usage.status.code(), Some(2));
    let version = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .arg("--version")
        .output()
        .expect("run");
    assert_eq!(version.status.code(), Some(0));
}
