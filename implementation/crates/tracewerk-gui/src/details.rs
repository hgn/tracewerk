//! Derived detail views for the selected requirement and coverage overview.

use crate::model::{DRAFT_LABEL, ViewModel};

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
    pub is_draft: bool,
    pub draft_label: Option<&'static str>,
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

    /// The neighbor graph of the selection. Its center is the selection.
    pub fn graph(&self) -> Option<NeighborGraph> {
        let req = self.selected_requirement()?;
        let mut nodes = vec![GraphNode {
            kind: GraphNodeKind::Requirement,
            id: req.id.clone(),
            label: req.title.clone(),
        }];
        for id in req.parent_ids.iter().chain(&req.child_ids) {
            if let Some(ix) = self.cache.requirement_index(id)
                && let Some(n) = self.requirements().get(ix)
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
        self.cache
            .with_state(|state| state.metrics.detail_builds += 1);
        Some(NeighborGraph {
            center: req.id.clone(),
            nodes,
        })
    }

    /// The inspector values of the selected requirement, linked graph node, or active draft.
    pub fn inspector(&self) -> Option<Inspector> {
        if let Some(req) = self.selected_requirement() {
            if let Some(link) = self.selected_graph_link() {
                let (kind_label, links) = match link.kind {
                    GraphNodeKind::Arch => ("architecture", &req.arch_links),
                    GraphNodeKind::Impl => ("implementation", &req.impl_links),
                    GraphNodeKind::Ver => ("verification", &req.ver_static_links),
                    GraphNodeKind::Requirement => ("definition", &req.arch_links),
                };
                let locations = links
                    .iter()
                    .filter(|l| format!("{}:{}", l.file, l.line) == link.id)
                    .map(|l| InspectorLocation {
                        kind: kind_label,
                        file: l.file.clone(),
                        line: l.line,
                    })
                    .collect();
                let tests = if link.kind == GraphNodeKind::Ver {
                    req.ver_tests
                        .iter()
                        .map(|t| InspectorTest {
                            classname: t.classname.clone(),
                            name: t.name.clone(),
                            outcome: t.outcome.to_string(),
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                self.cache
                    .with_state(|state| state.metrics.detail_builds += 1);
                return Some(Inspector {
                    id: link.id.clone(),
                    title: link.label.clone(),
                    status: req.status.clone(),
                    covered: req.covered,
                    verification_state: req.verification_state.label().to_string(),
                    is_draft: false,
                    draft_label: None,
                    locations,
                    tests,
                });
            }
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
            self.cache
                .with_state(|state| state.metrics.detail_builds += 1);
            return Some(Inspector {
                id: req.id.clone(),
                title: req.title.clone(),
                status: req.status.clone(),
                covered: req.covered,
                verification_state: req.verification_state.label().to_string(),
                is_draft: false,
                draft_label: self
                    .active_draft()
                    .filter(|draft| draft.id == req.id)
                    .map(|_| DRAFT_LABEL),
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
            });
        }
        let selected_id = self.selected_id()?;
        let draft = self.drafts().iter().find(|d| d.id == selected_id)?;
        self.cache
            .with_state(|state| state.metrics.detail_builds += 1);
        Some(Inspector {
            id: draft.id.clone(),
            title: draft.title.clone(),
            status: DRAFT_LABEL.to_lowercase(),
            covered: false,
            verification_state: DRAFT_LABEL.to_lowercase(),
            is_draft: true,
            draft_label: Some(DRAFT_LABEL),
            locations: Vec::new(),
            tests: Vec::new(),
        })
    }
}
