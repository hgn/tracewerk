//! Ticket tests for `tracewerk check` reports and gate: REQ-0016, REQ-0026, REQ-0029, REQ-0030.
//! Runs the real binary against golden files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const OTHER: &str = "A000000000000003";
const UNKNOWN: &str = "FFFFFFFFFFFFFFFF";

const ADVISORY_LINE: &str = "WARNING: W_COVERAGE_ADVISORY: coverage 66.67% is below \
                             coverage_threshold 100.00% (gate_mode advisory)";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-cli-reports-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create workspace");
        Workspace { root }
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(path, content).expect("write file");
    }

    fn read(&self, relative: &str) -> Vec<u8> {
        fs::read(self.root.join(relative)).expect("read file")
    }

    fn manifest(&self, mode: &str, threshold: &str) {
        self.write(
            "tracewerk.toml",
            &format!(
                "gate_mode = \"{mode}\"\ncoverage_threshold = {threshold}\n\
                 [[sources]]\nname = \"d\"\nkind = \"markdown\"\nroot = \"docs\"\n\
                 include = [\"*.md\"]\n\
                 [[sources]]\nname = \"s\"\nkind = \"text\"\nroot = \"src\"\n\
                 include = [\"*.txt\"]\n\
                 [[sources]]\nname = \"j\"\nkind = \"junit\"\nroot = \"reports\"\n\
                 include = [\"*.xml\"]\n"
            ),
        );
    }

    /// The reference workspace: two of three requirements covered, advisory mode.
    fn reference() -> Self {
        let ws = Workspace::new();
        ws.manifest("advisory", "100.0");
        ws.write(
            "docs/requirements.md",
            &format!(
                "# TW:DEF:{OTHER} Other\n# TW:DEF:{CHILD} Child\nnote: See CI evidence\n\
                 attr.owner: operations\nTW:REF:{PARENT}\n# TW:DEF:{PARENT} Parent\n"
            ),
        );
        ws.write(
            "src/evidence.txt",
            &format!("TW:IMPL:{CHILD}\nTW:ARCH:{CHILD}\nTW:VER:{CHILD}\n"),
        );
        ws.write(
            "reports/test.xml",
            &format!(
                "<testsuite>\n<testcase classname=\"Suite\" name=\"TW_VER_{CHILD}\"/>\n\
                 </testsuite>\n"
            ),
        );
        ws
    }

    fn files(&self) -> Vec<(String, Vec<u8>)> {
        let mut found = Vec::new();
        let mut pending = vec![self.root.clone()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).expect("list") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let name = path.strip_prefix(&self.root).expect("prefix");
                    found.push((
                        name.to_string_lossy().into_owned(),
                        fs::read(&path).expect("read"),
                    ));
                }
            }
        }
        found.sort();
        found
    }

    fn check(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&self.root)
            .arg("check")
            .args(args)
            .output()
            .expect("run tracewerk")
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn golden(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    fs::read(path).expect("golden file")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8")
}

#[test]
fn req_0030_check_json_markdown_terminal_match_golden_and_are_byte_stable() {
    let ws = Workspace::reference();
    let before = ws.files();
    for (args, name) in [
        (&["--format", "json"][..], "check_report.json"),
        (&["--format", "markdown"][..], "check_report.md"),
        (&["--format", "terminal"][..], "check_report.txt"),
        (&[][..], "check_report.txt"),
    ] {
        let first = ws.check(args);
        let second = ws.check(args);
        assert_eq!(first.status.code(), Some(0), "{args:?}: {}", stderr(&first));
        assert_eq!(first.stdout, golden(name), "{args:?}");
        assert_eq!(first.stdout, second.stdout, "{args:?} is not byte stable");
        assert_eq!(stderr(&first), format!("{ADVISORY_LINE}\n"));
    }
    assert_eq!(ws.files(), before, "check must not change any file");
}

