//! Session-only UI, dialog, and draft state accessors on `ViewModel`.

use crate::model::{DraftState, ViewModel};
use crate::tokens::Theme;

impl ViewModel {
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
            || self.drafts.iter().any(|d| d.state == DraftState::Dirty)
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.draft_active && self.draft_can_undo
    }

    pub(crate) fn can_redo(&self) -> bool {
        self.draft_active && self.draft_can_redo
    }

    pub(crate) fn clear_workspace(&mut self) {
        self.manifest_path = None;
        self.report = None;
        self.diagnostics.clear();
        self.search.clear();
        self.selected = None;
        self.history.clear();
        self.anchor_search.clear();
        self.overview_shown = false;
        self.active_category = None;
        self.collapsed.clear();
        self.tree_scroll_offset = 0;
        self.draft_active = false;
        self.draft_dirty = false;
        self.draft_can_undo = false;
        self.draft_can_redo = false;
        self.drafts.clear();
        self.active_draft = None;
        self.id_generation_error = None;
    }
}
