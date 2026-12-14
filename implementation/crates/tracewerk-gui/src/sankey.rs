//! Headless 3-column Sankey traceability flow model (`REQ-0115`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use tracewerk_core::report::ReportRequirement;

use crate::model::ViewModel;
use crate::tokens::ArtifactKind;

/// The three columns of the dashboard Sankey traceability flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SankeyColumn {
    RootGroup,
    Binding,
    VerificationState,
}

/// Mutually exclusive requirement binding classification for Column 2.
/// Precedence: deprecated > waived > transitive_parent > impl_and_ver > impl_only > ver_only > unlinked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingClass {
    Deprecated,
    Waived,
    TransitiveParent,
    ImplAndVer,
    ImplOnly,
    VerOnly,
    Unlinked,
}

impl BindingClass {
    pub fn key(self) -> &'static str {
        match self {
            BindingClass::Deprecated => "deprecated",
            BindingClass::Waived => "waived",
            BindingClass::TransitiveParent => "transitive_parent",
            BindingClass::ImplAndVer => "impl_and_ver",
            BindingClass::ImplOnly => "impl_only",
            BindingClass::VerOnly => "ver_only",
            BindingClass::Unlinked => "unlinked",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BindingClass::Deprecated => "Deprecated",
            BindingClass::Waived => "Waived",
            BindingClass::TransitiveParent => "Transitive parent",
            BindingClass::ImplAndVer => "Impl + Ver",
            BindingClass::ImplOnly => "Impl only",
            BindingClass::VerOnly => "Ver only",
            BindingClass::Unlinked => "Unlinked",
        }
    }

    pub fn classify(req: &ReportRequirement) -> Self {
        let state = req.verification_state.label();
        if req.status == "deprecated" || state == "deprecated" {
            BindingClass::Deprecated
        } else if req.status == "waived" || state == "waived" {
            BindingClass::Waived
        } else if state == "transitive" {
            BindingClass::TransitiveParent
        } else {
            let has_impl = !req.impl_links.is_empty();
            let has_ver = !req.ver_static_links.is_empty() || !req.ver_tests.is_empty();
            match (has_impl, has_ver) {
                (true, true) => BindingClass::ImplAndVer,
                (true, false) => BindingClass::ImplOnly,
                (false, true) => BindingClass::VerOnly,
                (false, false) => BindingClass::Unlinked,
            }
        }
    }
}

/// One node in the 3-column Sankey flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SankeyNode {
    pub column: SankeyColumn,
    pub id: String,
    pub label: String,
    pub count: usize,
    pub kinds: Vec<ArtifactKind>,
}

impl SankeyNode {
    pub fn primary_kind(&self) -> ArtifactKind {
        self.kinds.first().copied().unwrap_or(ArtifactKind::Req)
    }

    /// Returns one `(ArtifactKind, "[LABEL]")` mark per kind on this node.
    pub fn mark_labels(&self) -> Vec<(ArtifactKind, String)> {
        if self.kinds.is_empty() {
            return vec![(
                ArtifactKind::Req,
                format!("[{}]", ArtifactKind::Req.label()),
            )];
        }
        self.kinds
            .iter()
            .copied()
            .map(|kind| (kind, format!("[{}]", kind.label())))
            .collect()
    }
}

/// One positive-weight directed link between adjacent columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SankeyEdge {
    pub source_column: SankeyColumn,
    pub source_id: String,
    pub target_column: SankeyColumn,
    pub target_id: String,
    pub weight: usize,
    pub source_kinds: Vec<ArtifactKind>,
    pub label: String,
}

/// Complete 3-column Sankey traceability flow derived from `tracewerk-core`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SankeyFlow {
    pub total: usize,
    pub nodes: Vec<SankeyNode>,
    pub edges: Vec<SankeyEdge>,
    pub legend: Vec<ArtifactKind>,
}

fn binding_kinds(binding: BindingClass) -> Vec<ArtifactKind> {
    match binding {
        BindingClass::ImplAndVer => vec![ArtifactKind::Impl, ArtifactKind::Ver],
        BindingClass::ImplOnly => vec![ArtifactKind::Impl],
        BindingClass::VerOnly => vec![ArtifactKind::Ver],
        BindingClass::Deprecated
        | BindingClass::Waived
        | BindingClass::TransitiveParent
        | BindingClass::Unlinked => vec![ArtifactKind::Req],
    }
}

fn smallest_root_ancestor_bfs(
    id: &str,
    reqs: &[ReportRequirement],
    id_index: &HashMap<String, usize>,
) -> String {
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let mut roots: BTreeSet<&str> = BTreeSet::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    queue.push_back(id);

    while let Some(curr) = queue.pop_front() {
        if !visited.insert(curr) {
            continue;
        }
        let Some(&ix) = id_index.get(curr) else {
            roots.insert(curr);
            continue;
        };
        let req = &reqs[ix];
        let known_parents: Vec<&str> = req
            .parent_ids
            .iter()
            .map(String::as_str)
            .filter(|p| id_index.contains_key(*p))
            .collect();
        if known_parents.is_empty() {
            roots.insert(curr);
        } else {
            for parent in known_parents {
                if !visited.contains(parent) {
                    queue.push_back(parent);
                }
            }
        }
    }

    roots
        .into_iter()
        .next()
        .or_else(|| visited.into_iter().next())
        .unwrap_or(id)
        .to_string()
}

