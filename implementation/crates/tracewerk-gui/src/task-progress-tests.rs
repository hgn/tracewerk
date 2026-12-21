use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;

fn northline_manifest() -> PathBuf {
    let scenarios_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/scenarios");
    for entry in std::fs::read_dir(&scenarios_dir).expect("read scenarios dir") {
        let entry = entry.expect("dir entry");
        let manifest = entry.path().join("workspace/tracewerk.toml");
        if !manifest.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains("northline") {
            return manifest;
        }
        let reqs = entry.path().join("workspace/requirements.md");
        if reqs.is_file()
            && std::fs::read_to_string(&reqs)
                .map(|s| s.contains("OPS-000031"))
                .unwrap_or(false)
        {
            return manifest;
        }
    }
    panic!("Northline manifest not found under {:?}", scenarios_dir);
}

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

/// REQ-0082: The dashboard lists the four tasks and each opens its view in 1 action on Northline.
#[test]
fn req_0082_dashboard_lists_four_tasks_and_each_opens_its_view_in_one_action() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.dashboard_shown());

    let dashboard = model.dashboard().expect("northline dashboard");
    let tasks: Vec<(DashboardTask, &'static str)> = dashboard
        .tasks
        .iter()
        .map(|entry| (entry.task, entry.label))
        .collect();
    assert_eq!(
        tasks,
        vec![
            (DashboardTask::ExploreRequirements, "Explore requirements"),
            (DashboardTask::PrepareRequirement, "Prepare a requirement"),
            (DashboardTask::ReviseRequirement, "Revise a requirement"),
            (
                DashboardTask::ReviewFailedRequirements,
                "Review failed requirements"
            ),
        ]
    );

    // 1. Explore requirements opens the requirement tree in 1 action.
    let explore = model.start_task(DashboardTask::ExploreRequirements);
    assert_eq!(explore, TaskStartOutcome::Opened(ActiveView::Tree));
    assert_eq!(model.active_view(), ActiveView::Tree);
    assert!(!model.dashboard_shown());
    assert_eq!(model.focus(), FocusTarget::Tree);

    // 2. Review failed requirements on Northline lists the requirements of the failed category.
    model.show_dashboard();
    let failed_outcome = model.start_task(DashboardTask::ReviewFailedRequirements);
    assert_eq!(
        failed_outcome,
        TaskStartOutcome::Opened(ActiveView::FailedList)
    );
    assert_eq!(model.active_view(), ActiveView::FailedList);
    assert_eq!(model.active_category(), Some(HealthCategory::Failed));
    let drilldown = model
        .category_drilldown()
        .expect("failed category drilldown");
    let expected_failed: Vec<String> = model
        .requirements()
        .iter()
        .filter(|r| HealthCategory::Failed.matches(r))
        .map(|r| r.id.clone())
        .collect();
    let actual_failed: Vec<String> = drilldown.items.iter().map(|i| i.id.clone()).collect();
    assert_eq!(actual_failed, expected_failed);

    // 3. Prepare a requirement opens the New ID view in 1 action.
    model.show_dashboard();
    let prepare = model.start_task(DashboardTask::PrepareRequirement);
    assert_eq!(prepare, TaskStartOutcome::Opened(ActiveView::NewId));
    assert_eq!(model.active_view(), ActiveView::NewId);
    let new_draft = model.active_draft().expect("new ID draft created");
    assert!(new_draft.revision_base().is_none());
    assert_eq!(model.focus(), FocusTarget::DraftTitle);

    // 4. Revise a requirement opens the revision view for the selection in 1 action.
    let target_id = model
        .requirements()
        .first()
        .expect("northline has requirements")
        .id
        .clone();
    model.select(&target_id);
    model.show_dashboard();
    let revise = model.start_task(DashboardTask::ReviseRequirement);
    assert_eq!(revise, TaskStartOutcome::Opened(ActiveView::Revision));
    assert_eq!(model.active_view(), ActiveView::Revision);
    let rev_draft = model.active_draft().expect("revision draft opened");
    assert_eq!(rev_draft.id, target_id);
    assert!(rev_draft.revision_base().is_some());
}

