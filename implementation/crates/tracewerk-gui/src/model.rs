//! The view model: everything the window shows, as plain data.
//!
//! Open and Reload both run `analyze`, which replaces the whole state.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tracewerk_core::RevisionWorkspace;
use tracewerk_core::report::CheckReport;
use tracewerk_core::report::ReportRequirement;
use tracewerk_core::report::ReportSummary;
use tracewerk_core::report::ReportViolation;
use tracewerk_core::report::ReportWarning;

use crate::layout::{DisplayConfig, LayoutMetrics, LayoutMode, SUPPORTED_DISPLAYS, compute_layout};
pub use crate::tokens::ArtifactKind;
use crate::tokens::Theme;

#[path = "analysis.rs"]
mod analysis;
pub use analysis::{WorkspaceAnalysisRequest, WorkspaceAnalysisResult};

#[path = "cache.rs"]
mod cache;
pub use cache::CacheMetrics;

#[path = "categories.rs"]
mod categories;
pub use categories::BrowseMode;

#[path = "dashboard.rs"]
mod dashboard;
pub use dashboard::{
    ArchLinksDrilldown, CategoryDrilldown, CategoryEntry, CategoryItem, Dashboard, DashboardCard,
    DashboardCardKind, DashboardDrilldown, HealthCategory, WorkspaceState,
};

#[path = "dashboard-tasks.rs"]
mod dashboard_tasks;
pub use dashboard_tasks::{
    ActiveView, DashboardTask, TaskContext, TaskEntry, TaskStartOutcome, TaskStartRequest,
    TaskStartResult,
};

#[path = "details.rs"]
mod details;
pub use details::{
    AttentionItem, GraphNode, GraphNodeKind, Inspector, InspectorLocation, InspectorTest,
    NeighborGraph, Overview,
};

#[path = "draft.rs"]
mod draft;
pub use draft::{
    COPY_LINK_ROLES, Clipboard, CoreIdGenerator, DRAFT_LABEL, DiscardDraftOutcome, Draft,
    DraftFormView, DraftFormat, DraftState, IdGenerator,
};

#[path = "menu.rs"]
mod menu;
pub use menu::{
    AppCommand, CloseWorkspaceOutcome, MenuEntry, MenuId, MenuItemId, MenuSection, Shortcut,
};

#[path = "accessibility.rs"]
mod accessibility;
pub use accessibility::{
    AccessibleControl, ControlRegion, ControlState, HeaderControl, RareControlPath,
    RequirementBadgeState, ViewKind,
};

#[path = "navigation.rs"]
mod navigation;
pub use navigation::{ArrowDirection, GraphLayout, GraphNodeBox, GraphRect};

#[path = "paging.rs"]
mod paging;
pub use paging::{DRILLDOWN_PAGE_SIZE, FixReference, PageInfo, ViolationPage};

#[path = "progress.rs"]
mod progress;
pub use progress::{
    Clock, CommandFeedbackSample, FEEDBACK_LIMIT_MS, FeedbackSample, MonotonicClock, MotionState,
    PROGRESS_THRESHOLD, ProgressIndicator, ProgressOperation, TimedCommand,
};

#[path = "revision.rs"]
mod revision;
pub use revision::{
    RevisionImpact, RevisionImpactRequest, RevisionImpactResult, RevisionSourceIssue,
    RevisionState, RevisionVersionView,
};

#[path = "sankey.rs"]
mod sankey;
pub use sankey::{BindingClass, SankeyColumn, SankeyEdge, SankeyFlow, SankeyNode};

#[path = "session.rs"]
mod session;

#[path = "settings.rs"]
mod settings;
pub use settings::{DashboardFocus, SettingsViewState};

#[path = "tree.rs"]
mod tree;
pub use tree::TreeRow;

#[path = "work-modes.rs"]
mod work_modes;
pub use work_modes::{GlobalJumpMatch, MainView, OverviewHealthCard, WorkMode};

/// Which UI region or draft input currently holds keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusTarget {
    Open,
    Reload,
    Retry,
    Dashboard,
    Search,
    #[default]
    Tree,
    Graph,
    Inspector,
    DraftTitle,
    DraftDescription,
}

