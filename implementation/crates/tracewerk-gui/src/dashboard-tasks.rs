//! Dashboard task definitions, background task-start execution, and active-view routing (`REQ-0082`, `REQ-0087`).

use std::collections::VecDeque;

use tracewerk_core::GeneratedId;
use tracewerk_core::LinkRole;
use tracewerk_core::RevisionBase;
use tracewerk_core::RevisionWorkspace;

use crate::model::{
    CoreIdGenerator, FocusTarget, HealthCategory, IdGenerator, ProgressOperation, TimedCommand,
    ViewModel,
};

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

/// Session-only snapshot of the active task and its workspace context (`REQ-0083`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskContext {
    pub task: DashboardTask,
    pub selected: Option<String>,
    pub search: String,
    pub anchor_search: String,
    pub history: Vec<(String, String)>,
    pub active_draft_id: Option<String>,
    pub tree_scroll_offset: usize,
    pub focus: FocusTarget,
}

/// Primary view currently shown by the model (`REQ-0082`, `REQ-0128`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    NoWorkspace,
    Dashboard,
    Tree,
    FailedList,
    NewId,
    Revision,
    Trace,
    Repair,
    Release,
    Setup,
}

/// Outcome of starting a dashboard task (`REQ-0082`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStartOutcome {
    Opened(ActiveView),
    SelectionRequired(String),
    Failed(String),
    Superseded,
}

/// Background request for starting a dashboard task off the UI thread (`REQ-0082`, `REQ-0087`).
#[derive(Debug)]
pub struct TaskStartRequest {
    op_id: u64,
    task: DashboardTask,
    work: TaskStartWork,
}

#[derive(Debug)]
enum TaskStartWork {
    Immediate,
    NoWorkspace,
    SelectionRequired,
    ExistingDraft(String),
    GenerateIds,
    PrepareRevision {
        id: String,
        workspace: Option<RevisionWorkspace>,
    },
}

/// Completed background result for a dashboard task (`REQ-0082`, `REQ-0087`).
#[derive(Debug)]
pub struct TaskStartResult {
    op_id: u64,
    task: DashboardTask,
    payload: TaskStartPayload,
}

#[derive(Debug)]
enum TaskStartPayload {
    Immediate,
    NoWorkspace,
    SelectionRequired,
    ExistingDraft(String),
    GeneratedIds(Vec<Result<GeneratedId, String>>),
    PreparedRevision(Box<Result<(RevisionBase, bool), String>>),
}

impl TaskStartRequest {
    pub fn progress_id(&self) -> u64 {
        self.op_id
    }

    /// Executes the slow portion of task start (ID generation or revision file parsing) off the UI thread.
    pub fn run(self) -> TaskStartResult {
        let payload = match self.work {
            TaskStartWork::Immediate => TaskStartPayload::Immediate,
            TaskStartWork::NoWorkspace => TaskStartPayload::NoWorkspace,
            TaskStartWork::SelectionRequired => TaskStartPayload::SelectionRequired,
            TaskStartWork::ExistingDraft(id) => TaskStartPayload::ExistingDraft(id),
            TaskStartWork::GenerateIds => {
                let ids = (0..4)
                    .map(|_| tracewerk_core::generate_id(LinkRole::Def).map_err(|e| e.to_string()))
                    .collect();
                TaskStartPayload::GeneratedIds(ids)
            }
            TaskStartWork::PrepareRevision { id, workspace } => {
                let result = workspace
                    .as_ref()
                    .ok_or_else(|| "No workspace loaded".to_string())
                    .and_then(|ws| {
                        let supported = ws.is_supported_source(&id);
                        ws.prepare_revision(&id).map(|base| (base, supported))
                    });
                TaskStartPayload::PreparedRevision(Box::new(result))
            }
        };
        TaskStartResult {
            op_id: self.op_id,
            task: self.task,
            payload,
        }
    }
}

struct PreGeneratedIdGenerator {
    ids: VecDeque<Result<GeneratedId, String>>,
    fallback: CoreIdGenerator,
}