/// REQ-0082: Revise a requirement with no selection asks the user to select 1 requirement and creates no draft.
#[test]
fn req_0082_revise_without_selection_prompts_and_changes_no_state() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.dashboard_shown());
    assert_eq!(model.selected_id(), None);
    let initial_focus = model.focus();
    let initial_category = model.active_category();

    let outcome = model.start_task(DashboardTask::ReviseRequirement);
    match outcome {
        TaskStartOutcome::SelectionRequired(msg) => {
            let lower = msg.to_lowercase();
            assert!(
                lower.contains("select") && lower.contains("requirement"),
                "expected prompt to select a requirement, got: {msg}"
            );
            assert_eq!(model.task_message(), Some(msg.as_str()));
        }
        other => panic!("expected SelectionRequired, got {other:?}"),
    }

    assert!(model.drafts().is_empty());
    assert!(model.active_draft().is_none());
    assert!(model.dashboard_shown());
    assert_eq!(model.active_view(), ActiveView::Dashboard);
    assert_eq!(model.selected_id(), None);
    assert_eq!(model.focus(), initial_focus);
    assert_eq!(model.active_category(), initial_category);

    assert!(model.handle_shortcut(Shortcut::Esc));
    assert_eq!(model.task_message(), None);
    assert!(model.drafts().is_empty());
    assert_eq!(model.active_view(), ActiveView::Dashboard);
}

/// REQ-0087: With a test delay of 500 ms, the model shows progress named Reload within 150 ms,
/// stays responsive to Tab and Esc, and shows no progress after the result.
#[test]
fn req_0087_slow_reload_shows_progress_within_150ms_stays_responsive_and_clears() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    let clock = Arc::new(FakeClock::new());
    model.set_clock(clock.clone());
    model.set_search("OPS");
    assert_eq!(model.search(), "OPS");

    let request = model.begin_reload().expect("reload request");
    assert_eq!(model.progress(), None);

    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        release_rx.recv().expect("500 ms test delay signal");
        request.run()
    });

    clock.advance(Duration::from_millis(100));
    assert_eq!(
        model.progress(),
        None,
        "progress must not appear at or before 100 ms"
    );

    clock.advance(Duration::from_millis(20)); // 120 ms (< 150 ms)
    let indicator = model.progress().expect("progress visible within 150 ms");
    assert_eq!(indicator.operation, ProgressOperation::Reload);
    assert_eq!(indicator.label, "Reload");
    assert!(indicator.animated);

    let focus_before_tab = model.focus();
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_ne!(
        model.focus(),
        focus_before_tab,
        "Tab must stay responsive while progress is shown"
    );

    assert_eq!(model.search(), "OPS");
    assert!(model.handle_shortcut(Shortcut::Esc));
    assert_eq!(
        model.search(),
        "",
        "Esc must produce an observable effect (clearing search) while Reload is in flight"
    );
    assert!(
        model.progress().is_some(),
        "Esc must remain responsive without cancelling active progress"
    );

    clock.advance(Duration::from_millis(380)); // 500 ms total
    release_tx.send(()).expect("release slow reload");
    let result = worker.join().expect("reload worker finished");
    model.finish_analysis(result);
    assert_eq!(model.progress(), None);
    assert!(model.report().is_some());
    assert!(model.diagnostics().is_empty());

    // Failing 500 ms reload also shows progress within 150 ms and clears on error.
    let failing_request = model.begin_reload().expect("failing reload request");
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Reload, "Reload"))
    );
    let failing_result = failing_request.run_with(|_| Err(vec!["reload failed".to_string()]));
    clock.advance(Duration::from_millis(380)); // 500 ms total
    model.finish_analysis(failing_result);
    assert_eq!(model.progress(), None);
    assert_eq!(model.diagnostics(), ["reload failed"]);
}

