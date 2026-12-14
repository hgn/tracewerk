//! Tree rows, search filtering, collapse/expand state, and scroll reveal for `ViewModel`.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use tracewerk_core::report::ReportRequirement;

use crate::model::cache::{CachedTreeOrder, TreeNodeRef};
use crate::model::{DRAFT_LABEL, ViewModel};
use crate::tokens::ArtifactKind;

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
    pub is_draft: bool,
    pub draft_label: Option<&'static str>,
    pub artifact_kind: ArtifactKind,
}

impl ViewModel {
    /// Sets the search text. An empty text shows all requirements.
    pub fn set_search(&mut self, text: &str) {
        if self.search == text {
            return;
        }
        let dispatch_ms = self.command_dispatch_time();
        self.search = text.to_string();
        self.cache.invalidate_tree_order();
        if self.selected_visible() {
            self.anchor_search = self.search.clone();
            self.reveal_selected();
        }
        self.commit_command_dispatch(crate::model::TimedCommand::Search, dispatch_ms);
    }

    pub(super) fn is_id_visible(&self, id: &str) -> bool {
        self.ensure_tree_order().id_positions.contains_key(id)
    }

    pub(super) fn first_visible_id(&self) -> Option<String> {
        let order = self.ensure_tree_order();
        let first = order.entries.first().copied()?;
        Some(match first {
            TreeNodeRef::Requirement { req_idx, .. } => self.requirements()[req_idx].id.clone(),
            TreeNodeRef::Draft { draft_idx } => self.drafts()[draft_idx].id.clone(),
        })
    }

