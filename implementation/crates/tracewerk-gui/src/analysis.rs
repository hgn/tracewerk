//! Workspace loading, manifest checking, and background analysis on `ViewModel`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tracewerk_core::RevisionWorkspace;
use tracewerk_core::check::check_workspace_with_workers;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::report::CheckReport;
use tracewerk_core::report::build_check_report;

use crate::model::progress::ProgressOperation;
use crate::model::{SetupSource, TimedCommand, ViewModel};

type AnalysisOutcome = Result<
    (
        CheckReport,
        BTreeMap<String, String>,
        Option<RevisionWorkspace>,
    ),
    Vec<String>,
>;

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
    sources: Vec<SetupSource>,
    analysis_duration: Duration,
}

impl WorkspaceAnalysisResult {
    /// Returns the elapsed core workspace analysis duration for this result (`REQ-0122`).
    pub fn analysis_duration(&self) -> Duration {
        self.analysis_duration
    }
}

impl WorkspaceAnalysisRequest {
    /// Returns the progress operation ID associated with this request.
    pub fn progress_id(&self) -> u64 {
        self.progress_id
    }

    /// Runs manifest loading and workspace checking off the UI thread.
    pub fn run(self) -> WorkspaceAnalysisResult {
        let start = Instant::now();
        let (outcome, sources) = analyze_path(&self.path);
        WorkspaceAnalysisResult {
            progress_id: self.progress_id,
            path: self.path,
            reset_selection: self.reset_selection,
            outcome,
            sources,
            analysis_duration: start.elapsed(),
        }
    }

    /// Runs a caller-supplied operation (such as a test delay) and wraps its outcome.
    pub fn run_with<F>(self, f: F) -> WorkspaceAnalysisResult
    where
        F: FnOnce(&Path) -> AnalysisOutcome,
    {
        let start = Instant::now();
        let outcome = f(&self.path);
        WorkspaceAnalysisResult {
            progress_id: self.progress_id,
            path: self.path,
            reset_selection: self.reset_selection,
            outcome,
            sources: Vec::new(),
            analysis_duration: start.elapsed(),
        }
    }
}

fn resolve_manifest_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