/// REQ-0087: Failing or replaced operations end progress; reduced motion removes all animation.
#[test]
fn req_0087_failing_or_replaced_operation_ends_progress_and_reduced_motion_disables_animation() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    let clock = Arc::new(FakeClock::new());
    model.set_clock(clock.clone());

    for op in [
        ProgressOperation::Open,
        ProgressOperation::Retry,
        ProgressOperation::Impact,
        ProgressOperation::StartTask(DashboardTask::ExploreRequirements),
    ] {
        let id = model.begin_operation(op);
        clock.advance(Duration::from_millis(120));
        assert!(model.progress().is_some());
        model.fail_operation(id);
        assert_eq!(model.progress(), None, "failing {op:?} must clear progress");
    }

    // Newer operation replaces older one and ignores stale completion.
    let op1 = model.begin_operation(ProgressOperation::Open);
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| p.operation),
        Some(ProgressOperation::Open)
    );

    let op2 = model.begin_operation(ProgressOperation::Retry);
    assert_eq!(
        model.progress(),
        None,
        "new operation resets the 100 ms threshold"
    );
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| p.operation),
        Some(ProgressOperation::Retry)
    );

    model.finish_operation(op1);
    model.fail_operation(op1);
    assert_eq!(
        model.progress().map(|p| p.operation),
        Some(ProgressOperation::Retry),
        "stale operation id must not clear newer operation"
    );
    model.finish_operation(op2);
    assert_eq!(model.progress(), None);

    // Reduced motion removes all animation.
    model.set_session_reduced_motion(true);
    let id = model.begin_operation(ProgressOperation::Reload);
    clock.advance(Duration::from_millis(120));
    let indicator = model.progress().expect("progress visible");
    assert!(!indicator.animated);
    model.finish_operation(id);

    model.set_session_reduced_motion(false);
    model.set_os_reduced_motion(true);
    let id = model.begin_operation(ProgressOperation::Reload);
    clock.advance(Duration::from_millis(120));
    let indicator = model
        .progress()
        .expect("progress visible with OS reduced motion");
    assert!(!indicator.animated);
    model.finish_operation(id);

    // Slow failing Retry and slow StartTask clear progress on completion.
    model.set_os_reduced_motion(false);
    let retry_req = model.begin_retry().expect("retry request");
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Retry, "Retry"))
    );
    let retry_res = retry_req.run_with(|_| Err(vec!["invalid manifest".to_string()]));
    model.finish_analysis(retry_res);
    assert_eq!(model.progress(), None);
    assert_eq!(model.diagnostics(), ["invalid manifest"]);

    let open_req = model.begin_open(&manifest).expect("open request");
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Open, "Open"))
    );
    let open_res = open_req.run();
    model.finish_analysis(open_res);
    assert_eq!(model.progress(), None);
    assert!(model.report().is_some());

    let task_op = model.begin_start_task(DashboardTask::PrepareRequirement);
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((
            ProgressOperation::StartTask(DashboardTask::PrepareRequirement),
            "Prepare a requirement"
        ))
    );
    let outcome = model.finish_start_task(task_op, DashboardTask::PrepareRequirement);
    assert_eq!(outcome, TaskStartOutcome::Opened(ActiveView::NewId));
    assert_eq!(model.progress(), None);
}

/// REQ-0087: A superseded task start must not mutate view state, create drafts, or clear newer progress.
#[test]
fn req_0087_superseded_start_task_changes_no_state_and_preserves_newer_progress() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    let clock = Arc::new(FakeClock::new());
    model.set_clock(clock.clone());

    let stale_op = model.begin_start_task(DashboardTask::PrepareRequirement);
    let _reload_req = model.begin_reload().expect("reload request");
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Reload, "Reload"))
    );

    let outcome = model.finish_start_task(stale_op, DashboardTask::PrepareRequirement);
    assert_eq!(outcome, TaskStartOutcome::Superseded);
    assert!(model.drafts().is_empty());
    assert_eq!(model.active_view(), ActiveView::Dashboard);
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Reload, "Reload"))
    );
}

/// REQ-0087: Revision impact shows progress named Impact after 100 ms, stays responsive, and clears on ready or failure.
#[test]
fn req_0087_impact_progress_shows_after_100ms_stays_responsive_and_clears_on_finish_or_failure() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    let clock = Arc::new(FakeClock::new());
    model.set_clock(clock.clone());

    let target_id = model
        .requirements()
        .first()
        .expect("northline has requirements")
        .id
        .clone();
    model.select(&target_id);
    assert_eq!(
        model.start_task(DashboardTask::ReviseRequirement),
        TaskStartOutcome::Opened(ActiveView::Revision)
    );

    let req = model.begin_revision_impact().expect("impact request");
    assert_eq!(model.progress(), None);

    clock.advance(Duration::from_millis(100));
    assert_eq!(model.progress(), None);

    clock.advance(Duration::from_millis(20));
    let indicator = model.progress().expect("impact progress after 100 ms");
    assert_eq!(indicator.operation, ProgressOperation::Impact);
    assert_eq!(indicator.label, "Impact");
    assert!(indicator.animated);

    let focus_before_tab = model.focus();
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_ne!(model.focus(), focus_before_tab);
    assert!(model.handle_shortcut(Shortcut::Esc));
    assert!(model.progress().is_some());

    let ready = req.run();
    model.finish_revision_impact(ready);
    assert_eq!(model.progress(), None);
    assert!(matches!(
        model.revision_impact(),
        Some(RevisionImpact::Ready(_))
    ));

    // Re-open revision to trigger a second impact query that fails.
    let _ = model.request_discard_draft();
    model.select(&target_id);
    assert_eq!(
        model.start_task(DashboardTask::ReviseRequirement),
        TaskStartOutcome::Opened(ActiveView::Revision)
    );
    let failing_req = model
        .begin_revision_impact()
        .expect("second impact request");
    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Impact, "Impact"))
    );
    let failed = failing_req.run_with(|_, _| RevisionImpact::Failed("impact failed".to_string()));
    model.finish_revision_impact(failed);
    assert_eq!(model.progress(), None);
    assert_eq!(
        model.revision_impact(),
        Some(&RevisionImpact::Failed("impact failed".to_string()))
    );
}

