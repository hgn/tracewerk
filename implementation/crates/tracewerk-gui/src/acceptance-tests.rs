//! REQ-0088, REQ-0095, REQ-0107, REQ-0112: final acceptance tests on Market Bell and Northline.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use super::draft_tests::{market_bell_workspace, workspace_digests};
use super::*;
use crate::layout;

#[derive(Default)]
struct TestClipboard(Option<String>);

impl TestClipboard {
    fn last(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl Clipboard for TestClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.0 = Some(text.to_string());
        Ok(())
    }
}

fn northline_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/scenarios/northline/workspace")
}

fn p95_u64(samples: &mut [u64]) -> u64 {
    assert!(!samples.is_empty());
    samples.sort_unstable();
    let idx = ((samples.len() as f64) * 0.95).ceil() as usize;
    let clamped = idx.saturating_sub(1).min(samples.len() - 1);
    samples[clamped]
}

fn record_cmd_sample(model: &mut ViewModel, cmd: TimedCommand) -> CommandFeedbackSample {
    let sample = model
        .record_command_feedback_presented()
        .unwrap_or_else(|| panic!("expected feedback sample for {cmd:?}"));
    assert_eq!(sample.command, cmd);
    sample
}

fn dispatch_all_14_commands(
    model: &mut ViewModel,
    manifest: &Path,
    req_id: &str,
    slow_hold_for_open: bool,
) -> Vec<CommandFeedbackSample> {
    let mut out = Vec::with_capacity(TimedCommand::ALL.len());
    let mut clipboard = TestClipboard::default();

    // 1. Select
    model.select(req_id);
    out.push(record_cmd_sample(model, TimedCommand::Select));

    // 2. Search
    model.set_search(req_id);
    out.push(record_cmd_sample(model, TimedCommand::Search));
    model.set_search("");
    let _ = model.record_command_feedback_presented();

    // 3. Drilldown
    let _ = model.open_category(HealthCategory::Uncovered);
    out.push(record_cmd_sample(model, TimedCommand::Drilldown));

    // 4. Back
    model.select(req_id);
    let _ = model.record_command_feedback_presented();
    model.back();
    out.push(record_cmd_sample(model, TimedCommand::Back));

    // 5. NewId
    let _ = model.new_id();
    out.push(record_cmd_sample(model, TimedCommand::NewId));

    // 6. Edit
    model.set_draft_title("Acceptance test title");
    out.push(record_cmd_sample(model, TimedCommand::Edit));

    // 7. Undo
    assert!(model.undo_draft());
    out.push(record_cmd_sample(model, TimedCommand::Undo));

    // 8. Copy
    model.copy_id_with(&mut clipboard).expect("copy id");
    out.push(record_cmd_sample(model, TimedCommand::Copy));

    // 9. TaskStart
    let _ = model.start_task(DashboardTask::ExploreRequirements);
    out.push(record_cmd_sample(model, TimedCommand::TaskStart));

    // 10. Resume
    let _ = model.resume_task();
    out.push(record_cmd_sample(model, TimedCommand::Resume));

    // 11. Open (with optional 500 ms slow hold confirming progress > 100 ms)
    let open_req = model.begin_open(manifest);
    if slow_hold_for_open {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let (done_tx, done_rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            release_rx.recv().expect("release");
            done_tx.send(open_req.run()).expect("send");
        });
        assert_eq!(
            model.record_command_feedback_presented(),
            None,
            "Open must not record feedback before 100 ms progress threshold"
        );
        thread::sleep(Duration::from_millis(110));
        assert!(
            model.progress().is_some(),
            "progress indicator must be visible after 100 ms during 500 ms slow hold"
        );
        let sample = record_cmd_sample(model, TimedCommand::Open);
        assert!(sample.feedback_ms >= 100);
        thread::sleep(Duration::from_millis(390));
        release_tx.send(()).expect("release");
        let res = done_rx.recv().expect("open result");
        handle.join().expect("join");
        model.finish_analysis(res);
        out.push(sample);
    } else {
        let res = open_req.run();
        model.finish_analysis(res);
        out.push(record_cmd_sample(model, TimedCommand::Open));
    }

    // 12. Reload
    let reload_req = model.begin_reload().expect("reload request");
    let res = reload_req.run();
    model.finish_analysis(res);
    out.push(record_cmd_sample(model, TimedCommand::Reload));

    // 13. Retry
    let retry_req = model.begin_retry().expect("retry request");
    let res = retry_req.run();
    model.finish_analysis(res);
    out.push(record_cmd_sample(model, TimedCommand::Retry));

    // 14. Impact
    model.select(req_id);
    let _ = model.record_command_feedback_presented();
    model.revise_selected().expect("revise selected");
    let _ = model.record_command_feedback_presented();
    let impact_req = model.begin_revision_impact().expect("impact request");
    let sample = record_cmd_sample(model, TimedCommand::Impact);
    let res = impact_req.run();
    model.finish_revision_impact(res);
    out.push(sample);

    out
}

