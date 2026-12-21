//! Headless five-lane layered trace view model and interactions (`REQ-0134`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use tracewerk_core::TraceDepth;
use tracewerk_core::TraceDirection;
use tracewerk_core::TraceEdge;
use tracewerk_core::TraceLocation;
use tracewerk_core::TraceNode;
use tracewerk_core::TraceQuery;
use tracewerk_core::TraceResult;
use tracewerk_core::query_trace_expanded_with_workspace;

use super::navigation::ArrowDirection;
use super::work_modes::WorkMode;
use super::{ActiveView, Clipboard, ViewModel};

/// Opens a source file at a 1-based line number in an external editor or system handler.
pub trait SourceOpener {
    fn open(&mut self, path: &Path, line: u32) -> Result<(), String>;
}

/// The five canonical lanes of the layered trace view (`REQ-0134`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TraceLane {
    HlrOrParent,
    Req,
    Arch,
    Impl,
    Ver,
}

impl TraceLane {
    pub const ALL: [TraceLane; 5] = [
        TraceLane::HlrOrParent,
        TraceLane::Req,
        TraceLane::Arch,
        TraceLane::Impl,
        TraceLane::Ver,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TraceLane::HlrOrParent => "HLR / Parent",
            TraceLane::Req => "REQ",
            TraceLane::Arch => "ARCH",
            TraceLane::Impl => "IMPL",
            TraceLane::Ver => "VER",
        }
    }

    pub fn from_core_lane(lane: &str) -> Self {
        match lane {
            "upstream" => TraceLane::HlrOrParent,
            "focus" | "downstream" => TraceLane::Req,
            "arch" => TraceLane::Arch,
            "impl" => TraceLane::Impl,
            _ => TraceLane::Ver,
        }
    }
}

/// Persisted session state for the layered trace view.
#[derive(Debug, Clone)]
pub struct LayeredTraceState {
    pub depth: TraceDepth,
    pub direction: TraceDirection,
    pub expanded_branches: BTreeSet<String>,
    pub focused_card_id: Option<String>,
    pub hovered_card_id: Option<String>,
    pub detail_card_id: Option<String>,
    pub pinned_card_id: Option<String>,
    pub breadcrumbs: Vec<String>,
    pub last_opened_source: Option<TraceLocation>,
}

impl Default for LayeredTraceState {
    fn default() -> Self {
        Self {
            depth: TraceDepth::One,
            direction: TraceDirection::Both,
            expanded_branches: BTreeSet::new(),
            focused_card_id: None,
            hovered_card_id: None,
            detail_card_id: None,
            pinned_card_id: None,
            breadcrumbs: Vec::new(),
            last_opened_source: None,
        }
    }
}

/// Card summary rendered inside a trace lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceCardView {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    pub owner: Option<String>,
    pub last_change: Option<String>,
    pub lane: TraceLane,
    pub hop: usize,
    pub is_focus: bool,
    pub is_focused: bool,
    pub is_hovered: bool,
    pub is_pinned: bool,
    pub is_active_path: bool,
    pub is_expanded: bool,
    pub is_requirement: bool,
    pub verification_state: Option<&'static str>,
    pub covered: Option<bool>,
    pub primary_location: Option<TraceLocation>,
    pub origin: String,
    pub origin_role: crate::origin_icons::EvidenceRole,
}

impl TraceCardView {
    pub fn origin_icon(&self) -> crate::origin_icons::OriginIcon {
        crate::origin_icons::origin_icon(Some(self.origin.as_str()), self.origin_role)
    }
}

/// One lane column in the five-lane trace view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceLaneColumn {
    pub lane: TraceLane,
    pub label: &'static str,
    pub cards: Vec<TraceCardView>,
}

/// Labeled edge between two cards in the layered trace view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEdgeView {
    pub source: String,
    pub target: String,
    pub role: String,
    pub location: Option<TraceLocation>,
    pub active_path: bool,
}