impl IdGenerator for PreGeneratedIdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String> {
        if let Some(next) = self.ids.pop_front() {
            next
        } else {
            self.fallback.generate(role)
        }
    }
}

impl ViewModel {
    /// Starts tracking a dashboard task in the delayed progress tracker (`REQ-0087`).
    pub fn begin_start_task(&mut self, task: DashboardTask) -> u64 {
        self.record_async_command_dispatch(TimedCommand::TaskStart);
        self.begin_operation(ProgressOperation::StartTask(task))
    }

    /// Captures state to run a dashboard task's slow work off the UI thread (`REQ-0082`, `REQ-0087`).
    pub fn prepare_start_task(&mut self, task: DashboardTask) -> TaskStartRequest {
        let op_id = self.begin_start_task(task);
        let work = if self.report().is_none() {
            TaskStartWork::NoWorkspace
        } else {
            match task {
                DashboardTask::ExploreRequirements | DashboardTask::ReviewFailedRequirements => {
                    TaskStartWork::Immediate
                }
                DashboardTask::PrepareRequirement => TaskStartWork::GenerateIds,
                DashboardTask::ReviseRequirement => {
                    let Some(req) = self.selected_requirement() else {
                        return TaskStartRequest {
                            op_id,
                            task,
                            work: TaskStartWork::SelectionRequired,
                        };
                    };
                    let id = req.id.clone();
                    if self.drafts().iter().any(|d| d.id == id) {
                        TaskStartWork::ExistingDraft(id)
                    } else {
                        TaskStartWork::PrepareRevision {
                            id,
                            workspace: self.revision_workspace_clone(),
                        }
                    }
                }
            }
        };
        TaskStartRequest { op_id, task, work }
    }

    /// Applies the background task-start result on the UI thread if the operation is still current.
    pub fn apply_start_task(&mut self, result: TaskStartResult) -> TaskStartOutcome {
        if !self.is_operation_active(result.op_id) {
            return TaskStartOutcome::Superseded;
        }
        let outcome = if self.report().is_none() {
            TaskStartOutcome::Failed("No workspace open".to_string())
        } else {
            self.progress.enter_command_scope();
            let outcome = match (result.task, result.payload) {
                (DashboardTask::ExploreRequirements, _) => {
                    self.start_task(DashboardTask::ExploreRequirements)
                }
                (DashboardTask::ReviewFailedRequirements, _) => {
                    self.start_task(DashboardTask::ReviewFailedRequirements)
                }
                (DashboardTask::PrepareRequirement, TaskStartPayload::GeneratedIds(ids)) => {
                    self.task_message = None;
                    self.exploring_tree = true;
                    self.set_active_category(None);
                    let mut generator = PreGeneratedIdGenerator {
                        ids: ids.into(),
                        fallback: CoreIdGenerator,
                    };
                    match self.new_id_with(&mut generator) {
                        Ok(_) => TaskStartOutcome::Opened(ActiveView::NewId),
                        Err(err) => {
                            self.task_message = Some(err.clone());
                            TaskStartOutcome::Failed(err)
                        }
                    }
                }
                (DashboardTask::ReviseRequirement, TaskStartPayload::SelectionRequired) => {
                    let msg = "Select 1 requirement to revise.".to_string();
                    self.task_message = Some(msg.clone());
                    TaskStartOutcome::SelectionRequired(msg)
                }
                (DashboardTask::ReviseRequirement, TaskStartPayload::ExistingDraft(id)) => {
                    self.task_message = None;
                    self.exploring_tree = true;
                    self.set_active_category(None);
                    if self.select_draft(&id) {
                        match self.activate_revision_view() {
                            Ok(_) => TaskStartOutcome::Opened(ActiveView::Revision),
                            Err(err) => {
                                self.task_message = Some(err.clone());
                                TaskStartOutcome::Failed(err)
                            }
                        }
                    } else {
                        self.start_task(DashboardTask::ReviseRequirement)
                    }
                }
                (
                    DashboardTask::ReviseRequirement,
                    TaskStartPayload::PreparedRevision(prepared),
                ) => {
                    self.task_message = None;
                    self.exploring_tree = true;
                    self.set_active_category(None);
                    match *prepared {
                        Ok((base, supported)) => {
                            self.push_revision_draft(base, supported);
                            match self.activate_revision_view() {
                                Ok(_) => TaskStartOutcome::Opened(ActiveView::Revision),
                                Err(err) => {
                                    self.task_message = Some(err.clone());
                                    TaskStartOutcome::Failed(err)
                                }
                            }
                        }
                        Err(err) => {
                            self.task_message = Some(err.clone());
                            TaskStartOutcome::Failed(err)
                        }
                    }
                }
                (task, _) => self.start_task(task),
            };
            self.progress.exit_command_scope();
            outcome
        };
        if matches!(outcome, TaskStartOutcome::Failed(_)) {
            self.fail_operation(result.op_id);
        } else {
            if matches!(outcome, TaskStartOutcome::Opened(_)) {
                self.active_task = Some(result.task);
                self.capture_task_context();
            }
            self.finish_operation(result.op_id);
        }
        outcome
    }

