//! Actionable repair queue view model and location actions (`REQ-0136`, `REQ-0137`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tracewerk_core::RepairGroupBy;
use tracewerk_core::RepairItem;
use tracewerk_core::RepairLocation;
use tracewerk_core::RepairsQuery;
use tracewerk_core::query_repairs_with_workspace;

use crate::model::{Clipboard, SourceOpener, ViewModel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairLocationAction {
    OpenInEditor,
    InspectReport,
    CopyPath,
}

impl RepairLocationAction {
    pub fn for_location(loc: &RepairLocation) -> Vec<Self> {
        if loc.editability == "generated" {
            vec![Self::InspectReport, Self::CopyPath]
        } else {
            vec![Self::OpenInEditor, Self::CopyPath]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RepairItemKey {
    code: String,
    target_id: Option<String>,
    testcase: Option<String>,
}

impl RepairItemKey {
    fn from_item(item: &RepairItem) -> Self {
        Self {
            code: item.code.clone(),
            target_id: item.target_id.clone(),
            testcase: item.testcase.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairQueueGroup {
    pub key: String,
    pub label: String,
    pub items: Vec<RepairItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairQueueView {
    pub group_by: RepairGroupBy,
    pub category_filter: Option<String>,
    pub search: Option<String>,
    pub total_items: usize,
    pub cleared_count: usize,
    pub position: Option<usize>,
    pub selected_index: Option<usize>,
    pub groups: Vec<RepairQueueGroup>,
    pub items: Vec<RepairItem>,
    pub cleared_items: Vec<RepairItem>,
}

impl RepairQueueView {
    pub fn selected_item(&self) -> Option<&RepairItem> {
        self.selected_index.and_then(|ix| self.items.get(ix))
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RepairQueueState {
    pub group_by: RepairGroupBy,
    pub search: String,
    pub selected_key: Option<RepairItemKey>,
    pub items: Vec<RepairItem>,
    pub cleared_items: Vec<RepairItem>,
}

impl RepairQueueState {
    pub fn reset(&mut self) {
        self.group_by = RepairGroupBy::CauseCategory;
        self.search.clear();
        self.selected_key = None;
        self.items.clear();
        self.cleared_items.clear();
    }

    pub fn sync_for_scope(&mut self, new_items: Vec<RepairItem>) {
        self.cleared_items.clear();
        self.items = new_items;
        let has_selected = self.selected_key.as_ref().is_some_and(|key| {
            self.items
                .iter()
                .any(|i| &RepairItemKey::from_item(i) == key)
        });
        if !has_selected {
            self.selected_key = self.items.first().map(RepairItemKey::from_item);
        }
    }

    pub fn reconcile_after_reload(&mut self, new_items: Vec<RepairItem>) {
        let new_keys: BTreeSet<RepairItemKey> =
            new_items.iter().map(RepairItemKey::from_item).collect();
        let prev_selected_ix = self.selected_key.as_ref().and_then(|key| {
            self.items
                .iter()
                .position(|i| &RepairItemKey::from_item(i) == key)
        });

        for old in &self.items {
            let key = RepairItemKey::from_item(old);
            if !new_keys.contains(&key)
                && !self
                    .cleared_items
                    .iter()
                    .any(|c| RepairItemKey::from_item(c) == key)
            {
                self.cleared_items.push(old.clone());
            }
        }

        self.items = new_items;
        if let Some(key) = &self.selected_key
            && new_keys.contains(key)
        {
            return;
        }
        if self.items.is_empty() {
            self.selected_key = None;
        } else {
            let next_ix = prev_selected_ix
                .unwrap_or(0)
                .min(self.items.len().saturating_sub(1));
            self.selected_key = Some(RepairItemKey::from_item(&self.items[next_ix]));
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        let key = self.selected_key.as_ref()?;
        self.items
            .iter()
            .position(|i| &RepairItemKey::from_item(i) == key)
            .or_else(|| (!self.items.is_empty()).then_some(0))
    }
}

fn group_label(group_by: RepairGroupBy, key: &str) -> String {
    match group_by {
        RepairGroupBy::CauseCategory => match key {
            "failed" => "Failed tests".to_string(),
            "skipped" => "Skipped tests".to_string(),
            "missing_evidence" => "Missing evidence".to_string(),
            "structural_finding" => "Structural findings".to_string(),
            other => other.to_string(),
        },
        RepairGroupBy::Source => key.to_string(),
    }
}

fn build_groups(group_by: RepairGroupBy, items: &[RepairItem]) -> Vec<RepairQueueGroup> {
    let mut grouped: BTreeMap<String, Vec<RepairItem>> = BTreeMap::new();
    for item in items {
        let key = match group_by {
            RepairGroupBy::CauseCategory => item.category.clone(),
            RepairGroupBy::Source => item
                .locations
                .first()
                .map_or_else(|| "workspace".to_string(), |l| l.file.clone()),
        };
        grouped.entry(key).or_default().push(item.clone());
    }
    grouped
        .into_iter()
        .map(|(key, group_items)| RepairQueueGroup {
            label: group_label(group_by, &key),
            key,
            items: group_items,
        })
        .collect()
}

impl ViewModel {
    pub(crate) fn refresh_repair_queue(&mut self, preserve_scope_for_reload: bool) {
        let Some(report) = self.report.as_ref() else {
            if !preserve_scope_for_reload {
                self.repair_queue.reset();
            } else {
                self.repair_queue.items.clear();
            }
            return;
        };
        let search = self.repair_queue.search.trim();
        let query = RepairsQuery {
            search: (!search.is_empty()).then(|| search.to_string()),
            category: self.repair_category_filter.clone(),
            group_by: self.repair_queue.group_by,
            page: None,
            page_size: None,
        };
        let result = query_repairs_with_workspace(report, self.revision_workspace.as_ref(), &query);
        if preserve_scope_for_reload {
            self.repair_queue.reconcile_after_reload(result.items);
        } else {
            self.repair_queue.sync_for_scope(result.items);
        }
    }

    pub fn repair_group_by(&self) -> RepairGroupBy {
        self.repair_queue.group_by
    }

    pub fn set_repair_group_by(&mut self, group_by: RepairGroupBy) {
        self.repair_queue.group_by = group_by;
        self.refresh_repair_queue(false);
    }

    pub fn repair_search(&self) -> &str {
        &self.repair_queue.search
    }

    pub fn set_repair_search(&mut self, search: Option<&str>) {
        self.repair_queue.search = search.unwrap_or("").to_string();
        self.refresh_repair_queue(false);
    }

    pub fn repair_queue_view(&self) -> Option<RepairQueueView> {
        self.report.as_ref()?;
        let items = self.repair_queue.items.clone();
        let selected_index = self.repair_queue.selected_index();
        let position = selected_index.map(|ix| ix + 1);
        let search = self.repair_queue.search.trim();
        let groups = build_groups(self.repair_queue.group_by, &items);
        Some(RepairQueueView {
            group_by: self.repair_queue.group_by,
            category_filter: self.repair_category_filter.clone(),
            search: (!search.is_empty()).then(|| search.to_string()),
            total_items: items.len(),
            cleared_count: self.repair_queue.cleared_items.len(),
            position,
            selected_index,
            groups,
            items,
            cleared_items: self.repair_queue.cleared_items.clone(),
        })
    }

    pub fn repair_next(&mut self) -> bool {
        let Some(ix) = self.repair_queue.selected_index() else {
            return false;
        };
        if ix + 1 >= self.repair_queue.items.len() {
            return false;
        }
        let next_item = &self.repair_queue.items[ix + 1];
        self.repair_queue.selected_key = Some(RepairItemKey::from_item(next_item));
        if let Some(id) = &next_item.target_id
            && self.cache.has_requirement(id)
        {
            self.selected = Some(id.clone());
        }
        true
    }

    pub fn repair_prev(&mut self) -> bool {
        let Some(ix) = self.repair_queue.selected_index() else {
            return false;
        };
        if ix == 0 {
            return false;
        }
        let prev_item = &self.repair_queue.items[ix - 1];
        self.repair_queue.selected_key = Some(RepairItemKey::from_item(prev_item));
        if let Some(id) = &prev_item.target_id
            && self.cache.has_requirement(id)
        {
            self.selected = Some(id.clone());
        }
        true
    }

    pub fn repair_location_actions(loc: &RepairLocation) -> Vec<RepairLocationAction> {
        RepairLocationAction::for_location(loc)
    }

    pub fn open_repair_location(
        &mut self,
        loc: &RepairLocation,
        opener: &mut dyn SourceOpener,
    ) -> Result<(), String> {
        if loc.editability != "editable" {
            return Err(
                "Generated report locations are read-only; use Inspect report instead.".to_string(),
            );
        }
        let resolved = self.resolve_workspace_path(&loc.file);
        opener.open(&resolved, loc.line)
    }

    pub fn inspect_repair_report(&mut self, loc: &RepairLocation) -> Result<String, String> {
        let resolved = self.resolve_workspace_path(&loc.file);
        let text = fs::read_to_string(&resolved)
            .map_err(|err| format!("failed to read report {}: {err}", loc.file))?;
        let lines: Vec<&str> = text.lines().collect();
        let target = usize::try_from(loc.line.saturating_sub(1)).unwrap_or(0);
        let start = target.saturating_sub(2);
        let end = (target + 3).min(lines.len());
        let snippet = lines[start..end]
            .iter()
            .enumerate()
            .map(|(offset, line)| format!("{}: {}", start + offset + 1, line))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(snippet)
    }

    pub fn copy_repair_location(
        &mut self,
        loc: &RepairLocation,
        clipboard: &mut dyn Clipboard,
    ) -> Result<String, String> {
        let text = format!("{}:{}", loc.file.replace('\\', "/"), loc.line);
        clipboard.write(&text)?;
        Ok(text)
    }

    fn resolve_workspace_path(&self, rel: &str) -> std::path::PathBuf {
        let rel_path = Path::new(rel);
        if rel_path.is_absolute() {
            return rel_path.to_path_buf();
        }
        match self.manifest_path.as_deref().and_then(Path::parent) {
            Some(root) if !root.as_os_str().is_empty() => root.join(rel_path),
            _ => rel_path.to_path_buf(),
        }
    }
}