#[derive(Debug, Clone)]
pub struct ViewModel {
    manifest_path: Option<PathBuf>,
    manifest_groups: BTreeMap<String, String>,
    report: Option<CheckReport>,
    revision_workspace: Option<RevisionWorkspace>,
    revision_impact: Option<(u64, String, RevisionImpact)>,
    impact_request_id: u64,
    /// One entry per input error line, in the order the command-line tool prints them.
    diagnostics: Vec<String>,
    search: String,
    selected: Option<String>,
    selected_link: Option<GraphNode>,
    /// Earlier selections, oldest first: selected id and the search text then.
    history: Vec<(String, String)>,
    category_browse: categories::CategoryBrowseState,
    category_history: Vec<categories::CategoryBrowseState>,
    /// The last search text under which the selection was visible in the tree.
    anchor_search: String,
    /// True when the user asked for the coverage overview while a selection exists.
    overview_shown: bool,
    active_category: Option<HealthCategory>,
    category_page: usize,
    violations_open: bool,
    violations_page: usize,
    arch_links_open: bool,
    arch_links_page: usize,
    active_fix: Option<paging::FixCursor>,
    fix_session_active: bool,
    collapsed: HashSet<String>,
    tree_scroll_offset: usize,
    tree_viewport_rows: usize,
    theme: Theme,
    os_reduced_motion: bool,
    session_reduced_motion: bool,
    settings_open: bool,
    dashboard_focus: DashboardFocus,
    settings_focused_dashboard_focus: DashboardFocus,
    shortcuts_dialog_open: bool,
    about_dialog_open: bool,
    close_confirmation_pending: bool,
    discard_confirmation_pending: bool,
    quit_requested: bool,
    focus: FocusTarget,
    search_selected: bool,
    draft_active: bool,
    draft_dirty: bool,
    draft_can_undo: bool,
    draft_can_redo: bool,
    drafts: Vec<Draft>,
    active_draft: Option<usize>,
    id_generation_error: Option<String>,
    copy_error: Option<String>,
    pending_copy_payload: Option<String>,
    clock: Arc<dyn Clock + Send + Sync>,
    progress: progress::ProgressTracker,
    last_analysis_duration: Option<std::time::Duration>,
    task_message: Option<String>,
    exploring_tree: bool,
    active_task: Option<DashboardTask>,
    last_task_context: Option<TaskContext>,
    layout: LayoutMetrics,
    focused_category: Option<HealthCategory>,
    focused_tree_row: Option<String>,
    hovered_tree_row: Option<String>,
    focused_graph_node: Option<String>,
    layout_mode: LayoutMode,
    cache: cache::AnalysisCache,
    active_work_mode: Option<WorkMode>,
    global_jump_open: bool,
    global_jump_query: String,
    nav_history: Vec<work_modes::NavigationSnapshot>,
    nav_order: Vec<work_modes::NavOrigin>,
}

impl Default for ViewModel {
    fn default() -> Self {
        Self {
            manifest_path: None,
            manifest_groups: BTreeMap::new(),
            report: None,
            revision_workspace: None,
            revision_impact: None,
            impact_request_id: 0,
            diagnostics: Vec::new(),
            search: String::new(),
            selected: None,
            selected_link: None,
            history: Vec::new(),
            category_browse: categories::CategoryBrowseState::default(),
            category_history: Vec::new(),
            anchor_search: String::new(),
            overview_shown: false,
            active_category: None,
            category_page: 0,
            violations_open: false,
            violations_page: 0,
            arch_links_open: false,
            arch_links_page: 0,
            active_fix: None,
            fix_session_active: false,
            collapsed: HashSet::new(),
            tree_scroll_offset: 0,
            tree_viewport_rows: 12,
            theme: Theme::Light,
            os_reduced_motion: false,
            session_reduced_motion: false,
            settings_open: false,
            dashboard_focus: DashboardFocus::default(),
            settings_focused_dashboard_focus: DashboardFocus::default(),
            shortcuts_dialog_open: false,
            about_dialog_open: false,
            close_confirmation_pending: false,
            discard_confirmation_pending: false,
            quit_requested: false,
            focus: FocusTarget::Tree,
            search_selected: false,
            draft_active: false,
            draft_dirty: false,
            draft_can_undo: false,
            draft_can_redo: false,
            drafts: Vec::new(),
            active_draft: None,
            id_generation_error: None,
            copy_error: None,
            pending_copy_payload: None,
            clock: Arc::new(MonotonicClock::new()),
            progress: progress::ProgressTracker::default(),
            last_analysis_duration: None,
            task_message: None,
            exploring_tree: false,
            active_task: None,
            last_task_context: None,
            layout: {
                let (w, h) = SUPPORTED_DISPLAYS[1].logical_size();
                compute_layout(w, h)
            },
            focused_category: None,
            focused_tree_row: None,
            hovered_tree_row: None,
            focused_graph_node: None,
            layout_mode: LayoutMode::Wide,
            cache: cache::AnalysisCache::default(),
            active_work_mode: None,
            global_jump_open: false,
            global_jump_query: String::new(),
            nav_history: Vec::new(),
            nav_order: Vec::new(),
        }
    }
}

impl ViewModel {
    /// Recomputes window layout metrics for a new logical size without resetting UI state (`REQ-0092`).
    pub fn resize(&mut self, logical_width: f32, logical_height: f32) -> LayoutMetrics {
        self.layout = compute_layout(logical_width, logical_height);
        self.layout_mode = self.layout.mode;
        self.layout
    }

