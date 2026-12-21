//! Dashboard health categories, workspace state, and category drilldown types.

use tracewerk_core::report::ReportRequirement;

use crate::model::paging::{DRILLDOWN_PAGE_SIZE, page_bounds};
use crate::model::{
    ActiveView, DashboardFocus, DashboardTask, PageInfo, TaskEntry, ViewModel, ViolationPage,
};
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

/// The four focusable summary cards on the dashboard (`REQ-0124`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DashboardCardKind {
    Uncovered,
    ArchitectureLinks,
    Failed,
    Violations,
}

impl DashboardCardKind {
    pub const BASE_ORDER: [DashboardCardKind; 4] = [
        DashboardCardKind::Uncovered,
        DashboardCardKind::ArchitectureLinks,
        DashboardCardKind::Failed,
        DashboardCardKind::Violations,
    ];

    pub fn key(self) -> &'static str {
        match self {
            DashboardCardKind::Uncovered => "uncovered",
            DashboardCardKind::ArchitectureLinks => "architecture_links",
            DashboardCardKind::Failed => "failed",
            DashboardCardKind::Violations => "violations",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DashboardCardKind::Uncovered => "Uncovered requirements",
            DashboardCardKind::ArchitectureLinks => "Requirements with architecture links",
            DashboardCardKind::Failed => "Failed requirements",
            DashboardCardKind::Violations => "Violations",
        }
    }

    pub fn artifact_kind(self) -> ArtifactKind {
        match self {
            DashboardCardKind::Uncovered | DashboardCardKind::Failed => ArtifactKind::Req,
            DashboardCardKind::ArchitectureLinks => ArtifactKind::Arch,
            DashboardCardKind::Violations => ArtifactKind::Req,
        }
    }
}

/// One ordered focus card on the dashboard (`REQ-0124`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashboardCard {
    pub kind: DashboardCardKind,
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
    pub focus: DashboardFocus,
    pub cards: Vec<DashboardCard>,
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

/// The drilldown list for requirements with architecture links (`REQ-0124`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchLinksDrilldown {
    pub label: &'static str,
    pub count: usize,
    pub page: PageInfo,
    pub items: Vec<CategoryItem>,
    pub empty_message: Option<&'static str>,
}

