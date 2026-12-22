//! Coverage matrix view model, evidence drawer, CSV export, and Repair/Trace handoff (`REQ-0140`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet};

use tracewerk_core::DEFAULT_MATRIX_COLUMNS;
use tracewerk_core::MatrixCategoryRollup;
use tracewerk_core::MatrixCell;
use tracewerk_core::MatrixLocation;
use tracewerk_core::MatrixOrder;
use tracewerk_core::MatrixQuery;
use tracewerk_core::MatrixResult;
use tracewerk_core::MatrixRow;
use tracewerk_core::UNCATEGORIZED_PATH;
use tracewerk_core::format_matrix_citation;
use tracewerk_core::query_matrix_with_workspace;
use tracewerk_core::render_matrix_csv;

use crate::model::{Clipboard, SourceOpener, ViewModel, WorkMode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageMatrixState {
    pub group: Option<String>,
    pub descendants: bool,
    pub site: Option<String>,
    pub gaps_only: bool,
    pub failed_only: bool,
    pub order: MatrixOrder,
    pub columns: Vec<String>,
    pub page: usize,
    pub page_size: usize,
    pub expanded_groups: BTreeSet<String>,
    pub drawer: Option<MatrixEvidenceDrawer>,
}

impl Default for CoverageMatrixState {
    fn default() -> Self {
        Self {
            group: None,
            descendants: true,
            site: None,
            gaps_only: false,
            failed_only: false,
            order: MatrixOrder::GapsFirst,
            columns: DEFAULT_MATRIX_COLUMNS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            page: 1,
            page_size: 50,
            expanded_groups: BTreeSet::new(),
            drawer: None,
        }
    }
}

impl CoverageMatrixState {
    pub fn to_query(&self) -> MatrixQuery {
        MatrixQuery {
            group: self.group.clone(),
            descendants: self.descendants,
            site: self.site.clone(),
            gaps_only: self.gaps_only,
            failed_only: self.failed_only,
            order: self.order,
            columns: Some(self.columns.clone()),
            page: Some(self.page),
            page_size: Some(self.page_size),
        }
    }

    pub fn to_unpaged_query(&self) -> MatrixQuery {
        MatrixQuery {
            group: self.group.clone(),
            descendants: self.descendants,
            site: self.site.clone(),
            gaps_only: self.gaps_only,
            failed_only: self.failed_only,
            order: self.order,
            columns: Some(self.columns.clone()),
            page: None,
            page_size: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageMatrixGroup {
    pub path: String,
    pub label: String,
    pub total: usize,
    pub column_totals: BTreeMap<String, usize>,
    pub gap_count: usize,
    pub failed_count: usize,
    pub ready_count: usize,
    pub expanded: bool,
    pub rows: Vec<MatrixRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixEvidenceDrawer {
    pub id: String,
    pub title: String,
    pub column: String,
    pub readiness: String,
    pub cell: MatrixCell,
    pub arch: MatrixCell,
    pub impl_cell: MatrixCell,
    pub ver_link: MatrixCell,
    pub junit_run: MatrixCell,
    pub citation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageMatrixView {
    pub scoped_count: usize,
    pub page: usize,
    pub page_size: usize,
    pub total_pages: usize,
    pub columns: Vec<String>,
    pub column_totals: BTreeMap<String, usize>,
    /// Totals over all columns, independent of which table columns are shown.
    pub header_totals: BTreeMap<String, usize>,
    pub category_rollups: Vec<MatrixCategoryRollup>,
    pub groups: Vec<CoverageMatrixGroup>,
    pub rows: Vec<MatrixRow>,
    pub drawer: Option<MatrixEvidenceDrawer>,
    pub has_categories: bool,
    pub available_sites: Vec<String>,
    pub group_filter: Option<String>,
    pub descendants: bool,
    pub site_filter: Option<String>,
    pub gaps_only: bool,
    pub failed_only: bool,
    pub order: MatrixOrder,
}

fn cell_for_column(row: &MatrixRow, column: &str) -> Option<MatrixCell> {
    match column {
        "arch" => Some(row.arch.clone()),
        "impl" => Some(row.impl_cell.clone()),
        "ver_link" => Some(row.ver_link.clone()),
        "junit_run" => Some(row.junit_run.clone()),
        _ => None,
    }
}

fn preferred_citation(id: &str, column: &str, cell: &MatrixCell) -> Option<String> {
    let loc = cell
        .locations
        .iter()
        .find(|l| l.editability == "editable")
        .or_else(|| cell.locations.first())?;
    Some(format_matrix_citation(id, column, loc))
}

impl ViewModel {
    fn current_matrix_result(&self) -> Option<MatrixResult> {
        let report = self.report.as_ref()?;
        let query = self.coverage_matrix.to_query();
        Some(query_matrix_with_workspace(
            report,
            self.revision_workspace.as_ref(),
            &query,
        ))
    }

    pub fn coverage_matrix_view(&self) -> Option<CoverageMatrixView> {
        let report = self.report.as_ref()?;
        let result = self.current_matrix_result()?;
        let mut header_query = self.coverage_matrix.to_query();
        header_query.columns = None;
        header_query.page = Some(1);
        let header_totals =
            query_matrix_with_workspace(report, self.revision_workspace.as_ref(), &header_query)
                .column_totals;
        let mut available_sites = BTreeSet::new();
        for req in &report.requirements {
            if let Some(group) = req
                .attributes
                .get("group")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                && let Some(site) = group
                    .split(':')
                    .nth(2)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                available_sites.insert(site.to_string());
            }
        }
        let total_pages = if result.scoped_count == 0 {
            1
        } else {
            result.scoped_count.div_ceil(result.page_size.max(1))
        };

        let mut rows_by_category: BTreeMap<String, Vec<MatrixRow>> = BTreeMap::new();
        if result
            .category_rollups
            .iter()
            .any(|r| self.coverage_matrix.expanded_groups.contains(&r.path))
        {
            let unpaged_query = self.coverage_matrix.to_unpaged_query();
            let unpaged = query_matrix_with_workspace(
                report,
                self.revision_workspace.as_ref(),
                &unpaged_query,
            );
            for row in unpaged.rows {
                let category = row
                    .group
                    .clone()
                    .unwrap_or_else(|| UNCATEGORIZED_PATH.to_string());
                rows_by_category.entry(category).or_default().push(row);
            }
        }

        let groups = result
            .category_rollups
            .iter()
            .map(|rollup| {
                let expanded = self.coverage_matrix.expanded_groups.contains(&rollup.path);
                // An expanded group lists all matching rows in scope for its exact category.
                let group_rows = if expanded {
                    rows_by_category.remove(&rollup.path).unwrap_or_default()
                } else {
                    Vec::new()
                };
                CoverageMatrixGroup {
                    path: rollup.path.clone(),
                    label: rollup.label.clone(),
                    total: rollup.total,
                    column_totals: rollup.column_totals.clone(),
                    gap_count: rollup.gap_count,
                    failed_count: rollup.failed_count,
                    ready_count: rollup.ready_count,
                    expanded,
                    rows: group_rows,
                }
            })
            .collect();

        Some(CoverageMatrixView {
            scoped_count: result.scoped_count,
            page: result.page,
            page_size: result.page_size,
            total_pages,
            columns: result.columns,
            column_totals: result.column_totals,
            header_totals,
            category_rollups: result.category_rollups,
            groups,
            rows: result.rows,
            drawer: self.coverage_matrix.drawer.clone(),
            has_categories: self.has_categories(),
            available_sites: available_sites.into_iter().collect(),
            group_filter: self.coverage_matrix.group.clone(),
            descendants: self.coverage_matrix.descendants,
            site_filter: self.coverage_matrix.site.clone(),
            gaps_only: self.coverage_matrix.gaps_only,
            failed_only: self.coverage_matrix.failed_only,
            order: self.coverage_matrix.order,
        })
    }

    pub fn set_matrix_group(&mut self, group: Option<String>, descendants: bool) {
        self.coverage_matrix.group = group;
        self.coverage_matrix.descendants = descendants;
        self.coverage_matrix.page = 1;
    }

    pub fn set_matrix_site(&mut self, site: Option<String>) {
        self.coverage_matrix.site = site.and_then(|s| {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });
        self.coverage_matrix.page = 1;
    }

    pub fn set_matrix_order(&mut self, order: MatrixOrder) {
        self.coverage_matrix.order = order;
        self.coverage_matrix.page = 1;
    }

    pub fn toggle_matrix_column(&mut self, col: &str) -> bool {
        if !DEFAULT_MATRIX_COLUMNS.contains(&col) {
            return false;
        }
        if let Some(pos) = self.coverage_matrix.columns.iter().position(|c| c == col) {
            if self.coverage_matrix.columns.len() <= 1 {
                return false;
            }
            self.coverage_matrix.columns.remove(pos);
        } else {
            let mut next = Vec::new();
            for default_col in DEFAULT_MATRIX_COLUMNS {
                if default_col == col
                    || self
                        .coverage_matrix
                        .columns
                        .iter()
                        .any(|c| c == default_col)
                {
                    next.push(default_col.to_string());
                }
            }
            self.coverage_matrix.columns = next;
        }
        true
    }

    pub fn set_matrix_columns(&mut self, columns: Vec<String>) -> bool {
        let filtered: Vec<String> = columns
            .into_iter()
            .filter(|c| DEFAULT_MATRIX_COLUMNS.contains(&c.as_str()))
            .collect();
        if filtered.is_empty() {
            return false;
        }
        self.coverage_matrix.columns = filtered;
        true
    }

    pub fn toggle_matrix_gaps_only(&mut self) {
        self.coverage_matrix.gaps_only = !self.coverage_matrix.gaps_only;
        self.coverage_matrix.page = 1;
    }

    pub fn set_matrix_gaps_only(&mut self, gaps_only: bool) {
        self.coverage_matrix.gaps_only = gaps_only;
        self.coverage_matrix.page = 1;
    }

    pub fn toggle_matrix_failed_only(&mut self) {
        self.coverage_matrix.failed_only = !self.coverage_matrix.failed_only;
        self.coverage_matrix.page = 1;
    }

    pub fn set_matrix_failed_only(&mut self, failed_only: bool) {
        self.coverage_matrix.failed_only = failed_only;
        self.coverage_matrix.page = 1;
    }

    pub fn set_matrix_page(&mut self, page: usize) {
        self.coverage_matrix.page = page.max(1);
    }

    pub fn set_matrix_page_size(&mut self, page_size: usize) {
        self.coverage_matrix.page_size = page_size.max(1);
        self.coverage_matrix.page = 1;
    }

    pub fn toggle_matrix_group_expanded(&mut self, path: &str) {
        if !self.coverage_matrix.expanded_groups.remove(path) {
            self.coverage_matrix
                .expanded_groups
                .insert(path.to_string());
        }
    }

    pub fn expand_matrix_group(&mut self, path: &str) {
        self.coverage_matrix
            .expanded_groups
            .insert(path.to_string());
    }

    pub fn collapse_matrix_group(&mut self, path: &str) {
        self.coverage_matrix.expanded_groups.remove(path);
    }

    pub fn open_matrix_cell(&mut self, id: &str, column: &str) -> bool {
        let Some(report) = self.report.as_ref() else {
            return false;
        };
        let query = self.coverage_matrix.to_unpaged_query();
        let result = query_matrix_with_workspace(report, self.revision_workspace.as_ref(), &query);
        let Some(row) = result.rows.iter().find(|r| r.id == id) else {
            return false;
        };
        let Some(cell) = cell_for_column(row, column) else {
            return false;
        };
        let citation = preferred_citation(&row.id, column, &cell);
        self.coverage_matrix.drawer = Some(MatrixEvidenceDrawer {
            id: row.id.clone(),
            title: row.title.clone(),
            column: column.to_string(),
            readiness: row.readiness.clone(),
            cell,
            arch: row.arch.clone(),
            impl_cell: row.impl_cell.clone(),
            ver_link: row.ver_link.clone(),
            junit_run: row.junit_run.clone(),
            citation,
        });
        self.select(id);
        true
    }

    pub fn close_matrix_drawer(&mut self) {
        self.coverage_matrix.drawer = None;
    }

    pub fn copy_matrix_citation(&self, clipboard: &mut dyn Clipboard) -> Option<String> {
        let drawer = self.coverage_matrix.drawer.as_ref()?;
        let citation = drawer
            .citation
            .clone()
            .unwrap_or_else(|| format!("{} [{}] {}", drawer.id, drawer.column, drawer.readiness));
        clipboard.write(&citation).ok()?;
        Some(citation)
    }

    pub fn open_matrix_location(
        &self,
        loc: &MatrixLocation,
        opener: &mut dyn SourceOpener,
    ) -> Result<(), String> {
        if loc.editability != "editable" {
            return Err("Generated report locations are read-only.".to_string());
        }
        let resolved = self.resolve_workspace_path(&loc.file);
        opener.open(&resolved, loc.line)
    }

    pub fn export_matrix_csv(&self) -> Option<String> {
        let report = self.report.as_ref()?;
        let query = self.coverage_matrix.to_unpaged_query();
        let result = query_matrix_with_workspace(report, self.revision_workspace.as_ref(), &query);
        Some(render_matrix_csv(&result))
    }

    pub fn open_repair_from_matrix_drawer(&mut self) -> bool {
        let Some(id) = self.coverage_matrix.drawer.as_ref().map(|d| d.id.clone()) else {
            return false;
        };
        if !self.cache.has_requirement(&id) {
            return false;
        }
        if !self.open_work_mode(WorkMode::Repair) {
            return false;
        }
        let mut item = self
            .repair_queue
            .items
            .iter()
            .find(|i| i.target_id.as_deref() == Some(id.as_str()))
            .cloned();
        if item.is_none()
            && (!self.repair_queue.search.is_empty() || self.repair_category_filter.is_some())
        {
            self.repair_queue.search.clear();
            self.repair_category_filter = None;
            self.refresh_repair_queue(false);
            item = self
                .repair_queue
                .items
                .iter()
                .find(|i| i.target_id.as_deref() == Some(id.as_str()))
                .cloned();
        }
        if let Some(item) = item {
            self.select_repair_item(&item);
        } else {
            self.select(&id);
        }
        true
    }

    pub fn open_trace_from_matrix_drawer(&mut self) -> bool {
        let Some(id) = self.coverage_matrix.drawer.as_ref().map(|d| d.id.clone()) else {
            return false;
        };
        if !self.cache.has_requirement(&id) {
            return false;
        }
        if !self.open_work_mode(WorkMode::Trace) {
            return false;
        }
        self.select(&id);
        self.layered_trace.focused_card_id = Some(id.clone());
        self.layered_trace.detail_card_id = Some(id);
        true
    }
}