    /// Recomputes window layout metrics for one of the supported display configurations (`REQ-0092`).
    pub fn resize_display(&mut self, display: DisplayConfig) -> LayoutMetrics {
        let (w, h) = display.logical_size();
        self.resize(w, h)
    }

    /// Current adaptive layout metrics.
    pub fn layout(&self) -> LayoutMetrics {
        self.layout
    }

    /// Selects one requirement. An unknown id clears the selection.
    /// A known id that differs from the selection saves the old selection and
    /// its search text in the selection history.
    pub fn select(&mut self, id: &str) {
        let dispatch_ms = self.command_dispatch_time();
        let before_selected = self.selected.clone();
        let before_overview = self.overview_shown;
        let before_link = self.selected_link.is_some();
        let before_draft = self.active_draft;
        self.with_command_scope(|this| {
            this.overview_shown = false;
            this.selected_link = None;
            let known = this.cache.has_requirement(id);
            if !known && this.select_draft(id) {
                return;
            }
            if known
                && let Some(current) = this.selected.clone()
                && current != id
            {
                // Keep a search under which the outgoing requirement was visible.
                let saved = if this.selected_visible() {
                    this.search.clone()
                } else {
                    this.anchor_search.clone()
                };
                this.history.push((current, saved));
                this.category_history.push(this.category_browse.clone());
                this.nav_order.push(work_modes::NavOrigin::Selection);
            }
            this.selected = known.then(|| id.to_string());
            this.focused_graph_node = this.selected.clone();
            if !this.select_draft(id) {
                this.deactivate_revision();
            }
            this.anchor_search = if this.selected_visible() {
                this.search.clone()
            } else {
                String::new()
            };
            this.reveal_selected();
        });
        if self.selected != before_selected
            || self.overview_shown != before_overview
            || self.selected_link.is_some() != before_link
            || self.active_draft != before_draft
        {
            self.commit_command_dispatch(TimedCommand::Select, dispatch_ms);
        }
    }

    /// Selects a parent or child of the selection. A search that hides it is cleared.
    pub fn follow(&mut self, id: &str) {
        let Some(req) = self.selected_requirement() else {
            return;
        };
        if !req.parent_ids.iter().chain(&req.child_ids).any(|n| n == id) {
            return;
        }
        let hidden = !self.is_id_visible(id);
        self.select(id);
        if hidden {
            self.set_search("");
        }
    }

    /// Activates a node in the neighbor graph: follows parent/child requirements
    /// or selects a linked architecture, implementation, or verification node.
    pub fn activate_graph_node(&mut self, id: &str) {
        if self.selected_id() == Some(id) {
            self.selected_link = None;
            self.focused_graph_node = Some(id.to_string());
            return;
        }
        let Some(graph) = self.graph() else {
            return;
        };
        let Some(node) = graph.nodes.into_iter().find(|n| n.id == id) else {
            return;
        };
        match node.kind {
            GraphNodeKind::Requirement => self.follow(id),
            GraphNodeKind::Arch | GraphNodeKind::Impl | GraphNodeKind::Ver => {
                self.selected_link = Some(node);
                self.focused_graph_node = Some(id.to_string());
            }
        }
    }

    /// Shows the coverage overview with all violations. The selection and Back history stay.
    pub fn show_overview(&mut self) {
        self.overview_shown = true;
    }

    /// True when the overview replaces the graph.
    pub fn overview_shown(&self) -> bool {
        self.overview_shown
    }

    pub fn can_back(&self) -> bool {
        !self.history.is_empty() || !self.nav_history.is_empty()
    }

    /// Returns to the previous selection and its search text, or previous mode/overview state.
    pub fn back(&mut self) {
        let dispatch_ms = self.command_dispatch_time();
        let popped = self.with_command_scope(|this| {
            let origin = this.nav_order.pop();
            if (matches!(origin, Some(work_modes::NavOrigin::ModeTransition))
                || (this.history.is_empty() && !this.nav_history.is_empty()))
                && let Some(snap) = this.nav_history.pop()
            {
                this.restore_navigation_snapshot(snap);
                return true;
            }
            let Some((id, search)) = this.history.pop() else {
                if let Some(snap) = this.nav_history.pop() {
                    this.restore_navigation_snapshot(snap);
                    return true;
                }
                return false;
            };
            if let Some(cat_state) = this.category_history.pop() {
                this.category_browse = cat_state;
            }
            this.overview_shown = false;
            this.selected_link = None;
            if !this.select_draft(&id) {
                this.selected = Some(id);
                this.focused_graph_node = this.selected.clone();
                this.deactivate_revision();
            }
            if this.search != search {
                this.search = search.clone();
                this.cache.invalidate_tree_order();
            }
            this.anchor_search = search;
            this.reveal_selected();
            true
        });
        if popped {
            self.commit_command_dispatch(TimedCommand::Back, dispatch_ms);
        }
    }