fn smallest_root_ancestor_memo(
    req_idx: usize,
    reqs: &[ReportRequirement],
    id_index: &HashMap<String, usize>,
    memo: &mut [Option<String>],
    visiting: &mut HashSet<usize>,
) -> String {
    if let Some(cached) = &memo[req_idx] {
        return cached.clone();
    }
    let req = &reqs[req_idx];
    let known_parents: Vec<usize> = req
        .parent_ids
        .iter()
        .filter_map(|p| id_index.get(p.as_str()).copied())
        .collect();
    if known_parents.is_empty() {
        memo[req_idx] = Some(req.id.clone());
        return req.id.clone();
    }
    if !visiting.insert(req_idx) {
        return smallest_root_ancestor_bfs(&req.id, reqs, id_index);
    }
    let mut best: Option<String> = None;
    for parent_idx in known_parents {
        let root = if visiting.contains(&parent_idx) {
            smallest_root_ancestor_bfs(&req.id, reqs, id_index)
        } else {
            smallest_root_ancestor_memo(parent_idx, reqs, id_index, memo, visiting)
        };
        best = Some(match best {
            Some(current) if current <= root => current,
            _ => root,
        });
    }
    visiting.remove(&req_idx);
    let resolved = best.unwrap_or_else(|| req.id.clone());
    memo[req_idx] = Some(resolved.clone());
    resolved
}

impl ViewModel {
    /// Computes the 3-column Sankey traceability flow for the open workspace.
    pub fn sankey_flow(&self) -> Option<SankeyFlow> {
        let report = self.report()?;
        let summary = &report.summary;
        let reqs = &report.requirements;

        self.cache.with_state(|state| {
            if let Some(cached) = &state.sankey {
                return Some(cached.clone());
            }

            let mut col1_counts: BTreeMap<String, usize> = BTreeMap::new();
            let mut col2_counts: BTreeMap<BindingClass, usize> = BTreeMap::new();
            let mut col3_counts: BTreeMap<&'static str, usize> = BTreeMap::new();
            let mut col1_to_2: BTreeMap<(String, BindingClass), usize> = BTreeMap::new();
            let mut col2_to_3: BTreeMap<(BindingClass, &'static str), usize> = BTreeMap::new();

            let mut memo = vec![None; reqs.len()];
            let mut visiting = HashSet::new();

            for (ix, req) in reqs.iter().enumerate() {
                let root = smallest_root_ancestor_memo(
                    ix,
                    reqs,
                    &state.id_index,
                    &mut memo,
                    &mut visiting,
                );
                let binding = BindingClass::classify(req);
                let state_label = req.verification_state.label();

                *col1_counts.entry(root.clone()).or_insert(0) += 1;
                *col2_counts.entry(binding).or_insert(0) += 1;
                *col3_counts.entry(state_label).or_insert(0) += 1;
                *col1_to_2.entry((root, binding)).or_insert(0) += 1;
                *col2_to_3.entry((binding, state_label)).or_insert(0) += 1;
            }

            let mut nodes = Vec::new();
            let mut root_kinds: BTreeMap<String, ArtifactKind> = BTreeMap::new();
            for (id, count) in col1_counts {
                if count > 0 {
                    let kind = state
                        .id_index
                        .get(&id)
                        .and_then(|&ix| reqs.get(ix))
                        .map(|r| {
                            ArtifactKind::from_requirement_kind_attr(
                                r.attributes.get("kind").map(String::as_str),
                            )
                        })
                        .unwrap_or(ArtifactKind::Req);
                    root_kinds.insert(id.clone(), kind);
                    nodes.push(SankeyNode {
                        column: SankeyColumn::RootGroup,
                        label: id.clone(),
                        id,
                        count,
                        kinds: vec![kind],
                    });
                }
            }
            for (binding, count) in col2_counts {
                if count > 0 {
                    nodes.push(SankeyNode {
                        column: SankeyColumn::Binding,
                        id: binding.key().to_string(),
                        label: binding.label().to_string(),
                        count,
                        kinds: binding_kinds(binding),
                    });
                }
            }
            for (state_label, count) in col3_counts {
                if count > 0 {
                    nodes.push(SankeyNode {
                        column: SankeyColumn::VerificationState,
                        id: state_label.to_string(),
                        label: state_label.to_string(),
                        count,
                        kinds: vec![ArtifactKind::Ver],
                    });
                }
            }

            let mut edges = Vec::new();
            for ((root, binding), weight) in col1_to_2 {
                if weight > 0 {
                    let root_kind = root_kinds.get(&root).copied().unwrap_or(ArtifactKind::Req);
                    let label = format!("{root} -> {}", binding.label());
                    edges.push(SankeyEdge {
                        source_column: SankeyColumn::RootGroup,
                        source_id: root,
                        target_column: SankeyColumn::Binding,
                        target_id: binding.key().to_string(),
                        weight,
                        source_kinds: vec![root_kind],
                        label,
                    });
                }
            }
            for ((binding, state_label), weight) in col2_to_3 {
                if weight > 0 {
                    let label = format!("{} -> {state_label}", binding.label());
                    edges.push(SankeyEdge {
                        source_column: SankeyColumn::Binding,
                        source_id: binding.key().to_string(),
                        target_column: SankeyColumn::VerificationState,
                        target_id: state_label.to_string(),
                        weight,
                        source_kinds: binding_kinds(binding),
                        label,
                    });
                }
            }

            let legend: Vec<ArtifactKind> = nodes
                .iter()
                .flat_map(|n| n.kinds.iter().copied())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();

            let flow = SankeyFlow {
                total: summary.total,
                nodes,
                edges,
                legend,
            };
            state.metrics.sankey_calculations += 1;
            state.sankey = Some(flow.clone());
            Some(flow)
        })
    }
}
