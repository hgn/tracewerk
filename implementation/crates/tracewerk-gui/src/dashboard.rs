//! Dashboard health categories, workspace state, and category drilldown types.

use tracewerk_core::report::ReportRequirement;

use crate::model::paging::{DRILLDOWN_PAGE_SIZE, page_bounds};
use crate::model::{ActiveView, DashboardTask, PageInfo, TaskEntry, ViewModel};
use crate::tokens::ArtifactKind;

/// The 8 health categories shown on the workspace dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HealthCategory {
    Covered,
    Uncovered,
    Failed,
    Unverified,
    Skipped,
    StaticOnly,
    Waived,
    Deprecated,
}

impl HealthCategory {
    pub const ALL: [HealthCategory; 8] = [
        HealthCategory::Covered,
        HealthCategory::Uncovered,
        HealthCategory::Failed,
        HealthCategory::Unverified,
        HealthCategory::Skipped,
        HealthCategory::StaticOnly,
        HealthCategory::Waived,
        HealthCategory::Deprecated,
    ];

    pub fn key(self) -> &'static str {
        match self {
            HealthCategory::Covered => "covered",
            HealthCategory::Uncovered => "uncovered",
            HealthCategory::Failed => "failed",
            HealthCategory::Unverified => "unverified",
            HealthCategory::Skipped => "skipped",
            HealthCategory::StaticOnly => "static_only",
            HealthCategory::Waived => "waived",
            HealthCategory::Deprecated => "deprecated",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HealthCategory::Covered => "Covered",
            HealthCategory::Uncovered => "Uncovered",
            HealthCategory::Failed => "Failed",
            HealthCategory::Unverified => "Unverified",
            HealthCategory::Skipped => "Skipped",
            HealthCategory::StaticOnly => "Static only",
            HealthCategory::Waived => "Waived",
            HealthCategory::Deprecated => "Deprecated",
        }
    }

    pub fn matches(self, req: &ReportRequirement) -> bool {
        let state = req.verification_state.label();
        match self {
            HealthCategory::Covered => req.covered,
            HealthCategory::Uncovered => !req.covered && req.status != "deprecated",
            HealthCategory::Failed => state == "failed",
            HealthCategory::Unverified => state == "unverified",
            HealthCategory::Skipped => state == "skipped",
            HealthCategory::StaticOnly => state == "static_only",
            HealthCategory::Waived => state == "waived",
            HealthCategory::Deprecated => state == "deprecated",
        }
    }
}

/// High-level workspace lifecycle state for the dashboard and toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceState {
    NoWorkspace,
    Ready,
    Error,
}

/// One category entry on the dashboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryEntry {
    pub category: HealthCategory,
    pub label: &'static str,
    pub count: usize,
    pub artifact_kind: ArtifactKind,
}

/// Workspace health summary shown on the dashboard.
#[derive(Debug, Clone, PartialEq)]
pub struct Dashboard {
    pub total: usize,
    pub covered: usize,
    pub uncovered: usize,
    pub coverage_percent: f64,
    pub categories: Vec<CategoryEntry>,
    pub tasks: Vec<TaskEntry>,
    pub resume: Option<TaskEntry>,
}

impl Dashboard {
    pub fn count(&self, category: HealthCategory) -> usize {
        self.categories
            .iter()
            .find(|c| c.category == category)
            .map_or(0, |c| c.count)
    }
}

/// One requirement row inside a category drilldown list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryItem {
    pub id: String,
    pub title: String,
    pub covered: bool,
    pub verification_state: String,
    pub artifact_kind: ArtifactKind,
}

/// The drilldown list for a selected dashboard health category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryDrilldown {
    pub category: HealthCategory,
    pub label: &'static str,
    pub count: usize,
    pub page: PageInfo,
    pub items: Vec<CategoryItem>,
    pub empty_message: Option<&'static str>,
}

impl ViewModel {
    pub fn workspace_state(&self) -> WorkspaceState {
        if self.manifest_path().is_none() {
            WorkspaceState::NoWorkspace
        } else if self.report().is_some() {
            WorkspaceState::Ready
        } else {
            WorkspaceState::Error
        }
    }

