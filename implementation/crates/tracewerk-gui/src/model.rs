//! The view model: everything the window shows, as plain data.
//!
//! Open and Reload both run `analyze`, which replaces the whole state.

use std::path::{Path, PathBuf};

use tracewerk_core::check::check_workspace_with_workers;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::report::{
    CheckReport, ReportRequirement, ReportSummary, ReportViolation, ReportWarning,
    build_check_report,
};

/// One row of the flat, fully expanded requirement tree.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRow {
    pub id: String,
    pub title: String,
    pub depth: usize,
    pub covered: bool,
    pub verification_state: String,
    pub status: String,
    pub has_children: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ViewModel {
    manifest_path: Option<PathBuf>,
    report: Option<CheckReport>,
    error: Option<String>,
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
        self.analyze(path);
    }

    /// Analyzes the open workspace again from disk. Nothing of the old result stays.
    pub fn reload(&mut self) {
        if let Some(path) = self.manifest_path.clone() {
            self.analyze(&path);
        }
    }

    fn analyze(&mut self, path: &Path) {
        self.manifest_path = Some(path.to_path_buf());
        self.report = None;
        self.error = None;
        let manifest = match load_manifest(path) {
            Ok(manifest) => manifest,
            Err(diagnostic) => {
                self.error = Some(diagnostic.to_string());
                return;
            }
        };
        // The same root rule as the command-line tool: the folder of the manifest.
        let root = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let outcome = check_workspace_with_workers(root, &manifest, Some(0));
        match build_check_report(&outcome) {
            Some(report) => self.report = Some(report),
            None => {
                let text: Vec<String> = outcome.diagnostics.iter().map(|d| d.to_string()).collect();
                self.error = Some(if text.is_empty() {
                    "the workspace has input errors".to_string()
                } else {
                    text.join("\n")
                });
            }
        }
    }

    pub fn manifest_path(&self) -> Option<&Path> {
        self.manifest_path.as_deref()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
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

    /// The requirement tree as flat rows. Roots have no parent. A child sits under
    /// each of its parents. A cycle stops at the repeated requirement.
    pub fn tree_rows(&self) -> Vec<TreeRow> {
        let requirements = self.requirements();
        let mut rows = Vec::new();
        for root in requirements.iter().filter(|r| r.parent_ids.is_empty()) {
            let mut path = vec![root.id.as_str()];
            push_rows(requirements, root, 0, &mut path, &mut rows);
        }
        rows
    }

    /// Ids of tree roots, in report order.
    pub fn root_ids(&self) -> Vec<&str> {
        self.requirements()
            .iter()
            .filter(|r| r.parent_ids.is_empty())
            .map(|r| r.id.as_str())
            .collect()
    }
}

fn push_rows<'a>(
    all: &'a [ReportRequirement],
    req: &'a ReportRequirement,
    depth: usize,
    path: &mut Vec<&'a str>,
    rows: &mut Vec<TreeRow>,
) {
    rows.push(TreeRow {
        id: req.id.clone(),
        title: req.title.clone(),
        depth,
        covered: req.covered,
        verification_state: req.verification_state.label().to_string(),
        status: req.status.clone(),
        has_children: !req.child_ids.is_empty(),
    });
    for child_id in &req.child_ids {
        if path.contains(&child_id.as_str()) {
            continue;
        }
        if let Some(child) = all.iter().find(|r| &r.id == child_id) {
            path.push(child.id.as_str());
            push_rows(all, child, depth + 1, path, rows);
            path.pop();
        }
    }
}
