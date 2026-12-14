//! Read-only accessors and workspace retry helpers on `ViewModel`.

use std::path::Path;

use tracewerk_core::RevisionWorkspace;
use tracewerk_core::report::CheckReport;
use tracewerk_core::report::ReportRequirement;
use tracewerk_core::report::ReportSummary;
use tracewerk_core::report::ReportViolation;
use tracewerk_core::report::ReportWarning;

use super::ViewModel;
use super::cache::CacheMetrics;
use super::dashboard::HealthCategory;
use super::details::GraphNode;
use super::progress::TimedCommand;

impl ViewModel {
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

    pub fn requirement_by_id(&self, id: &str) -> Option<&ReportRequirement> {
        let ix = self.cache.requirement_index(id)?;
        self.requirements().get(ix)
    }

    pub fn selected_requirement(&self) -> Option<&ReportRequirement> {
        let id = self.selected.as_deref()?;
        let ix = self.cache.requirement_index(id)?;
        self.requirements().get(ix)
    }

    pub fn manifest_path(&self) -> Option<&Path> {
        self.manifest_path.as_deref()
    }

    pub fn last_synced_hms(&self) -> Option<&str> {
        self.last_synced_hms.as_deref()
    }

    pub fn source_file_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for source in &self.manifest_sources {
            let label = Path::new(&source.root)
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|s| !s.is_empty() && *s != ".")
                .unwrap_or(&source.name)
                .to_string();
            if !names.contains(&label) {
                names.push(label);
            }
        }
        names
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
