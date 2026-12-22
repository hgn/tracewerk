//! Headless progress tracking for slow operations (`REQ-0087`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::model::{DashboardTask, RevisionImpact, ViewModel};

/// Operations only show a progress indicator once they run longer than 100 ms.
pub const PROGRESS_THRESHOLD: Duration = Duration::from_millis(100);

/// First-frame feedback limit from `REQ-0088` (strictly less than 400 ms).
pub const FEEDBACK_LIMIT_MS: u64 = 400;

/// Monotonic clock abstraction for deterministic headless testing.
pub trait Clock: std::fmt::Debug {
    fn now_millis(&self) -> u64;
}

/// Default monotonic clock backed by `std::time::Instant`.
#[derive(Debug)]
pub struct MonotonicClock {
    epoch: Instant,
}

impl MonotonicClock {
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for MonotonicClock {
    fn now_millis(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }
}

/// Operation that may run longer than 100 ms and display progress feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressOperation {
    Open,
    Reload,
    Retry,
    Impact,
    StartTask(DashboardTask),
}

impl ProgressOperation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Reload => "Reload",
            Self::Retry => "Retry",
            Self::Impact => "Impact",
            Self::StartTask(task) => task.label(),
        }
    }
}

/// Visible progress indicator derived from the active operation and clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressIndicator {
    pub id: u64,
    pub operation: ProgressOperation,
    pub label: &'static str,
    pub animated: bool,
}

/// First presented feedback frame timing for a dispatched command (`REQ-0088`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackSample {
    pub operation: ProgressOperation,
    pub dispatch_ms: u64,
    pub presented_ms: u64,
    pub feedback_ms: u64,
}

/// The 14 pointer/keyboard commands timed for first-frame feedback (`REQ-0088`, `REQ-0107`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimedCommand {
    Select,
    Search,
    Drilldown,
    Back,
    NewId,
    Edit,
    Undo,
    Copy,
    TaskStart,
    Resume,
    Open,
    Reload,
    Retry,
    Impact,
}

impl TimedCommand {
    pub const ALL: [Self; 14] = [
        Self::Select,
        Self::Search,
        Self::Drilldown,
        Self::Back,
        Self::NewId,
        Self::Edit,
        Self::Undo,
        Self::Copy,
        Self::TaskStart,
        Self::Resume,
        Self::Open,
        Self::Reload,
        Self::Retry,
        Self::Impact,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Select => "SELECT",
            Self::Search => "SEARCH",
            Self::Drilldown => "DRILLDOWN",
            Self::Back => "BACK",
            Self::NewId => "NEW_ID",
            Self::Edit => "EDIT",
            Self::Undo => "UNDO",
            Self::Copy => "COPY",
            Self::TaskStart => "TASK_START",
            Self::Resume => "RESUME",
            Self::Open => "OPEN",
            Self::Reload => "RELOAD",
            Self::Retry => "RETRY",
            Self::Impact => "IMPACT",
        }
    }
}

/// Reduced-motion state reported by the model (`REQ-0107`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionState {
    pub reduced_motion: bool,
    pub animations: usize,
    pub transitions: usize,
    pub transition_duration_ms: u64,
}

/// First presented feedback frame timing and motion telemetry for a timed command (`REQ-0088`, `REQ-0107`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandFeedbackSample {
    pub command: TimedCommand,
    pub dispatch_ms: u64,
    pub presented_ms: u64,
    pub feedback_ms: u64,
    pub animations: usize,
    pub transitions: usize,
}

#[derive(Debug, Clone, Copy)]
struct PendingCommand {
    command: TimedCommand,
    started_ms: u64,
    completed: bool,
}

