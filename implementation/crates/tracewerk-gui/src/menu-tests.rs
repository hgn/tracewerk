//! REQ-0113: headless top menu bar model tests.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::*;
use crate::tokens::Theme;

fn market_bell_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

#[test]
fn menu_bar_has_four_menus_in_order_with_zero_duplicates() {
    let model = ViewModel::empty();
    let sections = model.menu_bar();

    let top_labels: Vec<&str> = sections.iter().map(|s| s.label).collect();
    assert_eq!(top_labels, vec!["Tracewerk", "File", "Edit", "Help"]);

    type ExpectedMenu<'a> = (&'a str, Vec<(&'a str, Option<&'a str>)>);
    let expected: [ExpectedMenu<'_>; 4] = [
        (
            "Tracewerk",
            vec![
                ("Settings", None),
                ("Theme: Light", None),
                ("Theme: Dark", None),
                ("Quit", Some("Ctrl+Q")),
            ],
        ),
        (
            "File",
            vec![
                ("Open Workspace", Some("Ctrl+O")),
                ("Reload", Some("Ctrl+R")),
                ("Close Workspace", None),
            ],
        ),
        (
            "Edit",
            vec![
                ("New ID", Some("Ctrl+N")),
                ("Undo", Some("Ctrl+Z")),
                ("Redo", Some("Ctrl+Shift+Z")),
                ("Copy ID", None),
                ("Copy Definition", None),
                ("Find", Some("Ctrl+F")),
            ],
        ),
        (
            "Help",
            vec![("Keyboard Shortcuts", None), ("About Tracewerk", None)],
        ),
    ];

    let mut seen_ids = BTreeSet::new();
    let mut seen_labels = BTreeSet::new();
    for (section, (exp_section, exp_items)) in sections.iter().zip(expected.iter()) {
        assert_eq!(section.label, *exp_section);
        let actual_items: Vec<(&str, Option<&str>)> = section
            .items
            .iter()
            .map(|i| (i.label, i.shortcut))
            .collect();
        assert_eq!(&actual_items, exp_items);
        for item in &section.items {
            assert!(
                seen_ids.insert(item.id),
                "duplicate menu item id: {:?}",
                item.id
            );
            assert!(
                seen_labels.insert((section.label, item.label)),
                "duplicate menu item label: {} -> {}",
                section.label,
                item.label
            );
        }
    }
}

#[test]
fn menu_disabled_states_match_no_workspace_and_active_workspace() {
    let mut model = ViewModel::empty();
    let find_item = |m: &ViewModel, id: MenuItemId| -> MenuEntry {
        m.menu_bar()
            .into_iter()
            .flat_map(|s| s.items)
            .find(|i| i.id == id)
            .expect("menu item exists")
    };

    // NoWorkspace: Open, Settings, Theme, Quit, Help are enabled; Reload, Close, Find, draft actions disabled.
    assert!(find_item(&model, MenuItemId::OpenWorkspace).enabled);
    assert!(find_item(&model, MenuItemId::Settings).enabled);
    assert!(find_item(&model, MenuItemId::Quit).enabled);
    assert!(!find_item(&model, MenuItemId::Reload).enabled);
    assert!(!find_item(&model, MenuItemId::CloseWorkspace).enabled);
    assert!(!find_item(&model, MenuItemId::Find).enabled);
    assert!(find_item(&model, MenuItemId::NewId).enabled);
    assert!(!find_item(&model, MenuItemId::Undo).enabled);
    assert!(!find_item(&model, MenuItemId::Redo).enabled);
    assert!(!find_item(&model, MenuItemId::CopyId).enabled);
    assert!(!find_item(&model, MenuItemId::CopyDefinition).enabled);

    // Dispatching disabled commands returns false and does not error.
    assert!(!model.dispatch(AppCommand::Reload));
    assert!(!model.dispatch(AppCommand::CloseWorkspace));
    assert!(!model.dispatch(AppCommand::Undo));

    // Active workspace: Reload, Close, NewId, Find become enabled; draft/selection actions still follow draft/selection state.
    model.open_path(&market_bell_manifest());
    assert!(find_item(&model, MenuItemId::Reload).enabled);
    assert!(find_item(&model, MenuItemId::CloseWorkspace).enabled);
    assert!(find_item(&model, MenuItemId::NewId).enabled);
    assert!(find_item(&model, MenuItemId::Find).enabled);
    assert!(!find_item(&model, MenuItemId::Undo).enabled);
    assert!(!find_item(&model, MenuItemId::Redo).enabled);
    assert!(!find_item(&model, MenuItemId::CopyId).enabled);
    assert!(!find_item(&model, MenuItemId::CopyDefinition).enabled);

    // Selecting a requirement without an active draft enables Copy ID only.
    let first_id = model.requirements()[0].id.clone();
    model.select(&first_id);
    assert!(find_item(&model, MenuItemId::CopyId).enabled);
    assert!(!find_item(&model, MenuItemId::CopyDefinition).enabled);

    // Active draft with undo/redo enables Copy Definition and Undo/Redo accordingly.
    model.set_draft_state(true, true, true, false);
    assert!(find_item(&model, MenuItemId::Undo).enabled);
    assert!(!find_item(&model, MenuItemId::Redo).enabled);
    model.set_draft_state(true, true, false, true);
    assert!(!find_item(&model, MenuItemId::Undo).enabled);
    assert!(find_item(&model, MenuItemId::Redo).enabled);
}

