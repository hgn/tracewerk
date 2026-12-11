use std::fs;
use std::path::PathBuf;

use super::{extract_workspace_with_workers, scan_pool};
use crate::check::check_workspace_with_workers;
use crate::impact::{ImpactDirection, impact_workspace_with_workers};
use crate::impact_report;
use crate::manifest::{Manifest, parse_manifest};
use crate::report::{build_check_report, render_json};
use crate::report_markdown::render_markdown;

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const WORKER_COUNTS: [Option<usize>; 4] = [Some(1), Some(2), None, Some(0)];

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("tracewerk-workers-{}", std::process::id()));
        fs::create_dir(&path).expect("create workspace");
        Self(path)
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("file directory")).expect("create directory");
        fs::write(path, content).expect("write source file");
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn req_0037_effective_pool_size() {
    let available = std::thread::available_parallelism().map_or(1, |count| count.get());
    for (workers, expected) in WORKER_COUNTS.into_iter().zip([1, 2, available, available]) {
        let pool = scan_pool(workers).expect("create the scan pool");
        assert_eq!(pool.install(rayon::current_num_threads), expected);
    }
}

#[test]
fn req_0037_output_bytes_and_diagnostics_match_across_worker_counts() {
    let workspace = Workspace::new();
    workspace.write("docs/parent.md", &format!("# TW:DEF:{PARENT} Parent\n"));
    workspace.write(
        "docs/child.md",
        &format!("# TW:DEF:{CHILD} Child\r\nTW:REF:{PARENT}\nTW:BAD:{CHILD}\n"),
    );
    workspace.write(
        "src/tokens.txt",
        &format!("TW:ARCH:{PARENT}\nTW:IMPL:{CHILD}\n"),
    );
    workspace.write(
        "tests/pass.xml",
        &format!("<testsuite><testcase name=\"TW_VER_{CHILD}\"/></testsuite>\n"),
    );
    workspace.write("tests/empty.xml", "<testsuite/>\n");
    workspace.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "coverage = \"any\"\n",
    );
    let manifest = parse_manifest(
        r#"
        [[sources]]
        name = "docs"
        kind = "markdown"
        root = "docs"
        include = ["*.md"]
        [[sources]]
        name = "src"
        kind = "text"
        root = "src"
        include = ["*.txt"]
        [[sources]]
        name = "tests"
        kind = "junit"
        root = "tests"
        include = ["*.xml"]
        "#,
        "tracewerk.toml",
    )
    .expect("parse manifest");

    let baseline = capture_outputs(&workspace, &manifest, Some(1));
    for workers in WORKER_COUNTS.into_iter().skip(1) {
        assert_eq!(capture_outputs(&workspace, &manifest, workers), baseline);
    }

    workspace.write(
        "docs/invalid.md",
        &format!("# TW:DEF:{CHILD} Bad\nstatus: wrong\n"),
    );
    workspace.write("src/invalid.txt", "Line one\nLone CR\r");
    let baseline = capture_input_errors(&workspace, &manifest, Some(1));
    for workers in WORKER_COUNTS.into_iter().skip(1) {
        assert_eq!(
            capture_input_errors(&workspace, &manifest, workers),
            baseline
        );
    }
}

fn capture_outputs(
    workspace: &Workspace,
    manifest: &Manifest,
    workers: Option<usize>,
) -> Vec<String> {
    let extract = extract_workspace_with_workers(&workspace.0, manifest, workers);
    let check = check_workspace_with_workers(&workspace.0, manifest, workers);
    let impact = impact_workspace_with_workers(
        &workspace.0,
        manifest,
        &[CHILD.into()],
        ImpactDirection::Both,
        workers,
    );
    assert_eq!(
        [extract.exit_code, check.exit_code, impact.exit_code],
        [1, 1, 1]
    );
    assert_eq!(extract.source_identities.len(), 6);
    assert_eq!(check.source_identities, extract.source_identities);
    assert_eq!(impact.source_identities, extract.source_identities);
    let check_report = build_check_report(&check).expect("check report");
    let impact_report = impact.report.expect("impact report");
    let mut output = vec![
        extract
            .intermediate
            .expect("intermediate file")
            .to_canonical_json(),
        render_json(&check_report),
        render_markdown(&check_report),
        impact_report::render_json(&impact_report),
        impact_report::render_markdown(&impact_report),
    ];
    for diagnostics in [extract.diagnostics, check.diagnostics, impact.diagnostics] {
        assert_eq!(diagnostics.len(), 2);
        output.extend(diagnostics.iter().map(ToString::to_string));
    }
    output
}

fn capture_input_errors(
    workspace: &Workspace,
    manifest: &Manifest,
    workers: Option<usize>,
) -> Vec<String> {
    let extract = extract_workspace_with_workers(&workspace.0, manifest, workers);
    let check = check_workspace_with_workers(&workspace.0, manifest, workers);
    let impact = impact_workspace_with_workers(
        &workspace.0,
        manifest,
        &[CHILD.into()],
        ImpactDirection::Both,
        workers,
    );
    assert_eq!(
        [extract.exit_code, check.exit_code, impact.exit_code],
        [2, 2, 2]
    );
    assert!(
        extract.intermediate.is_none() && check.intermediate.is_none() && impact.report.is_none()
    );
    let mut output = Vec::new();
    for diagnostics in [extract.diagnostics, check.diagnostics, impact.diagnostics] {
        assert_eq!(
            diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
            ["E_LONE_CR", "E_PARSE", "W_JUNIT_EMPTY"]
        );
        output.extend(diagnostics.iter().map(ToString::to_string));
    }
    output
}