#[test]
fn req_0088_all_14_commands_telemetry_under_400ms_on_northline_with_500ms_slow_hold() {
    assert_eq!(TimedCommand::ALL.len(), 14);
    let manifest = northline_workspace().join("tracewerk.toml");
    let mut model = ViewModel::empty();
    model.set_clock(Arc::new(MonotonicClock::new()));
    let init = model.begin_open(&manifest).run();
    model.finish_analysis(init);
    let _ = model.record_command_feedback_presented();
    let req_id = model.requirements()[0].id.clone();

    let mut per_cmd: Vec<Vec<u64>> = vec![Vec::with_capacity(20); TimedCommand::ALL.len()];
    for trial in 0..20 {
        let samples = dispatch_all_14_commands(&mut model, &manifest, &req_id, trial == 0);
        assert_eq!(samples.len(), TimedCommand::ALL.len());
        for (idx, sample) in samples.into_iter().enumerate() {
            assert!(
                sample.presented_ms >= sample.dispatch_ms,
                "monotonic clock went backwards for {:?}",
                sample.command
            );
            assert!(
                sample.feedback_ms < FEEDBACK_LIMIT_MS,
                "trial {trial} command {:?} took {}ms >= {FEEDBACK_LIMIT_MS}ms",
                sample.command,
                sample.feedback_ms
            );
            per_cmd[idx].push(sample.feedback_ms);
        }
    }

    for (idx, cmd) in TimedCommand::ALL.iter().enumerate() {
        let mut latencies = per_cmd[idx].clone();
        let p95 = p95_u64(&mut latencies);
        let max = *latencies.last().expect("non-empty latencies");
        assert!(p95 < FEEDBACK_LIMIT_MS, "{cmd:?} p95={p95}ms");
        assert!(max < FEEDBACK_LIMIT_MS, "{cmd:?} max={max}ms");
    }
}

#[test]
fn req_0107_reduced_motion_reports_zero_animations_and_transitions_for_all_14_commands() {
    let manifest = northline_workspace().join("tracewerk.toml");
    let mut model = ViewModel::empty();
    model.set_clock(Arc::new(MonotonicClock::new()));
    let init = model.begin_open(&manifest).run();
    model.finish_analysis(init);
    let _ = model.record_command_feedback_presented();
    let req_id = model.requirements()[0].id.clone();

    for (os_rm, session_rm) in [(true, false), (false, true), (true, true)] {
        model.set_os_reduced_motion(os_rm);
        model.set_session_reduced_motion(session_rm);
        let motion = model.motion_state();
        assert!(motion.reduced_motion);
        assert_eq!(motion.animations, 0);
        assert_eq!(motion.transitions, 0);
        assert_eq!(motion.transition_duration_ms, 0);

        let samples = dispatch_all_14_commands(&mut model, &manifest, &req_id, false);
        assert_eq!(samples.len(), TimedCommand::ALL.len());
        for sample in samples {
            assert_eq!(sample.animations, 0, "{:?} animated", sample.command);
            assert_eq!(sample.transitions, 0, "{:?} transitioned", sample.command);
            assert!(
                sample.feedback_ms < FEEDBACK_LIMIT_MS,
                "{:?} took {}ms under reduced motion",
                sample.command,
                sample.feedback_ms
            );
        }
    }
}

