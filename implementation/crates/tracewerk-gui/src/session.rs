//! Session-only UI, dialog, and draft state accessors on `ViewModel`.

use crate::model::{DashboardFocus, FocusTarget, ViewModel};
use crate::tokens::Theme;

impl ViewModel {
    pub fn dashboard_focus(&self) -> DashboardFocus {
        self.dashboard_focus
    }

    /// Sets the session-only dashboard focus without altering counts, Resume context, or summary visibility.
    pub fn set_dashboard_focus(&mut self, focus: DashboardFocus) {
        self.dashboard_focus = focus;
        self.settings_focused_dashboard_focus = focus;
    }

    pub fn settings_focused_dashboard_focus(&self) -> DashboardFocus {
        self.settings_focused_dashboard_focus
    }

    pub fn step_settings_dashboard_focus(&mut self, forward: bool) {
        let len = DashboardFocus::ALL.len();
        let cur = DashboardFocus::ALL
            .iter()
            .position(|&f| f == self.settings_focused_dashboard_focus)
            .unwrap_or(0);
        let next = if forward {
            (cur + 1) % len
        } else if cur == 0 {
            len - 1
        } else {
            cur - 1
        };
        self.settings_focused_dashboard_focus = DashboardFocus::ALL[next];
    }
    pub fn theme(&self) -> Theme {
        self.theme
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub fn os_reduced_motion(&self) -> bool {
        self.os_reduced_motion
    }

    pub fn set_os_reduced_motion(&mut self, active: bool) {
        self.os_reduced_motion = active;
    }

    pub fn session_reduced_motion(&self) -> bool {
        self.session_reduced_motion
    }

    pub fn set_session_reduced_motion(&mut self, active: bool) {
        self.session_reduced_motion = active;
    }

    pub fn settings_open(&self) -> bool {
        self.settings_open
    }

    pub(crate) fn set_settings_open(&mut self, open: bool) {
        self.settings_open = open;
    }

    pub fn shortcuts_dialog_open(&self) -> bool {
        self.shortcuts_dialog_open
    }

    pub(crate) fn open_shortcuts_dialog(&mut self) {
        self.shortcuts_dialog_open = true;
    }

    pub fn about_dialog_open(&self) -> bool {
        self.about_dialog_open
    }

    pub(crate) fn open_about_dialog(&mut self) {
        self.about_dialog_open = true;
    }

    pub(crate) fn close_help_dialogs(&mut self) {
        self.shortcuts_dialog_open = false;
        self.about_dialog_open = false;
    }

    pub fn close_confirmation_pending(&self) -> bool {
        self.close_confirmation_pending
    }

    pub(crate) fn set_close_confirmation_pending(&mut self, pending: bool) {
        self.close_confirmation_pending = pending;
    }

    pub fn discard_confirmation_pending(&self) -> bool {
        self.discard_confirmation_pending
    }

    pub fn focus(&self) -> FocusTarget {
        self.focus
    }

    pub fn set_focus(&mut self, target: FocusTarget) {
        self.focus = target;
        if target != FocusTarget::Search {
            self.search_selected = false;
        }
    }

    pub fn search_selected(&self) -> bool {
        self.search_selected
    }

    pub fn is_draft_focused(&self) -> bool {
        matches!(
            self.focus,
            FocusTarget::DraftTitle | FocusTarget::DraftDescription
        )
    }

    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    pub(crate) fn request_quit(&mut self) {
        self.quit_requested = true;
    }

    pub fn set_draft_state(&mut self, active: bool, dirty: bool, can_undo: bool, can_redo: bool) {
        self.draft_active = active;
        self.draft_dirty = dirty;
        self.draft_can_undo = can_undo;
        self.draft_can_redo = can_redo;
    }

    pub fn has_active_draft(&self) -> bool {
        self.draft_active || !self.drafts.is_empty()
    }

    pub fn has_dirty_draft(&self) -> bool {
        (self.draft_active && self.draft_dirty)
            || self.drafts.iter().any(|d| d.has_edits_or_history())
    }

    pub(crate) fn can_undo(&self) -> bool {
        if let Some(draft) = self.active_draft() {
            self.is_draft_focused() && draft.can_undo()
        } else {
            self.draft_active && self.draft_can_undo
        }
    }

    pub(crate) fn can_redo(&self) -> bool {
        if let Some(draft) = self.active_draft() {
            self.is_draft_focused() && draft.can_redo()
        } else {
            self.draft_active && self.draft_can_redo
        }
    }

    pub(crate) fn clear_workspace(&mut self) {
        self.manifest_path = None;
        self.report = None;
        self.revision_workspace = None;
        self.revision_impact = None;
        self.diagnostics.clear();
        self.search.clear();
        self.selected = None;
        self.selected_link = None;
        self.history.clear();
        self.anchor_search.clear();
        self.overview_shown = false;
        self.exploring_tree = false;
        self.task_message = None;
        self.active_category = None;
        self.arch_links_open = false;
        self.arch_links_page = 0;
        self.active_task = None;
        self.last_task_context = None;
        self.collapsed.clear();
        self.tree_scroll_offset = 0;
        self.draft_active = false;
        self.draft_dirty = false;
        self.draft_can_undo = false;
        self.draft_can_redo = false;
        self.drafts.clear();
        self.active_draft = None;
        self.id_generation_error = None;
        self.discard_confirmation_pending = false;
        self.search_selected = false;
        self.focused_category = None;
        self.focused_tree_row = None;
        self.focused_graph_node = None;
        self.hovered_tree_row = None;
        self.focus = FocusTarget::Tree;
        self.cache.invalidate_tree_order();
    }
}