/// Detailed inspection payload for a hovered, Space-opened, or pinned trace card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceCardDetails {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    pub owner: Option<String>,
    pub last_change: Option<String>,
    pub group: Option<String>,
    pub lane: TraceLane,
    pub hop: usize,
    pub verification_state: Option<&'static str>,
    pub covered: Option<bool>,
    pub locations: Vec<TraceLocation>,
    pub primary_location: Option<TraceLocation>,
    pub is_requirement: bool,
    pub is_pinned: bool,
    pub is_active_path: bool,
    pub can_open_source: bool,
    pub can_show_impact: bool,
}

/// Complete headless view snapshot for the five-lane layered trace (`REQ-0134`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayeredTraceView {
    pub focus_id: String,
    pub depth: TraceDepth,
    pub direction: TraceDirection,
    pub breadcrumbs: Vec<String>,
    pub expanded_branches: Vec<String>,
    pub lanes: Vec<TraceLaneColumn>,
    pub edges: Vec<TraceEdgeView>,
    pub hidden_upstream: usize,
    pub hidden_downstream: usize,
    pub focused_card_id: Option<String>,
    pub hovered_card_id: Option<String>,
    pub pinned_card_id: Option<String>,
    pub preview: Option<TraceCardDetails>,
    pub legend: Vec<(&'static str, &'static str)>,
    pub core_result: TraceResult,
}

fn primary_location_for(node: &TraceNode) -> Option<TraceLocation> {
    node.locations
        .iter()
        .find(|l| !l.file.is_empty() && l.line > 0 && l.editability == "editable")
        .or_else(|| node.locations.first())
        .cloned()
}

fn card_details_from_node(
    node: &TraceNode,
    pinned_id: Option<&str>,
    active_ids: &BTreeSet<String>,
) -> TraceCardDetails {
    let primary_location = primary_location_for(node);
    let can_open_source = primary_location
        .as_ref()
        .is_some_and(|l| !l.file.is_empty() && l.line > 0);
    let is_requirement = node.verification_state.is_some();
    TraceCardDetails {
        id: node.id.clone(),
        kind: node.kind.clone(),
        title: node.title.clone(),
        description: node.description.clone(),
        owner: node.owner.clone(),
        last_change: node.last_change.clone(),
        group: node.group.clone(),
        lane: TraceLane::from_core_lane(&node.lane),
        hop: node.hop,
        verification_state: node.verification_state.map(|s| s.label()),
        covered: node.covered,
        locations: node.locations.clone(),
        primary_location,
        is_requirement,
        is_pinned: pinned_id == Some(node.id.as_str()),
        is_active_path: active_ids.contains(&node.id),
        can_open_source,
        can_show_impact: is_requirement,
    }
}

impl ViewModel {
    pub fn trace_depth(&self) -> TraceDepth {
        self.layered_trace.depth
    }

    pub fn set_trace_depth(&mut self, depth: TraceDepth) {
        self.layered_trace.depth = depth;
    }

    pub fn trace_direction(&self) -> TraceDirection {
        self.layered_trace.direction
    }

    pub fn set_trace_direction(&mut self, direction: TraceDirection) {
        self.layered_trace.direction = direction;
    }

    pub fn trace_breadcrumbs(&self) -> Vec<String> {
        let Some(focus_id) = self.current_trace_focus_id() else {
            return self.layered_trace.breadcrumbs.clone();
        };
        let mut trail = self.layered_trace.breadcrumbs.clone();
        if trail.last().map(String::as_str) != Some(focus_id.as_str()) {
            trail.push(focus_id);
        }
        trail
    }

    pub fn focused_trace_card_id(&self) -> Option<&str> {
        self.layered_trace.focused_card_id.as_deref()
    }

    pub fn hovered_trace_card_id(&self) -> Option<&str> {
        self.layered_trace.hovered_card_id.as_deref()
    }

    pub fn pinned_trace_card_id(&self) -> Option<&str> {
        self.layered_trace.pinned_card_id.as_deref()
    }