    pub fn no_workspace_message(&self) -> Option<&'static str> {
        (self.workspace_state() == WorkspaceState::NoWorkspace).then_some("No workspace open")
    }

    pub fn can_open(&self) -> bool {
        true
    }

    pub fn can_reload(&self) -> bool {
        self.manifest_path().is_some()
    }

    pub fn handle_ctrl_r(&mut self) {
        if self.can_reload() {
            self.reload();
        }
    }

    pub fn dashboard(&self) -> Option<Dashboard> {
        let report = self.report()?;
        let summary = &report.summary;
        let cached = self.cache.ensure_categories(report);
        let categories = HealthCategory::ALL
            .into_iter()
            .enumerate()
            .map(|(ix, category)| {
                let count = match category {
                    HealthCategory::Covered => summary.covered,
                    HealthCategory::Uncovered => summary.uncovered,
                    _ => cached.counts[ix],
                };
                CategoryEntry {
                    category,
                    label: category.label(),
                    count,
                    artifact_kind: ArtifactKind::Req,
                }
            })
            .collect();
        let tasks = DashboardTask::ALL
            .into_iter()
            .map(|task| TaskEntry {
                task,
                label: task.label(),
            })
            .collect();
        let resume = self.last_task_context().map(|ctx| TaskEntry {
            task: ctx.task,
            label: ctx.task.label(),
        });
        Some(Dashboard {
            total: summary.total,
            covered: summary.covered,
            uncovered: summary.uncovered,
            coverage_percent: summary.coverage_percent,
            categories,
            tasks,
            resume,
        })
    }

    pub fn dashboard_shown(&self) -> bool {
        self.report().is_some()
            && (self.overview_shown() || (!self.exploring_tree && self.selected_id().is_none()))
    }

    pub fn show_dashboard(&mut self) {
        if self.active_task().is_some() && self.active_view() != ActiveView::Dashboard {
            self.capture_task_context();
        }
        self.set_active_category(None);
        self.show_overview();
    }

    pub fn activate_category(&mut self, category: HealthCategory) {
        if self.report().is_none() {
            return;
        }
        self.category_page = 0;
        self.set_active_category(Some(category));
    }

    pub fn open_category(&mut self, category: HealthCategory) -> Option<CategoryDrilldown> {
        self.report()?;
        let changed = self.active_category() != Some(category) || self.category_page != 0;
        let dispatch_ms = self.command_dispatch_time();
        self.activate_category(category);
        if changed {
            self.commit_command_dispatch(crate::model::TimedCommand::Drilldown, dispatch_ms);
        }
        self.category_drilldown()
    }

    pub fn close_category(&mut self) {
        self.category_page = 0;
        self.set_active_category(None);
    }

    pub fn category_drilldown(&self) -> Option<CategoryDrilldown> {
        let category = self.active_category()?;
        let report = self.report()?;
        let cached = self.cache.ensure_categories(report);
        let cat_ix = HealthCategory::ALL
            .iter()
            .position(|&c| c == category)
            .unwrap_or(0);
        let member_indices = &cached.members[cat_ix];
        let count = member_indices.len();
        let (page, start, end) = page_bounds(count, self.category_page, DRILLDOWN_PAGE_SIZE);
        let items: Vec<CategoryItem> = member_indices[start..end]
            .iter()
            .filter_map(|&ix| report.requirements.get(ix))
            .map(|r| CategoryItem {
                id: r.id.clone(),
                title: r.title.clone(),
                covered: r.covered,
                verification_state: r.verification_state.label().to_string(),
                artifact_kind: ArtifactKind::from_requirement_kind_attr(
                    r.attributes.get("kind").map(String::as_str),
                ),
            })
            .collect();
        self.cache
            .with_state(|state| state.metrics.drilldown_rows_built += items.len());
        let empty_message = (count == 0).then_some("No requirements in this category.");
        Some(CategoryDrilldown {
            category,
            label: category.label(),
            count,
            page,
            items,
            empty_message,
        })
    }

    pub fn category_page_count(&self) -> usize {
        let Some(category) = self.active_category() else {
            return 0;
        };
        let Some(report) = self.report() else {
            return 0;
        };
        let cached = self.cache.ensure_categories(report);
        let cat_ix = HealthCategory::ALL
            .iter()
            .position(|&c| c == category)
            .unwrap_or(0);
        cached.members[cat_ix].len().div_ceil(DRILLDOWN_PAGE_SIZE)
    }

    pub fn step_category_next(&mut self) {
        let page_count = self.category_page_count();
        if self.category_page + 1 < page_count {
            self.category_page += 1;
        }
    }

    pub fn category_next_page(&mut self) -> Option<CategoryDrilldown> {
        self.step_category_next();
        self.category_drilldown()
    }

    pub fn step_category_prev(&mut self) {
        self.category_page = self.category_page.saturating_sub(1);
    }

    pub fn category_prev_page(&mut self) -> Option<CategoryDrilldown> {
        self.step_category_prev();
        self.category_drilldown()
    }

    pub fn set_category_page(&mut self, page: usize) -> Option<CategoryDrilldown> {
        let page_count = self.category_page_count();
        self.category_page = if page_count == 0 {
            0
        } else {
            page.min(page_count - 1)
        };
        self.category_drilldown()
    }

    pub fn select_from_category(&mut self, id: &str) {
        self.select(id);
        self.record_command_dispatch(crate::model::TimedCommand::Select);
    }
}