/// Active drilldown opened from a dashboard focus card (`REQ-0124`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DashboardDrilldown {
    Category(CategoryDrilldown),
    ArchitectureLinks(ArchLinksDrilldown),
    Violations(ViolationPage),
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
        let focus = self.dashboard_focus();
        let promoted = focus.card_kind();
        let mut card_order = Vec::with_capacity(DashboardCardKind::BASE_ORDER.len());
        card_order.push(promoted);
        for kind in DashboardCardKind::BASE_ORDER {
            if kind != promoted {
                card_order.push(kind);
            }
        }
        let failed_count = cached.counts[HealthCategory::ALL
            .iter()
            .position(|&c| c == HealthCategory::Failed)
            .unwrap_or(2)];
        let cards = card_order
            .into_iter()
            .map(|kind| {
                let count = match kind {
                    DashboardCardKind::Uncovered => summary.uncovered,
                    DashboardCardKind::ArchitectureLinks => cached.arch_linked_members.len(),
                    DashboardCardKind::Failed => failed_count,
                    DashboardCardKind::Violations => report.violations.len(),
                };
                DashboardCard {
                    kind,
                    label: kind.label(),
                    count,
                    artifact_kind: kind.artifact_kind(),
                }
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
            focus,
            cards,
            categories,
            tasks,
            resume,
        })
    }

    pub fn dashboard_shown(&self) -> bool {
        self.report().is_some()
            && (self.overview_shown()
                || (self.active_work_mode.is_none()
                    && !self.exploring_tree
                    && self.selected_id().is_none()))
    }

    pub fn show_dashboard(&mut self) {
        if self.active_task().is_some() && self.active_view() != ActiveView::Dashboard {
            self.capture_task_context();
        }
        self.new_id_modal_open = false;
        self.suspended_revision_draft = None;
        self.active_work_mode = None;
        self.close_category();
        self.close_arch_links();
        self.close_violations();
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
        let hidden = !self.is_id_visible(id);
        self.select(id);
        if hidden {
            self.set_search("");
        }
        self.record_command_dispatch(crate::model::TimedCommand::Select);
    }

    pub fn arch_links_open(&self) -> bool {
        self.arch_links_open
    }

    pub fn open_arch_links(&mut self) -> Option<ArchLinksDrilldown> {
        self.report()?;
        self.close_category();
        self.close_violations();
        self.arch_links_page = 0;
        self.arch_links_open = true;
        self.arch_links_drilldown()
    }

    pub fn close_arch_links(&mut self) {
        self.arch_links_open = false;
        self.arch_links_page = 0;
    }

    pub fn arch_links_drilldown(&self) -> Option<ArchLinksDrilldown> {
        if !self.arch_links_open {
            return None;
        }
        let report = self.report()?;
        let cached = self.cache.ensure_categories(report);
        let member_indices = &cached.arch_linked_members;
        let count = member_indices.len();
        let (page, start, end) = page_bounds(count, self.arch_links_page, DRILLDOWN_PAGE_SIZE);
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
        let empty_message = (count == 0).then_some("No requirements with architecture links.");
        Some(ArchLinksDrilldown {
            label: DashboardCardKind::ArchitectureLinks.label(),
            count,
            page,
            items,
            empty_message,
        })
    }

    pub fn arch_links_page_count(&self) -> usize {
        if !self.arch_links_open {
            return 0;
        }
        let Some(report) = self.report() else {
            return 0;
        };
        let cached = self.cache.ensure_categories(report);
        cached
            .arch_linked_members
            .len()
            .div_ceil(DRILLDOWN_PAGE_SIZE)
    }

    pub fn step_arch_links_next(&mut self) {
        let page_count = self.arch_links_page_count();
        if self.arch_links_page + 1 < page_count {
            self.arch_links_page += 1;
        }
    }

    pub fn arch_links_next_page(&mut self) -> Option<ArchLinksDrilldown> {
        self.step_arch_links_next();
        self.arch_links_drilldown()
    }

    pub fn step_arch_links_prev(&mut self) {
        self.arch_links_page = self.arch_links_page.saturating_sub(1);
    }

    pub fn arch_links_prev_page(&mut self) -> Option<ArchLinksDrilldown> {
        self.step_arch_links_prev();
        self.arch_links_drilldown()
    }

    pub fn set_arch_links_page(&mut self, page: usize) -> Option<ArchLinksDrilldown> {
        let page_count = self.arch_links_page_count();
        self.arch_links_page = if page_count == 0 {
            0
        } else {
            page.min(page_count - 1)
        };
        self.arch_links_drilldown()
    }

    /// Activates any dashboard card (pointer or keyboard) and returns its opened drilldown (`REQ-0124`).
    pub fn activate_dashboard_card(
        &mut self,
        card: DashboardCardKind,
    ) -> Option<DashboardDrilldown> {
        self.report()?;
        match card {
            DashboardCardKind::Uncovered => {
                self.close_arch_links();
                self.close_violations();
                self.open_category(HealthCategory::Uncovered)
                    .map(DashboardDrilldown::Category)
            }
            DashboardCardKind::ArchitectureLinks => self
                .open_arch_links()
                .map(DashboardDrilldown::ArchitectureLinks),
            DashboardCardKind::Failed => {
                self.close_arch_links();
                self.close_violations();
                self.open_category(HealthCategory::Failed)
                    .map(DashboardDrilldown::Category)
            }
            DashboardCardKind::Violations => {
                self.close_category();
                self.close_arch_links();
                self.open_violations();
                self.violation_page().map(DashboardDrilldown::Violations)
            }
        }
    }

    /// Activates the default drilldown for the current session dashboard focus (`REQ-0124`).
    pub fn activate_default_drilldown(&mut self) -> Option<DashboardDrilldown> {
        self.activate_dashboard_card(self.dashboard_focus().card_kind())
    }

    /// Returns whichever dashboard drilldown is currently open (`REQ-0124`).
    pub fn active_dashboard_drilldown(&self) -> Option<DashboardDrilldown> {
        if let Some(cd) = self.category_drilldown() {
            return Some(DashboardDrilldown::Category(cd));
        }
        if let Some(ad) = self.arch_links_drilldown() {
            return Some(DashboardDrilldown::ArchitectureLinks(ad));
        }
        if let Some(vp) = self.violation_page() {
            return Some(DashboardDrilldown::Violations(vp));
        }
        None
    }
}