    pub fn last_opened_trace_source(&self) -> Option<&TraceLocation> {
        self.layered_trace.last_opened_source.as_ref()
    }

    fn current_trace_focus_id(&self) -> Option<String> {
        let report = self.report.as_ref()?;
        self.selected
            .clone()
            .or_else(|| report.requirements.first().map(|r| r.id.clone()))
    }

    fn compute_active_path(
        focus_id: &str,
        target_id: &str,
        edges: &[TraceEdge],
    ) -> (BTreeSet<String>, BTreeSet<(String, String, String)>) {
        let mut active_nodes = BTreeSet::from([focus_id.to_string(), target_id.to_string()]);
        let mut active_edges = BTreeSet::new();

        if target_id == focus_id {
            for edge in edges {
                if edge.source == focus_id || edge.target == focus_id {
                    active_nodes.insert(edge.source.clone());
                    active_nodes.insert(edge.target.clone());
                    active_edges.insert((
                        edge.source.clone(),
                        edge.target.clone(),
                        edge.role.clone(),
                    ));
                }
            }
            return (active_nodes, active_edges);
        }

        let mut adj: BTreeMap<&str, Vec<(&str, &TraceEdge)>> = BTreeMap::new();
        for edge in edges {
            adj.entry(edge.source.as_str())
                .or_default()
                .push((edge.target.as_str(), edge));
            adj.entry(edge.target.as_str())
                .or_default()
                .push((edge.source.as_str(), edge));
        }

        let mut dist: BTreeMap<&str, usize> = BTreeMap::from([(focus_id, 0)]);
        let mut queue = VecDeque::from([focus_id]);
        while let Some(curr) = queue.pop_front() {
            let d = dist[curr];
            if let Some(neighbors) = adj.get(curr) {
                for &(next, _) in neighbors {
                    if !dist.contains_key(next) {
                        dist.insert(next, d + 1);
                        queue.push_back(next);
                    }
                }
            }
        }

        if !dist.contains_key(target_id) {
            return (active_nodes, active_edges);
        }

        let mut visited_back = BTreeSet::from([target_id]);
        let mut back_queue = VecDeque::from([target_id]);
        while let Some(curr) = back_queue.pop_front() {
            let d = dist[curr];
            if d == 0 {
                continue;
            }
            if let Some(neighbors) = adj.get(curr) {
                for &(prev, edge) in neighbors {
                    if dist.get(prev).copied() == Some(d - 1) {
                        active_nodes.insert(prev.to_string());
                        active_edges.insert((
                            edge.source.clone(),
                            edge.target.clone(),
                            edge.role.clone(),
                        ));
                        if visited_back.insert(prev) {
                            back_queue.push_back(prev);
                        }
                    }
                }
            }
        }

        (active_nodes, active_edges)
    }