    pub(super) fn selected_visible(&self) -> bool {
        self.selected
            .as_deref()
            .is_some_and(|id| self.is_id_visible(id))
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub(super) fn ensure_tree_order(&self) -> Arc<CachedTreeOrder> {
        let reqs = self.requirements();
        let drafts = self.drafts();
        let query = self.search.trim().to_lowercase();
        let draft_revision_ids: HashSet<&str> = drafts
            .iter()
            .filter(|d| d.revision_base().is_some())
            .map(|d| d.id.as_str())
            .collect();

        self.cache.with_state(|state| {
            if let Some(cached) = &state.tree_order {
                return Arc::clone(cached);
            }

            let mut entries = Vec::new();
            let mut id_positions = HashMap::new();
            let mut path = Vec::new();
            let mut seen_search = HashSet::new();

            for (req_idx, root) in reqs.iter().enumerate() {
                if !root.parent_ids.is_empty() {
                    continue;
                }
                path.clear();
                path.push(req_idx);
                push_indexed_rows(
                    reqs,
                    &state.id_index,
                    &self.collapsed,
                    &draft_revision_ids,
                    &query,
                    req_idx,
                    0,
                    &mut path,
                    &mut seen_search,
                    &mut entries,
                    &mut id_positions,
                );
            }

            for (draft_idx, draft) in drafts.iter().enumerate() {
                if draft.revision_base().is_some() && state.id_index.contains_key(&draft.id) {
                    continue;
                }
                if !query.is_empty()
                    && !draft.title.to_lowercase().contains(&query)
                    && !draft.id.to_lowercase().starts_with(&query)
                {
                    continue;
                }
                let pos = entries.len();
                entries.push(TreeNodeRef::Draft { draft_idx });
                id_positions.entry(draft.id.clone()).or_insert(pos);
            }

            state.metrics.tree_traversals += 1;
            let cached = Arc::new(CachedTreeOrder {
                entries,
                id_positions,
            });
            state.tree_order = Some(Arc::clone(&cached));
            cached
        })
    }

    fn materialize_entry(&self, entry: TreeNodeRef) -> TreeRow {
        match entry {
            TreeNodeRef::Requirement {
                req_idx,
                depth,
                has_children,
                is_draft_revision,
            } => {
                let req = &self.requirements()[req_idx];
                TreeRow {
                    id: req.id.clone(),
                    title: req.title.clone(),
                    depth,
                    covered: req.covered,
                    verification_state: req.verification_state.label().to_string(),
                    status: req.status.clone(),
                    has_children,
                    is_draft: false,
                    draft_label: is_draft_revision.then_some(DRAFT_LABEL),
                    artifact_kind: ArtifactKind::from_requirement_kind_attr(
                        req.attributes.get("kind").map(String::as_str),
                    ),
                }
            }
            TreeNodeRef::Draft { draft_idx } => {
                let draft = &self.drafts()[draft_idx];
                TreeRow {
                    id: draft.id.clone(),
                    title: draft.title.clone(),
                    depth: 0,
                    covered: false,
                    verification_state: DRAFT_LABEL.to_lowercase(),
                    status: DRAFT_LABEL.to_lowercase(),
                    has_children: false,
                    is_draft: true,
                    draft_label: Some(DRAFT_LABEL),
                    artifact_kind: ArtifactKind::Draft,
                }
            }
        }
    }

    /// Tree rows whose title contains the search text, or whose id starts with it.
    /// Case does not matter. An empty search keeps all rows.
    pub fn visible_rows(&self) -> Vec<TreeRow> {
        let total = self.visible_row_count();
        self.visible_rows_in_range(0..total)
    }

    pub fn collapse(&mut self, id: &str) {
        if self.collapsed.insert(id.to_string()) {
            self.cache.invalidate_tree_order();
        }
    }

    pub fn expand(&mut self, id: &str) {
        if self.collapsed.remove(id) {
            self.cache.invalidate_tree_order();
        }
    }

    pub fn toggle_collapsed(&mut self, id: &str) {
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.to_string());
        }
        self.cache.invalidate_tree_order();
    }

    pub fn is_collapsed(&self, id: &str) -> bool {
        self.collapsed.contains(id)
    }

    pub fn tree_scroll_offset(&self) -> usize {
        self.tree_scroll_offset
    }

    pub fn set_tree_scroll_offset(&mut self, offset: usize) {
        self.tree_scroll_offset = offset;
    }

    pub fn tree_viewport_rows(&self) -> usize {
        self.tree_viewport_rows
    }

    pub fn set_tree_viewport_rows(&mut self, rows: usize) {
        self.tree_viewport_rows = rows.max(1);
    }

    pub fn visible_row_count(&self) -> usize {
        self.ensure_tree_order().entries.len()
    }

    pub fn viewport_row_range(&self) -> Range<usize> {
        let total = self.visible_row_count();
        if total == 0 {
            return 0..0;
        }
        let offset = self.tree_scroll_offset.min(total);
        let vp = self.tree_viewport_rows.max(1);
        let start = offset.saturating_sub(1);
        let end = offset.saturating_add(vp).saturating_add(1).min(total);
        start..end
    }

    pub fn visible_rows_in_range(&self, range: Range<usize>) -> Vec<TreeRow> {
        let order = self.ensure_tree_order();
        let start = range.start.min(order.entries.len());
        let end = range.end.min(order.entries.len());
        if start >= end {
            return Vec::new();
        }
        let rows: Vec<TreeRow> = order.entries[start..end]
            .iter()
            .copied()
            .map(|entry| self.materialize_entry(entry))
            .collect();
        self.cache
            .with_state(|state| state.metrics.tree_rows_built += rows.len());
        rows
    }

    pub fn viewport_rows(&self) -> Vec<TreeRow> {
        self.visible_rows_in_range(self.viewport_row_range())
    }

    pub fn selected_row_index(&self) -> Option<usize> {
        let id = self.selected.as_deref()?;
        self.ensure_tree_order().id_positions.get(id).copied()
    }

    pub fn is_selected_row_in_view(&self) -> bool {
        let Some(idx) = self.selected_row_index() else {
            return false;
        };
        let vp = self.tree_viewport_rows.max(1);
        idx >= self.tree_scroll_offset && idx < self.tree_scroll_offset + vp
    }

    pub(super) fn reveal_selected(&mut self) {
        let Some(selected_id) = self.selected.clone() else {
            return;
        };
        let mut visited = HashSet::new();
        {
            let reqs = self.requirements();
            let mut queue: Vec<String> = self
                .cache
                .requirement_index(&selected_id)
                .and_then(|ix| reqs.get(ix))
                .map(|r| r.parent_ids.clone())
                .unwrap_or_default();
            while let Some(anc) = queue.pop() {
                if !visited.insert(anc.clone()) {
                    continue;
                }
                if let Some(r) = self
                    .cache
                    .requirement_index(&anc)
                    .and_then(|ix| reqs.get(ix))
                {
                    queue.extend(r.parent_ids.iter().cloned());
                }
            }
        }
        let mut expanded_any = false;
        for anc in visited {
            if self.collapsed.remove(&anc) {
                expanded_any = true;
            }
        }
        if expanded_any {
            self.cache.invalidate_tree_order();
        }
        if let Some(idx) = self.selected_row_index() {
            let vp = self.tree_viewport_rows.max(1);
            if idx < self.tree_scroll_offset {
                self.tree_scroll_offset = idx;
            } else if idx >= self.tree_scroll_offset + vp {
                self.tree_scroll_offset = idx + 1 - vp;
            }
        }
    }

    /// The requirement tree as flat rows. Roots have no parent. A child sits under
    /// each of its parents. A cycle stops at the repeated requirement.
    pub fn tree_rows(&self) -> Vec<TreeRow> {
        let reqs = self.requirements();
        let drafts = self.drafts();
        let draft_revision_ids: HashSet<&str> = drafts
            .iter()
            .filter(|d| d.revision_base().is_some())
            .map(|d| d.id.as_str())
            .collect();
        let empty_collapsed = HashSet::new();
        let mut entries = Vec::new();
        let mut id_positions = HashMap::new();
        let mut path = Vec::new();
        let mut seen = HashSet::new();

        self.cache.with_state(|state| {
            for (req_idx, root) in reqs.iter().enumerate() {
                if !root.parent_ids.is_empty() {
                    continue;
                }
                path.clear();
                path.push(req_idx);
                push_indexed_rows(
                    reqs,
                    &state.id_index,
                    &empty_collapsed,
                    &draft_revision_ids,
                    "",
                    req_idx,
                    0,
                    &mut path,
                    &mut seen,
                    &mut entries,
                    &mut id_positions,
                );
            }
            for (draft_idx, draft) in drafts.iter().enumerate() {
                if draft.revision_base().is_some() && state.id_index.contains_key(&draft.id) {
                    continue;
                }
                entries.push(TreeNodeRef::Draft { draft_idx });
            }
        });

        entries
            .into_iter()
            .map(|entry| self.materialize_entry(entry))
            .collect()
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

#[allow(clippy::too_many_arguments)]
fn push_indexed_rows(
    all: &[ReportRequirement],
    id_index: &HashMap<String, usize>,
    collapsed: &HashSet<String>,
    draft_revision_ids: &HashSet<&str>,
    query: &str,
    req_idx: usize,
    depth: usize,
    path: &mut Vec<usize>,
    seen_search: &mut HashSet<usize>,
    entries: &mut Vec<TreeNodeRef>,
    id_positions: &mut HashMap<String, usize>,
) {
    let req = &all[req_idx];
    let has_children = !req.child_ids.is_empty();
    let include = if query.is_empty() {
        true
    } else {
        (req.title.to_lowercase().contains(query) || req.id.to_lowercase().starts_with(query))
            && seen_search.insert(req_idx)
    };
    if include {
        let pos = entries.len();
        entries.push(TreeNodeRef::Requirement {
            req_idx,
            depth,
            has_children,
            is_draft_revision: draft_revision_ids.contains(req.id.as_str()),
        });
        id_positions.entry(req.id.clone()).or_insert(pos);
    }
    if query.is_empty() && collapsed.contains(&req.id) {
        return;
    }
    for child_id in &req.child_ids {
        let Some(&child_idx) = id_index.get(child_id.as_str()) else {
            continue;
        };
        if path.contains(&child_idx) {
            continue;
        }
        path.push(child_idx);
        push_indexed_rows(
            all,
            id_index,
            collapsed,
            draft_revision_ids,
            query,
            child_idx,
            depth + 1,
            path,
            seen_search,
            entries,
            id_positions,
        );
        path.pop();
    }
}
