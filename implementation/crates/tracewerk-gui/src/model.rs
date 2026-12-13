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
}

/// The kind of one node in the neighbor graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GraphNodeKind {
    Requirement,
    Arch,
    Impl,
    Ver,
}

/// One node in the neighbor graph. A link node has the id `file:line`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GraphNode {
    pub kind: GraphNodeKind,
    pub id: String,
    pub label: String,
}

/// The selected requirement with its direct parents, children and linked items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeighborGraph {
    pub center: String,
    pub nodes: Vec<GraphNode>,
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

/// One requirement that needs a look: not covered, failed or skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionItem {
    pub id: String,
    pub title: String,
    pub covered: bool,
    pub verification_state: String,
}

/// Live counts for the opening view, taken from the report.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    pub total: usize,
    pub covered: usize,
    pub uncovered: usize,
    pub coverage_percent: f64,
    /// Verification state label and requirement count. Zero counts are left out.
    pub states: Vec<(&'static str, usize)>,
    pub attention: Vec<AttentionItem>,
}

impl ViewModel {
    /// The coverage overview. `None` when no report exists.
    pub fn overview(&self) -> Option<Overview> {
        let summary = self.summary()?;
        let mut states: Vec<(&'static str, usize)> = Vec::new();
        let mut attention = Vec::new();
        for req in self.requirements() {
            let label = req.verification_state.label();
            match states.iter_mut().find(|(name, _)| *name == label) {
                Some((_, n)) => *n += 1,
                None => states.push((label, 1)),
            }
            if !req.covered || label == "failed" || label == "skipped" {
                attention.push(AttentionItem {
                    id: req.id.clone(),
                    title: req.title.clone(),
                    covered: req.covered,
                    verification_state: label.to_string(),
                });
            }
        }
        Some(Overview {
            total: summary.total,
            covered: summary.covered,
            uncovered: summary.uncovered,
            coverage_percent: summary.coverage_percent,
            states,
            attention,
        })
    }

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
        self.history.clear();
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
        let known: Vec<String> = self.requirements().iter().map(|r| r.id.clone()).collect();
        self.history.retain(|(id, _)| known.contains(id));
    }

    fn analyze_inner(&mut self, path: &Path) {
        self.manifest_path = Some(path.to_path_buf());
        self.report = None;
        self.diagnostics.clear();
        let manifest = match load_manifest(path) {
            Ok(manifest) => manifest,
            Err(diagnostic) => {
                self.diagnostics = vec![diagnostic.to_string()];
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
                self.diagnostics = outcome.diagnostics.iter().map(|d| d.to_string()).collect();
                if self.diagnostics.is_empty() {
                    self.diagnostics
                        .push("the workspace has input errors".to_string());
                }
            }
        }
    }

    /// Sets the search text. An empty text shows all requirements.
    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
        if self.selected_visible() {
            self.anchor_search = self.search.clone();
        }
    }

    fn selected_visible(&self) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|id| self.visible_rows().iter().any(|r| &r.id == id))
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
    /// A known id that differs from the selection saves the old selection and
    /// its search text in the selection history.
    pub fn select(&mut self, id: &str) {
        self.overview_shown = false;
        let known = self.requirements().iter().any(|r| r.id == id);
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
        self.anchor_search = if self.selected_visible() {
            self.search.clone()
        } else {
            String::new()
        };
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
            self.selected = Some(id);
            self.search = search.clone();
            self.anchor_search = search;
        }
    }

    /// The neighbor graph of the selection. Its center is the selection.
    pub fn graph(&self) -> Option<NeighborGraph> {
        let req = self.selected_requirement()?;
        let mut nodes = vec![GraphNode {
            kind: GraphNodeKind::Requirement,
            id: req.id.clone(),
            label: req.title.clone(),
        }];
        for id in req.parent_ids.iter().chain(&req.child_ids) {
            if let Some(n) = self.requirements().iter().find(|r| &r.id == id)
                && !nodes.iter().any(|g| g.id == n.id)
            {
                nodes.push(GraphNode {
                    kind: GraphNodeKind::Requirement,
                    id: n.id.clone(),
                    label: n.title.clone(),
                });
            }
        }
        let links = [
            (GraphNodeKind::Arch, &req.arch_links),
            (GraphNodeKind::Impl, &req.impl_links),
            (GraphNodeKind::Ver, &req.ver_static_links),
        ];
        for (kind, list) in links {
            for l in list {
                let id = format!("{}:{}", l.file, l.line);
                if !nodes.iter().any(|g| g.kind == kind && g.id == id) {
                    nodes.push(GraphNode {
                        kind,
                        label: id.clone(),
                        id,
                    });
                }
            }
        }
        Some(NeighborGraph {
            center: req.id.clone(),
            nodes,
        })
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
#[path = "model-tests.rs"]
mod tests;

#[cfg(test)]
#[path = "diagnostics-tests.rs"]
mod diagnostics_tests;