    /// Builds the complete headless 5-lane layered trace view (`REQ-0134`, `REQ-0141`).
    pub fn layered_trace_view(&self) -> Option<LayeredTraceView> {
        let report = self.report.as_ref()?;
        let focus_id = self.current_trace_focus_id()?;
        let core_result = query_trace_expanded_with_workspace(
            report,
            self.revision_workspace.as_ref(),
            &TraceQuery {
                focus_id: focus_id.clone(),
                depth: self.layered_trace.depth,
                direction: self.layered_trace.direction,
            },
            &self.layered_trace.expanded_branches,
        )
        .ok()?;

        let nodes_map: BTreeMap<String, TraceNode> = core_result
            .nodes
            .iter()
            .map(|n| (n.id.clone(), n.clone()))
            .collect();

        let target_card_id = self
            .layered_trace
            .focused_card_id
            .as_deref()
            .filter(|id| nodes_map.contains_key(*id))
            .or_else(|| {
                self.layered_trace
                    .pinned_card_id
                    .as_deref()
                    .filter(|id| nodes_map.contains_key(*id))
            })
            .unwrap_or(focus_id.as_str());

        let (active_ids, active_edge_keys) =
            Self::compute_active_path(&focus_id, target_card_id, &core_result.edges);

        let focused_id = self
            .layered_trace
            .focused_card_id
            .clone()
            .filter(|id| nodes_map.contains_key(id))
            .or_else(|| Some(focus_id.clone()));
        let hovered_id = self
            .layered_trace
            .hovered_card_id
            .clone()
            .filter(|id| nodes_map.contains_key(id));
        let pinned_id = self
            .layered_trace
            .pinned_card_id
            .clone()
            .filter(|id| nodes_map.contains_key(id));

        let mut origin_map: BTreeMap<String, (&str, crate::origin_icons::EvidenceRole)> =
            BTreeMap::new();
        for req in &report.requirements {
            let role = if req.parent_ids.is_empty() {
                crate::origin_icons::EvidenceRole::Def
            } else {
                crate::origin_icons::EvidenceRole::Ref
            };
            origin_map
                .entry(req.id.clone())
                .or_insert((&req.origin, role));
            for loc in &req.arch_links {
                origin_map
                    .entry(format!("ARCH:{}:{}", loc.file, loc.line))
                    .or_insert((&loc.origin, crate::origin_icons::EvidenceRole::Arch));
            }
            for loc in &req.impl_links {
                origin_map
                    .entry(format!("IMPL:{}:{}", loc.file, loc.line))
                    .or_insert((&loc.origin, crate::origin_icons::EvidenceRole::Impl));
            }
            for loc in &req.ver_static_links {
                origin_map
                    .entry(format!("VER:{}:{}", loc.file, loc.line))
                    .or_insert((&loc.origin, crate::origin_icons::EvidenceRole::Ver));
            }
            for tc in &req.ver_tests {
                origin_map
                    .entry(format!("JUNIT:{}::{}", tc.classname, tc.name))
                    .or_insert((&tc.origin, crate::origin_icons::EvidenceRole::Junit));
            }
        }

        let mut lane_buckets: BTreeMap<TraceLane, Vec<TraceCardView>> = TraceLane::ALL
            .into_iter()
            .map(|lane| (lane, Vec::new()))
            .collect();

        for node in nodes_map.values() {
            let lane = TraceLane::from_core_lane(&node.lane);
            let (origin, origin_role) = origin_map.get(&node.id).copied().unwrap_or_else(|| {
                (
                    "workspace",
                    crate::origin_icons::EvidenceRole::from_trace_kind(&node.kind),
                )
            });
            let card = TraceCardView {
                id: node.id.clone(),
                kind: node.kind.clone(),
                title: node.title.clone(),
                description: node.description.clone(),
                owner: node.owner.clone(),
                last_change: node.last_change.clone(),
                lane,
                hop: node.hop,
                is_focus: node.id == focus_id,
                is_focused: focused_id.as_deref() == Some(node.id.as_str()),
                is_hovered: hovered_id.as_deref() == Some(node.id.as_str()),
                is_pinned: pinned_id.as_deref() == Some(node.id.as_str()),
                is_active_path: active_ids.contains(&node.id),
                is_expanded: self.layered_trace.expanded_branches.contains(&node.id),
                is_requirement: node.verification_state.is_some(),
                verification_state: node.verification_state.map(|s| s.label()),
                covered: node.covered,
                primary_location: primary_location_for(node),
                origin: origin.to_string(),
                origin_role,
            };
            if let Some(bucket) = lane_buckets.get_mut(&lane) {
                bucket.push(card);
            }
        }

        for cards in lane_buckets.values_mut() {
            cards.sort_by(|a, b| {
                b.is_focus
                    .cmp(&a.is_focus)
                    .then_with(|| a.hop.cmp(&b.hop))
                    .then_with(|| a.id.cmp(&b.id))
            });
        }

        let lanes = TraceLane::ALL
            .into_iter()
            .map(|lane| TraceLaneColumn {
                lane,
                label: lane.label(),
                cards: lane_buckets.remove(&lane).unwrap_or_default(),
            })
            .collect();

        let edges = core_result
            .edges
            .iter()
            .cloned()
            .map(|edge| {
                let active_path = active_edge_keys.contains(&(
                    edge.source.clone(),
                    edge.target.clone(),
                    edge.role.clone(),
                ));
                TraceEdgeView {
                    source: edge.source,
                    target: edge.target,
                    role: edge.role,
                    location: edge.location,
                    active_path,
                }
            })
            .collect();

        let preview_id = self
            .layered_trace
            .detail_card_id
            .as_deref()
            .filter(|id| nodes_map.contains_key(*id))
            .or(hovered_id.as_deref())
            .or(pinned_id.as_deref())
            .or(focused_id.as_deref());
        let preview = preview_id
            .and_then(|id| nodes_map.get(id))
            .map(|node| card_details_from_node(node, pinned_id.as_deref(), &active_ids));

        Some(LayeredTraceView {
            focus_id,
            depth: self.layered_trace.depth,
            direction: self.layered_trace.direction,
            breadcrumbs: self.trace_breadcrumbs(),
            expanded_branches: self
                .layered_trace
                .expanded_branches
                .iter()
                .cloned()
                .collect(),
            lanes,
            edges,
            hidden_upstream: core_result.hidden_upstream,
            hidden_downstream: core_result.hidden_downstream,
            focused_card_id: focused_id,
            hovered_card_id: hovered_id,
            pinned_card_id: pinned_id,
            preview,
            legend: vec![
                ("HLR / Parent", "Upstream requirements"),
                ("REQ", "Focus & child requirements"),
                ("ARCH", "Architecture evidence"),
                ("IMPL", "Implementation evidence"),
                ("VER", "Verification & JUnit"),
                ("Active path", "Connected to selected card"),
            ],
            core_result,
        })
    }

