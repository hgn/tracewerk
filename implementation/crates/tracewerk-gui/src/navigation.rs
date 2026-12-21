//! Headless keyboard/pointer navigation, accessible control metadata, primary-action
//! limits, header/rare-control reachability, and exact graph hit-testing
//! (`REQ-0086`, `REQ-0101`, `REQ-0102`, `REQ-0103`, `REQ-0104`, `REQ-0111`).

use crate::layout::{LayoutMode, compute_layout};
use crate::model::{FocusTarget, GraphNodeKind, HealthCategory, ViewModel, WorkspaceState};
use crate::tokens;

/// Cardinal direction for keyboard navigation in the neighbor graph (`REQ-0102`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Axis-aligned rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl GraphRect {
    /// Returns the center point `(x, y)` of the rectangle.
    pub fn center(self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    /// Half-open hit-test matching pixel rasterization bounds `[x, x + w) x [y, y + h)`.
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.width && py >= self.y && py < self.y + self.height
    }
}

/// Positioned node in the neighbor graph (`REQ-0111`).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNodeBox {
    pub id: String,
    pub kind: GraphNodeKind,
    pub is_center: bool,
    pub rect: GraphRect,
}

/// Deterministic neighbor graph layout in logical window coordinates (`REQ-0111`).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphLayout {
    pub nodes: Vec<GraphNodeBox>,
}

impl ViewModel {
    pub fn layout_mode(&self) -> LayoutMode {
        self.layout_mode
    }

    pub fn set_layout_mode(&mut self, mode: LayoutMode) {
        self.layout_mode = mode;
    }

    pub fn focused_category(&self) -> Option<HealthCategory> {
        self.focused_category
    }

    pub fn set_focused_category(&mut self, category: Option<HealthCategory>) {
        self.focused_category = category;
    }

    pub fn focused_tree_row(&self) -> Option<&str> {
        self.focused_tree_row.as_deref()
    }

    pub fn set_focused_tree_row(&mut self, id: Option<String>) {
        self.focused_tree_row = id;
    }

    pub fn focused_graph_node(&self) -> Option<&str> {
        self.focused_graph_node.as_deref()
    }

    /// True when keyboard focus is in the graph and `node_id` is the focused node (`REQ-0102`).
    pub fn graph_node_has_focus_ring(&self, node_id: &str) -> bool {
        if self.focus() != FocusTarget::Graph {
            return false;
        }
        match self.focused_graph_node.as_deref() {
            Some(focused) => focused == node_id,
            None => self.selected_id() == Some(node_id),
        }
    }

    /// Canonical Tab focus order across visible, enabled regions (`REQ-0086`, `REQ-0144`).
    pub fn focus_order(&self) -> Vec<FocusTarget> {
        if self.is_new_id_modal_open() {
            return vec![FocusTarget::DraftTitle, FocusTarget::DraftDescription];
        }
        let ready = self.workspace_state() == WorkspaceState::Ready;
        if !ready {
            let mut order = Vec::new();
            if self.can_open() {
                order.push(FocusTarget::Open);
            }
            order.push(FocusTarget::Dashboard);
            if self.can_reload() {
                order.push(FocusTarget::Reload);
            }
            if !self.diagnostics().is_empty() {
                order.push(FocusTarget::Retry);
            }
            return order;
        }
        let dashboard = self.dashboard_shown();
        let panes = match self.layout_mode {
            LayoutMode::Compact => (false, false),
            LayoutMode::TwoPane => (true, false),
            LayoutMode::ThreePane | LayoutMode::Wide => (true, true),
        };
        let (show_explorer, show_inspector) = panes;

        let mut order = Vec::new();
        if dashboard && self.report().is_some() {
            order.push(FocusTarget::Dashboard);
        }
        if ready {
            order.push(FocusTarget::Search);
        }
        if !dashboard && ready && show_explorer {
            order.push(FocusTarget::Tree);
        }
        if !dashboard && self.graph().is_some() {
            order.push(FocusTarget::Graph);
        }
        if !dashboard && self.inspector().is_some() && show_inspector {
            order.push(FocusTarget::Inspector);
        }
        if self.active_draft().is_some() {
            order.push(FocusTarget::DraftTitle);
            order.push(FocusTarget::DraftDescription);
        }
        order
    }

    /// Moves keyboard focus forward through `focus_order` (`REQ-0086`).
    pub fn handle_tab(&mut self) -> bool {
        let order = self.focus_order();
        if order.is_empty() {
            return false;
        }
        let next = match order.iter().position(|t| *t == self.focus()) {
            Some(idx) => order[(idx + 1) % order.len()],
            None => order[0],
        };
        self.set_focus(next);
        self.sync_region_subfocus(next);
        true
    }

