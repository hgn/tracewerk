//! REQ-0122 & REQ-0088: Open, Reload, Retry, and impact run on a worker while the UI stays responsive.
use crate::common;

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use tracewerk_gui::model::{
    Clock, DashboardTask, FEEDBACK_LIMIT_MS, FeedbackSample, FocusTarget, MonotonicClock,
    PROGRESS_THRESHOLD, ProgressOperation, RevisionImpact, Shortcut, ViewModel,
};

#[derive(Debug, Default)]
struct FakeClock {
    now_ms: Mutex<u64>,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            now_ms: Mutex::new(0),
        }
    }

    fn advance(&self, delta: Duration) {
        let mut guard = self.now_ms.lock().expect("clock lock");
        *guard += delta.as_millis() as u64;
    }
}

impl Clock for FakeClock {
    fn now_millis(&self) -> u64 {
        *self.now_ms.lock().expect("clock lock")
    }
}

fn cli_json(manifest: &Path, args: &[&str]) -> Value {
    let implementation = common::crate_dir().join("../..");
    let built = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "tracewerk-cli"])
        .current_dir(&implementation)
        .status()
        .expect("build tracewerk-cli");
    assert!(built.success());
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| implementation.join("target"));
    let output = Command::new(target.join("debug/tracewerk"))
        .args(args)
        .args(["--format", "json", "--manifest"])
        .arg(manifest)
        .output()
        .expect("run tracewerk-cli");
    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("CLI prints JSON")
}

fn assert_model_matches_cli(model: &ViewModel, cli: &Value, context: &str) {
    let report = model.report().expect("report");
    assert_eq!(json!(report.summary), cli["summary"], "{context} summary");
    assert_eq!(
        json!(model.violations()),
        cli["violations"],
        "{context} violations"
    );
    let cli_reqs = cli["requirements"].as_array().expect("cli requirements");
    assert_eq!(
        model.requirements().len(),
        cli_reqs.len(),
        "{context} req count"
    );
    for (mine, theirs) in model.requirements().iter().zip(cli_reqs) {
        let mine = json!(mine);
        for field in [
            "id",
            "title",
            "status",
            "covered",
            "verification_state",
            "parent_ids",
            "child_ids",
            "arch_links",
            "impl_links",
            "ver_static_links",
            "ver_tests",
        ] {
            assert_eq!(mine[field], theirs[field], "{context} {field}");
        }
    }
}

fn run_held_worker_check(
    model: &mut ViewModel,
    clock: &FakeClock,
    op: ProgressOperation,
    request: tracewerk_gui::model::WorkspaceAnalysisRequest,
    expected_cli: &Value,
) {
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let (done_tx, done_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        release_rx.recv().expect("release worker");
        let res = request.run();
        done_tx.send(res).expect("send result");
    });

    assert_eq!(model.progress(), None, "{op:?} must not show at 0 ms");
    clock.advance(Duration::from_millis(500));

    let indicator = model
        .progress()
        .unwrap_or_else(|| panic!("{op:?} progress indicator must appear after 500 ms"));
    assert_eq!(indicator.operation, op);
    assert_eq!(indicator.label, op.label());

    let before_focus = model.focus();
    assert!(
        model.handle_shortcut(Shortcut::Tab),
        "{op:?} Tab must be handled while worker is held"
    );
    let after_focus = model.focus();
    assert_ne!(
        after_focus, before_focus,
        "{op:?} Tab must change focus while worker is held (before={before_focus:?}, after={after_focus:?})"
    );
    assert!(done_rx.try_recv().is_err(), "{op:?} worker released early");

    release_tx.send(()).expect("release");
    let result = done_rx.recv().expect("worker result");
    handle.join().expect("join worker");
    model.finish_analysis(result);

    assert_eq!(
        model.progress(),
        None,
        "{op:?} progress must clear on finish"
    );
    assert!(
        model.diagnostics().is_empty(),
        "{op:?} diagnostics should be empty: {:?}",
        model.diagnostics()
    );
    assert_model_matches_cli(model, expected_cli, op.label());
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).expect("create dir");
    for entry in std::fs::read_dir(src).expect("read dir") {
        let entry = entry.expect("dir entry");
        let ty = entry.file_type().expect("file type");
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path);
        } else {
            std::fs::copy(entry.path(), dst_path).expect("copy file");
        }
    }
}

