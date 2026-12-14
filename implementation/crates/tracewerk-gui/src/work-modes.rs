//! Baseline 4 work modes, overview drilldowns, global jump (Ctrl+K), and navigation snapshots (`REQ-0128`, `REQ-0129`, `REQ-0141`).

use std::collections::BTreeSet;

use tracewerk_core::MatrixQuery;
use tracewerk_core::MatrixResult;
use tracewerk_core::OverviewQuery;
use tracewerk_core::OverviewResult;
use tracewerk_core::RepairGroupBy;
use tracewerk_core::RepairsQuery;
use tracewerk_core::RepairsResult;
use tracewerk_core::TraceDepth;
use tracewerk_core::TraceDirection;
use tracewerk_core::TraceQuery;
use tracewerk_core::TraceResult;
use tracewerk_core::ops_code;
use tracewerk_core::query_matrix;
use tracewerk_core::query_overview;
use tracewerk_core::query_repairs;
use tracewerk_core::query_trace;
use tracewerk_core::report::ReportRequirement;

use crate::model::categories::CategoryBrowseState;
use crate::model::{ActiveView, HealthCategory, ViewModel, WorkspaceState};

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
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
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

    /// Computes the workspace overview by delegating directly to `tracewerk_core::query_overview`.
    pub fn workspace_overview(&self) -> Option<OverviewResult> {
        let report = self.report.as_ref()?;
        let query = OverviewQuery {
            active_id: self.selected.clone(),
            priority_limit: None,
        };
        Some(query_overview(report, &self.manifest_groups, &query))
    }

    /// Follows one of the four overview health cards into its matching scope or requirement.
    pub fn open_overview_health_card(&mut self, card: OverviewHealthCard) -> bool {
        let Some(overview) = self.workspace_overview() else {
            return false;
        };
        self.push_navigation_snapshot();
        self.overview_shown = false;
        self.active_category = None;
        self.repair_category_filter = None;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;

        match card {
            OverviewHealthCard::Coverage => {
                self.active_work_mode = Some(WorkMode::Specify);
                if overview.coverage.uncovered > 0 {
                    self.set_category_health_filter(Some("unverified"));
                } else {
                    self.set_category_health_filter(None);
                }
                if let Some(first) = self
                    .requirements()
                    .iter()
                    .find(|r| !r.covered && r.status != "deprecated")
                    .or_else(|| self.requirements().first())
                    .map(|r| r.id.clone())
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
            OverviewHealthCard::FailedTests => {
                self.active_work_mode = Some(WorkMode::Repair);
                self.repair_category_filter = Some("failed".to_string());
                self.set_category_health_filter(Some("failed"));
                if let Some(first) = self
                    .requirements()
                    .iter()
                    .find(|r| r.verification_state.label() == "failed")
                    .map(|r| r.id.clone())
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
            OverviewHealthCard::SkippedTests => {
                self.active_work_mode = Some(WorkMode::Repair);
                self.repair_category_filter = Some("skipped".to_string());
                self.set_category_health_filter(Some("skipped"));
                if let Some(first) = self
                    .requirements()
                    .iter()
                    .find(|r| r.verification_state.label() == "skipped")
                    .map(|r| r.id.clone())
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
            OverviewHealthCard::StructuralFindings => {
                self.active_work_mode = Some(WorkMode::Repair);
                self.repair_category_filter = Some("structural_finding".to_string());
                self.violations_open = true;
                self.violations_page = 0;
                if let Some(first) = self
                    .report
                    .as_ref()
                    .and_then(|r| r.violations.iter().find_map(|v| v.target_id.clone()))
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
        }
        self.reveal_selected();
        true
    }

    /// Follows one of the four overview flow bands into its matching mode, filter, and sample ID.
    pub fn open_overview_flow_band(&mut self, band_key: &str) -> bool {
        let Some(overview) = self.workspace_overview() else {
            return false;
        };
        let Some(band) = overview.flow.bands.into_iter().find(|b| b.key == band_key) else {
            return false;
        };
        let mode = WorkMode::from_key(&band.target_mode).unwrap_or(WorkMode::Trace);
        self.push_navigation_snapshot();
        self.active_work_mode = Some(mode);
        self.repair_category_filter = None;
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;
        self.set_category_health_filter(band.health_filter.as_deref());
        if let Some(sample_id) = band.sample_id {
            self.selected = Some(sample_id);
            self.focused_graph_node = self.selected.clone();
        }
        self.reveal_selected();
        true
    }

    /// Follows a priority queue item into Repair (or Trace) with that requirement selected.
    pub fn open_overview_priority_item(&mut self, id: &str) -> bool {
        if !self.cache.has_requirement(id) {
            return false;
        }
        self.push_navigation_snapshot();
        self.active_work_mode = Some(WorkMode::Repair);
        self.repair_category_filter = None;
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;
        self.selected = Some(id.to_string());
        self.focused_graph_node = self.selected.clone();
        self.reveal_selected();
        true
    }

    /// Follows the active context card into Trace with the active requirement selected.
    pub fn open_overview_active_context(&mut self) -> bool {
        let Some(overview) = self.workspace_overview() else {
            return false;
        };
        let Some(ctx) = overview.active_context else {
            return false;
        };
        self.push_navigation_snapshot();
        self.active_work_mode = Some(WorkMode::Trace);
        self.repair_category_filter = None;
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;
        self.selected = Some(ctx.id);
        self.focused_graph_node = self.selected.clone();
        self.reveal_selected();
        true
    }

    pub fn open_global_jump(&mut self) -> bool {
        if self.workspace_state() != WorkspaceState::Ready {
            return false;
        }
        self.global_jump_open = true;
        true
    }

    pub fn close_global_jump(&mut self) {
        self.global_jump_open = false;
    }

    pub fn global_jump_open(&self) -> bool {
        self.global_jump_open
    }

    pub fn global_jump_query(&self) -> &str {
        &self.global_jump_query
    }

    pub fn set_global_jump_query(&mut self, query: &str) {
        self.global_jump_query = query.to_string();
    }

    /// Returns bounded deterministic matches across Tracewerk ID, OPS code, title, and category path.
    pub fn global_jump_results(&self) -> Vec<GlobalJumpMatch> {
        let query = self.global_jump_query.trim().to_ascii_lowercase();
        let reqs = self.requirements();
        let mut ranked: Vec<(u8, &ReportRequirement, Option<String>, Option<String>)> = Vec::new();
        let mut seen_ids = BTreeSet::new();

        for req in reqs {
            if !seen_ids.insert(req.id.as_str()) {
                continue;
            }
            let ops_code = ops_code(req);
            let group = req
                .attributes
                .get("group")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            if query.is_empty() {
                ranked.push((3, req, ops_code, group));
                continue;
            }

            let id_lower = req.id.to_ascii_lowercase();
            let ops_lower = ops_code.as_deref().map(str::to_ascii_lowercase);
            let title_lower = req.title.to_ascii_lowercase();
            let group_lower = group.as_deref().map(str::to_ascii_lowercase);

            let rank = if id_lower == query || ops_lower.as_deref() == Some(query.as_str()) {
                0
            } else if id_lower.starts_with(&query)
                || ops_lower
                    .as_deref()
                    .is_some_and(|ops| ops.starts_with(&query))
            {
                1
            } else if id_lower.contains(&query)
                || ops_lower.as_deref().is_some_and(|ops| ops.contains(&query))
                || title_lower.contains(&query)
                || group_lower.as_deref().is_some_and(|g| g.contains(&query))
            {
                2
            } else {
                continue;
            };
            ranked.push((rank, req, ops_code, group));
        }

        ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
        ranked
            .into_iter()
            .take(20)
            .map(|(_, req, ops_code, group)| GlobalJumpMatch {
                id: req.id.clone(),
                ops_code,
                title: req.title.clone(),
                group,
                verification_state: req.verification_state.label(),
            })
            .collect()
    }

    /// Jumps to a requirement selected from Ctrl+K, closing the palette and preserving Back state.
    pub fn activate_global_jump_match(&mut self, id: &str) -> bool {
        if !self.cache.has_requirement(id) {
            return false;
        }
        self.push_navigation_snapshot();
        self.global_jump_open = false;
        self.overview_shown = false;
        if self.active_work_mode.is_none() {
            self.active_work_mode = Some(WorkMode::Trace);
        }
        self.active_draft = None;
        self.draft_active = false;
        self.selected = Some(id.to_string());
        self.focused_graph_node = self.selected.clone();
        self.reveal_selected();
        true
    }

    pub fn repair_category_filter(&self) -> Option<&str> {
        self.repair_category_filter.as_deref()
    }

    pub fn set_repair_category_filter(&mut self, filter: Option<&str>) {
        self.repair_category_filter = filter.map(str::to_string);
    }

    /// Returns the layered trace result for the currently selected requirement (or first requirement).
    pub fn layered_trace(
        &self,
        depth: TraceDepth,
        direction: TraceDirection,
    ) -> Option<TraceResult> {
        let report = self.report.as_ref()?;
        let focus_id = self
            .selected
            .clone()
            .or_else(|| report.requirements.first().map(|r| r.id.clone()))?;
        query_trace(
            report,
            &TraceQuery {
                focus_id,
                depth,
                direction,
            },
        )
        .ok()
    }

    /// Returns the actionable repair queue from core, optionally filtered by category.
    pub fn repair_queue(
        &self,
        search: Option<&str>,
        group_by: RepairGroupBy,
    ) -> Option<RepairsResult> {
        let report = self.report.as_ref()?;
        Some(query_repairs(
            report,
            &RepairsQuery {
                search: search.map(str::to_string),
                category: self.repair_category_filter.clone(),
                group_by,
                page: None,
                page_size: Some(200),
            },
        ))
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

    /// Returns the coverage matrix from core for the Release view.
    pub fn coverage_matrix(&self, query: &MatrixQuery) -> Option<MatrixResult> {
        let report = self.report.as_ref()?;
        Some(query_matrix(report, query))
    }

    /// Returns `(manifest_path, configured_group_count, diagnostics)` for the Setup view.
    pub fn setup_summary(&self) -> (Option<String>, usize, Vec<String>) {
        (
            self.manifest_path.as_ref().map(|p| p.display().to_string()),
            self.manifest_groups.len(),
            self.diagnostics.clone(),
        )
    }
}