    /// Moves keyboard focus backward through `focus_order` (`REQ-0086`).
    pub fn handle_shift_tab(&mut self) -> bool {
        let order = self.focus_order();
        if order.is_empty() {
            return false;
        }
        let prev = match order.iter().position(|t| *t == self.focus()) {
            Some(0) | None => order[order.len() - 1],
            Some(idx) => order[idx - 1],
        };
        self.set_focus(prev);
        self.sync_region_subfocus(prev);
        true
    }

    fn sync_region_subfocus(&mut self, target: FocusTarget) {
        match target {
            FocusTarget::Dashboard => {
                if self.focused_category.is_none() {
                    self.focused_category = self
                        .dashboard()
                        .and_then(|d| d.categories.first().map(|c| c.category));
                }
            }
            FocusTarget::Tree => {
                let rows = self.visible_rows();
                let still_visible = self
                    .focused_tree_row
                    .as_deref()
                    .is_some_and(|id| rows.iter().any(|r| r.id == id));
                if !still_visible {
                    self.focused_tree_row = self
                        .selected_id()
                        .filter(|id| rows.iter().any(|r| r.id == *id))
                        .map(str::to_string)
                        .or_else(|| rows.first().map(|r| r.id.clone()));
                }
            }
            _ => {}
        }
    }

    /// Activates the currently focused control with Enter (`REQ-0086`, `REQ-0102`, `REQ-0124`).
    pub fn handle_enter(&mut self) -> bool {
        if self.settings_open() {
            let focus = self.settings_focused_dashboard_focus();
            self.set_dashboard_focus(focus);
            return true;
        }
        if !self.is_new_id_modal_open()
            && !self.global_jump_open()
            && !self.shortcuts_dialog_open()
            && !self.about_dialog_open()
            && matches!(
                self.new_id_reload_notice(),
                Some(crate::model::NewIdReloadNotice::Found { .. })
            )
        {
            return self.jump_to_new_id_item();
        }
        if !self.global_jump_open()
            && !self.shortcuts_dialog_open()
            && !self.about_dialog_open()
            && self.active_view() == crate::model::ActiveView::Trace
        {
            return self.handle_trace_enter();
        }
        match self.focus() {
            FocusTarget::Dashboard => {
                if let Some(category) = self.focused_category {
                    self.activate_category(category);
                    self.active_category().is_some()
                } else {
                    self.activate_default_drilldown().is_some()
                }
            }
            FocusTarget::Tree => {
                let target = self
                    .focused_tree_row
                    .clone()
                    .or_else(|| self.first_visible_id());
                if let Some(id) = target {
                    self.select(&id);
                    true
                } else {
                    false
                }
            }
            FocusTarget::Graph => {
                let Some(id) = self.focused_graph_node.clone() else {
                    return false;
                };
                let in_neighbor_graph = self
                    .graph()
                    .is_some_and(|g| g.nodes.iter().any(|n| n.id == id));
                if in_neighbor_graph {
                    self.activate_graph_node(&id);
                } else {
                    // Sibling cards of the refinement view (REQ-0158) are not graph neighbors.
                    self.select(&id);
                }
                true
            }
            _ => false,
        }
    }

    /// Routes arrow keys to Settings, Trace, Dashboard, Tree, or the neighbor graph (`REQ-0086`, `REQ-0102`, `REQ-0124`).
    pub fn handle_arrow(&mut self, dir: ArrowDirection) -> bool {
        if self.settings_open() {
            let forward = matches!(dir, ArrowDirection::Down | ArrowDirection::Right);
            self.step_settings_dashboard_focus(forward);
            return true;
        }
        if !self.global_jump_open()
            && !self.shortcuts_dialog_open()
            && !self.about_dialog_open()
            && self.active_view() == crate::model::ActiveView::Trace
        {
            return self.handle_trace_arrow(dir);
        }
        let forward = matches!(dir, ArrowDirection::Down | ArrowDirection::Right);
        if self.focus() == FocusTarget::Dashboard && self.dashboard_shown() {
            let Some(categories) = self
                .dashboard()
                .map(|d| d.categories.iter().map(|c| c.category).collect::<Vec<_>>())
            else {
                return false;
            };
            if categories.is_empty() {
                return false;
            }
            let next = match self
                .focused_category
                .and_then(|cur| categories.iter().position(|c| *c == cur))
            {
                Some(idx) if forward => (idx + 1) % categories.len(),
                Some(idx) => (idx + categories.len() - 1) % categories.len(),
                None => 0,
            };
            self.focused_category = Some(categories[next]);
            return true;
        }
        if self.focus() == FocusTarget::Tree && !self.dashboard_shown() {
            let rows = self.visible_rows();
            if rows.is_empty() {
                return false;
            }
            let next = match self
                .focused_tree_row
                .as_deref()
                .and_then(|cur| rows.iter().position(|r| r.id == cur))
            {
                Some(idx) if forward => (idx + 1) % rows.len(),
                Some(idx) => (idx + rows.len() - 1) % rows.len(),
                None => 0,
            };
            self.focused_tree_row = Some(rows[next].id.clone());
            return true;
        }
        self.handle_graph_arrow(dir)
    }