#[test]
fn req_0122_held_open_reload_retry_workers_show_progress_allow_tab_and_match_cli() {
    let manifest = common::market_bell_manifest();
    let expected_cli = cli_json(&manifest, &["check"]);

    // 1. Open from empty workspace (no report yet).
    let open_clock = Arc::new(FakeClock::new());
    let mut open_model = ViewModel::empty();
    open_model.set_clock(open_clock.clone());
    assert!(open_model.report().is_none());
    let open_req = open_model.begin_open(&manifest).expect("open request");
    run_held_worker_check(
        &mut open_model,
        &open_clock,
        ProgressOperation::Open,
        open_req,
        &expected_cli,
    );

    // 2. Reload from healthy workspace (tree view).
    let _ = open_model.start_task(DashboardTask::ExploreRequirements);
    let reload_req = open_model.begin_reload().expect("reload request");
    run_held_worker_check(
        &mut open_model,
        &open_clock,
        ProgressOperation::Reload,
        reload_req,
        &expected_cli,
    );

    // 3. Retry from diagnostics view (invalid manifest fixed before Retry).
    let temp = tempfile::tempdir().expect("tempdir");
    let src_ws = manifest.parent().expect("market bell workspace");
    let dst_ws = temp.path().join("market-bell");
    copy_dir_recursive(src_ws, &dst_ws);
    let temp_manifest = dst_ws.join("tracewerk.toml");
    let valid_toml = std::fs::read_to_string(&temp_manifest).expect("read manifest");
    std::fs::write(&temp_manifest, "not = [valid toml").expect("corrupt manifest");

    let retry_clock = Arc::new(FakeClock::new());
    let mut retry_model = ViewModel::open(&temp_manifest);
    retry_model.set_clock(retry_clock.clone());
    assert!(
        !retry_model.diagnostics().is_empty(),
        "corrupt manifest must enter diagnostics view"
    );
    std::fs::write(&temp_manifest, valid_toml).expect("restore manifest");

    let retry_req = retry_model.begin_retry().expect("retry request");
    run_held_worker_check(
        &mut retry_model,
        &retry_clock,
        ProgressOperation::Retry,
        retry_req,
        &expected_cli,
    );
}

#[test]
fn req_0122_held_impact_worker_shows_progress_allows_tab_and_match_cli() {
    let manifest = common::market_bell_manifest();
    let clock = Arc::new(FakeClock::new());
    let mut model = ViewModel::open(&manifest);
    model.set_clock(clock.clone());

    let id = model.requirements()[0].id.clone();
    let expected = cli_json(&manifest, &["impact", &id, "--direction", "both"]);

    model.select(&id);
    model.revise_selected().expect("prepare revision");
    let request = model.begin_revision_impact().expect("impact request");
    assert_eq!(model.revision_impact(), Some(&RevisionImpact::Loading));

    let (release_tx, release_rx) = mpsc::channel::<()>();
    let (done_tx, done_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        release_rx.recv().expect("release worker");
        let res = request.run();
        done_tx.send(res).expect("send result");
    });

    clock.advance(Duration::from_millis(500));
    let indicator = model
        .progress()
        .expect("Impact progress indicator must appear after 500 ms");
    assert_eq!(indicator.operation, ProgressOperation::Impact);
    assert_eq!(indicator.label, "Impact");

    let before_focus = model.focus();
    assert_eq!(before_focus, FocusTarget::DraftTitle);
    assert!(
        model.handle_shortcut(Shortcut::Tab),
        "Tab must be handled while impact worker is held"
    );
    let after_focus = model.focus();
    assert_ne!(after_focus, before_focus, "Tab must change focus");
    assert!(done_rx.try_recv().is_err(), "impact worker released early");

    release_tx.send(()).expect("release");
    let result = done_rx.recv().expect("impact result");
    handle.join().expect("join impact worker");
    model.finish_revision_impact(result);

    assert_eq!(model.progress(), None);
    let Some(RevisionImpact::Ready(report)) = model.revision_impact() else {
        panic!("expected RevisionImpact::Ready");
    };
    assert_eq!(
        serde_json::to_value(report).expect("serialize impact"),
        expected
    );
}

