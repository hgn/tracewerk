//! Actionable repair queue view model and location actions (`REQ-0136`, `REQ-0137`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tracewerk_core::RepairGroupBy;
use tracewerk_core::RepairItem;
use tracewerk_core::RepairLocation;
use tracewerk_core::RepairsQuery;
use tracewerk_core::query_repairs_with_workspace;

use crate::model::{Clipboard, SourceOpener, ViewModel, WorkMode};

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
pub(crate) struct RepairGroupKey {
    code: String,
    target_id: Option<String>,
    testcase: Option<String>,
}

impl RepairGroupKey {
    fn from_item(item: &RepairItem) -> Self {
        Self {
            code: item.code.clone(),
            target_id: item.target_id.clone(),
            testcase: item.testcase.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RepairItemKey {
    code: String,
    target_id: Option<String>,
    testcase: Option<String>,
    locations: Vec<(String, u32, String)>,
    raw_message: String,
}

impl RepairItemKey {
    fn from_item(item: &RepairItem) -> Self {
        Self {
            code: item.code.clone(),
            target_id: item.target_id.clone(),
            testcase: item.testcase.clone(),
            locations: item
                .locations
                .iter()
                .map(|l| (l.file.clone(), l.line, l.role.clone()))
                .collect(),
            raw_message: item.raw_message.clone(),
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
    pub unfiltered_total: usize,
    pub category_counts: BTreeMap<String, usize>,
    pub cleared_count: usize,
    pub position: Option<usize>,
    pub selected_index: Option<usize>,
    pub groups: Vec<RepairQueueGroup>,
    pub items: Vec<RepairItem>,
    pub cleared_items: Vec<RepairItem>,
    pub report_preview: Option<(String, Result<String, String>)>,
}

impl RepairQueueView {
    pub fn selected_item(&self) -> Option<&RepairItem> {
        self.selected_index.and_then(|ix| self.items.get(ix))
    }

    pub fn category_count(&self, category: &str) -> usize {
        self.category_counts.get(category).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LineContext {
    line: String,
    prev: String,
    next: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RepairQueueState {
    pub group_by: RepairGroupBy,
    pub search: String,
    pub selected_key: Option<RepairItemKey>,
    pub items: Vec<RepairItem>,
    pub item_contexts: Vec<Option<LineContext>>,
    pub category_counts: BTreeMap<String, usize>,
    pub unfiltered_total: usize,
    pub cleared_items: Vec<RepairItem>,
    pub report_preview: Option<(String, Result<String, String>)>,
}

impl RepairQueueState {
    pub fn reset(&mut self) {
        self.group_by = RepairGroupBy::CauseCategory;
        self.search.clear();
        self.selected_key = None;
        self.items.clear();
        self.item_contexts.clear();
        self.category_counts.clear();
        self.unfiltered_total = 0;
        self.cleared_items.clear();
        self.report_preview = None;
    }

    pub fn sync_for_scope(
        &mut self,
        new_items: Vec<RepairItem>,
        new_contexts: Vec<Option<LineContext>>,
    ) {
        self.cleared_items.clear();
        self.items = new_items;
        self.item_contexts = new_contexts;
        let has_selected = self.selected_key.as_ref().is_some_and(|key| {
            self.items
                .iter()
                .any(|i| &RepairItemKey::from_item(i) == key)
        });
        if !has_selected {
            self.selected_key = self.items.first().map(RepairItemKey::from_item);
        }
    }

    pub fn reconcile_after_reload(
        &mut self,
        new_items: Vec<RepairItem>,
        new_contexts: Vec<Option<LineContext>>,
    ) {
        let new_keys: BTreeSet<RepairItemKey> =
            new_items.iter().map(RepairItemKey::from_item).collect();
        let prev_selected_ix = self.selected_key.as_ref().and_then(|key| {
            self.items
                .iter()
                .position(|i| &RepairItemKey::from_item(i) == key)
        });

        let mut old_by_group: BTreeMap<RepairGroupKey, Vec<(&RepairItem, Option<&LineContext>)>> =
            BTreeMap::new();
        for (ix, old) in self.items.iter().enumerate() {
            let ctx = self.item_contexts.get(ix).and_then(Option::as_ref);
            old_by_group
                .entry(RepairGroupKey::from_item(old))
                .or_default()
                .push((old, ctx));
        }
        let mut new_by_group: BTreeMap<RepairGroupKey, Vec<(&RepairItem, Option<&LineContext>)>> =
            BTreeMap::new();
        for (ix, new) in new_items.iter().enumerate() {
            let ctx = new_contexts.get(ix).and_then(Option::as_ref);
            new_by_group
                .entry(RepairGroupKey::from_item(new))
                .or_default()
                .push((new, ctx));
        }

        let mut matched_selected: Option<RepairItemKey> = None;
        for (group_key, old_group) in old_by_group {
            let new_group = new_by_group.remove(&group_key).unwrap_or_default();
            let mut new_used = vec![false; new_group.len()];
            let mut old_unmatched = Vec::new();

            for (old, old_ctx) in old_group {
                let old_key = RepairItemKey::from_item(old);
                if let Some(pos) = new_group.iter().enumerate().position(|(ix, (n, n_ctx))| {
                    !new_used[ix]
                        && RepairItemKey::from_item(n) == old_key
                        && context_mismatch(old_ctx, *n_ctx) == 0
                }) {
                    new_used[pos] = true;
                    if self.selected_key.as_ref() == Some(&old_key) {
                        matched_selected = Some(old_key);
                    }
                } else {
                    old_unmatched.push((old, old_ctx));
                }
            }

            let remaining_new: Vec<(&RepairItem, Option<&LineContext>)> = new_group
                .iter()
                .enumerate()
                .filter(|(ix, _)| !new_used[*ix])
                .map(|(_, entry)| *entry)
                .collect();

            let mut pairs: Vec<((usize, usize, u64), usize, usize)> = Vec::new();
            for (old_ix, (old, old_ctx)) in old_unmatched.iter().enumerate() {
                for (new_ix, (new, new_ctx)) in remaining_new.iter().enumerate() {
                    pairs.push((
                        item_match_cost(old, *old_ctx, new, *new_ctx),
                        old_ix,
                        new_ix,
                    ));
                }
            }
            pairs.sort_by_key(|&(cost, old_ix, new_ix)| (cost, old_ix, new_ix));

            let mut matched_old = vec![false; old_unmatched.len()];
            let mut matched_new = vec![false; remaining_new.len()];
            for (_, old_ix, new_ix) in pairs {
                if matched_old[old_ix] || matched_new[new_ix] {
                    continue;
                }
                matched_old[old_ix] = true;
                matched_new[new_ix] = true;
                let old_key = RepairItemKey::from_item(old_unmatched[old_ix].0);
                if self.selected_key.as_ref() == Some(&old_key) {
                    matched_selected = Some(RepairItemKey::from_item(remaining_new[new_ix].0));
                }
            }

            for (old_ix, (old, _)) in old_unmatched.into_iter().enumerate() {
                if !matched_old[old_ix] {
                    let key = RepairItemKey::from_item(old);
                    if !self
                        .cleared_items
                        .iter()
                        .any(|c| RepairItemKey::from_item(c) == key)
                    {
                        self.cleared_items.push(old.clone());
                    }
                }
            }
        }

        self.items = new_items;
        self.item_contexts = new_contexts;
        if let Some(key) = matched_selected
            && new_keys.contains(&key)
        {
            self.selected_key = Some(key);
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

fn context_mismatch(old: Option<&LineContext>, new: Option<&LineContext>) -> usize {
    match (old, new) {
        (Some(o), Some(n)) => {
            usize::from(o.line != n.line)
                + usize::from(o.prev != n.prev)
                + usize::from(o.next != n.next)
        }
        (None, None) => 0,
        _ => 3,
    }
}

fn item_match_cost(
    old: &RepairItem,
    old_ctx: Option<&LineContext>,
    new: &RepairItem,
    new_ctx: Option<&LineContext>,
) -> (usize, usize, u64) {
    match (old.locations.first(), new.locations.first()) {
        (Some(o), Some(n)) => (
            usize::from(o.file != n.file),
            context_mismatch(old_ctx, new_ctx),
            u64::from(o.line.abs_diff(n.line)),
        ),
        (None, None) => (0, 0, 0),
        _ => (1, 3, u64::MAX),
    }
}

fn read_line_context(
    cache: &mut BTreeMap<String, Option<Vec<String>>>,
    item: &RepairItem,
    resolve: &impl Fn(&str) -> std::path::PathBuf,
) -> Option<LineContext> {
    let loc = item.locations.first()?;
    let line_ix = usize::try_from(loc.line.checked_sub(1)?).ok()?;
    let lines = cache
        .entry(loc.file.clone())
        .or_insert_with(|| {
            fs::read_to_string(resolve(&loc.file))
                .ok()
                .map(|s| s.lines().map(str::to_string).collect())
        })
        .as_ref()?;
    let line = lines.get(line_ix)?.trim().to_string();
    let prev = lines[..line_ix]
        .iter()
        .rev()
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string();
    let next = lines
        .get(line_ix + 1..)
        .and_then(|rest| rest.iter().map(|s| s.trim()).find(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string();
    Some(LineContext { line, prev, next })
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
                self.repair_queue.category_counts.clear();
                self.repair_queue.unfiltered_total = 0;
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
        let unfiltered_buf;
        let unfiltered_items = if self.repair_category_filter.is_some() {
            let unfiltered_query = RepairsQuery {
                search: (!search.is_empty()).then(|| search.to_string()),
                category: None,
                group_by: self.repair_queue.group_by,
                page: None,
                page_size: None,
            };
            unfiltered_buf = query_repairs_with_workspace(
                report,
                self.revision_workspace.as_ref(),
                &unfiltered_query,
            );
            unfiltered_buf.items.as_slice()
        } else {
            result.items.as_slice()
        };
        let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();
        for item in unfiltered_items {
            *category_counts.entry(item.category.clone()).or_insert(0) += 1;
        }
        self.repair_queue.unfiltered_total = unfiltered_items.len();
        self.repair_queue.category_counts = category_counts;
        let groups = build_groups(self.repair_queue.group_by, &result.items);
        let ordered_items: Vec<RepairItem> = groups.into_iter().flat_map(|g| g.items).collect();
        let mut file_cache: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();
        let resolve = |rel: &str| self.resolve_workspace_path(rel);
        let ordered_contexts: Vec<Option<LineContext>> = ordered_items
            .iter()
            .map(|item| read_line_context(&mut file_cache, item, &resolve))
            .collect();
        if preserve_scope_for_reload {
            self.repair_queue
                .reconcile_after_reload(ordered_items, ordered_contexts);
        } else {
            self.repair_queue
                .sync_for_scope(ordered_items, ordered_contexts);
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
            unfiltered_total: self.repair_queue.unfiltered_total,
            category_counts: self.repair_queue.category_counts.clone(),
            cleared_count: self.repair_queue.cleared_items.len(),
            position,
            selected_index,
            groups,
            items,
            cleared_items: self.repair_queue.cleared_items.clone(),
            report_preview: self.repair_queue.report_preview.clone(),
        })
    }

    pub fn select_repair_item(&mut self, item: &RepairItem) {
        self.repair_queue.selected_key = Some(RepairItemKey::from_item(item));
        self.repair_queue.report_preview = None;
        if let Some(id) = &item.target_id
            && self.cache.has_requirement(id)
        {
            self.selected = Some(id.clone());
        }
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
        self.repair_queue.report_preview = None;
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
        self.repair_queue.report_preview = None;
        if let Some(id) = &prev_item.target_id
            && self.cache.has_requirement(id)
        {
            self.selected = Some(id.clone());
        }
        true
    }

    pub fn can_inspect_repair_target(&self, item: &RepairItem) -> bool {
        item.target_id
            .as_deref()
            .is_some_and(|id| self.cache.has_requirement(id))
    }

    /// Opens Layered Trace focused on the requirement referenced by a repair item.
    pub fn open_repair_target_in_trace(&mut self, item: &RepairItem) -> bool {
        let Some(target_id) = item.target_id.as_deref() else {
            return false;
        };
        if !self.cache.has_requirement(target_id) {
            return false;
        }
        let target_id = target_id.to_string();
        if !self.open_work_mode(WorkMode::Trace) {
            return false;
        }
        self.select(&target_id);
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
        let result = match fs::read_to_string(&resolved) {
            Ok(text) => {
                let lines: Vec<&str> = text.lines().collect();
                let target = usize::try_from(loc.line.saturating_sub(1)).unwrap_or(0);
                let end = target.saturating_add(3).min(lines.len());
                let start = target.saturating_sub(2).min(end);
                Ok(lines[start..end]
                    .iter()
                    .enumerate()
                    .map(|(offset, line)| format!("{}: {}", start + offset + 1, line))
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            Err(err) => Err(format!("failed to read report {}: {err}", loc.file)),
        };
        let label = format!("{}:{}", loc.file.replace('\\', "/"), loc.line);
        self.repair_queue.report_preview = Some((label, result.clone()));
        result
    }

    pub fn clear_repair_report_preview(&mut self) {
        self.repair_queue.report_preview = None;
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

    pub(crate) fn resolve_workspace_path(&self, rel: &str) -> std::path::PathBuf {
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
