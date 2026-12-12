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
    search: String,
    selected: Option<String>,
}

/// One source location in the inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectorLocation {
    /// `definition`, `architecture`, `implementation` or `verification`.
    pub kind: &'static str,
    pub file: String,
    pub line: u32,
}

/// One linked test case in the inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectorTest {
    pub classname: String,
    pub name: String,
    pub outcome: String,
}

/// The details of the selected requirement, as the check report gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspector {
    pub id: String,
    pub title: String,
    pub status: String,
    pub covered: bool,
    pub verification_state: String,
    pub locations: Vec<InspectorLocation>,
    pub tests: Vec<InspectorTest>,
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
        self.search.clear();
        self.selected = None;
        self.analyze(path);
    }

    /// Analyzes the open workspace again from disk. Nothing of the old result stays.
    pub fn reload(&mut self) {
        if let Some(path) = self.manifest_path.clone() {
            self.analyze(&path);
        }
    }

    fn analyze(&mut self, path: &Path) {
        self.analyze_inner(path);
        if let Some(id) = self.selected.clone()
            && !self.requirements().iter().any(|r| r.id == id)
        {
            self.selected = None;
        }
    }

    fn analyze_inner(&mut self, path: &Path) {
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

    /// Sets the search text. An empty text shows all requirements.
    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    /// Tree rows whose title contains the search text, or whose id starts with it.
    /// Case does not matter. An empty search keeps all rows.
    pub fn visible_rows(&self) -> Vec<TreeRow> {
        let query = self.search.trim().to_lowercase();
        let rows = self.tree_rows();
        if query.is_empty() {
            return rows;
        }
        // A child under several parents is one requirement: keep its first row only.
        let mut seen = std::collections::HashSet::new();
        rows.into_iter()
            .filter(|row| {
                (row.title.to_lowercase().contains(&query)
                    || row.id.to_lowercase().starts_with(&query))
                    && seen.insert(row.id.clone())
            })
            .collect()
    }

    /// Selects one requirement. An unknown id clears the selection.
    pub fn select(&mut self, id: &str) {
        self.selected = self
            .requirements()
            .iter()
            .any(|r| r.id == id)
            .then(|| id.to_string());
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn selected_requirement(&self) -> Option<&ReportRequirement> {
        let id = self.selected.as_deref()?;
        self.requirements().iter().find(|r| r.id == id)
    }

    /// The inspector values of the selected requirement.
    pub fn inspector(&self) -> Option<Inspector> {
        let req = self.selected_requirement()?;
        let mut locations = vec![InspectorLocation {
            kind: "definition",
            file: req.file.clone(),
            line: req.line,
        }];
        let links = [
            ("architecture", &req.arch_links),
            ("implementation", &req.impl_links),
            ("verification", &req.ver_static_links),
        ];
        for (kind, list) in links {
            locations.extend(list.iter().map(|l| InspectorLocation {
                kind,
                file: l.file.clone(),
                line: l.line,
            }));
        }
        Some(Inspector {
            id: req.id.clone(),
            title: req.title.clone(),
            status: req.status.clone(),
            covered: req.covered,
            verification_state: req.verification_state.label().to_string(),
            locations,
            tests: req
                .ver_tests
                .iter()
                .map(|t| InspectorTest {
                    classname: t.classname.clone(),
                    name: t.name.clone(),
                    outcome: t.outcome.to_string(),
                })
                .collect(),
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL_ID: &str = "0EDC04B9D2F718AC";

    fn market_bell() -> ViewModel {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
        let model = ViewModel::open(&path);
        assert_eq!(model.error(), None);
        model
    }

    #[test]
    fn search_pickup_matches_titles() {
        let mut model = market_bell();
        model.set_search("pickup");
        let rows = model.visible_rows();
        assert!(!rows.is_empty());
        assert!(rows.iter().any(|r| r.title == "Print a pickup label"));
        assert!(
            rows.iter()
                .all(|r| r.title.to_lowercase().contains("pickup"))
        );
    }

    #[test]
    fn search_lowercase_id_prefix_and_full_id() {
        let mut model = market_bell();
        model.set_search("0edc04");
        let rows = model.visible_rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, LABEL_ID);
        model.set_search(&LABEL_ID.to_lowercase());
        let rows = model.visible_rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, LABEL_ID);
    }

    #[test]
    fn clearing_search_shows_all_rows() {
        let mut model = market_bell();
        model.set_search("pickup");
        model.set_search("");
        assert_eq!(model.visible_rows().len(), model.tree_rows().len());
        assert_eq!(model.visible_rows().len(), 5);
    }

    #[test]
    fn select_gives_inspector_with_skipped_and_locations() {
        let mut model = market_bell();
        model.select(LABEL_ID);
        assert_eq!(model.selected_id(), Some(LABEL_ID));
        let inspector = model.inspector().expect("inspector");
        assert_eq!(inspector.id, LABEL_ID);
        assert_eq!(inspector.title, "Print a pickup label");
        assert_eq!(inspector.verification_state, "skipped");
        assert!(inspector.tests.iter().any(|t| t.outcome == "skipped"));
        let first = &inspector.locations[0];
        assert_eq!(first.kind, "definition");
        assert!(first.file.ends_with("counter.md"));
        assert!(first.line > 0);
        assert!(inspector.locations.iter().all(|l| !l.file.is_empty()));
    }

    #[test]
    fn unknown_id_clears_selection_and_inspector() {
        let mut model = market_bell();
        model.select(LABEL_ID);
        model.select("UNKNOWN");
        assert_eq!(model.selected_id(), None);
        assert!(model.inspector().is_none());
    }
}
