//! Ticket tests for the coverage gate in `check`: REQ-0016, REQ-0022, REQ-0025, REQ-0026.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::check::{
    CheckOutcome, GateSettings, ReportStatus, check_intermediates_in, check_workspace,
};
use tracewerk_core::error::{
    E_TEST_FAILED, Level, W_COVERAGE_ADVISORY, W_EMPTY_REQUIREMENTS, W_JUNIT_EMPTY,
};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::manifest::{GateMode, parse_manifest};
use tracewerk_core::model::{Link, LinkRole, Requirement, TestResult};

const A: &str = "A000000000000001";
const B: &str = "A000000000000002";

struct Temp {
    root: PathBuf,
}

impl Temp {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-gate-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create workspace");
        Temp { root }
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(&path, content).expect("write file");
        path
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn settings(threshold: f64, mode: GateMode) -> GateSettings {
    GateSettings {
        coverage_threshold: threshold,
        gate_mode: mode,
    }
}

fn req(id: &str, status: &str, line: u32) -> Requirement {
    Requirement {
        status: status.to_string(),
        rationale: "because".to_string(),
        ..Requirement::new(id, "docs/r.md", line)
    }
}

/// `covered` of `total` requirements are covered. IDs are `A..1`, `A..2`, and so on.
fn graph(total: usize, covered: usize) -> IntermediateFile {
    let mut file = IntermediateFile::new();
    for n in 0..total {
        let id = format!("A{:015X}", n + 1);
        file.requirements.push(req(&id, "active", n as u32 + 1));
        if n < covered {
            file.links.push(Link {
                role: LinkRole::Impl,
                target_id: id.clone(),
                source_id: None,
                file: "src/a.txt".to_string(),
                line: n as u32 + 1,
                origin: None,
            });
            file.test_results.push(TestResult {
                classname: "S".to_string(),
                name: format!("t{n}"),
                outcome: "passed".to_string(),
                target_ids: vec![id],
                file: "reports/t.xml".to_string(),
                line: 1,
                origin: None,
            });
        }
    }
    file.canonicalize();
    file
}

fn run(file: &IntermediateFile, settings: &GateSettings) -> CheckOutcome {
    let temp = Temp::new();
    let path = temp.write("in.json", &file.to_canonical_json());
    check_intermediates_in(&temp.root, &[path], settings)
}

fn warning_codes(outcome: &CheckOutcome) -> Vec<&'static str> {
    outcome.warnings.iter().map(|w| w.code).collect()
}

#[test]
fn req_0026_strict_below_threshold_fails_exit_1_status_fail_no_advisory_warning() {
    let outcome = run(&graph(3, 2), &settings(100.0, GateMode::Strict));
    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.status, ReportStatus::Fail);
    assert!(!warning_codes(&outcome).contains(&W_COVERAGE_ADVISORY));
    assert!(outcome.violations.is_empty());
}

#[test]
fn req_0026_strict_at_threshold_passes() {
    let outcome = run(&graph(3, 3), &settings(100.0, GateMode::Strict));
    assert_eq!((outcome.exit_code, outcome.status), (0, ReportStatus::Pass));
}

#[test]
fn req_0026_strict_exact_comparison_unrounded() {
    let file = graph(3, 1);
    for (threshold, exit) in [(33.33, 0), (33.333, 0), (33.3334, 1), (0.0, 0)] {
        let outcome = run(&file, &settings(threshold, GateMode::Strict));
        assert_eq!(outcome.exit_code, exit, "threshold {threshold}");
    }
}

#[test]
fn req_0026_advisory_below_threshold_pass_exit_0_with_w_coverage_advisory_mentioning_33_33() {
    let outcome = run(&graph(3, 1), &settings(100.0, GateMode::Advisory));
    assert_eq!((outcome.exit_code, outcome.status), (0, ReportStatus::Pass));
    let warning = outcome
        .warnings
        .iter()
        .find(|w| w.code == W_COVERAGE_ADVISORY)
        .expect("advisory warning");
    assert_eq!(warning.file, None);
    assert!(warning.message.contains("33.33"), "{}", warning.message);
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.to_string().starts_with("WARNING: W_COVERAGE_ADVISORY: "))
    );
}

#[test]
fn req_0026_advisory_at_threshold_has_no_warning() {
    let outcome = run(&graph(2, 2), &settings(100.0, GateMode::Advisory));
    assert!(warning_codes(&outcome).is_empty());
}

