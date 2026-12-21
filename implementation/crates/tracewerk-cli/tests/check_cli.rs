//! Ticket tests for `tracewerk check`: exit-2 precedence and exit-1 violation fixtures.
//! Runs the real binary.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const UNKNOWN: &str = "FFFFFFFFFFFFFFFF";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// `sources` are `(kind, root, include)`.
    fn new(sources: &[(&str, &str, &str)]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-cli-check-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create workspace");
        let mut manifest = "coverage_threshold = 0\n".to_string();
        for (n, (kind, dir, include)) in sources.iter().enumerate() {
            manifest.push_str(&format!(
                "[[sources]]\nname = \"s{n}\"\nkind = \"{kind}\"\nroot = \"{dir}\"\n\
                 include = [\"{include}\"]\n"
            ));
        }
        let ws = Workspace { root };
        ws.write("tracewerk.toml", manifest);
        ws
    }

    fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(path, content).expect("write file");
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

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8")
}

/// The `ERROR: ` lines of stderr.
fn errors(output: &Output) -> Vec<String> {
    stderr(output)
        .lines()
        .filter(|l| l.starts_with("ERROR: "))
        .map(str::to_string)
        .collect()
}

/// `(code, file)` of each error line, with a trailing `:<line>` removed from the location.
fn code_and_file(lines: &[String]) -> Vec<(String, String)> {
    lines
        .iter()
        .map(|line| {
            let mut parts = line.splitn(4, ": ");
            let (_, code, location) = (parts.next(), parts.next(), parts.next());
            let location = location.unwrap_or_default();
            let file = location.rsplit_once(':').map_or(location, |(f, _)| f);
            (code.unwrap_or_default().to_string(), file.to_string())
        })
        .collect()
}