fn is_same_manifest(current: &Path, candidate: &Path) -> bool {
    if current == candidate {
        return true;
    }
    match (
        std::fs::canonicalize(current),
        std::fs::canonicalize(candidate),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn format_utc_hms(now: std::time::SystemTime) -> String {
    let secs = now
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day_secs = secs % 86_400;
    let h = day_secs / 3_600;
    let m = (day_secs % 3_600) / 60;
    let s = day_secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn analyze_path(path: &Path) -> (AnalysisOutcome, Vec<SetupSource>) {
    let manifest = match load_manifest(path) {
        Ok(manifest) => manifest,
        Err(diagnostic) => return (Err(vec![diagnostic.to_string()]), Vec::new()),
    };
    let sources = manifest
        .sources
        .iter()
        .map(|src| SetupSource {
            name: src.name.clone(),
            kind: src.kind.as_str().to_string(),
            root: src.root.clone(),
            include: src.include.clone(),
            exclude: src.exclude.clone(),
        })
        .collect();
    // The same root rule as the command-line tool: the folder of the manifest.
    let root = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let result = match build_check_report(&outcome) {
        Some(report) => Ok((
            report,
            manifest.groups.clone(),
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
    };
    (result, sources)
}

/// Parsed command-line action for `tracewerk-gui`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiAction {
    /// Print help text on stdout and exit 0.
    Help,
    /// Print version text on stdout and exit 0.
    Version,
    /// Open the window with an optional initial manifest path.
    Open(Option<PathBuf>),
}

impl ViewModel {
    /// The empty state: nothing is open and the file chooser is needed.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Parses CLI arguments (without the program name) into a launch action.
    /// `-h`/`--help` and `-V`/`--version` return without opening a window.
    pub fn cli_action_from_args(args: &[String]) -> GuiAction {
        let mut iter = args.iter();
        let mut manifest = None;
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "-h" | "--help" => return GuiAction::Help,
                "-V" | "--version" => return GuiAction::Version,
                "--manifest" => {
                    if let Some(path) = iter.next() {
                        manifest = Some(PathBuf::from(path));
                    }
                }
                other => {
                    if let Some(path) = other.strip_prefix("--manifest=") {
                        if !path.is_empty() {
                            manifest = Some(PathBuf::from(path));
                        }
                    } else if !other.starts_with('-') && manifest.is_none() {
                        manifest = Some(PathBuf::from(other));
                    }
                }
            }
        }
        GuiAction::Open(manifest)
    }

    /// Formats the `--help` output for `tracewerk-gui`.
    pub fn cli_help_text() -> &'static str {
        "Usage: tracewerk-gui [OPTIONS] [MANIFEST]\n\
         \n\
         Options:\n\
         \x20     --manifest <PATH>  Path to the manifest file\n\
         \x20 -h, --help             Print help\n\
         \x20 -V, --version          Print version\n"
    }

    /// Formats the `--version` output for `tracewerk-gui`.
    pub fn cli_version_text() -> String {
        format!("tracewerk-gui {}", env!("CARGO_PKG_VERSION"))
    }

    /// Extracts the manifest path from CLI arguments (`<path>`, `--manifest <path>`, or `--manifest=<path>`).
    pub fn manifest_path_from_args(args: &[String]) -> Option<PathBuf> {
        match Self::cli_action_from_args(args) {
            GuiAction::Open(path) => path,
            GuiAction::Help | GuiAction::Version => None,
        }
    }

    /// Opens a workspace from the command-line arguments (without the program name).
    /// No argument gives the empty state.
    pub fn open_from_args(args: &[String]) -> Self {
        match Self::manifest_path_from_args(args) {
            Some(path) => Self::open(&path),
            None => Self::empty(),
        }
    }

    /// Returns the elapsed core analysis duration of the most recent completed analysis.
    pub fn last_analysis_duration(&self) -> Option<Duration> {
        self.last_analysis_duration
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
        self.record_command_dispatch(TimedCommand::Open);
        self.reset_workspace_view_state();
        self.analyze(path);
    }

    /// Starts an off-thread Open operation with delayed progress tracking (`REQ-0087`).
    ///
    /// When an edited draft exists and a different manifest is chosen, requests confirmation
    /// via the same confirmation state as `close_workspace` and returns `None` (`REQ-0100`, `REQ-0113`).
    pub fn begin_open(&mut self, path: &Path) -> Option<WorkspaceAnalysisRequest> {
        let switching_manifest = self
            .manifest_path
            .as_deref()
            .is_some_and(|current| !is_same_manifest(current, path));
        if switching_manifest && self.has_dirty_draft() {
            self.set_pending_open_path(Some(path.to_path_buf()));
            self.set_close_confirmation_pending(true);
            return None;
        }
        let reset_selection = self
            .manifest_path
            .as_deref()
            .is_none_or(|current| !is_same_manifest(current, path));
        Some(self.start_open(path, reset_selection))
    }

    /// Confirms switching to the pending manifest and discards active drafts (`REQ-0100`, `REQ-0113`).
    pub fn confirm_open_workspace(&mut self) -> Option<WorkspaceAnalysisRequest> {
        self.set_close_confirmation_pending(false);
        let path = self.pending_open_path.take()?;
        let reset_selection = self
            .manifest_path
            .as_deref()
            .is_none_or(|current| !is_same_manifest(current, &path));
        Some(self.start_open(&path, reset_selection))
    }

    fn start_open(&mut self, path: &Path, reset_selection: bool) -> WorkspaceAnalysisRequest {
        self.record_async_command_dispatch(TimedCommand::Open);
        let progress_id = self.begin_operation(ProgressOperation::Open);
        WorkspaceAnalysisRequest {
            progress_id,
            path: path.to_path_buf(),
            reset_selection,
        }
    }

    /// Starts an off-thread Reload operation with delayed progress tracking (`REQ-0087`).
    pub fn begin_reload(&mut self) -> Option<WorkspaceAnalysisRequest> {
        let path = self.manifest_path.clone()?;
        self.record_async_command_dispatch(TimedCommand::Reload);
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
        self.record_async_command_dispatch(TimedCommand::Retry);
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
            self.last_analysis_duration = Some(result.analysis_duration);
            self.cache
                .with_state(|state| state.metrics.workspace_scans += 1);
            if result.reset_selection {
                self.reset_workspace_view_state();
            }
            self.apply_analysis_outcome(&result.path, result.outcome, result.sources);
        }
        if succeeded {
            self.finish_operation(result.progress_id);
        } else {
            self.fail_operation(result.progress_id);
        }
    }

    /// Analyzes the open workspace again from disk. Nothing of the old result stays.
    pub fn reload(&mut self) {
        let Some(path) = self.manifest_path.clone() else {
            return;
        };
        let dispatch_ms = self.command_dispatch_time();
        self.analyze(&path);
        self.commit_command_dispatch(TimedCommand::Reload, dispatch_ms);
    }

    fn reset_workspace_view_state(&mut self) {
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
        self.category_browse = crate::model::categories::CategoryBrowseState::default();
        self.anchor_search.clear();
        self.overview_shown = false;
        self.exploring_tree = false;
        self.task_message = None;
        self.active_category = None;
        self.category_page = 0;
        self.violations_open = false;
        self.violations_page = 0;
        self.arch_links_open = false;
        self.arch_links_page = 0;
        self.active_fix = None;
        self.fix_session_active = false;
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
        self.new_id_modal_open = false;
        self.suspended_revision_draft = None;
        self.discard_confirmation_pending = false;
        self.id_generation_error = None;
        self.pending_new_ids.clear();
        self.new_id_reload_notice = None;
        self.focused_category = None;
        self.focused_tree_row = None;
        self.hovered_tree_row = None;
        self.focused_graph_node = None;
        self.cache.invalidate_tree_order();
    }

    fn analyze(&mut self, path: &Path) {
        // A new or reloaded tree is measured again on the next resize.
        self.explorer_fit_width = None;
        self.cache
            .with_state(|state| state.metrics.workspace_scans += 1);
        let (outcome, sources) = analyze_path(path);
        self.apply_analysis_outcome(path, outcome, sources);
    }

    fn apply_analysis_outcome(
        &mut self,
        path: &Path,
        outcome: AnalysisOutcome,
        sources: Vec<SetupSource>,
    ) {
        self.manifest_path = Some(resolve_manifest_path(path));
        self.report = None;
        self.manifest_groups.clear();
        self.manifest_sources = sources;
        self.revision_workspace = None;
        self.revision_impact = None;
        self.dismiss_copy_error();
        self.diagnostics.clear();
        match outcome {
            Ok((report, groups, revision_workspace)) => {
                self.last_synced_hms = Some(format_utc_hms(std::time::SystemTime::now()));
                self.report = Some(report);
                self.manifest_groups = groups;
                self.revision_workspace = revision_workspace;
                self.refresh_revision_states();
            }
            Err(diagnostics) => {
                self.last_synced_hms = None;
                self.diagnostics = diagnostics;
            }
        }
        if self.report.is_none() {
            self.active_category = None;
        }
        self.reconcile_fix_after_reload();
        self.refresh_repair_queue(true);
        self.cache.reset_for_report(self.report.as_ref());
        if let Some(id) = self.selected.clone()
            && !self.cache.has_requirement(&id)
            && !self.drafts.iter().any(|d| d.id == id)
        {
            self.selected = None;
        }
        let history_ids = self
            .cache
            .retain_known_ids(self.history.iter().map(|(id, _)| id.as_str()));
        let mut next_history = Vec::new();
        let mut next_cat_history = Vec::new();
        for (idx, entry) in self.history.drain(..).enumerate() {
            let cat_entry = self.category_history.get(idx).cloned();
            if history_ids.contains(&entry.0) {
                next_history.push(entry);
                if let Some(cat) = cat_entry {
                    next_cat_history.push(cat);
                }
            }
        }
        self.history = next_history;
        self.category_history = next_cat_history;
        self.reconcile_new_id_reload_notice();
    }

    /// Current New ID reload tracking notice, if any (`REQ-0153`).
    pub fn new_id_reload_notice(&self) -> Option<&crate::model::NewIdReloadNotice> {
        self.new_id_reload_notice.as_ref()
    }

    /// Dismisses the New ID reload notice (`REQ-0153`).
    pub fn dismiss_new_id_reload_notice(&mut self) {
        self.new_id_reload_notice = None;
        self.pending_new_ids.clear();
    }

    /// Jumps to the newly indexed requirement and clears the confirmation notice (`REQ-0153`).
    pub fn jump_to_new_id_item(&mut self) -> bool {
        let Some(crate::model::NewIdReloadNotice::Found { id, .. }) =
            self.new_id_reload_notice.clone()
        else {
            return false;
        };
        self.close_new_id_modal();
        self.overview_shown = false;
        self.active_category = None;
        self.active_work_mode = Some(crate::model::WorkMode::Specify);
        self.select(&id);
        self.new_id_reload_notice = None;
        self.selected_id() == Some(id.as_str())
    }

    fn remove_confirmed_new_id_draft(&mut self, confirmed_id: &str) {
        let Some(pos) = self
            .drafts
            .iter()
            .position(|d| !d.is_revision() && d.id == confirmed_id)
        else {
            return;
        };
        let was_active = self.active_draft == Some(pos);
        self.drafts.remove(pos);
        if was_active {
            self.active_draft = None;
            self.new_id_modal_open = false;
            self.pending_copy_closes_modal = false;
        } else if let Some(active) = self.active_draft
            && active > pos
        {
            self.active_draft = Some(active - 1);
        }
        self.sync_legacy_draft_flags();
        self.cache.invalidate_tree_order();
    }

    fn reconcile_new_id_reload_notice(&mut self) {
        if self.pending_new_ids.is_empty() {
            return;
        }
        if let Some(report) = &self.report {
            for idx in (0..self.pending_new_ids.len()).rev() {
                let id = &self.pending_new_ids[idx];
                if let Some(req) = report.requirements.iter().find(|r| r.id == *id) {
                    let found_id = req.id.clone();
                    self.new_id_reload_notice = Some(crate::model::NewIdReloadNotice::Found {
                        id: found_id.clone(),
                        file: req.file.clone(),
                        line: req.line,
                    });
                    self.pending_new_ids.remove(idx);
                    self.remove_confirmed_new_id_draft(&found_id);
                    return;
                }
            }
        }
        if let Some(last_id) = self.pending_new_ids.last() {
            self.new_id_reload_notice = Some(crate::model::NewIdReloadNotice::Pending {
                id: last_id.clone(),
            });
        }
    }
}
