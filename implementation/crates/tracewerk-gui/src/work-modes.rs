//! Baseline 4 work modes, main view routing, and navigation snapshots (`REQ-0128`, `REQ-0129`, `REQ-0141`).

use tracewerk_core::ops_code;

use crate::model::categories::CategoryBrowseState;
use crate::model::{ActiveView, CoverageMatrixState, HealthCategory, ViewModel, WorkspaceState};

/// The six Baseline 4 work modes in canonical rail/shortcut order (`Ctrl+1`..`Ctrl+6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkMode {
    Specify,
    Trace,
    Repair,
    Change,
    Release,
    Setup,
}

impl WorkMode {
    pub const ALL: [WorkMode; 6] = [
        WorkMode::Specify,
        WorkMode::Trace,
        WorkMode::Repair,
        WorkMode::Change,
        WorkMode::Release,
        WorkMode::Setup,
    ];

    pub fn key(self) -> &'static str {
        match self {
            WorkMode::Specify => "specify",
            WorkMode::Trace => "trace",
            WorkMode::Repair => "repair",
            WorkMode::Change => "change",
            WorkMode::Release => "release",
            WorkMode::Setup => "setup",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "specify" => Some(WorkMode::Specify),
            "trace" => Some(WorkMode::Trace),
            "repair" => Some(WorkMode::Repair),
            "change" => Some(WorkMode::Change),
            "release" => Some(WorkMode::Release),
            "setup" => Some(WorkMode::Setup),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorkMode::Specify => "Find & Specify",
            WorkMode::Trace => "Trace & Link",
            WorkMode::Repair => "Verify & Repair",
            WorkMode::Change => "Review a Change",
            WorkMode::Release => "Review & Release",
            WorkMode::Setup => "Set up & Recover",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            WorkMode::Specify => "Specify",
            WorkMode::Trace => "Trace",
            WorkMode::Repair => "Repair",
            WorkMode::Change => "Change",
            WorkMode::Release => "Release",
            WorkMode::Setup => "Setup",
        }
    }

    pub fn shortcut_label(self) -> &'static str {
        match self {
            WorkMode::Specify => "Ctrl+1",
            WorkMode::Trace => "Ctrl+2",
            WorkMode::Repair => "Ctrl+3",
            WorkMode::Change => "Ctrl+4",
            WorkMode::Release => "Ctrl+5",
            WorkMode::Setup => "Ctrl+6",
        }
    }
}

/// Named main view for each Baseline 4 work mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MainView {
    RequirementsByCategory,
    Refinements,
    LayeredTrace,
    RepairQueue,
    RevisionAndImpact,
    CoverageMatrix,
    SourceConfigurationAndDiagnostics,
}

impl MainView {
    pub fn name(self) -> &'static str {
        match self {
            MainView::RequirementsByCategory => "Requirements by category",
            MainView::Refinements => "Refinements",
            MainView::LayeredTrace => "Layered trace",
            MainView::RepairQueue => "Repair queue",
            MainView::RevisionAndImpact => "Revision and impact",
            MainView::CoverageMatrix => "Coverage matrix",
            MainView::SourceConfigurationAndDiagnostics => "Source configuration and diagnostics",
        }
    }
}

/// The four Baseline 4 overview health cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverviewHealthCard {
    Coverage,
    FailedTests,
    SkippedTests,
    StructuralFindings,
}

/// One configured source entry shown in the Setup & Recover view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupSource {
    pub name: String,
    pub kind: String,
    pub root: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

