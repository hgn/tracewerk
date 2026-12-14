//! The view model: everything the window shows, as plain data.
//!
//! Open and Reload both run `analyze`, which replaces the whole state.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tracewerk_core::RevisionWorkspace;
use tracewerk_core::check::check_workspace_with_workers;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::report::CheckReport;
use tracewerk_core::report::ReportRequirement;
use tracewerk_core::report::ReportSummary;
use tracewerk_core::report::ReportViolation;
use tracewerk_core::report::ReportWarning;
use tracewerk_core::report::build_check_report;

use crate::layout::{DisplayConfig, LayoutMetrics, SUPPORTED_DISPLAYS, compute_layout};
use crate::tokens::Theme;

#[path = "dashboard.rs"]
mod dashboard;
pub use dashboard::{
    CategoryDrilldown, CategoryEntry, CategoryItem, Dashboard, HealthCategory, WorkspaceState,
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

#[path = "progress.rs"]
mod progress;
pub use progress::{
    Clock, MonotonicClock, PROGRESS_THRESHOLD, ProgressIndicator, ProgressOperation,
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
pub use settings::SettingsViewState;

#[path = "tree.rs"]
mod tree;
pub use tree::TreeRow;

/// Which UI region or draft input currently holds keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusTarget {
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
    report: Option<CheckReport>,
    revision_workspace: Option<RevisionWorkspace>,
    revision_impact: Option<(u64, String, RevisionImpact)>,
    impact_request_id: u64,
    /// One entry per input error line, in the order the command-line tool prints them.
    diagnostics: Vec<String>,
    search: String,
    selected: Option<String>,
    /// Earlier selections, oldest first: selected id and the search text then.
    history: Vec<(String, String)>,
    /// The last search text under which the selection was visible in the tree.
    anchor_search: String,
    /// True when the user asked for the coverage overview while a selection exists.
    overview_shown: bool,
    active_category: Option<HealthCategory>,
    collapsed: HashSet<String>,
    tree_scroll_offset: usize,
    tree_viewport_rows: usize,
    theme: Theme,
    os_reduced_motion: bool,
    session_reduced_motion: bool,
    settings_open: bool,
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
    task_message: Option<String>,
    exploring_tree: bool,
    active_task: Option<DashboardTask>,
    last_task_context: Option<TaskContext>,
    layout: LayoutMetrics,
}

impl Default for ViewModel {
    fn default() -> Self {
        Self {
            manifest_path: None,
            report: None,
            revision_workspace: None,
            revision_impact: None,
            impact_request_id: 0,
            diagnostics: Vec::new(),
            search: String::new(),
            selected: None,
            history: Vec::new(),
            anchor_search: String::new(),
            overview_shown: false,
            active_category: None,
            collapsed: HashSet::new(),
            tree_scroll_offset: 0,
            tree_viewport_rows: 12,
            theme: Theme::Light,
            os_reduced_motion: false,
            session_reduced_motion: false,
            settings_open: false,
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
            task_message: None,
            exploring_tree: false,
            active_task: None,
            last_task_context: None,
            layout: {
                let (w, h) = SUPPORTED_DISPLAYS[1].logical_size();
                compute_layout(w, h)
            },
        }
    }
}

type AnalysisOutcome = Result<(CheckReport, Option<RevisionWorkspace>), Vec<String>>;

/// Background workspace analysis request for Open, Reload, and Retry (`REQ-0087`).
pub struct WorkspaceAnalysisRequest {
    progress_id: u64,
    path: PathBuf,
    reset_selection: bool,
}

/// Completed workspace analysis result ready to apply on the UI thread.
pub struct WorkspaceAnalysisResult {
    progress_id: u64,
    path: PathBuf,
    reset_selection: bool,
    outcome: AnalysisOutcome,
}

impl WorkspaceAnalysisRequest {
    /// Returns the progress operation ID associated with this request.
    pub fn progress_id(&self) -> u64 {
        self.progress_id
    }

    /// Runs manifest loading and workspace checking off the UI thread.
    pub fn run(self) -> WorkspaceAnalysisResult {
        let outcome = analyze_path(&self.path);
        WorkspaceAnalysisResult {
            progress_id: self.progress_id,
            path: self.path,
            reset_selection: self.reset_selection,
            outcome,
        }
    }

    /// Runs a caller-supplied operation (such as a test delay) and wraps its outcome.
    pub fn run_with<F>(self, f: F) -> WorkspaceAnalysisResult
    where
        F: FnOnce(&Path) -> AnalysisOutcome,
    {
        let outcome = f(&self.path);
        WorkspaceAnalysisResult {
            progress_id: self.progress_id,
            path: self.path,
            reset_selection: self.reset_selection,
            outcome,
        }
    }
}

fn analyze_path(path: &Path) -> AnalysisOutcome {
    let manifest = load_manifest(path).map_err(|diagnostic| vec![diagnostic.to_string()])?;
    // The same root rule as the command-line tool: the folder of the manifest.
    let root = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    match build_check_report(&outcome) {
        Some(report) => Ok((
            report,
            RevisionWorkspace::from_check_with_manifest(outcome, root, &manifest),
        )),
        None => {
            let mut diagnostics: Vec<String> =
                outcome.diagnostics.iter().map(|d| d.to_string()).collect();
            if diagnostics.is_empty() {
                diagnostics.push("the workspace has input errors".to_string());
            }
            Err(diagnostics)
        }
    }
}

impl ViewModel {
    /// The empty state: nothing is open and the file chooser is needed.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Opens a workspace from the command-line arguments (without the program name).
    /// No argument gives the empty state. The first argument is a manifest path.
    pub fn open_from_args(args: &[String]) -> Self {
        match args.first() {
            Some(path) => Self::open(Path::new(path)),
            None => Self::empty(),
        }
    }

    pub fn needs_chooser(&self) -> bool {
        self.manifest_path.is_none()
    }

    /// Analyzes the workspace of the manifest file at `path`.
    pub fn open(path: &Path) -> Self {
        let mut model = Self::default();
        model.analyze(path);
        model
    }

    /// Opens another manifest in this model. All earlier results are dropped.
    pub fn open_path(&mut self, path: &Path) {
        self.reset_workspace_view_state();
        self.analyze(path);
    }

    /// Starts an off-thread Open operation with delayed progress tracking (`REQ-0087`).
    pub fn begin_open(&mut self, path: &Path) -> WorkspaceAnalysisRequest {
        let progress_id = self.begin_operation(ProgressOperation::Open);
        WorkspaceAnalysisRequest {
            progress_id,
            path: path.to_path_buf(),
            reset_selection: true,
        }
    }

    /// Starts an off-thread Reload operation with delayed progress tracking (`REQ-0087`).
    pub fn begin_reload(&mut self) -> Option<WorkspaceAnalysisRequest> {
        let path = self.manifest_path.clone()?;
        let progress_id = self.begin_operation(ProgressOperation::Reload);
        Some(WorkspaceAnalysisRequest {
            progress_id,
            path,
            reset_selection: false,
        })
    }

    /// Starts an off-thread Retry operation with delayed progress tracking (`REQ-0087`).
    pub fn begin_retry(&mut self) -> Option<WorkspaceAnalysisRequest> {
        let path = self.manifest_path.clone()?;
        let progress_id = self.begin_operation(ProgressOperation::Retry);
        Some(WorkspaceAnalysisRequest {
            progress_id,
            path,
            reset_selection: false,
        })
    }

    /// Applies the result of a background workspace analysis and clears its progress indicator.
    pub fn finish_analysis(&mut self, result: WorkspaceAnalysisResult) {
        let succeeded = result.outcome.is_ok();
        if self.is_operation_active(result.progress_id) {
            if result.reset_selection {
                self.reset_workspace_view_state();
            }
            self.apply_analysis_outcome(&result.path, result.outcome);
        }
        if succeeded {
            self.finish_operation(result.progress_id);
        } else {
            self.fail_operation(result.progress_id);
        }
    }

    /// Analyzes the open workspace again from disk. Nothing of the old result stays.
    pub fn reload(&mut self) {
        if let Some(path) = self.manifest_path.clone() {
            self.analyze(&path);
        }
    }

    fn reset_workspace_view_state(&mut self) {
        self.search.clear();
        self.selected = None;
        self.history.clear();
        self.anchor_search.clear();
        self.overview_shown = false;
        self.exploring_tree = false;
        self.task_message = None;
        self.active_category = None;
        self.active_task = None;
        self.last_task_context = None;
        self.collapsed.clear();
        self.tree_scroll_offset = 0;
    }

    /// Recomputes window layout metrics for a new logical size without resetting UI state (`REQ-0092`).
    pub fn resize(&mut self, logical_width: f32, logical_height: f32) -> LayoutMetrics {
        self.layout = compute_layout(logical_width, logical_height);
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

    fn analyze(&mut self, path: &Path) {
        let outcome = analyze_path(path);
        self.apply_analysis_outcome(path, outcome);
    }

    fn apply_analysis_outcome(
        &mut self,
        path: &Path,
        outcome: Result<(CheckReport, Option<RevisionWorkspace>), Vec<String>>,
    ) {
        self.manifest_path = Some(path.to_path_buf());
        self.report = None;
        self.revision_workspace = None;
        self.revision_impact = None;
        self.dismiss_copy_error();
        self.diagnostics.clear();
        match outcome {
            Ok((report, revision_workspace)) => {
                self.report = Some(report);
                self.revision_workspace = revision_workspace;
                self.refresh_revision_states();
            }
            Err(diagnostics) => {
                self.diagnostics = diagnostics;
            }
        }
        if self.report.is_none() {
            self.active_category = None;
        }
        if let Some(id) = self.selected.clone()
            && !self.requirements().iter().any(|r| r.id == id)
            && !self.drafts.iter().any(|d| d.id == id)
        {
            self.selected = None;
        }
        let known: Vec<String> = self.requirements().iter().map(|r| r.id.clone()).collect();
        self.history.retain(|(id, _)| known.contains(id));
    }

    /// Selects one requirement. An unknown id clears the selection.
    /// A known id that differs from the selection saves the old selection and
    /// its search text in the selection history.
    pub fn select(&mut self, id: &str) {
        self.overview_shown = false;
        let known = self.requirements().iter().any(|r| r.id == id);
        if !known && self.select_draft(id) {
            return;
        }
        if known
            && let Some(current) = self.selected.clone()
            && current != id
        {
            // Keep a search under which the outgoing requirement was visible.
            let saved = if self.selected_visible() {
                self.search.clone()
            } else {
                self.anchor_search.clone()
            };
            self.history.push((current, saved));
        }
        self.selected = known.then(|| id.to_string());
        if !self.select_draft(id) {
            self.deactivate_revision();
        }
        self.anchor_search = if self.selected_visible() {
            self.search.clone()
        } else {
            String::new()
        };
        self.reveal_selected();
    }

    /// Selects a parent or child of the selection. A search that hides it is cleared.
    pub fn follow(&mut self, id: &str) {
        let Some(req) = self.selected_requirement() else {
            return;
        };
        if !req.parent_ids.iter().chain(&req.child_ids).any(|n| n == id) {
            return;
        }
        let hidden = !self.visible_rows().iter().any(|r| r.id == id);
        self.select(id);
        if hidden {
            self.set_search("");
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
        !self.history.is_empty()
    }

    /// Returns to the previous selection and its search text.
    pub fn back(&mut self) {
        if let Some((id, search)) = self.history.pop() {
            self.overview_shown = false;
            if !self.select_draft(&id) {
                self.selected = Some(id);
                self.deactivate_revision();
            }
            self.search = search.clone();
            self.anchor_search = search;
            self.reveal_selected();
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

    pub fn selected_requirement(&self) -> Option<&ReportRequirement> {
        let id = self.selected.as_deref()?;
        self.requirements().iter().find(|r| r.id == id)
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
        self.reload();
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
