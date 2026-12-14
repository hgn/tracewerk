use std::path::PathBuf;

use crate::layout::{LayoutMode, SUPPORTED_DISPLAYS};

use super::*;

const LABEL_ID: &str = "0EDC04B9D2F718AC";

fn market_bell_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

#[test]
fn req_0083_resume_restores_revise_task_context_and_absent_after_restart() {
    let mut model = ViewModel::open(&market_bell_manifest());
    assert_eq!(model.error(), None);
    assert!(!model.can_resume());
    assert_eq!(model.dashboard().expect("dashboard").resume, None);

    let first_id = model
        .requirements()
        .iter()
        .find(|r| r.id != LABEL_ID && !r.title.to_lowercase().contains("pickup"))
        .expect("another requirement")
        .id
        .clone();
    model.select(&first_id);
    model.set_search("pickup");
    model.select(LABEL_ID);
    let expected_history = vec![(first_id.clone(), String::new())];
    model.set_tree_scroll_offset(1);

    let outcome = model.start_task(DashboardTask::ReviseRequirement);
    assert_eq!(outcome, TaskStartOutcome::Opened(ActiveView::Revision));
    assert_eq!(model.active_task(), Some(DashboardTask::ReviseRequirement));
    let initial_draft = model
        .active_draft()
        .expect("initial revision draft")
        .clone();

    model.set_draft_title("Revised pickup label");
    model.set_draft_description("Updated pickup label description");
    assert_eq!(model.active_draft().expect("active draft").undo_len(), 2);

    model.show_dashboard();
    assert_eq!(model.active_view(), ActiveView::Dashboard);
    model.set_tree_scroll_offset(0);
    model.set_search("transient");
    assert!(model.can_resume());
    let resume_entry = model
        .dashboard()
        .expect("dashboard")
        .resume
        .expect("resume entry");
    assert_eq!(resume_entry.task, DashboardTask::ReviseRequirement);

    assert_eq!(model.resume_task(), Some(ActiveView::Revision));
    assert_eq!(model.active_task(), Some(DashboardTask::ReviseRequirement));
    assert_eq!(model.active_view(), ActiveView::Revision);
    assert_eq!(model.search(), "pickup");
    assert_eq!(model.selected_id(), Some(LABEL_ID));
    assert!(model.can_back());
    let ctx = model.last_task_context().expect("last task context");
    assert_eq!(ctx.history, expected_history);
    let draft = model.active_draft().expect("restored draft");
    assert_eq!(draft.title, "Revised pickup label");
    assert_eq!(draft.description, "Updated pickup label description");
    assert_eq!(draft.undo_len(), 2);
    assert_eq!(model.tree_scroll_offset(), 1);

    // Replay the 2 restored undo steps and the restored selection history.
    assert!(model.undo_draft());
    assert_eq!(
        model
            .active_draft()
            .expect("draft after 1st undo")
            .description,
        initial_draft.description
    );
    assert!(model.undo_draft());
    assert_eq!(
        model.active_draft().expect("draft after 2nd undo").title,
        initial_draft.title
    );
    assert!(!model.undo_draft());

    model.back();
    assert_eq!(model.selected_id(), Some(first_id.as_str()));
    assert_eq!(model.search(), "");

    // Simulate app restart with a fresh ViewModel.
    let restarted = ViewModel::open(&market_bell_manifest());
    assert!(!restarted.can_resume());
    assert_eq!(restarted.dashboard().expect("dashboard").resume, None);
    assert_eq!(restarted.last_task_context(), None);
}

#[test]
fn req_0083_resume_preserves_context_across_dashboard_changes() {
    let mut model = ViewModel::open(&market_bell_manifest());
    model.set_search("pickup");
    model.select(LABEL_ID);
    assert_eq!(
        model.start_task(DashboardTask::ReviseRequirement),
        TaskStartOutcome::Opened(ActiveView::Revision)
    );
    model.set_draft_title("Edited title");
    model.set_draft_description("Edited description");
    model.set_focus(FocusTarget::DraftTitle);

    model.show_dashboard();
    assert_eq!(model.active_view(), ActiveView::Dashboard);

    // Mutate transient dashboard and search state while on the dashboard.
    model.open_category(HealthCategory::Covered);
    model.set_search("other");
    model.set_focus(FocusTarget::Dashboard);

    assert_eq!(model.resume_task(), Some(ActiveView::Revision));
    assert_eq!(model.search(), "pickup");
    assert_eq!(model.selected_id(), Some(LABEL_ID));
    assert_eq!(model.focus(), FocusTarget::DraftTitle);
    assert_eq!(model.active_category(), None);
    let draft = model.active_draft().expect("active draft");
    assert_eq!(draft.title, "Edited title");
    assert_eq!(draft.description, "Edited description");
    assert_eq!(draft.undo_len(), 2);
}