#[derive(Debug, Clone, Copy)]
struct ActiveOperation {
    id: u64,
    operation: ProgressOperation,
    started_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct PendingFeedback {
    id: u64,
    operation: ProgressOperation,
    started_ms: u64,
    completed: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ProgressTracker {
    next_id: u64,
    active: Option<ActiveOperation>,
    pending_feedback: Option<PendingFeedback>,
    feedback_samples: Vec<FeedbackSample>,
    pending_command: Option<PendingCommand>,
    command_feedback_samples: Vec<CommandFeedbackSample>,
    command_scope_depth: usize,
}

impl ProgressTracker {
    pub(crate) fn begin(&mut self, operation: ProgressOperation, started_ms: u64) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.active = Some(ActiveOperation {
            id,
            operation,
            started_ms,
        });
        self.pending_feedback = Some(PendingFeedback {
            id,
            operation,
            started_ms,
            completed: false,
        });
        id
    }

    pub(crate) fn active_operation(&self) -> Option<ProgressOperation> {
        self.active.map(|op| op.operation)
    }

    pub(crate) fn should_record_presented(&self, visible_feedback: bool) -> bool {
        self.pending_feedback
            .is_some_and(|pending| pending.completed || visible_feedback)
    }

    pub(crate) fn record_presented(
        &mut self,
        now_ms: u64,
        visible_feedback: bool,
    ) -> Option<FeedbackSample> {
        let pending = self.pending_feedback?;
        if !pending.completed && !visible_feedback {
            return None;
        }
        self.pending_feedback = None;
        let sample = FeedbackSample {
            operation: pending.operation,
            dispatch_ms: pending.started_ms,
            presented_ms: now_ms,
            feedback_ms: now_ms.saturating_sub(pending.started_ms),
        };
        self.feedback_samples.push(sample);
        Some(sample)
    }

    pub(crate) fn last_feedback_sample(&self) -> Option<FeedbackSample> {
        self.feedback_samples.last().copied()
    }

    pub(crate) fn feedback_samples(&self) -> &[FeedbackSample] {
        &self.feedback_samples
    }

    pub(crate) fn clear(&mut self, id: u64) {
        if self.active.is_some_and(|op| op.id == id) {
            self.active = None;
        }
        if let Some(pending) = self.pending_feedback.as_mut()
            && pending.id == id
        {
            pending.completed = true;
        }
        if let Some(pending) = self.pending_command.as_mut() {
            pending.completed = true;
        }
    }

    pub(crate) fn cancel_active(&mut self) {
        self.active = None;
        self.pending_feedback = None;
        self.pending_command = None;
    }

    pub(crate) fn enter_command_scope(&mut self) {
        self.command_scope_depth += 1;
    }

    pub(crate) fn exit_command_scope(&mut self) {
        self.command_scope_depth = self.command_scope_depth.saturating_sub(1);
    }

    pub(crate) fn begin_command(
        &mut self,
        command: TimedCommand,
        started_ms: u64,
        completed: bool,
    ) {
        if self.command_scope_depth > 0 {
            return;
        }
        self.pending_command = Some(PendingCommand {
            command,
            started_ms,
            completed,
        });
    }

    pub(crate) fn should_record_command_presented(&self, visible_feedback: bool) -> bool {
        self.pending_command
            .is_some_and(|pending| pending.completed || visible_feedback)
    }

    pub(crate) fn record_command_presented(
        &mut self,
        now_ms: u64,
        visible_feedback: bool,
        motion: MotionState,
    ) -> Option<CommandFeedbackSample> {
        let pending = self.pending_command?;
        if !pending.completed && !visible_feedback {
            return None;
        }
        self.pending_command = None;
        let sample = CommandFeedbackSample {
            command: pending.command,
            dispatch_ms: pending.started_ms,
            presented_ms: now_ms,
            feedback_ms: now_ms.saturating_sub(pending.started_ms),
            animations: motion.animations,
            transitions: motion.transitions,
        };
        self.command_feedback_samples.push(sample);
        Some(sample)
    }

    pub(crate) fn last_command_feedback_sample(&self) -> Option<CommandFeedbackSample> {
        self.command_feedback_samples.last().copied()
    }

    pub(crate) fn command_feedback_samples(&self) -> &[CommandFeedbackSample] {
        &self.command_feedback_samples
    }

    pub(crate) fn is_active(&self, id: u64) -> bool {
        self.active.is_some_and(|op| op.id == id)
    }

    pub(crate) fn indicator(&self, now_ms: u64, reduced_motion: bool) -> Option<ProgressIndicator> {
        let active = self.active?;
        let elapsed_ms = now_ms.saturating_sub(active.started_ms);
        if elapsed_ms <= PROGRESS_THRESHOLD.as_millis() as u64 {
            return None;
        }
        Some(ProgressIndicator {
            id: active.id,
            operation: active.operation,
            label: active.operation.label(),
            animated: !reduced_motion,
        })
    }
}

impl ViewModel {
    /// Replaces the clock used for progress threshold evaluation.
    pub fn set_clock(&mut self, clock: Arc<dyn Clock + Send + Sync>) {
        self.clock = clock;
    }

    /// Starts tracking a potentially slow operation, superseding any earlier one.
    pub fn begin_operation(&mut self, operation: ProgressOperation) -> u64 {
        let now_ms = self.clock.now_millis();
        self.progress.begin(operation, now_ms)
    }

