//! Headless session-only Settings model (`REQ-0114`).
//!
//! Settings apply only to the running session and never write to the workspace.

use crate::model::{DashboardCardKind, FocusTarget, ViewModel};
use crate::tokens::Theme;

/// Session-only dashboard focus choice (`REQ-0124`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DashboardFocus {
    #[default]
    RequirementsEngineer,
    Architect,
    Tester,
    QualityLead,
}

impl DashboardFocus {
    pub const ALL: [DashboardFocus; 4] = [
        DashboardFocus::RequirementsEngineer,
        DashboardFocus::Architect,
        DashboardFocus::Tester,
        DashboardFocus::QualityLead,
    ];

    pub fn key(self) -> &'static str {
        match self {
            DashboardFocus::RequirementsEngineer => "requirements_engineer",
            DashboardFocus::Architect => "architect",
            DashboardFocus::Tester => "tester",
            DashboardFocus::QualityLead => "quality_lead",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DashboardFocus::RequirementsEngineer => "Requirements engineer",
            DashboardFocus::Architect => "Architect",
            DashboardFocus::Tester => "Tester",
            DashboardFocus::QualityLead => "Quality lead",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|focus| focus.key() == key)
    }

    pub fn card_kind(self) -> DashboardCardKind {
        match self {
            DashboardFocus::RequirementsEngineer => DashboardCardKind::Uncovered,
            DashboardFocus::Architect => DashboardCardKind::ArchitectureLinks,
            DashboardFocus::Tester => DashboardCardKind::Failed,
            DashboardFocus::QualityLead => DashboardCardKind::Violations,
        }
    }
}

/// Snapshot of the session-only Settings view state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsViewState {
    pub open: bool,
    pub theme: Theme,
    pub os_reduced_motion: bool,
    pub session_reduced_motion: bool,
    pub effective_reduced_motion: bool,
    pub dashboard_focus: DashboardFocus,
    pub focused_dashboard_focus: DashboardFocus,
}

impl ViewModel {
    pub fn open_settings(&mut self) {
        self.settings_focused_dashboard_focus = self.dashboard_focus;
        self.set_settings_open(true);
    }

    pub fn close_settings(&mut self) {
        self.set_settings_open(false);
    }

    pub fn settings(&self) -> SettingsViewState {
        SettingsViewState {
            open: self.settings_open(),
            theme: self.theme(),
            os_reduced_motion: self.os_reduced_motion(),
            session_reduced_motion: self.session_reduced_motion(),
            effective_reduced_motion: self.effective_reduced_motion(),
            dashboard_focus: self.dashboard_focus(),
            focused_dashboard_focus: self.settings_focused_dashboard_focus(),
        }
    }

    /// OS reduced motion acts as a floor: when active, motion remains reduced.
    pub fn effective_reduced_motion(&self) -> bool {
        self.os_reduced_motion() || self.session_reduced_motion()
    }

    /// Handles `Esc`: closes pending discard/close confirmations, Settings, or Help dialogs without discarding any draft or cancelling active progress.
    pub fn handle_escape(&mut self) {
        if self.global_jump_open() {
            self.close_global_jump();
            return;
        }
        if self.discard_confirmation_pending() {
            self.cancel_discard_draft();
            return;
        }
        if self.is_new_id_modal_open() {
            self.close_new_id_modal();
            return;
        }
        if self.close_confirmation_pending() {
            self.cancel_close_workspace();
            return;
        }
        if self.settings_open() {
            self.close_settings();
            return;
        }
        if self.shortcuts_dialog_open() || self.about_dialog_open() {
            self.close_help_dialogs();
            return;
        }
        if self.task_message().is_some() {
            self.dismiss_task_message();
            return;
        }
        if !self.search().is_empty() {
            self.set_search("");
            return;
        }
        if self.focus() != FocusTarget::Tree {
            self.set_focus(FocusTarget::Tree);
        }
    }
}