    /// Moves focus between the selected node and its neighbors in the graph (`REQ-0102`).
    pub fn handle_graph_arrow(&mut self, dir: ArrowDirection) -> bool {
        if let Some(sibling) = self.sibling_step(dir) {
            self.focused_graph_node = Some(sibling);
            return true;
        }
        let Some(layout) = self.graph_layout(self.layout.logical_width, self.layout.logical_height)
        else {
            return false;
        };
        if layout.nodes.is_empty() {
            return false;
        }
        let current_id = self.focused_graph_node.clone().unwrap_or_else(|| {
            layout
                .nodes
                .iter()
                .find(|n| n.is_center)
                .map_or_else(|| layout.nodes[0].id.clone(), |n| n.id.clone())
        });

        let Some(cur_idx) = layout.nodes.iter().position(|n| n.id == current_id) else {
            self.focused_graph_node = Some(layout.nodes[0].id.clone());
            return true;
        };
        let (cx, cy) = layout.nodes[cur_idx].rect.center();

        let next_idx = match dir {
            ArrowDirection::Up => best_directional_neighbor(&layout.nodes, cur_idx, |nx, ny| {
                (ny < cy - 1.0).then_some((cy - ny, (nx - cx).abs()))
            }),
            ArrowDirection::Down => best_directional_neighbor(&layout.nodes, cur_idx, |nx, ny| {
                (ny > cy + 1.0).then_some((ny - cy, (nx - cx).abs()))
            }),
            ArrowDirection::Left => best_directional_neighbor(&layout.nodes, cur_idx, |nx, ny| {
                ((ny - cy).abs() <= 1.0 && nx < cx - 1.0).then_some((cx - nx, 0.0))
            }),
            ArrowDirection::Right => best_directional_neighbor(&layout.nodes, cur_idx, |nx, ny| {
                ((ny - cy).abs() <= 1.0 && nx > cx + 1.0).then_some((nx - cx, 0.0))
            }),
        }
        .unwrap_or_else(|| match dir {
            ArrowDirection::Up | ArrowDirection::Left => {
                if cur_idx == 0 {
                    layout.nodes.len() - 1
                } else {
                    cur_idx - 1
                }
            }
            ArrowDirection::Down | ArrowDirection::Right => (cur_idx + 1) % layout.nodes.len(),
        });

        self.focused_graph_node = Some(layout.nodes[next_idx].id.clone());
        true
    }

    /// Left/Right from the selected card or a sibling card walk the sibling row that the
    /// refinement view draws beside the selection (REQ-0158).
    fn sibling_step(&self, dir: ArrowDirection) -> Option<String> {
        if !matches!(dir, ArrowDirection::Left | ArrowDirection::Right) {
            return None;
        }
        let selected = self.selected_requirement()?;
        let parent_id = selected.parent_ids.first()?;
        let row = &self.requirement_by_id(parent_id)?.child_ids;
        if row.len() < 2 {
            return None;
        }
        let current = self
            .focused_graph_node
            .clone()
            .unwrap_or_else(|| selected.id.clone());
        let ix = row.iter().position(|id| *id == current)?;
        // No wrap-around: at either end of the row the focus stays on the current card.
        let next = match dir {
            ArrowDirection::Right => (ix + 1).min(row.len() - 1),
            _ => ix.saturating_sub(1),
        };
        Some(row[next].clone())
    }

