//! Headless category browsing state and core facade delegation (`REQ-0132`).

use std::collections::BTreeSet;

use tracewerk_core::CategoriesResult;
use tracewerk_core::CategoryBranch;
use tracewerk_core::CategoryQuery;
use tracewerk_core::query_categories;

use crate::model::ViewModel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowseMode {
    #[default]
    Categories,
    Refinements,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CategoryBrowseState {
    pub browse_mode: BrowseMode,
    pub expanded_categories: BTreeSet<String>,
    pub selected_category: Option<String>,
    pub include_descendants: bool,
    pub search: String,
    pub health_filter: Option<String>,
    pub kind_filter: Option<String>,
    pub page: usize,
    pub page_size: usize,
}

impl Default for CategoryBrowseState {
    fn default() -> Self {
        Self {
            browse_mode: BrowseMode::Categories,
            expanded_categories: BTreeSet::new(),
            selected_category: None,
            include_descendants: false,
            search: String::new(),
            health_filter: None,
            kind_filter: None,
            page: 1,
            page_size: 25,
        }
    }
}

impl ViewModel {
    pub fn has_categories(&self) -> bool {
        let Some(report) = self.report.as_ref() else {
            return false;
        };
        report.requirements.iter().any(|r| {
            r.attributes
                .get("group")
                .is_some_and(|g| !g.trim().is_empty())
        })
    }

    pub fn browse_mode(&self) -> BrowseMode {
        if !self.has_categories() {
            BrowseMode::Refinements
        } else {
            self.category_browse.browse_mode
        }
    }

    pub fn set_browse_mode(&mut self, mode: BrowseMode) {
        if self.has_categories() {
            self.category_browse.browse_mode = mode;
        } else {
            self.category_browse.browse_mode = BrowseMode::Refinements;
        }
    }

    pub fn category_branches(&self) -> Vec<CategoryBranch> {
        let Some(report) = self.report.as_ref() else {
            return Vec::new();
        };
        query_categories(report, &self.manifest_groups, &CategoryQuery::default()).branches
    }

    pub fn is_category_expanded(&self, path: &str) -> bool {
        self.category_browse.expanded_categories.contains(path)
    }

    pub fn toggle_category_expanded(&mut self, path: &str) {
        if !self.category_browse.expanded_categories.remove(path) {
            self.category_browse
                .expanded_categories
                .insert(path.to_string());
        }
    }

    pub fn expand_category(&mut self, path: &str) {
        self.category_browse
            .expanded_categories
            .insert(path.to_string());
    }

    pub fn collapse_category(&mut self, path: &str) {
        self.category_browse.expanded_categories.remove(path);
    }

    pub fn selected_category(&self) -> Option<&str> {
        self.category_browse.selected_category.as_deref()
    }

    pub fn select_category(&mut self, path: Option<&str>) {
        self.category_browse.selected_category = path.map(str::to_string);
        self.category_browse.page = 1;
    }

    pub fn category_include_descendants(&self) -> bool {
        self.category_browse.include_descendants
    }

    pub fn set_category_include_descendants(&mut self, include: bool) {
        self.category_browse.include_descendants = include;
        self.category_browse.page = 1;
    }

    pub fn category_search(&self) -> &str {
        &self.category_browse.search
    }

    pub fn set_category_search(&mut self, search: &str) {
        self.category_browse.search = search.to_string();
        self.category_browse.page = 1;
    }

    pub fn category_health_filter(&self) -> Option<&str> {
        self.category_browse.health_filter.as_deref()
    }

    pub fn set_category_health_filter(&mut self, health: Option<&str>) {
        self.category_browse.health_filter = health
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.category_browse.page = 1;
    }

    pub fn category_kind_filter(&self) -> Option<&str> {
        self.category_browse.kind_filter.as_deref()
    }

    pub fn set_category_kind_filter(&mut self, kind: Option<&str>) {
        self.category_browse.kind_filter = kind
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.category_browse.page = 1;
    }

    pub fn category_table_page(&self) -> usize {
        self.category_browse.page
    }

    pub fn set_category_table_page(&mut self, page: usize) {
        self.category_browse.page = page.max(1);
    }

    pub fn category_table_page_size(&self) -> usize {
        self.category_browse.page_size
    }

    pub fn set_category_table_page_size(&mut self, page_size: usize) {
        self.category_browse.page_size = page_size.max(1);
        self.category_browse.page = 1;
    }

    pub fn category_view(&self) -> CategoriesResult {
        let Some(report) = self.report.as_ref() else {
            return CategoriesResult {
                grouped: false,
                branches: Vec::new(),
                total_rows: 0,
                page: self.category_browse.page.max(1),
                page_size: self.category_browse.page_size.max(1),
                rows: Vec::new(),
            };
        };
        let query = CategoryQuery {
            group: self.category_browse.selected_category.clone(),
            descendants: self.category_browse.include_descendants,
            search: (!self.category_browse.search.trim().is_empty())
                .then(|| self.category_browse.search.clone()),
            health: self.category_browse.health_filter.clone(),
            kind: self.category_browse.kind_filter.clone(),
            page: Some(self.category_browse.page.max(1)),
            page_size: Some(self.category_browse.page_size.max(1)),
        };
        query_categories(report, &self.manifest_groups, &query)
    }

    /// Opens the refinement/trace view focused on the current selection while
    /// preserving the active category browsing state for `back()`.
    pub fn trace_selected(&mut self) {
        let Some(current) = self.selected.clone() else {
            return;
        };
        let dispatch_ms = self.command_dispatch_time();
        self.with_command_scope(|this| {
            let saved = if this.selected_visible() {
                this.search.clone()
            } else {
                this.anchor_search.clone()
            };
            this.history.push((current.clone(), saved));
            this.category_history.push(this.category_browse.clone());
            this.nav_order
                .push(crate::model::work_modes::NavOrigin::Selection);
            this.overview_shown = false;
            this.selected_link = None;
            this.focused_graph_node = Some(current);
            this.set_browse_mode(BrowseMode::Refinements);
            this.reveal_selected();
        });
        self.commit_command_dispatch(crate::model::TimedCommand::Select, dispatch_ms);
    }
}