    /// Completes a tracked dashboard task and clears its progress indicator (`REQ-0082`, `REQ-0087`).
    pub fn finish_start_task(&mut self, op_id: u64, task: DashboardTask) -> TaskStartOutcome {
        if !self.is_operation_active(op_id) {
            return TaskStartOutcome::Superseded;
        }
        let outcome = self.with_command_scope(|this| this.start_task(task));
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
        let dispatch_ms = self.command_dispatch_time();
        let outcome = self.with_command_scope(|this| {
            let outcome = match task {
                DashboardTask::ExploreRequirements => {
                    this.overview_shown = false;
                    this.exploring_tree = true;
                    this.set_active_category(None);
                    this.task_message = None;
                    this.deactivate_active_draft();
                    this.set_focus(FocusTarget::Tree);
                    TaskStartOutcome::Opened(ActiveView::Tree)
                }
                DashboardTask::PrepareRequirement => {
                    this.task_message = None;
                    this.exploring_tree = true;
                    this.set_active_category(None);
                    match this.new_id() {
                        Ok(_) => TaskStartOutcome::Opened(ActiveView::NewId),
                        Err(err) => {
                            this.task_message = Some(err.clone());
                            TaskStartOutcome::Failed(err)
                        }
                    }
                }
                DashboardTask::ReviseRequirement => {
                    if this.selected_requirement().is_none() {
                        let msg = "Select 1 requirement to revise.".to_string();
                        this.task_message = Some(msg.clone());
                        return TaskStartOutcome::SelectionRequired(msg);
                    }
                    this.task_message = None;
                    this.exploring_tree = true;
                    this.set_active_category(None);
                    match this.revise_selected() {
                        Ok(_) => TaskStartOutcome::Opened(ActiveView::Revision),
                        Err(err) => {
                            this.task_message = Some(err.clone());
                            TaskStartOutcome::Failed(err)
                        }
                    }
                }
                DashboardTask::ReviewFailedRequirements => {
                    this.task_message = None;
                    this.overview_shown = true;
                    this.deactivate_active_draft();
                    this.activate_category(HealthCategory::Failed);
                    TaskStartOutcome::Opened(ActiveView::FailedList)
                }
            };
            if matches!(outcome, TaskStartOutcome::Opened(_)) {
                this.active_task = Some(task);
                this.capture_task_context();
            }
            outcome
        });
        self.commit_command_dispatch(TimedCommand::TaskStart, dispatch_ms);
        outcome
    }