#[test]
fn req_0122_req_0088_feedback_telemetry_under_400ms_for_all_four_commands() {
    let manifest = common::market_bell_manifest();
    let mut model = ViewModel::empty();
    model.set_clock(Arc::new(MonotonicClock::new()));

    // First open synchronously or via worker so Reload, Retry, and Impact have a workspace.
    let init_req = model.begin_open(&manifest).expect("open request");
    let _ = model.record_feedback_presented();
    model.finish_analysis(init_req.run());

    let req_id = model.requirements()[0].id.clone();

    for op in [
        ProgressOperation::Open,
        ProgressOperation::Reload,
        ProgressOperation::Retry,
        ProgressOperation::Impact,
    ] {
        let mut samples: Vec<FeedbackSample> = Vec::with_capacity(20);
        for trial in 0..20 {
            if op == ProgressOperation::Impact {
                model.select(&req_id);
                model.revise_selected().expect("prepare revision");
                let request = model.begin_revision_impact().expect("impact request");
                let (release_tx, release_rx) = mpsc::channel::<()>();
                let (done_tx, done_rx) = mpsc::channel();
                let handle = thread::spawn(move || {
                    release_rx.recv().expect("release");
                    done_tx.send(request.run()).expect("send");
                });
                let sample = model
                    .record_feedback_presented()
                    .expect("feedback sample recorded");
                if trial == 0 {
                    // Hold one trial for 500 ms after first-frame feedback is presented.
                    thread::sleep(Duration::from_millis(500));
                    assert!(
                        model.progress().is_some(),
                        "progress indicator visible during 500 ms hold"
                    );
                }
                release_tx.send(()).expect("release");
                let result = done_rx.recv().expect("result");
                handle.join().expect("join");
                model.finish_revision_impact(result);
                samples.push(sample);
            } else {
                let request = match op {
                    ProgressOperation::Open => model.begin_open(&manifest).expect("open request"),
                    ProgressOperation::Reload => model.begin_reload().expect("reload"),
                    ProgressOperation::Retry => model.begin_retry().expect("retry"),
                    _ => unreachable!(),
                };
                let (release_tx, release_rx) = mpsc::channel::<()>();
                let (done_tx, done_rx) = mpsc::channel();
                let handle = thread::spawn(move || {
                    release_rx.recv().expect("release");
                    done_tx.send(request.run()).expect("send");
                });
                if trial == 0 {
                    // Immediate redraw before 100 ms must NOT record an unchanged frame.
                    assert_eq!(
                        model.record_feedback_presented(),
                        None,
                        "{op:?} must not record feedback before progress indicator is eligible"
                    );
                    thread::sleep(Duration::from_millis(105));
                    assert!(
                        model.progress().is_some(),
                        "progress indicator visible during 500 ms hold (threshold {:?})",
                        PROGRESS_THRESHOLD
                    );
                    let sample = model
                        .record_feedback_presented()
                        .expect("feedback sample recorded once progress is visible");
                    thread::sleep(Duration::from_millis(395));
                    release_tx.send(()).expect("release");
                    let result = done_rx.recv().expect("result");
                    handle.join().expect("join");
                    model.finish_analysis(result);
                    samples.push(sample);
                } else {
                    // Fast completion before progress is due still records completion feedback.
                    release_tx.send(()).expect("release");
                    let result = done_rx.recv().expect("result");
                    handle.join().expect("join");
                    model.finish_analysis(result);
                    let sample = model
                        .record_feedback_presented()
                        .expect("completion feedback sample recorded");
                    samples.push(sample);
                }
            }
        }

        let mut latencies: Vec<u64> = samples.iter().map(|s| s.feedback_ms).collect();
        latencies.sort_unstable();
        let p95_idx = ((latencies.len() as f64) * 0.95).ceil() as usize;
        let p95 = latencies[p95_idx.saturating_sub(1).min(latencies.len() - 1)];
        let max = *latencies.last().expect("non-empty latencies");
        let violations = latencies
            .iter()
            .filter(|&&ms| ms >= FEEDBACK_LIMIT_MS)
            .count();
        assert_eq!(
            violations, 0,
            "{op:?} had {violations} runs >= {FEEDBACK_LIMIT_MS} ms"
        );
        assert!(
            p95 < FEEDBACK_LIMIT_MS,
            "{op:?} p95 {p95} ms >= {FEEDBACK_LIMIT_MS} ms"
        );
        assert!(
            max < FEEDBACK_LIMIT_MS,
            "{op:?} max {max} ms >= {FEEDBACK_LIMIT_MS} ms"
        );
    }

    assert!(!model.feedback_samples().is_empty());
    assert!(model.last_feedback_sample().is_some());
}

#[test]
fn req_0122_manifest_path_from_args_supports_positional_and_manifest_flags() {
    assert_eq!(ViewModel::manifest_path_from_args(&[]), None);
    assert_eq!(
        ViewModel::manifest_path_from_args(&["foo/tracewerk.toml".into()]),
        Some(std::path::PathBuf::from("foo/tracewerk.toml"))
    );
    assert_eq!(
        ViewModel::manifest_path_from_args(&["--manifest".into(), "bar/tracewerk.toml".into()]),
        Some(std::path::PathBuf::from("bar/tracewerk.toml"))
    );
    assert_eq!(
        ViewModel::manifest_path_from_args(&["--manifest=baz/tracewerk.toml".into()]),
        Some(std::path::PathBuf::from("baz/tracewerk.toml"))
    );
}

#[test]
fn first_run_gui_cli_action_handles_help_and_version_flags() {
    use tracewerk_gui::model::GuiAction;

    assert_eq!(ViewModel::cli_action_from_args(&[]), GuiAction::Open(None));
    assert_eq!(
        ViewModel::cli_action_from_args(&["--help".into()]),
        GuiAction::Help
    );
    assert_eq!(
        ViewModel::cli_action_from_args(&["-h".into()]),
        GuiAction::Help
    );
    assert_eq!(
        ViewModel::cli_action_from_args(&["foo.toml".into(), "--help".into()]),
        GuiAction::Help
    );
    assert_eq!(
        ViewModel::cli_action_from_args(&["--version".into()]),
        GuiAction::Version
    );
    assert_eq!(
        ViewModel::cli_action_from_args(&["-V".into()]),
        GuiAction::Version
    );
    assert_eq!(
        ViewModel::cli_action_from_args(&["--manifest".into(), "bar.toml".into()]),
        GuiAction::Open(Some(std::path::PathBuf::from("bar.toml")))
    );
    let help = ViewModel::cli_help_text();
    assert!(help.contains("tracewerk-gui") && help.contains("--manifest"));
    let version = ViewModel::cli_version_text();
    assert!(version.starts_with("tracewerk-gui "));
}