    /// Computes exact logical bounds for every node in the neighbor graph (`REQ-0111`).
    pub fn graph_layout(&self, logical_width: f32, logical_height: f32) -> Option<GraphLayout> {
        let graph = self.graph()?;
        let metrics = compute_layout(logical_width, logical_height);
        let node_w = tokens::length("explorer-width").unwrap_or(280.0);
        let node_h = tokens::length("rail-width").unwrap_or(48.0);
        let gap = tokens::length("space-3").unwrap_or(12.0);
        let connector_h = tokens::length("space-6").unwrap_or(24.0);
        let padding = tokens::length("space-4").unwrap_or(16.0);
        let titlebar_h = tokens::length("titlebar-height").unwrap_or(40.0);
        let statusbar_h = tokens::length("statusbar-height").unwrap_or(24.0);

        let parent_ids = self
            .selected_requirement()
            .map(|r| r.parent_ids.clone())
            .unwrap_or_default();

        let mut parents = Vec::new();
        let mut center = Vec::new();
        let mut bottom = Vec::new();

        for node in &graph.nodes {
            match node.kind {
                GraphNodeKind::Requirement if node.id == graph.center => center.push(node),
                GraphNodeKind::Requirement if parent_ids.contains(&node.id) => parents.push(node),
                _ => bottom.push(node),
            }
        }

        let work_x = metrics.explorer_width;
        let work_w = metrics.work_surface_width.max(node_w);
        let work_y = titlebar_h;
        let work_h = (logical_height - titlebar_h - statusbar_h).max(node_h);

        let bands: Vec<Vec<_>> = [parents, center, bottom]
            .into_iter()
            .filter(|b| !b.is_empty())
            .collect();

        let band_rows: Vec<(usize, usize)> = bands
            .iter()
            .map(|band| {
                let avail_w = (work_w - 2.0 * padding).max(node_w);
                let cols = (((avail_w + gap) / (node_w + gap)).floor() as usize).max(1);
                let rows = band.len().div_ceil(cols);
                (cols, rows)
            })
            .collect();

        let total_h: f32 = band_rows
            .iter()
            .enumerate()
            .map(|(idx, &(_, rows))| {
                let bh = rows as f32 * node_h + rows.saturating_sub(1) as f32 * gap;
                let conn = if idx + 1 < band_rows.len() {
                    connector_h
                } else {
                    0.0
                };
                bh + conn
            })
            .sum();

        let mut cur_y = work_y + ((work_h - total_h) * 0.5).max(padding);
        let mut nodes = Vec::with_capacity(graph.nodes.len());

        for (band_idx, band) in bands.into_iter().enumerate() {
            let (cols, rows) = band_rows[band_idx];
            for row_idx in 0..rows {
                let start = row_idx * cols;
                let end = (start + cols).min(band.len());
                let slice = &band[start..end];
                let row_w =
                    slice.len() as f32 * node_w + slice.len().saturating_sub(1) as f32 * gap;
                let start_x = work_x + ((work_w - row_w) * 0.5).max(padding);
                for (col_idx, node) in slice.iter().enumerate() {
                    let x = start_x + col_idx as f32 * (node_w + gap);
                    nodes.push(GraphNodeBox {
                        id: node.id.clone(),
                        kind: node.kind,
                        is_center: node.id == graph.center,
                        rect: GraphRect {
                            x,
                            y: cur_y,
                            width: node_w,
                            height: node_h,
                        },
                    });
                }
                cur_y += node_h + if row_idx + 1 < rows { gap } else { 0.0 };
            }
            if band_idx + 1 < band_rows.len() {
                cur_y += connector_h;
            }
        }

        Some(GraphLayout { nodes })
    }

    /// Returns the ID of the graph node at `(x, y)` in logical pixels, or `None` (`REQ-0111`).
    pub fn hit_test_graph_at(
        &self,
        logical_width: f32,
        logical_height: f32,
        x: f32,
        y: f32,
    ) -> Option<String> {
        let layout = self.graph_layout(logical_width, logical_height)?;
        layout
            .nodes
            .into_iter()
            .find(|n| n.rect.contains(x, y))
            .map(|n| n.id)
    }

    /// Handles a pointer click at `(x, y)` in the graph, matching keyboard selection (`REQ-0102`, `REQ-0111`).
    pub fn click_graph_at(
        &mut self,
        logical_width: f32,
        logical_height: f32,
        x: f32,
        y: f32,
    ) -> Option<String> {
        let hit = self.hit_test_graph_at(logical_width, logical_height, x, y)?;
        if self
            .graph()
            .is_some_and(|g| g.nodes.iter().any(|n| n.id == hit))
        {
            self.focused_graph_node = Some(hit.clone());
            self.activate_graph_node(&hit);
        }
        Some(hit)
    }
}

fn best_directional_neighbor<F>(
    nodes: &[GraphNodeBox],
    cur_idx: usize,
    score_fn: F,
) -> Option<usize>
where
    F: Fn(f32, f32) -> Option<(f32, f32)>,
{
    let mut best: Option<(usize, (f32, f32))> = None;
    for (idx, node) in nodes.iter().enumerate() {
        if idx == cur_idx {
            continue;
        }
        let (nx, ny) = node.rect.center();
        if let Some(score) = score_fn(nx, ny) {
            let better = match best {
                None => true,
                Some((_, best_score)) => {
                    score.0 < best_score.0
                        || ((score.0 - best_score.0).abs() < 0.5 && score.1 < best_score.1)
                }
            };
            if better {
                best = Some((idx, score));
            }
        }
    }
    best.map(|(idx, _)| idx)
}