    pub fn toggle_trace_branch(&mut self, node_id: &str) -> bool {
        let Some(view) = self.layered_trace_view() else {
            return false;
        };
        let exists = view
            .lanes
            .iter()
            .any(|l| l.cards.iter().any(|c| c.id == node_id));
        if !exists {
            return false;
        }
        if !self.layered_trace.expanded_branches.remove(node_id) {
            self.layered_trace
                .expanded_branches
                .insert(node_id.to_string());
        }
        true
    }

    pub fn focus_trace_card(&mut self, card_id: &str) -> bool {
        let Some(view) = self.layered_trace_view() else {
            return false;
        };
        let exists = view
            .lanes
            .iter()
            .any(|l| l.cards.iter().any(|c| c.id == card_id));
        if !exists {
            return false;
        }
        self.layered_trace.focused_card_id = Some(card_id.to_string());
        self.layered_trace.detail_card_id = Some(card_id.to_string());
        true
    }

    pub fn hover_trace_card(&mut self, card_id: Option<&str>) {
        self.layered_trace.hovered_card_id = card_id.map(str::to_string);
        if let Some(id) = card_id {
            self.layered_trace.detail_card_id = Some(id.to_string());
        }
    }

    pub fn hovered_trace_card_details(&self) -> Option<TraceCardDetails> {
        let hovered_id = self.layered_trace.hovered_card_id.as_deref()?;
        self.trace_card_details(hovered_id)
    }

    pub fn selected_trace_card_details(&self) -> Option<TraceCardDetails> {
        let view = self.layered_trace_view()?;
        view.preview
    }

    pub fn trace_card_details(&self, card_id: &str) -> Option<TraceCardDetails> {
        let view = self.layered_trace_view()?;
        let node = view.core_result.nodes.iter().find(|n| n.id == card_id)?;
        let active_ids: BTreeSet<String> = view
            .lanes
            .iter()
            .flat_map(|l| l.cards.iter())
            .filter(|c| c.is_active_path)
            .map(|c| c.id.clone())
            .collect();
        Some(card_details_from_node(
            node,
            view.pinned_card_id.as_deref(),
            &active_ids,
        ))
    }

