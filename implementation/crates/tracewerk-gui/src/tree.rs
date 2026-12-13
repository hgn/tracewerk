//! Tree rows, search filtering, collapse/expand state, and scroll reveal for `ViewModel`.

use std::collections::HashSet;

use tracewerk_core::report::ReportRequirement;

use crate::model::{DRAFT_LABEL, ViewModel};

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
}

impl ViewModel {
    /// Sets the search text. An empty text shows all requirements.
    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
        if self.selected_visible() {
            self.anchor_search = self.search.clone();
            self.reveal_selected();
        }
    }

    pub(super) fn selected_visible(&self) -> bool {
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
            if self.collapsed.is_empty() {
                return rows;
            }
            let mut visible = Vec::with_capacity(rows.len());
            let mut collapsed_depth: Option<usize> = None;
            for row in rows {
                if let Some(d) = collapsed_depth {
                    if row.depth > d {
                        continue;
                    }
                    collapsed_depth = None;
                }
                let collapse_children = row.has_children && self.collapsed.contains(&row.id);
                let depth = row.depth;
                visible.push(row);
                if collapse_children {
                    collapsed_depth = Some(depth);
                }
            }
            return visible;
        }
        // A child under several parents is one requirement: keep its first row only.
        let mut seen = HashSet::new();
        rows.into_iter()
            .filter(|row| {
                (row.title.to_lowercase().contains(&query)
                    || row.id.to_lowercase().starts_with(&query))
                    && seen.insert(row.id.clone())
            })
            .collect()
    }

    pub fn collapse(&mut self, id: &str) {
        self.collapsed.insert(id.to_string());
    }

    pub fn expand(&mut self, id: &str) {
        self.collapsed.remove(id);
    }

    pub fn toggle_collapsed(&mut self, id: &str) {
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.to_string());
        }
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

    pub fn selected_row_index(&self) -> Option<usize> {
        let id = self.selected.as_deref()?;
        self.visible_rows().iter().position(|r| r.id == id)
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
            let mut queue: Vec<String> = reqs
                .iter()
                .find(|r| r.id == selected_id)
                .map(|r| r.parent_ids.clone())
                .unwrap_or_default();
            while let Some(anc) = queue.pop() {
                if !visited.insert(anc.clone()) {
                    continue;
                }
                if let Some(r) = reqs.iter().find(|r| r.id == anc) {
                    queue.extend(r.parent_ids.iter().cloned());
                }
            }
        }
        for anc in visited {
            self.collapsed.remove(&anc);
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
        let requirements = self.requirements();
        let mut rows = Vec::new();
        for root in requirements.iter().filter(|r| r.parent_ids.is_empty()) {
            let mut path = vec![root.id.as_str()];
            push_rows(requirements, root, 0, &mut path, &mut rows);
        }
        for draft in self.drafts() {
            if draft.revision_base().is_some() {
                let mut found = false;
                for row in rows.iter_mut().filter(|row| row.id == draft.id) {
                    row.draft_label = Some(DRAFT_LABEL);
                    found = true;
                }
                if found {
                    continue;
                }
            }
            rows.push(TreeRow {
                id: draft.id.clone(),
                title: draft.title.clone(),
                depth: 0,
                covered: false,
                verification_state: DRAFT_LABEL.to_lowercase(),
                status: DRAFT_LABEL.to_lowercase(),
                has_children: false,
                is_draft: true,
                draft_label: Some(DRAFT_LABEL),
            });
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
        is_draft: false,
        draft_label: None,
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