#[test]
fn req_0095_daily_flow_market_bell_and_northline_preserves_workspace_digests() {
    for ws in [market_bell_workspace(), northline_workspace()] {
        let before = workspace_digests(&ws);
        let manifest = ws.join("tracewerk.toml");
        let mut model = ViewModel::open(&manifest);
        let mut clipboard = TestClipboard::default();

        for display in layout::SUPPORTED_DISPLAYS {
            let (w, h) = display.logical_size();
            let metrics = model.resize(w, h);
            assert!(metrics.content_width() <= metrics.logical_width);
            assert!(!metrics.has_horizontal_shell_scroll());
        }

        // Dashboard -> health check -> drilldown -> select -> Revise + impact -> edit -> undo -> copy
        assert!(
            model.open_category(HealthCategory::Uncovered).is_some() || model.summary().is_some()
        );
        let first_id = model.requirements()[0].id.clone();
        model.select(&first_id);
        model.revise_selected().expect("revise selected");
        if let Some(req) = model.begin_revision_impact() {
            let res = req.run();
            model.finish_revision_impact(res);
        }
        model.set_draft_title("Flow check title");
        assert!(model.undo_draft());
        model.copy_id_with(&mut clipboard).expect("copy revised id");

        // Reload -> Resume -> New ID + copy ID
        model.reload();
        let _ = model.start_task(DashboardTask::ExploreRequirements);
        let _ = model.resume_task();
        let new_id = model.new_id().expect("new id").id.clone();
        assert!(!new_id.is_empty());
        model.copy_id_with(&mut clipboard).expect("copy new id");
        assert!(clipboard.last().is_some());

        let after = workspace_digests(&ws);
        assert_eq!(before, after, "workspace files modified for {:?}", ws);
    }
}

#[test]
fn req_0112_gui_public_facade_only_and_cli_help_and_exit_codes_unchanged() {
    // 1. Source inspection of tracewerk-gui/src/ for public tracewerk_core facade only.
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let allowed_prefixes = [
        "tracewerk_core::check::check_workspace_with_workers",
        "tracewerk_core::check::check_workspace",
        "tracewerk_core::manifest::load_manifest",
        "tracewerk_core::report::CheckReport",
        "tracewerk_core::report::ReportRequirement",
        "tracewerk_core::report::ReportSummary",
        "tracewerk_core::report::ReportViolation",
        "tracewerk_core::report::ReportWarning",
        "tracewerk_core::report::build_check_report",
        "tracewerk_core::generate_id",
        "tracewerk_core::GeneratedId",
        "tracewerk_core::LinkRole",
        "tracewerk_core::DefinitionFields",
        "tracewerk_core::DefinitionFormat",
        "tracewerk_core::LINK_ROLES",
        "tracewerk_core::render_definition",
        "tracewerk_core::render_link",
        "tracewerk_core::validate_definition",
        "tracewerk_core::RevisionWorkspace",
        "tracewerk_core::RevisionBase",
        "tracewerk_core::ImpactDirection",
        "tracewerk_core::ImpactReport",
        "tracewerk_core::impact",
    ];
    for entry in fs::read_dir(&src_dir).expect("read src dir") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "rs")
            && !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with("-tests.rs"))
        {
            let text = fs::read_to_string(&path).expect("read source");
            for (line_no, line) in text.lines().enumerate() {
                let mut rest = line;
                while let Some(at) = rest.find("tracewerk_core::") {
                    let tail = &rest[at..];
                    let item: String = tail
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
                        .collect();
                    assert!(
                        allowed_prefixes
                            .iter()
                            .any(|p| item == *p || item.starts_with(&format!("{p}::"))),
                        "{}:{} uses non-facade tracewerk_core item {item}",
                        path.display(),
                        line_no + 1
                    );
                    rest = &tail["tracewerk_core::".len()..];
                }
            }
        }
    }

    // 2. CLI help text and exit codes when target binary is present.
    let target_bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/tracewerk");
    if target_bin.is_file() {
        let help = Command::new(&target_bin)
            .arg("--help")
            .output()
            .expect("run tracewerk --help");
        assert_eq!(help.status.code(), Some(0));
        let stdout = String::from_utf8_lossy(&help.stdout);
        for sub in ["check", "extract", "impact", "id"] {
            assert!(stdout.contains(sub), "CLI --help missing subcommand {sub}");
        }

        let missing = Command::new(&target_bin)
            .args(["check", "/nonexistent/tracewerk.toml"])
            .output()
            .expect("run tracewerk check on missing path");
        assert_ne!(missing.status.code(), Some(0));
    }
}