    pub fn active_category(&self) -> Option<HealthCategory> {
        self.active_category
    }

    pub(crate) fn set_active_category(&mut self, category: Option<HealthCategory>) {
        self.active_category = category;
    }

    pub(super) fn revision_workspace_clone(&self) -> Option<RevisionWorkspace> {
        self.revision_workspace.clone()
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn selected_graph_link(&self) -> Option<&GraphNode> {
        self.selected_link.as_ref()
    }

    pub fn selected_requirement(&self) -> Option<&ReportRequirement> {
        let id = self.selected.as_deref()?;
        let ix = self.cache.requirement_index(id)?;
        self.requirements().get(ix)
    }

    pub fn manifest_path(&self) -> Option<&Path> {
        self.manifest_path.as_deref()
    }

    /// The input error lines. Empty when the workspace was analyzed.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// All error lines as one text, or `None` when there are none.
    pub fn error(&self) -> Option<String> {
        (!self.diagnostics.is_empty()).then(|| self.diagnostics.join("\n"))
    }

    /// Analyzes the same workspace again, for example after the file was fixed.
    pub fn retry(&mut self) {
        if self.manifest_path.is_none() {
            return;
        }
        let dispatch_ms = self.command_dispatch_time();
        self.with_command_scope(|this| {
            this.reload();
        });
        self.commit_command_dispatch(TimedCommand::Retry, dispatch_ms);
    }

    pub fn report(&self) -> Option<&CheckReport> {
        self.report.as_ref()
    }

    pub fn summary(&self) -> Option<&ReportSummary> {
        self.report.as_ref().map(|r| &r.summary)
    }

    pub fn violations(&self) -> &[ReportViolation] {
        self.report.as_ref().map_or(&[], |r| &r.violations)
    }

    pub fn warnings(&self) -> &[ReportWarning] {
        self.report.as_ref().map_or(&[], |r| &r.warnings)
    }

    pub fn requirements(&self) -> &[ReportRequirement] {
        self.report.as_ref().map_or(&[], |r| &r.requirements)
    }

    pub fn covered(&self) -> usize {
        self.summary().map_or(0, |s| s.covered)
    }

    pub fn total(&self) -> usize {
        self.summary().map_or(0, |s| s.total)
    }

    pub fn metrics(&self) -> CacheMetrics {
        self.cache.metrics()
    }

    pub fn reset_metrics(&self) {
        self.cache.reset_metrics();
    }

    pub fn hovered_tree_row(&self) -> Option<&str> {
        self.hovered_tree_row.as_deref()
    }

    pub fn set_hovered_tree_row(&mut self, id: Option<String>) {
        self.hovered_tree_row = id;
    }
}

#[cfg(test)]
#[path = "model-tests.rs"]
mod tests;

#[cfg(test)]
#[path = "diagnostics-tests.rs"]
mod diagnostics_tests;

#[cfg(test)]
#[path = "dashboard-tests.rs"]
mod dashboard_tests;

#[cfg(test)]
#[path = "menu-tests.rs"]
mod menu_tests;

#[cfg(test)]
#[path = "settings-tests.rs"]
mod settings_tests;

#[cfg(test)]
#[path = "sankey-tests.rs"]
mod sankey_tests;

#[cfg(test)]
#[path = "widget-audit-tests.rs"]
mod widget_audit_tests;

#[cfg(test)]
#[path = "draft-tests.rs"]
mod draft_tests;

#[cfg(test)]
#[path = "draft-copy-tests.rs"]
mod draft_copy_tests;

#[cfg(test)]
#[path = "revision-tests.rs"]
mod revision_tests;

#[cfg(test)]
#[path = "revision-state-tests.rs"]
mod revision_state_tests;

#[cfg(test)]
#[path = "revision-protection-tests.rs"]
mod revision_protection_tests;

#[cfg(test)]
#[path = "task-progress-tests.rs"]
mod task_progress_tests;

#[cfg(test)]
#[path = "resume-resize-tests.rs"]
mod resume_resize_tests;

#[cfg(test)]
#[path = "navigation-tests.rs"]
mod navigation_tests;

#[cfg(test)]
#[path = "cache-tests.rs"]
mod cache_tests;

#[cfg(test)]
#[path = "paging-tests.rs"]
mod paging_tests;

#[cfg(test)]
#[path = "artifact-kind-tests.rs"]
mod artifact_kind_tests;

#[cfg(test)]
#[path = "acceptance-tests.rs"]
mod acceptance_tests;

#[cfg(test)]
#[path = "dashboard-focus-tests.rs"]
mod dashboard_focus_tests;
