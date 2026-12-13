//! Headless progress tracking for slow operations (`REQ-0087`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::model::{DashboardTask, ViewModel};

/// Operations only show a progress indicator once they run longer than 100 ms.
pub const PROGRESS_THRESHOLD: Duration = Duration::from_millis(100);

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

#[derive(Debug, Clone, Copy)]
struct ActiveOperation {
    id: u64,
    operation: ProgressOperation,
    started_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ProgressTracker {
    next_id: u64,
    active: Option<ActiveOperation>,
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
        id
    }

    pub(crate) fn clear(&mut self, id: u64) {
        if self.active.is_some_and(|op| op.id == id) {
            self.active = None;
        }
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
}