    pub(super) fn capture_task_context(&mut self) {
        let Some(task) = self.active_task else {
            return;
        };
        self.last_task_context = Some(TaskContext {
            task,
            selected: self.selected.clone(),
            search: self.search.clone(),
            anchor_search: self.anchor_search.clone(),
            history: self.history.clone(),
            active_draft_id: self.active_draft().map(|d| d.id.clone()),
            tree_scroll_offset: self.tree_scroll_offset,
            focus: self.focus,
        });
    }

    pub fn active_task(&self) -> Option<DashboardTask> {
        self.active_task
    }

    pub fn can_resume(&self) -> bool {
        self.report().is_some() && self.last_task_context.is_some()
    }

    pub fn last_task_context(&self) -> Option<&TaskContext> {
        self.last_task_context.as_ref()
    }

    /// Restores the last task and its session context (`REQ-0083`).
    pub fn resume_task(&mut self) -> Option<ActiveView> {
        let dispatch_ms = self.command_dispatch_time();
        self.report()?;
        let ctx = self.last_task_context.clone()?;
        let view = self.with_command_scope(|this| {
            this.active_task = Some(ctx.task);
            this.task_message = None;
            this.set_active_category(None);
            this.overview_shown = matches!(ctx.task, DashboardTask::ReviewFailedRequirements);
            this.exploring_tree = !this.overview_shown;
            if ctx.task == DashboardTask::ReviewFailedRequirements {
                this.set_active_category(Some(HealthCategory::Failed));
            }
            if this.search != ctx.search {
                this.search = ctx.search;
                this.cache.invalidate_tree_order();
            }
            this.anchor_search = ctx.anchor_search;
            this.history = ctx.history;
            this.selected = ctx.selected;
            if let Some(draft_id) = ctx.active_draft_id {
                if !this.select_draft(&draft_id) {
                    this.deactivate_active_draft();
                } else if matches!(ctx.task, DashboardTask::ReviseRequirement) {
                    let _ = this.activate_revision_view();
                }
            } else {
                this.deactivate_active_draft();
            }
            this.tree_scroll_offset = ctx.tree_scroll_offset;
            this.set_focus(ctx.focus);
            this.active_view()
        });
        self.commit_command_dispatch(TimedCommand::Resume, dispatch_ms);
        Some(view)
    }

    /// Underlying workspace view behind any blocking modal (`REQ-0144`).
    pub fn workspace_view(&self) -> ActiveView {
        if self.report().is_none() {
            return if self.active_work_mode() == Some(crate::model::WorkMode::Setup) {
                ActiveView::Setup
            } else {
                ActiveView::NoWorkspace
            };
        }
        if self.dashboard_shown() {
            return if self.active_category() == Some(HealthCategory::Failed) {
                ActiveView::FailedList
            } else {
                ActiveView::Dashboard
            };
        }
        if let Some(draft) = self.active_draft()
            && draft.revision_base().is_some()
        {
            return ActiveView::Revision;
        }
        if let Some(mode) = self.active_work_mode() {
            return match mode {
                crate::model::WorkMode::Specify => ActiveView::Tree,
                crate::model::WorkMode::Trace => ActiveView::Trace,
                crate::model::WorkMode::Repair => ActiveView::Repair,
                crate::model::WorkMode::Change => ActiveView::Revision,
                crate::model::WorkMode::Release => ActiveView::Release,
                crate::model::WorkMode::Setup => ActiveView::Setup,
            };
        }
        ActiveView::Tree
    }

    /// Current primary view derived from model state (`REQ-0082`, `REQ-0128`, `REQ-0144`).
    pub fn active_view(&self) -> ActiveView {
        if self.is_new_id_modal_open() {
            return ActiveView::NewId;
        }
        if self.report().is_none() || self.dashboard_shown() {
            return self.workspace_view();
        }
        if let Some(draft) = self.active_draft()
            && draft.revision_base().is_none()
        {
            return ActiveView::NewId;
        }
        self.workspace_view()
    }

    pub fn task_message(&self) -> Option<&str> {
        self.task_message.as_deref()
    }

    pub fn dismiss_task_message(&mut self) {
        self.task_message = None;
    }
}