    pub fn pin_trace_card(&mut self, card_id: &str) -> bool {
        let Some(view) = self.layered_trace_view() else {
            return false;
        };
        let exists = view
            .lanes
            .iter()
            .any(|l| l.cards.iter().any(|c| c.id == card_id));
        if !exists {
            return false;
        }
        self.layered_trace.pinned_card_id = Some(card_id.to_string());
        self.layered_trace.focused_card_id = Some(card_id.to_string());
        self.layered_trace.detail_card_id = Some(card_id.to_string());
        true
    }

    pub fn active_trace_card_id(&self) -> Option<String> {
        let view = self.layered_trace_view()?;
        view.focused_card_id
            .or(view.pinned_card_id)
            .or(Some(view.focus_id))
    }

    pub fn preview_trace_card_id(&self) -> Option<String> {
        let view = self.layered_trace_view()?;
        view.preview
            .map(|preview| preview.id)
            .or(view.focused_card_id)
            .or(view.pinned_card_id)
            .or(Some(view.focus_id))
    }

    pub fn copy_trace_card_id_with(
        &mut self,
        clipboard: &mut dyn Clipboard,
    ) -> Result<String, String> {
        let Some(id) = self.preview_trace_card_id() else {
            return Err("No trace card selected".to_string());
        };
        clipboard.write(&id)?;
        self.task_message = Some(format!("Copied trace ID {id}"));
        Ok(id)
    }

    pub fn open_trace_card_source_with(
        &mut self,
        opener: &mut dyn SourceOpener,
    ) -> Result<TraceLocation, String> {
        let Some(id) = self.preview_trace_card_id() else {
            return Err("No trace card selected".to_string());
        };
        let Some(details) = self.trace_card_details(&id) else {
            return Err("No trace card details available".to_string());
        };
        let Some(loc) = details.primary_location else {
            return Err("No source location for selected card".to_string());
        };
        if loc.file.is_empty() || loc.line == 0 {
            return Err("Invalid source location".to_string());
        }
        let workspace_root = self
            .manifest_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let target_path = if Path::new(&loc.file).is_absolute() {
            PathBuf::from(&loc.file)
        } else {
            workspace_root.join(&loc.file)
        };
        match opener.open(&target_path, loc.line) {
            Ok(()) => {
                self.layered_trace.last_opened_source = Some(loc.clone());
                self.task_message = Some(format!("Opened source {}:{}", loc.file, loc.line));
                Ok(loc)
            }
            Err(err) => {
                self.task_message = Some(format!(
                    "Failed to open source {}:{}: {err}",
                    loc.file, loc.line
                ));
                Err(err)
            }
        }
    }

    pub fn open_trace_card_impact(&mut self) -> bool {
        let Some(id) = self.preview_trace_card_id() else {
            return false;
        };
        if !self.cache.has_requirement(&id) {
            return false;
        }
        self.push_navigation_snapshot();
        self.select(&id);
        self.open_work_mode(WorkMode::Change);
        let _ = self.begin_revision_impact();
        true
    }

    pub fn follow_trace_node(&mut self, target_id: &str) -> bool {
        if !self.cache.has_requirement(target_id) {
            return false;
        }
        if let Some(current_focus) = self.current_trace_focus_id()
            && self.layered_trace.breadcrumbs.last().map(String::as_str)
                != Some(current_focus.as_str())
        {
            self.layered_trace.breadcrumbs.push(current_focus);
        }
        self.select(target_id);
        self.layered_trace.focused_card_id = Some(target_id.to_string());
        self.layered_trace.detail_card_id = Some(target_id.to_string());
        true
    }

    pub fn return_to_trace_breadcrumb(&mut self, index: usize) -> bool {
        let trail = self.trace_breadcrumbs();
        let Some(target) = trail.get(index).cloned() else {
            return false;
        };
        if !self.cache.has_requirement(&target) {
            return false;
        }
        self.layered_trace.breadcrumbs.truncate(index);
        self.select(&target);
        self.layered_trace.focused_card_id = Some(target.clone());
        self.layered_trace.detail_card_id = Some(target);
        true
    }