#[test]
fn req_0030_violations_rendered_in_json_and_markdown_exit_1() {
    let ws = Workspace::reference();
    ws.write("src/z.txt", &format!("TW:ARCH:{UNKNOWN}\n"));
    ws.write("src/a.txt", &format!("TW:IMPL:{UNKNOWN}\n"));
    let json = ws.check(&["--format", "json"]);
    assert_eq!(json.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json");
    assert_eq!(report["status"], "fail");
    let places: Vec<_> = report["violations"]
        .as_array()
        .expect("array")
        .iter()
        .map(|v| {
            (
                v["code"].as_str().expect("code"),
                v["file"].as_str().expect("file"),
            )
        })
        .collect();
    assert_eq!(
        places,
        [
            ("E_UNRESOLVED_REF", "src/a.txt"),
            ("E_UNRESOLVED_REF", "src/z.txt")
        ]
    );
    let markdown = ws.check(&["--format", "markdown"]);
    assert_eq!(markdown.status.code(), Some(1));
    let text = String::from_utf8(markdown.stdout).expect("utf-8");
    assert!(text.contains("\n## Violations\n"), "{text}");
    assert!(text.contains(UNKNOWN));
    assert!(stderr(&json).contains("ERROR: E_UNRESOLVED_REF: src/a.txt:1:"));
}

#[test]
fn req_0029_out_writes_single_format_file_stdout_empty_same_bytes_as_stdout_run() {
    let ws = Workspace::reference();
    for (format, name) in [("json", "report.json"), ("markdown", "report.md")] {
        let reference = ws.check(&["--format", format]);
        let written = ws.check(&["--format", format, "--out", name]);
        assert_eq!(written.status.code(), Some(0));
        assert!(written.stdout.is_empty());
        assert_eq!(written.stderr, reference.stderr);
        assert_eq!(ws.read(name), reference.stdout);
    }
}

#[test]
fn req_0029_json_out_and_md_out_write_both_reports_stdout_empty() {
    let ws = Workspace::reference();
    let dual = ws.check(&["--json-out", "dual.json", "--md-out", "dual.md"]);
    assert_eq!(dual.status.code(), Some(0));
    assert!(dual.stdout.is_empty());
    assert_eq!(stderr(&dual), format!("{ADVISORY_LINE}\n"));
    assert_eq!(ws.read("dual.json"), golden("check_report.json"));
    assert_eq!(ws.read("dual.md"), golden("check_report.md"));
}

#[test]
fn req_0029_out_with_json_out_or_md_out_or_both_exits_2_e_cli_and_writes_nothing() {
    let ws = Workspace::reference();
    let before = ws.files();
    for extra in [
        &["--json-out", "r.json"][..],
        &["--md-out", "r.md"][..],
        &["--json-out", "r.json", "--md-out", "r.md"][..],
    ] {
        let mut args = vec!["--out", "r.out"];
        args.extend_from_slice(extra);
        let output = ws.check(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(
            stderr(&output).starts_with("ERROR: E_CLI: "),
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(ws.files(), before);
}

#[test]
fn req_0029_out_targeting_a_matched_source_file_is_refused_e_io_exit_2() {
    let ws = Workspace::reference();
    let before = ws.files();
    let output = ws.check(&["--format", "json", "--out", "src/evidence.txt"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let text = stderr(&output);
    assert!(text.contains("ERROR: E_IO: "), "{text}");
    assert!(
        text.contains("evidence.txt: refusing to overwrite"),
        "{text}"
    );
    assert_eq!(ws.files(), before);
}

#[test]
fn req_0029_json_out_targeting_the_intermediate_input_is_refused() {
    let ws = Workspace::reference();
    let extract = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .current_dir(&ws.root)
        .args(["extract", "--out", "in.json"])
        .output()
        .expect("extract");
    assert_eq!(extract.status.code(), Some(0));
    let before = ws.read("in.json");
    let output = ws.check(&["--intermediate", "in.json", "--json-out", "in.json"]);
    assert_eq!(output.status.code(), Some(2));
    let text = stderr(&output);
    assert!(text.starts_with("ERROR: E_IO: "), "{text}");
    assert!(text.contains("in.json: refusing to overwrite"), "{text}");
    assert_eq!(ws.read("in.json"), before);
}

#[test]
fn req_0026_cli_strict_exit_1_advisory_exit_0_with_stderr_warning() {
    let ws = Workspace::reference();
    ws.manifest("strict", "100.0");
    let strict = ws.check(&["--format", "json"]);
    assert_eq!(strict.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&strict.stdout).expect("json");
    assert_eq!(report["status"], "fail");
    assert_eq!(report["gate_mode"], "strict");
    assert!(!stderr(&strict).contains("W_COVERAGE_ADVISORY"));
    ws.manifest("strict", "66.66");
    assert_eq!(ws.check(&[]).status.code(), Some(0));
    ws.manifest("advisory", "100.0");
    let advisory = ws.check(&[]);
    assert_eq!(advisory.status.code(), Some(0));
    assert_eq!(stderr(&advisory), format!("{ADVISORY_LINE}\n"));
}

// REQ-0026, REQ-0030
#[test]
fn req_0026_cli_strict_terminal_below_threshold_reports_reason_on_stderr() {
    let ws = Workspace::reference();
    ws.manifest("strict", "100.0");
    let output = ws.check(&["--format", "terminal"]);
    assert_eq!(output.status.code(), Some(1));
    let err = stderr(&output);
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 1, "{err:?}");
    assert!(
        lines[0].contains("66.67%") && lines[0].contains("100.00%"),
        "{err:?}"
    );
    assert!(!err.contains("W_COVERAGE_ADVISORY"), "{err:?}");
}

#[test]
fn req_0026_cli_intermediate_without_manifest_uses_default_strict_gate() {
    let ws = Workspace::reference();
    let extract = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .current_dir(&ws.root)
        .args(["extract", "--out", "in.json"])
        .output()
        .expect("extract");
    assert_eq!(extract.status.code(), Some(0));
    let output = ws.check(&["--intermediate", "in.json", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(report["gate_mode"], "strict");
    assert_eq!(report["coverage_threshold"], 100.0);
    assert_eq!(report["status"], "fail");
    // An explicit manifest supplies the gate settings only.
    let with_manifest = ws.check(&["--intermediate", "in.json", "--manifest", "tracewerk.toml"]);
    assert_eq!(with_manifest.status.code(), Some(0));
}

#[test]
fn req_0016_cli_empty_suite_strict_exit_1_advisory_exit_0() {
    let ws = Workspace::new();
    ws.write("docs/empty.md", "");
    ws.write(
        "src/a.txt",
        &format!("# TW:DEF:{PARENT} Req\nTW:IMPL:{PARENT}\n"),
    );
    for (mode, code) in [("strict", 1), ("advisory", 0)] {
        ws.manifest(mode, "100.0");
        let output = ws.check(&["--format", "json"]);
        assert_eq!(output.status.code(), Some(code), "{mode}");
        assert!(
            stderr(&output).contains("WARNING: W_JUNIT_EMPTY: "),
            "{}",
            stderr(&output)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
        assert_eq!(report["status"], if code == 0 { "pass" } else { "fail" });
    }
}

#[test]
fn req_0029_exit_2_input_error_writes_no_report_to_stdout_or_out_files() {
    let ws = Workspace::reference();
    ws.write("src/bad.txt", "ok\rbad\n");
    let before = ws.files();
    let output = ws.check(&["--json-out", "r.json", "--md-out", "r.md"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("E_LONE_CR"));
    let plain = ws.check(&["--format", "json"]);
    assert_eq!(plain.status.code(), Some(2));
    assert!(plain.stdout.is_empty());
    assert_eq!(ws.files(), before);
}

fn extract_snapshot(ws: &Workspace, destination: &str) {
    let extract = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .current_dir(&ws.root)
        .args(["extract", "--out", destination])
        .output()
        .expect("extract");
    assert_eq!(extract.status.code(), Some(0));
}

#[test]
fn req_0030_intermediate_mode_refuses_output_over_a_described_source_file() {
    let ws = Workspace::reference();
    extract_snapshot(&ws, "in.json");
    let before = ws.files();
    for args in [
        &["--format", "json", "--out", "src/evidence.txt"][..],
        &["--json-out", "src/evidence.txt"][..],
        &["--md-out", "./docs/requirements.md"][..],
    ] {
        let mut full = vec!["--intermediate", "in.json"];
        full.extend_from_slice(args);
        let output = ws.check(&full);
        assert_eq!(output.status.code(), Some(2), "{full:?}");
        assert!(output.stdout.is_empty());
        let text = stderr(&output);
        assert!(text.contains("ERROR: E_IO: "), "{text}");
        assert!(text.contains("refusing to overwrite"), "{text}");
        assert_eq!(ws.files(), before, "{full:?}");
    }
}

#[test]
fn req_0029_json_out_and_md_out_naming_one_file_exit_2_e_cli_and_write_nothing() {
    let ws = Workspace::reference();
    let before = ws.files();
    for (json, md) in [
        ("report", "./report"),
        ("r.out", "r.out"),
        ("sub/../r.out", "r.out"),
    ] {
        let output = ws.check(&["--json-out", json, "--md-out", md]);
        assert_eq!(output.status.code(), Some(2), "{json} {md}");
        assert!(output.stdout.is_empty());
        assert!(
            stderr(&output).starts_with("ERROR: E_CLI: "),
            "{}",
            stderr(&output)
        );
        assert_eq!(ws.files(), before);
    }
}

#[test]
fn req_0026_intermediate_with_manifest_reads_only_gate_settings() {
    let ws = Workspace::reference();
    extract_snapshot(&ws, "in.json");
    // The source entry is unfinished: it has no name. Only the gate settings count.
    ws.write(
        "gate.toml",
        "gate_mode = \"advisory\"\ncoverage_threshold = 50.0\n[[sources]]\nkind = \"text\"\n",
    );
    let output = ws.check(&["--intermediate", "in.json", "--manifest", "gate.toml"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stderr(&output).is_empty(), "{}", stderr(&output));
    // An invalid gate setting is still rejected.
    ws.write("gate.toml", "coverage_threshold = 150.0\n[[sources]]\n");
    let output = ws.check(&["--intermediate", "in.json", "--manifest", "gate.toml"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("E_MANIFEST"),
        "{}",
        stderr(&output)
    );
}

// REQ-0006, REQ-0029, REQ-0030
#[test]
fn req_0030_intermediate_from_parent_directory_refuses_output_over_a_described_source_file() {
    for (flags, remove_manifest) in [
        (&["--format", "json", "--out"][..], false),
        (&["--json-out"][..], false),
        (&["--md-out"][..], true),
    ] {
        let ws = Workspace::reference();
        fs::create_dir(ws.root.join("build")).expect("build directory");
        extract_snapshot(&ws, "build/in.json");
        if remove_manifest {
            fs::remove_file(ws.root.join("tracewerk.toml")).expect("remove manifest");
        }
        let before = ws.read("src/evidence.txt");
        let parent = ws.root.parent().expect("parent directory");
        let name = Path::new(ws.root.file_name().expect("directory name"));
        let source = name.join("src/evidence.txt");
        let destination = parent.join(&source).canonicalize().expect("destination");
        let intermediate = name.join("build/in.json");
        let check = |flags: &[&str], destination: &Path| {
            Command::new(env!("CARGO_BIN_EXE_tracewerk"))
                .current_dir(parent)
                .args(["check", "--intermediate"])
                .arg(&intermediate)
                .args(flags)
                .arg(destination)
                .output()
                .expect("run tracewerk")
        };
        let output = check(flags, &source);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{flags:?}: {}",
            stderr(&output)
        );
        assert!(output.stdout.is_empty());
        let diagnostic = format!("ERROR: E_IO: {}:", destination.display());
        assert!(stderr(&output).contains(&diagnostic), "{}", stderr(&output));
        assert_eq!(ws.read("src/evidence.txt"), before, "{flags:?}");

        if remove_manifest {
            let report = check(&["--json-out"], &name.join("build/report.json"));
            let reference = ws.check(&["--intermediate", "build/in.json", "--format", "json"]);
            assert_eq!(report.status.code(), Some(1), "{}", stderr(&report));
            assert!(report.stdout.is_empty());
            assert_eq!(ws.read("build/report.json"), reference.stdout);
        }
    }
}

// REQ-0006, REQ-0029, REQ-0030
#[test]
fn req_0030_intermediate_from_build_directory_refuses_output_over_a_described_source_file() {
    let ws = Workspace::reference();
    let build = ws.root.join("build");
    fs::create_dir(&build).expect("build directory");
    extract_snapshot(&ws, "build/in.json");
    let source = ws.root.join("src/evidence.txt");
    let destination = source.canonicalize().expect("destination");
    let before = ws.read("src/evidence.txt");

    for remove_manifest in [false, true] {
        if remove_manifest {
            fs::remove_file(ws.root.join("tracewerk.toml")).expect("remove manifest");
        }
        let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&build)
            .args([
                "check",
                "--intermediate",
                "in.json",
                "--format",
                "json",
                "--out",
                "../src/evidence.txt",
            ])
            .output()
            .expect("run tracewerk");
        let stderr = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert!(output.stdout.is_empty());
        let diagnostic = format!("ERROR: E_IO: {}:", destination.display());
        assert!(stderr.contains(&diagnostic), "{stderr}");
        assert_eq!(ws.read("src/evidence.txt"), before);
    }
}

// REQ-0006, REQ-0029, REQ-0030, REQ-0031
#[test]
fn req_0030_req_0031_enclosing_manifest_does_not_hide_intermediate_source_files() {
    let enclosing = Workspace::new();
    enclosing.write("tracewerk.toml", "coverage_threshold = 0.0\n");
    let component = Workspace {
        root: enclosing.root.join("component"),
    };
    component.write(
        "tracewerk.toml",
        "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = \"src\"\ninclude = [\"*.txt\"]\n",
    );
    let source = "src/evidence.txt";
    component.write(source, &format!("TW:DEF:{CHILD}\nTW:IMPL:{CHILD}\n"));
    let build = component.root.join("build");
    fs::create_dir(&build).expect("build directory");
    extract_snapshot(&component, "build/in.json");
    fs::remove_file(component.root.join("tracewerk.toml")).expect("remove component manifest");
    let before = component.read(source);
    let destination = component.root.join(source).canonicalize().expect("source");
    let diagnostic = format!("ERROR: E_IO: {}:", destination.display());

    for command in [&["check"][..], &["impact", CHILD][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&build)
            .args(command)
            .args([
                "--intermediate",
                "in.json",
                "--format",
                "json",
                "--out",
                "../src/evidence.txt",
            ])
            .output()
            .expect("run tracewerk");
        let stderr = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "{command:?}: {stderr}");
        assert!(output.stdout.is_empty());
        assert!(stderr.contains(&diagnostic), "{command:?}: {stderr}");
        assert_eq!(component.read(source), before, "{command:?}");
    }
}

// REQ-0003, REQ-0006, REQ-0029, REQ-0030, REQ-0031
#[test]
fn req_0030_req_0031_nested_manifest_does_not_hide_outer_workspace_source_files() {
    let outer = Workspace::new();
    outer.write(
        "tracewerk.toml",
        "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = \"src\"\ninclude = [\"*.txt\"]\n",
    );
    let source = "src/evidence.txt";
    outer.write(source, &format!("TW:DEF:{CHILD}\nTW:IMPL:{CHILD}\n"));
    let component = Workspace {
        root: outer.root.join("component"),
    };
    component.write("tracewerk.toml", "coverage_threshold = 0.0\n");
    let build = component.root.join("build");
    fs::create_dir(&build).expect("build directory");
    extract_snapshot(&outer, "component/build/in.json");
    let before = outer.read(source);
    let destination = outer.root.join(source).canonicalize().expect("source");
    let diagnostic = format!("ERROR: E_IO: {}:", destination.display());

    for command in [&["check"][..], &["impact", CHILD][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&build)
            .args(command)
            .args([
                "--intermediate",
                "in.json",
                "--format",
                "json",
                "--out",
                "../../src/evidence.txt",
            ])
            .output()
            .expect("run tracewerk");
        let stderr = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "{command:?}: {stderr}");
        assert!(output.stdout.is_empty());
        assert!(stderr.contains(&diagnostic), "{command:?}: {stderr}");
        assert_eq!(outer.read(source), before, "{command:?}");
    }
}