#[test]
fn close_workspace_returns_to_no_workspace_and_protects_dirty_draft() {
    let mut model = ViewModel::open(&market_bell_manifest());
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);

    // Clean close returns immediately to NoWorkspace.
    assert_eq!(model.close_workspace(), CloseWorkspaceOutcome::Closed);
    assert_eq!(model.workspace_state(), WorkspaceState::NoWorkspace);
    assert!(model.needs_chooser());
    assert!(!model.close_confirmation_pending());

    // Reopen and mark an edited (dirty) draft.
    model.open_path(&market_bell_manifest());
    model.set_draft_state(true, true, true, false);
    assert!(model.has_active_draft());
    assert!(model.has_dirty_draft());

    // Close Workspace asks for confirmation and keeps workspace + draft.
    assert_eq!(
        model.close_workspace(),
        CloseWorkspaceOutcome::ConfirmationRequired
    );
    assert!(model.close_confirmation_pending());
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);
    assert!(model.has_dirty_draft());

    // Cancel keeps workspace + draft.
    model.cancel_close_workspace();
    assert!(!model.close_confirmation_pending());
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);
    assert!(model.has_dirty_draft());

    // Confirm closes to NoWorkspace and clears draft.
    assert_eq!(
        model.close_workspace(),
        CloseWorkspaceOutcome::ConfirmationRequired
    );
    model.confirm_close_workspace();
    assert!(!model.close_confirmation_pending());
    assert_eq!(model.workspace_state(), WorkspaceState::NoWorkspace);
    assert!(!model.has_active_draft());
    assert!(!model.has_dirty_draft());
}

#[test]
fn close_workspace_cancels_pending_reload_and_ignores_result() {
    let mut model = ViewModel::open(&market_bell_manifest());
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);

    let request = model.begin_reload().expect("reload request");
    let op_id = request.progress_id();
    assert!(model.is_operation_active(op_id));

    assert_eq!(model.close_workspace(), CloseWorkspaceOutcome::Closed);
    assert_eq!(model.workspace_state(), WorkspaceState::NoWorkspace);
    assert!(!model.is_operation_active(op_id));
    assert_eq!(model.progress(), None);

    let result = request.run();
    model.finish_analysis(result);

    assert_eq!(model.workspace_state(), WorkspaceState::NoWorkspace);
    assert!(model.manifest_path().is_none());
    assert!(model.report().is_none());
    assert!(model.needs_chooser());
    assert!(model.diagnostics().is_empty());
    assert_eq!(model.progress(), None);
}

#[test]
fn enabled_menu_actions_dispatch_same_commands_as_toolbar_and_shortcuts() {
    let mut via_menu = ViewModel::open(&market_bell_manifest());
    let mut via_shortcut = ViewModel::open(&market_bell_manifest());

    let reload_entry = via_menu
        .menu_bar()
        .into_iter()
        .flat_map(|s| s.items)
        .find(|i| i.id == MenuItemId::Reload)
        .expect("Reload menu item");
    assert!(reload_entry.enabled);

    assert!(via_menu.dispatch(reload_entry.command));
    via_shortcut.handle_ctrl_r();
    assert_eq!(via_menu.total(), via_shortcut.total());
    assert_eq!(via_menu.covered(), via_shortcut.covered());
    assert_eq!(via_menu.workspace_state(), via_shortcut.workspace_state());

    // Theme, Settings, Help dialogs, and Quit dispatch cleanly.
    assert!(via_menu.dispatch(AppCommand::SetTheme(Theme::Dark)));
    assert_eq!(via_menu.theme(), Theme::Dark);
    assert!(via_menu.dispatch(AppCommand::OpenSettings));
    assert!(via_menu.settings_open());
    assert!(via_menu.dispatch(AppCommand::ShowKeyboardShortcuts));
    assert!(via_menu.shortcuts_dialog_open());
    assert!(via_menu.dispatch(AppCommand::ShowAbout));
    assert!(via_menu.about_dialog_open());
    assert!(via_menu.dispatch(AppCommand::Quit));
    assert!(via_menu.quit_requested());
}

#[test]
fn req_0155_rendered_menu_order_places_file_immediately_after_app_logo() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let sections = rendered_menu_sections(&model);
    let ids: Vec<_> = sections.iter().map(|section| section.id).collect();
    assert_eq!(
        ids,
        vec![MenuId::File, MenuId::Edit, MenuId::Help, MenuId::Tracewerk]
    );

    for theme in [Theme::Light, Theme::Dark] {
        model.set_theme(theme);
        assert!(model.open_work_mode(WorkMode::Trace));
        assert_eq!(model.workspace_view(), ActiveView::Trace);
        model.click_app_logo();
        assert_eq!(model.workspace_view(), ActiveView::Dashboard);
    }
}