/// REQ-0082: Returning to Dashboard preserves active draft edits and lets each task switch views in one action.
#[test]
fn req_0082_dashboard_navigation_preserves_draft_and_switches_views() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);

    assert_eq!(
        model.start_task(DashboardTask::PrepareRequirement),
        TaskStartOutcome::Opened(ActiveView::NewId)
    );
    assert_eq!(model.active_view(), ActiveView::NewId);
    model.set_draft_title("Preserved draft title");
    let draft_id = model.active_draft().expect("active draft").id.clone();

    model.show_dashboard();
    assert_eq!(model.active_view(), ActiveView::Dashboard);
    assert!(model.has_dirty_draft());
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(model.drafts()[0].id, draft_id);
    assert_eq!(model.drafts()[0].title, "Preserved draft title");

    assert_eq!(
        model.start_task(DashboardTask::ReviewFailedRequirements),
        TaskStartOutcome::Opened(ActiveView::FailedList)
    );
    assert_eq!(model.active_view(), ActiveView::FailedList);
    assert!(model.active_draft().is_none());
    assert!(model.draft_form().is_none());
    assert_eq!(model.drafts()[0].title, "Preserved draft title");

    assert_eq!(
        model.start_task(DashboardTask::ExploreRequirements),
        TaskStartOutcome::Opened(ActiveView::Tree)
    );
    assert_eq!(model.active_view(), ActiveView::Tree);
    assert_eq!(model.drafts()[0].title, "Preserved draft title");
}

/// REQ-0087: Background task start runs off-thread, shows progress after 100 ms, stays responsive, and respects superseding.
#[test]
fn req_0087_background_start_task_runs_off_thread_shows_progress_and_handles_superseding() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    let clock = Arc::new(FakeClock::new());
    model.set_clock(clock.clone());

    let target_id = model
        .requirements()
        .first()
        .expect("northline has requirements")
        .id
        .clone();
    model.select(&target_id);
    model.set_search("OPS");

    let request = model.prepare_start_task(DashboardTask::ReviseRequirement);
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        release_rx.recv().expect("500 ms task delay signal");
        request.run()
    });

    clock.advance(Duration::from_millis(120));
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((
            ProgressOperation::StartTask(DashboardTask::ReviseRequirement),
            "Revise a requirement"
        ))
    );

    let focus_before_tab = model.focus();
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_ne!(model.focus(), focus_before_tab);
    assert!(model.handle_shortcut(Shortcut::Esc));
    assert_eq!(model.search(), "");
    assert!(model.progress().is_some());

    clock.advance(Duration::from_millis(380));
    release_tx.send(()).expect("release revise task");
    let result = worker.join().expect("revise task worker");
    assert_eq!(
        model.apply_start_task(result),
        TaskStartOutcome::Opened(ActiveView::Revision)
    );
    assert_eq!(model.active_view(), ActiveView::Revision);
    assert_eq!(model.progress(), None);

    // Superseded background task start mutates no state and preserves newer progress.
    let _ = model.request_discard_draft();
    model.show_dashboard();
    let stale_req = model.prepare_start_task(DashboardTask::PrepareRequirement);
    let _reload_req = model.begin_reload().expect("reload request");
    clock.advance(Duration::from_millis(120));
    let stale_result = stale_req.run();
    assert_eq!(
        model.apply_start_task(stale_result),
        TaskStartOutcome::Superseded
    );
    assert!(model.drafts().is_empty());
    assert_eq!(
        model.progress().map(|p| (p.operation, p.label)),
        Some((ProgressOperation::Reload, "Reload"))
    );
}

#[test]
fn background_revise_task_keeps_selection_and_active_draft_in_step() {
    let mut model = ViewModel::open(&northline_manifest());
    let first_id = model.requirements()[0].id.clone();
    let second_id = model.requirements()[1].id.clone();
    assert_ne!(first_id, second_id);

    model.select(&first_id);
    let request = model.prepare_start_task(DashboardTask::ReviseRequirement);
    model.select(&second_id);
    assert_eq!(model.selected_id(), Some(second_id.as_str()));

    let result = request.run();
    assert_eq!(
        model.apply_start_task(result),
        TaskStartOutcome::Opened(ActiveView::Revision)
    );
    assert_eq!(model.selected_id(), Some(first_id.as_str()));
    assert_eq!(
        model.active_draft().map(|d| d.id.as_str()),
        Some(first_id.as_str())
    );
}