/// One search result in the Ctrl+K global jump palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalJumpMatch {
    pub id: String,
    pub ops_code: Option<String>,
    pub title: String,
    pub group: Option<String>,
    pub verification_state: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavOrigin {
    Selection,
    ModeTransition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NavigationSnapshot {
    pub selected: Option<String>,
    pub search: String,
    pub anchor_search: String,
    pub category_browse: CategoryBrowseState,
    pub active_work_mode: Option<WorkMode>,
    pub repair_category_filter: Option<String>,
    pub dashboard_shown: bool,
    pub overview_shown: bool,
    pub active_category: Option<HealthCategory>,
    pub category_page: usize,
    pub violations_open: bool,
    pub violations_page: usize,
    pub arch_links_open: bool,
    pub arch_links_page: usize,
    pub coverage_matrix: CoverageMatrixState,
}

impl ViewModel {
    pub(crate) fn capture_navigation_snapshot(&self) -> NavigationSnapshot {
        NavigationSnapshot {
            selected: self.selected.clone(),
            search: self.search.clone(),
            anchor_search: self.anchor_search.clone(),
            category_browse: self.category_browse.clone(),
            active_work_mode: self.active_work_mode,
            repair_category_filter: self.repair_category_filter.clone(),
            dashboard_shown: self.overview_shown,
            overview_shown: self.overview_shown,
            active_category: self.active_category,
            category_page: self.category_page,
            violations_open: self.violations_open,
            violations_page: self.violations_page,
            arch_links_open: self.arch_links_open,
            arch_links_page: self.arch_links_page,
            coverage_matrix: self.coverage_matrix.clone(),
        }
    }

    pub(crate) fn push_navigation_snapshot(&mut self) {
        let snap = self.capture_navigation_snapshot();
        self.nav_history.push(snap);
        self.nav_order.push(NavOrigin::ModeTransition);
    }

    pub(crate) fn restore_navigation_snapshot(&mut self, snap: NavigationSnapshot) {
        self.selected = snap.selected;
        self.focused_graph_node = self.selected.clone();
        self.selected_link = None;
        if self.search != snap.search {
            self.search = snap.search;
            self.cache.invalidate_tree_order();
        }
        self.anchor_search = snap.anchor_search;
        self.category_browse = snap.category_browse;
        self.active_work_mode = snap.active_work_mode;
        self.repair_category_filter = snap.repair_category_filter;
        self.overview_shown = snap.dashboard_shown;
        self.active_category = snap.active_category;
        self.category_page = snap.category_page;
        self.violations_open = snap.violations_open;
        self.violations_page = snap.violations_page;
        self.arch_links_open = snap.arch_links_open;
        self.arch_links_page = snap.arch_links_page;
        self.coverage_matrix = snap.coverage_matrix;
        self.deactivate_revision();
        self.reveal_selected();
    }

    /// Opens the main view for one of the six Baseline 4 work modes in a single action.
    pub fn open_work_mode(&mut self, mode: WorkMode) -> bool {
        if self.workspace_state() != WorkspaceState::Ready && mode != WorkMode::Setup {
            return false;
        }
        if self.active_work_mode == Some(mode)
            && !self.overview_shown
            && self.active_draft.is_none()
        {
            return true;
        }
        self.push_navigation_snapshot();
        self.active_work_mode = Some(mode);
        self.repair_category_filter = None;
        if mode == WorkMode::Repair {
            self.refresh_repair_queue(false);
        }
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.suspended_revision_draft = None;
        self.draft_active = false;
        if mode == WorkMode::Change
            && self.selected_id().is_none()
            && let Some(first_id) = self.requirements().first().map(|r| r.id.clone())
        {
            self.selected = Some(first_id);
            self.focused_graph_node = self.selected.clone();
        }
        true
    }

    pub fn active_work_mode(&self) -> Option<WorkMode> {
        self.active_work_mode
    }

    pub fn main_view(&self) -> Option<MainView> {
        let mode = self.active_work_mode?;
        Some(match mode {
            WorkMode::Specify => {
                if self.has_categories() {
                    MainView::RequirementsByCategory
                } else {
                    MainView::Refinements
                }
            }
            WorkMode::Trace => MainView::LayeredTrace,
            WorkMode::Repair => MainView::RepairQueue,
            WorkMode::Change => MainView::RevisionAndImpact,
            WorkMode::Release => MainView::CoverageMatrix,
            WorkMode::Setup => MainView::SourceConfigurationAndDiagnostics,
        })
    }

    /// Returns the human-readable name of the currently active view or mode main view.
    pub fn main_view_name(&self) -> &'static str {
        if let Some(view) = self.main_view()
            && !self.overview_shown
            && self.active_draft.is_none()
        {
            return view.name();
        }
        match self.active_view() {
            ActiveView::NoWorkspace => "No workspace",
            ActiveView::Dashboard => "Dashboard",
            ActiveView::Tree => {
                if self.has_categories() {
                    MainView::RequirementsByCategory.name()
                } else {
                    MainView::Refinements.name()
                }
            }
            ActiveView::FailedList => "Failed requirements",
            ActiveView::NewId => "New ID",
            ActiveView::Revision => MainView::RevisionAndImpact.name(),
            ActiveView::Trace => MainView::LayeredTrace.name(),
            ActiveView::Repair => MainView::RepairQueue.name(),
            ActiveView::Release => MainView::CoverageMatrix.name(),
            ActiveView::Setup => MainView::SourceConfigurationAndDiagnostics.name(),
        }
    }

    /// Clicking the Tracewerk app logo returns to Dashboard.
    pub fn click_app_logo(&mut self) {
        if self.active_view() != ActiveView::Dashboard {
            self.push_navigation_snapshot();
        }
        self.show_dashboard();
    }

    /// Returns a concise status-bar label for the active mode and scope (`REQ-0128`, `REQ-0129`).
    pub fn status_scope_label(&self) -> String {
        let base = match self.active_view() {
            ActiveView::NoWorkspace => return "No workspace".to_string(),
            ActiveView::Dashboard => "Dashboard",
            ActiveView::FailedList => "Dashboard · failed",
            ActiveView::NewId => "New ID",
            ActiveView::Tree => WorkMode::Specify.label(),
            ActiveView::Trace => WorkMode::Trace.label(),
            ActiveView::Repair => WorkMode::Repair.label(),
            ActiveView::Revision => WorkMode::Change.label(),
            ActiveView::Release => WorkMode::Release.label(),
            ActiveView::Setup => WorkMode::Setup.label(),
        };
        let mut parts = vec![base.to_string()];
        if let Some(cat) = self
            .repair_category_filter
            .as_deref()
            .or_else(|| self.category_health_filter())
        {
            parts.push(cat.to_string());
        }
        if let Some(id) = self.selected_id() {
            let ops = self
                .requirements()
                .iter()
                .find(|r| r.id == id)
                .and_then(ops_code);
            match ops {
                Some(code) => parts.push(format!("{code} ({id})")),
                None => parts.push(id.to_string()),
            }
        }
        parts.join(" · ")
    }
}
