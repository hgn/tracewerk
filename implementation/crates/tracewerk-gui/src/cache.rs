//! In-memory analysis cache, O(1) ID index, and instrumentation counters (`REQ-0117`, `REQ-0118`, `REQ-0121`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use tracewerk_core::report::CheckReport;

use crate::model::{HealthCategory, SankeyFlow};

/// Counters used by headless tests and benchmarks to verify caching and virtualization.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheMetrics {
    pub index_builds: usize,
    pub tree_traversals: usize,
    pub category_scans: usize,
    pub sankey_calculations: usize,
    pub tree_rows_built: usize,
    pub drilldown_rows_built: usize,
    pub violation_rows_built: usize,
    pub detail_builds: usize,
    pub workspace_scans: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct CachedCategories {
    pub counts: [usize; 8],
    pub members: [Vec<usize>; 8],
    pub arch_linked_members: Vec<usize>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum TreeNodeRef {
    Requirement {
        req_idx: usize,
        depth: usize,
        has_children: bool,
        is_draft_revision: bool,
    },
    Draft {
        draft_idx: usize,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct CachedTreeOrder {
    pub entries: Vec<TreeNodeRef>,
    pub id_positions: HashMap<String, usize>,
}

#[derive(Debug, Default)]
pub(crate) struct CacheState {
    pub metrics: CacheMetrics,
    pub id_index: HashMap<String, usize>,
    pub categories: Option<CachedCategories>,
    pub sankey: Option<SankeyFlow>,
    pub tree_order: Option<Arc<CachedTreeOrder>>,
}

/// Interior-mutable, `Send + Sync + Clone` cache attached to `ViewModel`.
#[derive(Debug, Clone, Default)]
pub(crate) struct AnalysisCache {
    inner: Arc<Mutex<CacheState>>,
}

impl AnalysisCache {
    pub fn with_state<R>(&self, f: impl FnOnce(&mut CacheState) -> R) -> R {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut guard)
    }

    pub fn metrics(&self) -> CacheMetrics {
        self.with_state(|state| state.metrics.clone())
    }

    pub fn reset_metrics(&self) {
        self.with_state(|state| state.metrics = CacheMetrics::default());
    }

    pub fn reset_for_report(&self, report: Option<&CheckReport>) {
        self.with_state(|state| {
            state.id_index.clear();
            state.categories = None;
            state.sankey = None;
            state.tree_order = None;
            if let Some(report) = report {
                state.id_index.reserve(report.requirements.len());
                for (ix, req) in report.requirements.iter().enumerate() {
                    state.id_index.entry(req.id.clone()).or_insert(ix);
                }
                state.metrics.index_builds += 1;
            }
        });
    }

    pub fn invalidate_tree_order(&self) {
        self.with_state(|state| {
            state.tree_order = None;
        });
    }

    pub fn requirement_index(&self, id: &str) -> Option<usize> {
        self.with_state(|state| state.id_index.get(id).copied())
    }

    pub fn has_requirement(&self, id: &str) -> bool {
        self.with_state(|state| state.id_index.contains_key(id))
    }

    pub fn retain_known_ids<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> HashSet<String> {
        let wanted: Vec<&str> = ids.into_iter().collect();
        self.with_state(|state| {
            wanted
                .into_iter()
                .filter(|id| state.id_index.contains_key(*id))
                .map(str::to_string)
                .collect()
        })
    }

    pub fn ensure_categories(&self, report: &CheckReport) -> CachedCategories {
        self.with_state(|state| {
            if let Some(cached) = &state.categories {
                return cached.clone();
            }
            let mut counts = [0usize; 8];
            let mut members: [Vec<usize>; 8] = Default::default();
            let mut arch_linked_members = Vec::new();
            for (ix, req) in report.requirements.iter().enumerate() {
                if !req.arch_links.is_empty() {
                    arch_linked_members.push(ix);
                }
                for (cat_ix, category) in HealthCategory::ALL.into_iter().enumerate() {
                    if category.matches(req) {
                        counts[cat_ix] += 1;
                        members[cat_ix].push(ix);
                    }
                }
            }
            state.metrics.category_scans += 1;
            let cached = CachedCategories {
                counts,
                members,
                arch_linked_members,
            };
            state.categories = Some(cached.clone());
            cached
        })
    }
}
