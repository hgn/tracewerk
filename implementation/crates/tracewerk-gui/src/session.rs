//! Session-only UI, dialog, and draft state accessors on `ViewModel`.

use std::path::{Path, PathBuf};

use crate::model::{DashboardFocus, FocusTarget, ViewModel};
use crate::tokens::Theme;

fn os_config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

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

    /// Detects the operating system's reduced-motion preference (`REQ-0107`).
    pub fn detect_os_reduced_motion() -> bool {
        if let Ok(val) = std::env::var("TRACEWERK_REDUCED_MOTION") {
            let trimmed = val.trim();
            if trimmed == "1" || trimmed.eq_ignore_ascii_case("true") {
                return true;
            }
            if trimmed == "0" || trimmed.eq_ignore_ascii_case("false") {
                return false;
            }
        }
        if std::env::var("GTK_ENABLE_ANIMATIONS")
            .ok()
            .is_some_and(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"))
            || std::env::var("QT_ENABLE_ANIMATIONS")
                .ok()
                .is_some_and(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"))
        {
            return true;
        }
        if let Some(config_dir) = os_config_dir() {
            for rel in [
                "gtk-4.0/settings.ini",
                "gtk-3.0/settings.ini",
                "kdeglobals",
                "kwinrc",
            ] {
                if let Ok(text) = std::fs::read_to_string(config_dir.join(rel))
                    && Self::parse_os_reduced_motion_config(&text)
                {
                    return true;
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(out) = std::process::Command::new("defaults")
                .args(["read", "com.apple.universalaccess", "reduceMotion"])
                .output()
                && out.status.success()
                && String::from_utf8_lossy(&out.stdout).trim() == "1"
            {
                return true;
            }
        }
        false
    }

    /// Parses GTK/KDE desktop configuration text for reduced-motion settings (`REQ-0107`).
    pub fn parse_os_reduced_motion_config(text: &str) -> bool {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some((key, val)) = trimmed.split_once('=') {
                let k = key.trim();
                let v = val.trim();
                if k.eq_ignore_ascii_case("gtk-enable-animations")
                    && (v == "0" || v.eq_ignore_ascii_case("false"))
                {
                    return true;
                }
                if k.eq_ignore_ascii_case("AnimationDurationFactor")
                    && v.parse::<f32>().is_ok_and(|f| f <= 0.0)
                {
                    return true;
                }
            }
        }
        false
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

    pub fn pending_open_path(&self) -> Option<&Path> {
        self.pending_open_path.as_deref()
    }

    pub(crate) fn set_pending_open_path(&mut self, path: Option<PathBuf>) {
        self.pending_open_path = path;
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
        self.progress.cancel_active();
        self.manifest_path = None;
        self.report = None;
        self.revision_workspace = None;
        self.revision_impact = None;
        self.diagnostics.clear();
        self.search.clear();
        self.selected = None;
        self.selected_link = None;
        self.history.clear();
        self.category_history.clear();
        self.nav_history.clear();
        self.nav_order.clear();
        self.active_work_mode = None;
        self.global_jump_open = false;
        self.global_jump_query.clear();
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
        self.suspended_revision_draft = None;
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

/// Side panes the user can resize with the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePane {
    Explorer,
    Inspector,
}

fn pane_widths_file() -> Option<PathBuf> {
    os_config_dir().map(|d| d.join("tracewerk").join("pane-widths"))
}

pub(crate) fn load_pane_widths() -> (Option<f32>, Option<f32>) {
    let Some(text) = pane_widths_file().and_then(|f| std::fs::read_to_string(f).ok()) else {
        return (None, None);
    };
    let mut explorer = None;
    let mut inspector = None;
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            let value = value.trim().parse::<f32>().ok().filter(|v| v.is_finite());
            match key.trim() {
                "explorer" => explorer = value,
                "inspector" => inspector = value,
                _ => {}
            }
        }
    }
    (explorer, inspector)
}

impl ViewModel {
    /// Sets a side pane width from a mouse drag; `None` restores the default.
    pub fn set_pane_width(&mut self, pane: SidePane, width: Option<f32>) {
        match pane {
            SidePane::Explorer => self.explorer_width_override = width,
            SidePane::Inspector => self.inspector_width_override = width,
        }
        self.layout = crate::layout::with_pane_widths(
            crate::layout::compute_layout(self.layout.logical_width, self.layout.logical_height),
            self.explorer_width_override,
            self.inspector_width_override,
        );
    }

    /// The width the user dragged a side pane to, if any.
    pub fn pane_width_override(&self, pane: SidePane) -> Option<f32> {
        match pane {
            SidePane::Explorer => self.explorer_width_override,
            SidePane::Inspector => self.inspector_width_override,
        }
    }

    /// Restores the pane widths saved by an earlier session.
    pub fn restore_pane_widths(&mut self) {
        let (explorer, inspector) = load_pane_widths();
        self.explorer_width_override = explorer;
        self.inspector_width_override = inspector;
    }

    /// Default explorer width: wide enough for the widest tree row plus a margin, so titles
    /// and badges are not cut. The layout still caps it at its share of the window; longer
    /// titles are then truncated with an ellipsis.
    pub fn fit_explorer_width(&self) -> f32 {
        let token = |name| {
            crate::tokens::length_for(name, crate::tokens::DisplayScale::Standard).unwrap_or(0.0)
        };
        // Average advance of the UI font relative to its size; a slight overestimate is fine.
        let char_width = token("body") * 0.6;
        // Toggle, kind chip, coverage badge, their gaps and the row and list padding.
        let row_chrome = 240.0 + token("space-2") * 2.0 + token("space-1") * 2.0;
        let margin = token("space-6");
        self.tree_rows()
            .iter()
            .map(|row| {
                token("space-4") * row.depth as f32
                    + row.title.chars().count() as f32 * char_width
                    + row_chrome
            })
            .fold(0.0, f32::max)
            + margin
    }

    /// Stores the dragged pane widths so they survive a restart. Failures are ignored.
    pub fn save_pane_widths(&self) {
        let Some(file) = pane_widths_file() else {
            return;
        };
        let mut text = String::new();
        if let Some(w) = self.explorer_width_override {
            text.push_str(&format!("explorer={w}\n"));
        }
        if let Some(w) = self.inspector_width_override {
            text.push_str(&format!("inspector={w}\n"));
        }
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, text);
    }
}