    pub fn return_to_previous_trace_breadcrumb(&mut self) -> bool {
        let Some(prev) = self.layered_trace.breadcrumbs.pop() else {
            return false;
        };
        if !self.cache.has_requirement(&prev) {
            return false;
        }
        self.select(&prev);
        self.layered_trace.focused_card_id = Some(prev.clone());
        self.layered_trace.detail_card_id = Some(prev);
        true
    }

    pub(crate) fn handle_space(&mut self) -> bool {
        if self.active_view() != ActiveView::Trace {
            return false;
        }
        let Some(id) = self.active_trace_card_id() else {
            return false;
        };
        self.layered_trace.focused_card_id = Some(id.clone());
        self.layered_trace.detail_card_id = Some(id);
        true
    }

    pub(crate) fn handle_trace_enter(&mut self) -> bool {
        let Some(id) = self.active_trace_card_id() else {
            return false;
        };
        self.pin_trace_card(&id)
    }

    pub(crate) fn handle_trace_arrow(&mut self, dir: ArrowDirection) -> bool {
        let Some(view) = self.layered_trace_view() else {
            return false;
        };
        let non_empty_lanes: Vec<&TraceLaneColumn> = view
            .lanes
            .iter()
            .filter(|col| !col.cards.is_empty())
            .collect();
        if non_empty_lanes.is_empty() {
            return false;
        }

        let current_id = view
            .focused_card_id
            .as_deref()
            .unwrap_or(view.focus_id.as_str());
        let (cur_lane_idx, cur_card_idx) = non_empty_lanes
            .iter()
            .enumerate()
            .find_map(|(li, col)| {
                col.cards
                    .iter()
                    .position(|c| c.id == current_id)
                    .map(|ci| (li, ci))
            })
            .unwrap_or((0, 0));

        let next_id = match dir {
            ArrowDirection::Left => {
                let target_lane = if cur_lane_idx == 0 {
                    non_empty_lanes.len() - 1
                } else {
                    cur_lane_idx - 1
                };
                let cards = &non_empty_lanes[target_lane].cards;
                cards[cur_card_idx.min(cards.len() - 1)].id.clone()
            }
            ArrowDirection::Right => {
                let target_lane = (cur_lane_idx + 1) % non_empty_lanes.len();
                let cards = &non_empty_lanes[target_lane].cards;
                cards[cur_card_idx.min(cards.len() - 1)].id.clone()
            }
            ArrowDirection::Up => {
                let cards = &non_empty_lanes[cur_lane_idx].cards;
                let next_card = if cur_card_idx == 0 {
                    cards.len() - 1
                } else {
                    cur_card_idx - 1
                };
                cards[next_card].id.clone()
            }
            ArrowDirection::Down => {
                let cards = &non_empty_lanes[cur_lane_idx].cards;
                let next_card = (cur_card_idx + 1) % cards.len();
                cards[next_card].id.clone()
            }
        };

        self.layered_trace.focused_card_id = Some(next_id.clone());
        self.layered_trace.detail_card_id = Some(next_id);
        true
    }
}

/// Resolved external editor command and argument list (`REQ-0137`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorInvocation {
    pub program: String,
    pub args: Vec<String>,
}

fn user_settings_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