#[test]
fn req_0092_resize_across_supported_displays_and_mode_changes_preserves_state() {
    let mut model = ViewModel::open(&market_bell_manifest());
    model.set_search("pickup");
    model.select(LABEL_ID);
    assert_eq!(
        model.start_task(DashboardTask::ReviseRequirement),
        TaskStartOutcome::Opened(ActiveView::Revision)
    );
    let initial_draft = model
        .active_draft()
        .expect("initial revision draft")
        .clone();
    model.set_draft_title("Pickup label v2");
    model.set_draft_description("Details for pickup label");
    model.set_draft_title_cursor(6);
    model.set_draft_description_cursor(7);
    model.set_focus(FocusTarget::DraftTitle);

    let steps = [
        (SUPPORTED_DISPLAYS[2], LayoutMode::Wide), // 3840x2160
        (SUPPORTED_DISPLAYS[1], LayoutMode::Wide), // 2560x1600
        (SUPPORTED_DISPLAYS[0], LayoutMode::Wide), // 1920x1080
        (SUPPORTED_DISPLAYS[1], LayoutMode::Wide), // back to 2560x1600
        (SUPPORTED_DISPLAYS[2], LayoutMode::Wide), // back to 3840x2160
    ];

    for (display, expected_mode) in steps {
        let metrics = model.resize_display(display);
        assert_eq!(metrics.mode, expected_mode);
        assert_eq!(model.layout_mode(), expected_mode);
        assert_eq!(model.layout(), metrics);
        assert_eq!(model.focus(), FocusTarget::DraftTitle);
        assert_eq!(model.selected_id(), Some(LABEL_ID));
        assert_eq!(model.search(), "pickup");
        assert_eq!(model.drafts().len(), 1);
        let draft = model.active_draft().expect("draft preserved");
        assert_eq!(draft.title, "Pickup label v2");
        assert_eq!(draft.description, "Details for pickup label");
        assert_eq!(draft.title_cursor, 6);
        assert_eq!(draft.description_cursor, 7);
        assert_eq!(draft.undo_len(), 2);
    }

    let mode_steps = [
        (900.0, 700.0, LayoutMode::Compact),
        (1100.0, 800.0, LayoutMode::TwoPane),
        (1400.0, 900.0, LayoutMode::ThreePane),
        (1920.0, 1080.0, LayoutMode::Wide),
    ];

    for (w, h, expected_mode) in mode_steps {
        let metrics = model.resize(w, h);
        assert_eq!(metrics.mode, expected_mode);
        assert_eq!(model.layout_mode(), expected_mode);
        assert_eq!(model.layout(), metrics);
        assert_eq!(model.focus(), FocusTarget::DraftTitle);
        assert_eq!(model.selected_id(), Some(LABEL_ID));
        assert_eq!(model.search(), "pickup");
        assert_eq!(model.drafts().len(), 1);
        let draft = model.active_draft().expect("draft preserved");
        assert_eq!(draft.title, "Pickup label v2");
        assert_eq!(draft.description, "Details for pickup label");
        assert_eq!(draft.title_cursor, 6);
        assert_eq!(draft.description_cursor, 7);
        assert_eq!(draft.undo_len(), 2);
    }

    assert!(model.undo_draft());
    assert_eq!(
        model
            .active_draft()
            .expect("draft after 1st undo")
            .description,
        initial_draft.description
    );
    assert!(model.undo_draft());
    assert_eq!(
        model.active_draft().expect("draft after 2nd undo").title,
        initial_draft.title
    );
    assert!(!model.undo_draft());
}

#[test]
fn req_0083_resume_restores_scrolled_position_when_selected_row_is_offscreen() {
    let mut model = ViewModel::open(&market_bell_manifest());
    assert_eq!(
        model.start_task(DashboardTask::ExploreRequirements),
        TaskStartOutcome::Opened(ActiveView::Tree)
    );
    let top_id = model.visible_rows()[0].id.clone();
    model.select(&top_id);
    assert_eq!(model.selected_row_index(), Some(0));

    model.set_tree_viewport_rows(3);
    model.set_tree_scroll_offset(6);
    assert!(!model.is_selected_row_in_view());

    model.show_dashboard();
    model.set_tree_scroll_offset(0);

    assert_eq!(model.resume_task(), Some(ActiveView::Tree));
    assert_eq!(model.selected_id(), Some(top_id.as_str()));
    assert_eq!(model.tree_scroll_offset(), 6);
}