    /// Marks an operation as completed; stale IDs are ignored.
    pub fn finish_operation(&mut self, id: u64) {
        self.progress.clear(id);
    }

    /// Marks an operation as failed; stale IDs are ignored.
    pub fn fail_operation(&mut self, id: u64) {
        self.progress.clear(id);
    }

    /// Returns whether `id` is still the active tracked operation.
    pub fn is_operation_active(&self, id: u64) -> bool {
        self.progress.is_active(id)
    }

    /// Returns the active progress indicator once the operation exceeds 100 ms.
    pub fn progress(&self) -> Option<ProgressIndicator> {
        self.progress
            .indicator(self.clock.now_millis(), self.effective_reduced_motion())
    }

    fn has_visible_feedback(&self, now_ms: u64) -> bool {
        let progress_visible = self
            .progress
            .indicator(now_ms, self.effective_reduced_motion())
            .is_some();
        let impact_loading = self.progress.active_operation() == Some(ProgressOperation::Impact)
            && matches!(self.revision_impact(), Some(RevisionImpact::Loading));
        progress_visible || impact_loading
    }

    /// True when the current frame displays command feedback (progress or completion) (`REQ-0088`).
    pub fn should_record_feedback(&self) -> bool {
        let now_ms = self.clock.now_millis();
        let visible = self.has_visible_feedback(now_ms);
        self.progress.should_record_presented(visible)
            || self.progress.should_record_command_presented(visible)
    }

    /// Records the first presented feedback frame for the active or just-completed operation (`REQ-0088`).
    pub fn record_feedback_presented(&mut self) -> Option<FeedbackSample> {
        let now_ms = self.clock.now_millis();
        let visible = self.has_visible_feedback(now_ms);
        let motion = self.motion_state();
        let _ = self
            .progress
            .record_command_presented(now_ms, visible, motion);
        self.progress.record_presented(now_ms, visible)
    }

    /// Returns the most recent first-frame feedback timing sample.
    pub fn last_feedback_sample(&self) -> Option<FeedbackSample> {
        self.progress.last_feedback_sample()
    }

    /// Returns all recorded first-frame feedback timing samples.
    pub fn feedback_samples(&self) -> &[FeedbackSample] {
        self.progress.feedback_samples()
    }

    /// Reports current motion/animation counts under effective reduced-motion settings (`REQ-0107`).
    pub fn motion_state(&self) -> MotionState {
        let reduced_motion = self.effective_reduced_motion();
        if reduced_motion {
            MotionState {
                reduced_motion: true,
                animations: 0,
                transitions: 0,
                transition_duration_ms: 0,
            }
        } else {
            MotionState {
                reduced_motion: false,
                animations: 1,
                transitions: 1,
                transition_duration_ms: 150,
            }
        }
    }

    /// Records dispatch of a synchronous command for first-frame telemetry (`REQ-0088`).
    pub fn record_command_dispatch(&mut self, command: TimedCommand) {
        let now_ms = self.clock.now_millis();
        self.progress.begin_command(command, now_ms, true);
    }

    pub(crate) fn command_dispatch_time(&self) -> u64 {
        self.clock.now_millis()
    }

    pub(crate) fn commit_command_dispatch(&mut self, command: TimedCommand, dispatch_ms: u64) {
        self.progress.begin_command(command, dispatch_ms, true);
    }

    pub(crate) fn with_command_scope<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.progress.enter_command_scope();
        let result = f(self);
        self.progress.exit_command_scope();
        result
    }

    /// Records dispatch of an asynchronous command awaiting progress or completion (`REQ-0088`).
    pub(crate) fn record_async_command_dispatch(&mut self, command: TimedCommand) {
        let now_ms = self.clock.now_millis();
        self.progress.begin_command(command, now_ms, false);
    }

    /// Records the first presented feedback frame for any timed command (`REQ-0088`, `REQ-0107`).
    pub fn record_command_feedback_presented(&mut self) -> Option<CommandFeedbackSample> {
        let now_ms = self.clock.now_millis();
        let visible = self.has_visible_feedback(now_ms);
        let motion = self.motion_state();
        let _ = self.progress.record_presented(now_ms, visible);
        self.progress
            .record_command_presented(now_ms, visible, motion)
    }

    /// Returns the most recent timed-command feedback sample.
    pub fn last_command_feedback_sample(&self) -> Option<CommandFeedbackSample> {
        self.progress.last_command_feedback_sample()
    }

    /// Returns all recorded timed-command feedback samples.
    pub fn command_feedback_samples(&self) -> &[CommandFeedbackSample] {
        self.progress.command_feedback_samples()
    }
}
