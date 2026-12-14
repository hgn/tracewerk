//! Dashboard health categories, workspace state, and category drilldown types.

use tracewerk_core::report::ReportRequirement;

use crate::model::{FocusTarget, ProgressOperation, ViewModel};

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
}

/// One of the four user tasks listed on the dashboard (`REQ-0082`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DashboardTask {
    ExploreRequirements,
    PrepareRequirement,
    ReviseRequirement,
    ReviewFailedRequirements,
}

impl DashboardTask {
    pub const ALL: [DashboardTask; 4] = [
        DashboardTask::ExploreRequirements,
        DashboardTask::PrepareRequirement,
        DashboardTask::ReviseRequirement,
        DashboardTask::ReviewFailedRequirements,
    ];

    pub fn key(self) -> &'static str {
        match self {
            DashboardTask::ExploreRequirements => "explore",
            DashboardTask::PrepareRequirement => "prepare",
            DashboardTask::ReviseRequirement => "revise",
            DashboardTask::ReviewFailedRequirements => "review-failed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DashboardTask::ExploreRequirements => "Explore requirements",
            DashboardTask::PrepareRequirement => "Prepare a requirement",
            DashboardTask::ReviseRequirement => "Revise a requirement",
            DashboardTask::ReviewFailedRequirements => "Review failed requirements",
        }
    }
}

/// One task entry shown on the dashboard (`REQ-0082`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskEntry {
    pub task: DashboardTask,
    pub label: &'static str,
}

/// Primary view currently shown by the model (`REQ-0082`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    NoWorkspace,
    Dashboard,
    Tree,
    FailedList,
    NewId,
    Revision,
}

/// Outcome of starting a dashboard task (`REQ-0082`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStartOutcome {
    Opened(ActiveView),
    SelectionRequired(String),
    Failed(String),
    Superseded,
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
}

/// The drilldown list for a selected dashboard health category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryDrilldown {
    pub category: HealthCategory,
    pub label: &'static str,
    pub count: usize,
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
        let summary = self.summary()?;
        let reqs = self.requirements();
        let categories = HealthCategory::ALL
            .into_iter()
            .map(|category| {
                let count = match category {
                    HealthCategory::Covered => summary.covered,
                    HealthCategory::Uncovered => summary.uncovered,
                    _ => reqs.iter().filter(|r| category.matches(r)).count(),
                };
                CategoryEntry {
                    category,
                    label: category.label(),
                    count,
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
        Some(Dashboard {
            total: summary.total,
            covered: summary.covered,
            uncovered: summary.uncovered,
            coverage_percent: summary.coverage_percent,
            categories,
            tasks,
        })
    }

    pub fn dashboard_shown(&self) -> bool {
        self.report().is_some()
            && (self.overview_shown() || (!self.exploring_tree && self.selected_id().is_none()))
    }

    pub fn show_dashboard(&mut self) {
        self.show_overview();
    }

    /// Starts tracking a dashboard task in the delayed progress tracker (`REQ-0087`).
    pub fn begin_start_task(&mut self, task: DashboardTask) -> u64 {
        self.begin_operation(ProgressOperation::StartTask(task))
    }

    /// Completes a tracked dashboard task and clears its progress indicator (`REQ-0082`, `REQ-0087`).
    pub fn finish_start_task(&mut self, op_id: u64, task: DashboardTask) -> TaskStartOutcome {
        if !self.is_operation_active(op_id) {
            return TaskStartOutcome::Superseded;
        }
        let outcome = self.start_task(task);
        if matches!(outcome, TaskStartOutcome::Failed(_)) {
            self.fail_operation(op_id);
        } else {
            self.finish_operation(op_id);
        }
        outcome
    }

    /// Starts one of the four dashboard tasks in a single action (`REQ-0082`).
    pub fn start_task(&mut self, task: DashboardTask) -> TaskStartOutcome {
        if self.report().is_none() {
            return TaskStartOutcome::Failed("No workspace open".to_string());
        }
        match task {
            DashboardTask::ExploreRequirements => {
                self.overview_shown = false;
                self.exploring_tree = true;
                self.set_active_category(None);
                self.task_message = None;
                self.set_focus(FocusTarget::Tree);
                TaskStartOutcome::Opened(ActiveView::Tree)
            }
            DashboardTask::PrepareRequirement => {
                self.task_message = None;
                self.exploring_tree = true;
                match self.new_id() {
                    Ok(_) => TaskStartOutcome::Opened(ActiveView::NewId),
                    Err(err) => {
                        self.task_message = Some(err.clone());
                        TaskStartOutcome::Failed(err)
                    }
                }
            }
            DashboardTask::ReviseRequirement => {
                if self.selected_requirement().is_none() {
                    let msg = "Select 1 requirement to revise.".to_string();
                    self.task_message = Some(msg.clone());
                    return TaskStartOutcome::SelectionRequired(msg);
                }
                self.task_message = None;
                self.exploring_tree = true;
                match self.revise_selected() {
                    Ok(_) => TaskStartOutcome::Opened(ActiveView::Revision),
                    Err(err) => {
                        self.task_message = Some(err.clone());
                        TaskStartOutcome::Failed(err)
                    }
                }
            }
            DashboardTask::ReviewFailedRequirements => {
                self.task_message = None;
                self.overview_shown = true;
                self.open_category(HealthCategory::Failed);
                TaskStartOutcome::Opened(ActiveView::FailedList)
            }
        }
    }

    /// Current primary view derived from model state (`REQ-0082`).
    pub fn active_view(&self) -> ActiveView {
        if self.report().is_none() {
            return ActiveView::NoWorkspace;
        }
        if let Some(draft) = self.active_draft() {
            return if draft.revision_base().is_some() {
                ActiveView::Revision
            } else {
                ActiveView::NewId
            };
        }
        if self.active_category() == Some(HealthCategory::Failed) && self.dashboard_shown() {
            return ActiveView::FailedList;
        }
        if self.dashboard_shown() {
            return ActiveView::Dashboard;
        }
        ActiveView::Tree
    }

    pub fn task_message(&self) -> Option<&str> {
        self.task_message.as_deref()
    }

    pub fn dismiss_task_message(&mut self) {
        self.task_message = None;
    }

    pub fn open_category(&mut self, category: HealthCategory) -> Option<CategoryDrilldown> {
        self.report()?;
        self.set_active_category(Some(category));
        self.category_drilldown()
    }

    pub fn close_category(&mut self) {
        self.set_active_category(None);
    }

    pub fn category_drilldown(&self) -> Option<CategoryDrilldown> {
        let category = self.active_category()?;
        self.report()?;
        let items: Vec<CategoryItem> = self
            .requirements()
            .iter()
            .filter(|r| category.matches(r))
            .map(|r| CategoryItem {
                id: r.id.clone(),
                title: r.title.clone(),
                covered: r.covered,
                verification_state: r.verification_state.label().to_string(),
            })
            .collect();
        let count = items.len();
        let empty_message = (count == 0).then_some("No requirements in this category.");
        Some(CategoryDrilldown {
            category,
            label: category.label(),
            count,
            items,
            empty_message,
        })
    }

    pub fn select_from_category(&mut self, id: &str) {
        self.select(id);
    }
}