fn non_empty_str(val: Option<&toml::Value>) -> Option<String> {
    val.and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn lookup_workspace_override(
    table: &toml::map::Map<String, toml::Value>,
    manifest_path: &Path,
) -> Option<String> {
    let raw = manifest_path.to_string_lossy();
    let normalized = raw.replace('\\', "/");
    if let Some(cmd) =
        non_empty_str(table.get(raw.as_ref())).or_else(|| non_empty_str(table.get(&normalized)))
    {
        return Some(cmd);
    }
    if let Ok(canon) = std::fs::canonicalize(manifest_path) {
        let canon_str = canon.to_string_lossy();
        let canon_norm = canon_str.replace('\\', "/");
        if let Some(cmd) = non_empty_str(table.get(canon_str.as_ref()))
            .or_else(|| non_empty_str(table.get(&canon_norm)))
        {
            return Some(cmd);
        }
    }
    None
}

/// Resolves the editor command in workspace override, global Settings, then `EDITOR` order.
pub fn resolve_editor_command(manifest_path: Option<&Path>) -> Option<String> {
    let config_dir = user_settings_dir();
    let visual = std::env::var("VISUAL").ok();
    let editor = std::env::var("EDITOR").ok();
    resolve_editor_command_with(
        manifest_path,
        config_dir.as_deref(),
        visual.as_deref(),
        editor.as_deref(),
    )
}

/// Testable helper for resolving the editor command from explicit config dir and env values.
pub fn resolve_editor_command_with(
    manifest_path: Option<&Path>,
    config_dir: Option<&Path>,
    visual: Option<&str>,
    editor: Option<&str>,
) -> Option<String> {
    if let Some(settings_path) = config_dir.map(|d| d.join("tracewerk").join("settings.toml"))
        && let Ok(text) = std::fs::read_to_string(&settings_path)
        && let Ok(parsed) = toml::from_str::<toml::Value>(&text)
    {
        if let Some(mp) = manifest_path {
            for section in ["workspace_overrides", "workspaces"] {
                if let Some(table) = parsed.get(section).and_then(|v| v.as_table())
                    && let Some(cmd) = lookup_workspace_override(table, mp)
                {
                    return Some(cmd);
                }
            }
        }
        if let Some(cmd) = non_empty_str(parsed.get("editor"))
            .or_else(|| non_empty_str(parsed.get("editor_command")))
        {
            return Some(cmd);
        }
    }

    editor
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .or_else(|| visual.map(str::trim).filter(|v| !v.is_empty()))
        .map(str::to_string)
}

fn split_command_line(cmd_line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in cmd_line.chars() {
        match quote {
            Some(q) if ch == q => {
                quote = None;
            }
            Some(_) => current.push(ch),
            None if ch == '\'' || ch == '"' => {
                quote = Some(ch);
            }
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Builds the program and arguments for launching an editor at `path:line`.
pub fn build_editor_invocation(
    cmd_line: &str,
    path: &Path,
    line: u32,
) -> Result<EditorInvocation, String> {
    let tokens = split_command_line(cmd_line);
    let mut iter = tokens.into_iter();
    let Some(program) = iter.next() else {
        return Err("configured editor command is empty".to_string());
    };

    let abs_path = if path.is_relative() {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let file_str = abs_path.display().to_string();
    let line_str = line.to_string();

    let raw_args: Vec<String> = iter.collect();
    let has_template = raw_args
        .iter()
        .any(|arg| arg.contains("{file}") || arg.contains("{line}"));
    let mut args: Vec<String> = raw_args
        .into_iter()
        .map(|arg| {
            arg.replace("{file}", &file_str)
                .replace("{line}", &line_str)
        })
        .collect();

    if !has_template {
        let bin = Path::new(&program)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&program)
            .to_ascii_lowercase();
        if matches!(
            bin.as_str(),
            "code" | "code-insiders" | "codium" | "cursor" | "windsurf"
        ) {
            args.push("--goto".to_string());
            args.push(format!("{file_str}:{line_str}"));
        } else if matches!(
            bin.as_str(),
            "subl" | "sublime_text" | "hx" | "helix" | "zed"
        ) {
            args.push(format!("{file_str}:{line_str}"));
        } else if matches!(
            bin.as_str(),
            "vim" | "nvim" | "vi" | "nano" | "emacs" | "kate" | "gedit"
        ) {
            args.push(format!("+{line_str}"));
            args.push(file_str);
        } else {
            args.push(file_str);
        }
    }

    Ok(EditorInvocation { program, args })
}