#[test]
fn req_0014_check_exit_2_sorted_stderr_for_all_file_error_classes() {
    let ws = Workspace::new(&[
        ("yaml", "yaml", "*.yaml"),
        ("markdown", "docs", "*.md"),
        ("junit", "reports", "*.xml"),
        ("text", "src", "*.txt"),
        ("text", "missing", "*.txt"),
    ]);
    ws.write(
        "src/violation.txt",
        format!("TW:BAD:{PARENT}\nTW:REF:{UNKNOWN}\n"),
    );
    ws.write("src/utf8.txt", b"\xff");
    ws.write("src/cr.txt", b"line 1\rline 2\n");
    ws.write("src/empty.txt", b"");
    ws.write(
        "docs/duplicate.md",
        format!("# TW:DEF:{PARENT} Parent\nnote: One\nnote: Two\n"),
    );
    ws.write(
        "docs/enum.md",
        format!("# TW:DEF:{CHILD} Child\ncoverage: some\n"),
    );
    ws.write("yaml/bad.yaml", "requirements: [\n");
    ws.write("reports/zero.xml", b"");
    ws.write("reports/invalid.xml", "<testsuite><testcase\n");
    let output = ws.check(&["--format", "json"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let expected = [
        ("E_IO", "missing"),
        ("E_LONE_CR", "src/cr.txt"),
        ("E_PARSE", "docs/duplicate.md"),
        ("E_PARSE", "docs/enum.md"),
        ("E_PARSE", "reports/invalid.xml"),
        ("E_PARSE", "reports/zero.xml"),
        ("E_PARSE", "yaml/bad.yaml"),
        ("E_UTF8", "src/utf8.txt"),
    ];
    let lines = errors(&output);
    let found = code_and_file(&lines);
    assert_eq!(
        found
            .iter()
            .map(|(c, f)| (c.as_str(), f.as_str()))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(output.stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn req_0014_check_workspace_escape_and_symlink_loop_exit_2() {
    let ws = Workspace::new(&[("text", "src", "*.txt")]);
    ws.write("src/ok.txt", "plain\n");
    let outside =
        std::env::temp_dir().join(format!("tracewerk-outside-{}.txt", std::process::id()));
    fs::write(&outside, "secret\n").expect("write outside");
    std::os::unix::fs::symlink(&outside, ws.root.join("src/escape.txt")).expect("symlink");
    std::os::unix::fs::symlink("loop.txt", ws.root.join("src/loop.txt")).expect("symlink");
    let output = ws.check(&[]);
    let _ = fs::remove_file(&outside);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let found = code_and_file(&errors(&output));
    let codes: Vec<&str> = found.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(codes, ["E_SYMLINK_LOOP", "E_WORKSPACE_ESCAPE"], "{found:?}");
}

#[test]
fn req_0015_check_missing_and_invalid_manifest_exit_2() {
    let ws = Workspace::new(&[]);
    fs::remove_file(ws.root.join("tracewerk.toml")).expect("remove manifest");
    let contents = [
        None,
        Some("coverage_threshold = [\n"),
        Some("coverage_threshold = -0.01\n"),
        Some("coverage_threshold = 100.01\n"),
        Some("gate_mode = \"optional\"\n"),
        Some("[[sources]]\nname = \"b\"\nkind = \"binary\"\nroot = \".\"\ninclude = [\"*\"]\n"),
    ];
    for content in contents {
        if let Some(text) = content {
            ws.write("tracewerk.toml", text);
        }
        let output = ws.check(&[]);
        assert_eq!(output.status.code(), Some(2), "{content:?}");
        let text = stderr(&output);
        assert!(
            text.starts_with("ERROR: E_MANIFEST: tracewerk.toml: "),
            "{content:?}: {text}"
        );
    }
}

#[test]
fn req_0015_check_out_with_json_or_md_out_is_e_cli() {
    let ws = Workspace::new(&[]);
    for other in ["--json-out", "--md-out"] {
        let output = ws.check(&["--out", "x", other, "y"]);
        assert_eq!(output.status.code(), Some(2));
        assert!(
            stderr(&output).starts_with("ERROR: E_CLI: "),
            "{}",
            stderr(&output)
        );
    }
}

#[test]
fn req_0015_check_blank_rationale_exit_2_with_canonical_line() {
    let ws = Workspace::new(&[("text", "src", "*.txt")]);
    ws.write("src/defs.txt", format!("TW:DEF:{PARENT}\n"));
    ws.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "status = \"waived\"\nrationale = \"  \"\n",
    );
    let output = ws.check(&[]);
    assert_eq!(output.status.code(), Some(2));
    let lines = errors(&output);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("ERROR: E_MISSING_RATIONALE: src/defs.txt:1: "),
        "{}",
        lines[0]
    );
    assert!(lines[0].contains(PARENT));
}

#[test]
fn req_0017_check_exit_1_with_all_four_structural_codes_in_canonical_order() {
    let ws = Workspace::new(&[("markdown", "docs", "*.md"), ("text", "src", "*.txt")]);
    ws.write(
        "docs/duplicate.md",
        format!("# TW:DEF:{CHILD} Child\n# TW:DEF:{CHILD} Child\n"),
    );
    ws.write(
        "docs/cycle.md",
        format!("# TW:DEF:{PARENT} Parent\nTW:REF:{PARENT}\n"),
    );
    ws.write(
        "src/code.txt",
        format!(
            "TW:VER:{UNKNOWN}\nTW:BAD:{PARENT}\n{}TW:BAD:{CHILD}\n",
            "\n".repeat(7)
        ),
    );
    let output = ws.check(&[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let lines = errors(&output);
    let places: Vec<(String, String)> = lines
        .iter()
        .map(|l| {
            let mut parts = l.splitn(4, ": ");
            (
                parts.nth(1).unwrap_or_default().to_string(),
                parts.next().unwrap_or_default().to_string(),
            )
        })
        .collect();
    let expected = [
        ("E_DUPLICATE_DEF", "docs/duplicate.md:2"),
        ("E_MALFORMED_TOKEN", "src/code.txt:2"),
        ("E_MALFORMED_TOKEN", "src/code.txt:10"),
        ("E_REFINEMENT_CYCLE", "docs/cycle.md:2"),
        ("E_UNRESOLVED_REF", "src/code.txt:1"),
    ];
    assert_eq!(
        places
            .iter()
            .map(|(c, p)| (c.as_str(), p.as_str()))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(
        lines[0].contains(CHILD) && lines[0].contains("(\"Child\")"),
        "{}",
        lines[0]
    );
    assert!(
        lines[3].contains(PARENT) && lines[3].contains("(\"Parent\")"),
        "{}",
        lines[3]
    );
}

#[test]
fn req_0017_check_orphan_policy_exit_1() {
    let ws = Workspace::new(&[("text", "src", "*.txt")]);
    ws.write("src/defs.txt", format!("TW:DEF:{PARENT}\n"));
    ws.write(
        &format!(".tracewerk/policies/{UNKNOWN}.toml"),
        "title = \"Orphan\"\n",
    );
    let output = ws.check(&[]);
    assert_eq!(output.status.code(), Some(1));
    let lines = errors(&output);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with(&format!(
        "ERROR: E_UNRESOLVED_REF: .tracewerk/policies/{UNKNOWN}.toml:1: "
    )));
}

#[test]
fn req_0018_check_deprecated_refs_exit_1_and_deprecated_to_deprecated_exit_0() {
    let ws = Workspace::new(&[
        ("markdown", "docs", "*.md"),
        ("text", "src", "*.txt"),
        ("junit", "reports", "*.xml"),
    ]);
    ws.write(
        "docs/deprecated.md",
        format!(
            "# TW:DEF:{PARENT} Parent\nstatus: deprecated\nrationale: Superseded\n\
             # TW:DEF:A000000000000003 Other\nstatus: deprecated\nrationale: Superseded\n\
             TW:REF:{PARENT}\n"
        ),
    );
    ws.write("docs/child.md", "");
    ws.write("src/links.txt", "");
    ws.write("reports/test.xml", "<testsuite/>\n");
    let baseline = ws.check(&[]);
    assert_eq!(baseline.status.code(), Some(0), "{}", stderr(&baseline));
    assert!(errors(&baseline).is_empty());
    for status in ["active", "waived"] {
        ws.write(
            "docs/child.md",
            format!(
                "# TW:DEF:{CHILD} Child\nstatus: {status}\nrationale: Recorded\nTW:REF:{PARENT}\n"
            ),
        );
        ws.write("src/links.txt", format!("TW:IMPL:{PARENT}\n"));
        ws.write(
            "reports/test.xml",
            format!("<testsuite>\n<testcase name=\"TW_VER_{PARENT}\"/>\n</testsuite>\n"),
        );
        let output = ws.check(&[]);
        assert_eq!(output.status.code(), Some(1), "{status}");
        let lines = errors(&output);
        assert_eq!(lines.len(), 3, "{lines:?}");
        for (line, place) in
            lines
                .iter()
                .zip(["docs/child.md:4", "reports/test.xml:2", "src/links.txt:1"])
        {
            assert!(
                line.starts_with(&format!("ERROR: E_DEPRECATED_REF: {place}: "))
                    && line.contains(PARENT)
                    && line.contains("(\"Parent\")"),
                "{status}: {line}"
            );
        }
    }
}

#[test]
fn req_0019_check_failed_and_errored_testcases_exit_1() {
    let ws = Workspace::new(&[("markdown", "docs", "*.md"), ("junit", "reports", "*.xml")]);
    ws.write(
        "docs/reqs.md",
        format!(
            "# TW:DEF:{PARENT} Parent\n# TW:DEF:{CHILD} Child\nstatus: waived\nrationale: Manual\n"
        ),
    );
    let harmless = "<testcase classname=\"Suite\" name=\"unlinked\"><failure/></testcase>\n\
        <testcase classname=\"Suite\" name=\"TW_VER_A000000000000002\"><skipped/></testcase>\n";
    ws.write(
        "reports/tests.xml",
        format!("<testsuite>\n{harmless}</testsuite>\n"),
    );
    let baseline = ws.check(&[]);
    assert_eq!(baseline.status.code(), Some(0), "{}", stderr(&baseline));
    let cases = [
        ("failure", PARENT, "active-failure"),
        ("error", PARENT, "active-error"),
        ("failure", CHILD, "waived-failure"),
        ("error", CHILD, "waived-error"),
    ];
    let mut body = String::new();
    for (kind, id, name) in cases {
        writeln!(
            body,
            "<testcase classname=\"Suite\" name=\"{name} TW_VER_{id}\"><{kind}/></testcase>"
        )
        .expect("format testcase");
    }
    ws.write(
        "reports/tests.xml",
        format!("<testsuite>\n{harmless}{body}</testsuite>\n"),
    );
    let output = ws.check(&[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let lines = errors(&output);
    assert_eq!(lines.len(), 4, "{lines:?}");
    for (n, (line, (_, id, name))) in lines.iter().zip(cases).enumerate() {
        let prefix = format!("ERROR: E_TEST_FAILED: reports/tests.xml:{}: ", n + 4);
        assert!(
            line.starts_with(&prefix) && line.contains(id) && line.contains(name),
            "{line}"
        );
    }
}

#[test]
fn req_0014_check_intermediate_option_checks_files_and_reports_bad_json() {
    let ws = Workspace::new(&[]);
    ws.write("bad.json", "{\"schema_version\": 1,\n");
    ws.write(
        "graph.json",
        format!(
            "{{\"schema_version\":1,\"requirements\":[],\"test_results\":[],\"links\":[\
             {{\"role\":\"VER\",\"target_id\":\"{UNKNOWN}\",\"source_id\":null,\
             \"file\":\"src/code.txt\",\"line\":2}}]}}"
        ),
    );
    let bad = ws.check(&["--intermediate", "graph.json", "--intermediate", "bad.json"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        stderr(&bad).contains("E_PARSE: bad.json"),
        "{}",
        stderr(&bad)
    );
    assert!(!stderr(&bad).contains("E_UNRESOLVED_REF"));
    let good = ws.check(&["--intermediate", "graph.json"]);
    assert_eq!(good.status.code(), Some(1));
    assert!(stderr(&good).contains("ERROR: E_UNRESOLVED_REF: src/code.txt:2: "));
}

#[test]
fn req_0034_absolute_intermediate_path_inside_workspace_prints_workspace_relative() {
    let ws = Workspace::new(&[]);
    ws.write("out/bad.json", "{\"schema_version\": 1,\n");
    let abs = ws.root.join("out/bad.json");
    let abs = abs.to_str().expect("utf-8 path");
    // The workspace root is the current directory.
    let from_cwd = ws.check(&["--intermediate", abs]);
    assert_eq!(from_cwd.status.code(), Some(2));
    assert!(
        stderr(&from_cwd).contains("E_PARSE: out/bad.json"),
        "{}",
        stderr(&from_cwd)
    );
    assert!(!stderr(&from_cwd).contains(abs), "{}", stderr(&from_cwd));
    // The workspace root is the manifest directory, not the current directory.
    let manifest = ws.root.join("tracewerk.toml");
    let elsewhere = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .current_dir(std::env::temp_dir())
        .args(["check", "--manifest"])
        .arg(&manifest)
        .args(["--intermediate", abs])
        .output()
        .expect("run tracewerk");
    assert_eq!(elsewhere.status.code(), Some(2));
    assert!(
        stderr(&elsewhere).contains("E_PARSE: out/bad.json"),
        "{}",
        stderr(&elsewhere)
    );
    assert!(!stderr(&elsewhere).contains(abs), "{}", stderr(&elsewhere));
}

#[test]
fn req_0034_intermediate_path_outside_workspace_keeps_the_typed_path() {
    let ws = Workspace::new(&[]);
    let other = Workspace::new(&[]);
    other.write("bad.json", "{\"schema_version\": 1,\n");
    let abs = other.root.join("bad.json");
    let abs = abs.to_str().expect("utf-8 path");
    let out = ws.check(&["--intermediate", abs]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains(&format!("E_PARSE: {abs}")),
        "{}",
        stderr(&out)
    );
}

#[test]
fn first_run_help_names_default_manifest_and_missing_manifest_gives_hint() {
    for subcommand in ["check", "impact"] {
        let help = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .args([subcommand, "--help"])
            .output()
            .expect("run tracewerk --help");
        assert_eq!(help.status.code(), Some(0));
        let stdout = String::from_utf8_lossy(&help.stdout);
        assert!(
            stdout.contains("./tracewerk.toml"),
            "{subcommand}: {stdout}"
        );
    }

    let empty = Workspace::new(&[]);
    fs::remove_file(empty.root.join("tracewerk.toml")).expect("remove manifest");
    let missing = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .current_dir(&empty.root)
        .arg("check")
        .output()
        .expect("run tracewerk check");
    assert_eq!(missing.status.code(), Some(2));
    let err = stderr(&missing);
    assert!(
        err.contains("tracewerk.toml") && err.contains("--manifest"),
        "{err}"
    );
}
