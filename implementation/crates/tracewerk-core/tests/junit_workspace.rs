//! Ticket tests for `junit` sources in `extract_workspace`. Public API only.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::error::{E_MALFORMED_TOKEN, E_PARSE, Level};
use tracewerk_core::extract::{ExtractOutcome, extract_workspace};
use tracewerk_core::manifest::parse_manifest;

struct TempDir {
    root: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-junit-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create workspace");
        TempDir { root }
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(path, content).expect("write file");
    }

    fn run(&self, include: &str) -> ExtractOutcome {
        let text = format!(
            "[[sources]]\nname = \"j\"\nkind = \"junit\"\nroot = \"reports\"\n\
             include = [\"{include}\"]\n"
        );
        let manifest = parse_manifest(&text, "tracewerk.toml").expect("manifest");
        extract_workspace(&self.root, &manifest)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn assert_one_warning(outcome: &ExtractOutcome, file: &str) {
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    assert_eq!(outcome.diagnostics.len(), 1, "{:?}", outcome.diagnostics);
    let warning = &outcome.diagnostics[0];
    assert_eq!(warning.level, Level::Warning);
    assert_eq!(warning.code, "W_JUNIT_EMPTY");
    assert_eq!(warning.file.as_deref(), Some(file));
    assert!(
        warning
            .to_string()
            .starts_with(&format!("WARNING: W_JUNIT_EMPTY: {file}: "))
    );
    let intermediate = outcome.intermediate.as_ref().expect("intermediate");
    assert!(intermediate.test_results.is_empty());
    assert_eq!(intermediate.warnings.len(), 1);
    assert_eq!(intermediate.warnings[0].code, "W_JUNIT_EMPTY");
    assert_eq!(intermediate.warnings[0].file, file);
}

/// REQ-0016
#[test]
fn req_0016_missing_junit_root_warns_exit_0() {
    let dir = TempDir::new();
    assert_one_warning(&dir.run("*.xml"), "reports");
}

/// REQ-0016
#[test]
fn req_0016_zero_glob_matches_warns_exit_0() {
    let dir = TempDir::new();
    dir.write("reports/ignored.txt", "x");
    assert_one_warning(&dir.run("*.xml"), "reports");
}

/// REQ-0016
#[test]
fn req_0016_empty_suite_file_warns_with_file_path_exit_0() {
    let dir = TempDir::new();
    dir.write("reports/empty.xml", "<testsuite/>");
    assert_one_warning(&dir.run("*.xml"), "reports/empty.xml");
}

/// REQ-0004
#[test]
fn req_0004_zero_byte_and_invalid_xml_exit_2_sorted_with_other_input_errors() {
    let dir = TempDir::new();
    dir.write("reports/zero.xml", "");
    dir.write("reports/invalid.xml", "<testsuite><testcase");
    dir.write(
        "reports/ok.xml",
        "<testsuite><testcase name=\"a\"/></testsuite>",
    );
    let outcome = dir.run("*.xml");
    assert_eq!(outcome.exit_code, 2);
    assert!(outcome.intermediate.is_none());
    let seen: Vec<(&str, Option<&str>)> = outcome
        .diagnostics
        .iter()
        .map(|d| (d.code, d.file.as_deref()))
        .collect();
    assert_eq!(
        seen,
        vec![
            (E_PARSE, Some("reports/invalid.xml")),
            (E_PARSE, Some("reports/zero.xml")),
        ]
    );
}

/// REQ-0004
#[test]
fn req_0004_junit_malformed_token_gives_exit_1() {
    let dir = TempDir::new();
    dir.write(
        "reports/bad.xml",
        "<testsuite>\n<testcase name=\"TW_VER_short\"/>\n</testsuite>",
    );
    let outcome = dir.run("*.xml");
    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.diagnostics.len(), 1);
    assert_eq!(outcome.diagnostics[0].code, E_MALFORMED_TOKEN);
    assert_eq!(outcome.diagnostics[0].line, Some(2));
}

/// REQ-0016
#[test]
fn req_0016_warning_alone_never_sets_exit_1_but_follows_errors() {
    let dir = TempDir::new();
    dir.write("reports/empty.xml", "<testsuite/>");
    dir.write("reports/zero.xml", "");
    let outcome = dir.run("*.xml");
    assert_eq!(outcome.exit_code, 2);
    let levels: Vec<(Level, &str)> = outcome
        .diagnostics
        .iter()
        .map(|d| (d.level, d.code))
        .collect();
    assert_eq!(
        levels,
        vec![(Level::Error, E_PARSE), (Level::Warning, "W_JUNIT_EMPTY")]
    );
}