#[test]
fn req_0026_advisory_with_violation_exit_1_status_fail_and_no_advisory_warning() {
    let mut file = graph(3, 1);
    file.links.push(Link {
        role: LinkRole::Impl,
        target_id: "FFFFFFFFFFFFFFFF".to_string(),
        source_id: None,
        file: "src/x.txt".to_string(),
        line: 1,
        origin: None,
    });
    file.canonicalize();
    let outcome = run(&file, &settings(100.0, GateMode::Advisory));
    assert_eq!((outcome.exit_code, outcome.status), (1, ReportStatus::Fail));
    assert!(!warning_codes(&outcome).contains(&W_COVERAGE_ADVISORY));
}

#[test]
fn req_0025_empty_requirements_emit_w_empty_requirements_exit_0_percent_100() {
    for mode in [GateMode::Strict, GateMode::Advisory] {
        let outcome = run(&IntermediateFile::new(), &settings(100.0, mode));
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(warning_codes(&outcome), vec![W_EMPTY_REQUIREMENTS]);
        let coverage = outcome.coverage.expect("coverage");
        assert_eq!(coverage.summary.coverage_percent(), 100.0);
    }
}

#[test]
fn req_0022_waived_with_failed_test_yields_e_test_failed_and_covered_true() {
    let mut file = IntermediateFile::new();
    file.requirements.push(req(A, "waived", 1));
    file.test_results.push(TestResult {
        classname: "S".to_string(),
        name: "t".to_string(),
        outcome: "failed".to_string(),
        target_ids: vec![A.to_string()],
        file: "reports/t.xml".to_string(),
        line: 1,
        origin: None,
    });
    let outcome = run(&file, &settings(100.0, GateMode::Strict));
    assert_eq!(outcome.exit_code, 1);
    assert!(outcome.violations.iter().any(|v| v.code == E_TEST_FAILED));
    let coverage = outcome.coverage.expect("coverage");
    assert!(coverage.requirements[0].covered);
}

#[test]
fn req_0026_exit_2_has_no_coverage_and_no_gate_warning() {
    let temp = Temp::new();
    let path = temp.write("in.json", "{not json");
    let outcome = check_intermediates_in(&temp.root, &[path], &settings(100.0, GateMode::Strict));
    assert_eq!(outcome.exit_code, 2);
    assert!(outcome.coverage.is_none());
    assert!(outcome.warnings.iter().all(|w| w.level == Level::Warning));
}

const MANIFEST: &str = "[[sources]]\nname = \"t\"\nkind = \"text\"\nroot = \"src\"\n\
                        include = [\"*.txt\"]\n[[sources]]\nname = \"j\"\nkind = \"junit\"\n\
                        root = \"reports\"\ninclude = [\"*.xml\"]\n";

#[test]
fn req_0016_missing_junit_root_strict_exit_1_advisory_exit_0_with_w_junit_empty() {
    let temp = Temp::new();
    temp.write("src/a.txt", &format!("# TW:DEF:{A} Req\nTW:IMPL:{A}\n"));
    for (mode_line, exit, advisory) in [
        ("gate_mode = \"strict\"\n", 1, false),
        ("gate_mode = \"advisory\"\n", 0, true),
    ] {
        let manifest =
            parse_manifest(&format!("{mode_line}{MANIFEST}"), "tracewerk.toml").expect("manifest");
        let outcome = check_workspace(&temp.root, &manifest);
        assert_eq!(outcome.exit_code, exit, "{mode_line}");
        let codes = warning_codes(&outcome);
        assert!(codes.contains(&W_JUNIT_EMPTY), "{codes:?}");
        assert_eq!(codes.contains(&W_COVERAGE_ADVISORY), advisory);
    }
}

#[test]
fn req_0026_workspace_uses_manifest_threshold() {
    let temp = Temp::new();
    temp.write(
        "src/a.txt",
        &format!("# TW:DEF:{A} A\n# TW:DEF:{B} B\nTW:IMPL:{A}\n"),
    );
    let manifest = parse_manifest("coverage_threshold = 0\n[[sources]]\nname = \"t\"\nkind = \"text\"\nroot = \"src\"\ninclude = [\"*.txt\"]\n", "tracewerk.toml").expect("manifest");
    let outcome = check_workspace(&temp.root, &manifest);
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    assert_eq!(outcome.settings.coverage_threshold, 0.0);
}
