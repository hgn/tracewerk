//! Env-gated Northline release feedback benchmark for `REQ-0122` and `REQ-0088`.
//! Active only when `TRACEWERK_BENCH_FEEDBACK=1` is set.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, Window};
use tracewerk_gui::model::{
    AppCommand, Clipboard, DashboardTask, FEEDBACK_LIMIT_MS, FocusTarget, HealthCategory,
    TimedCommand,
};

use super::super::TracewerkWindow;
use super::BenchState;

const TRIALS_PER_COMMAND: usize = 20;

#[derive(Default)]
struct BenchClipboard;

impl Clipboard for BenchClipboard {
    fn write(&mut self, _text: &str) -> Result<(), String> {
        Ok(())
    }
}

pub(in crate::window) struct FeedbackBench {
    started: bool,
    in_flight: bool,
    manifest: PathBuf,
    req_a: String,
    req_b: String,
    cmd_idx: usize,
    trial: usize,
    prev_sample_count: usize,
    samples: [Vec<u64>; TimedCommand::ALL.len()],
}

impl FeedbackBench {
    pub(super) fn new() -> Self {
        Self {
            started: false,
            in_flight: false,
            manifest: PathBuf::new(),
            req_a: String::new(),
            req_b: String::new(),
            cmd_idx: 0,
            trial: 0,
            prev_sample_count: 0,
            samples: std::array::from_fn(|_| Vec::new()),
        }
    }
}

fn p95_u64(samples: &mut [u64]) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    samples.sort_unstable();
    let idx = ((samples.len() as f64) * 0.95).ceil() as usize;
    let clamped = idx.saturating_sub(1).min(samples.len().saturating_sub(1));
    samples[clamped]
}

impl TracewerkWindow {
    pub(super) fn drive_feedback_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BenchState::Feedback(state)) = self.bench.as_mut() else {
            return;
        };
        if state.started || self.model.report().is_none() {
            return;
        }
        let Some(manifest) = self.model.manifest_path().map(|p| p.to_path_buf()) else {
            return;
        };
        let Some(req_a) = self.model.requirements().first().map(|r| r.id.clone()) else {
            return;
        };
        let Some(req_b) = self.model.requirements().get(1).map(|r| r.id.clone()) else {
            return;
        };
        state.started = true;
        state.manifest = manifest;
        state.req_a = req_a;
        state.req_b = req_b;
        state.prev_sample_count = self.model.command_feedback_samples().len();
        self.start_next_feedback_trial(window, cx);
    }

    fn start_next_feedback_trial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BenchState::Feedback(state)) = self.bench.as_mut() else {
            return;
        };
        if state.in_flight {
            return;
        }
        if state.cmd_idx >= TimedCommand::ALL.len() {
            let mut total_violations = 0usize;
            for (idx, cmd) in TimedCommand::ALL.iter().enumerate() {
                let mut vals = state.samples[idx].clone();
                let max = vals.iter().copied().max().unwrap_or(0);
                let p95 = p95_u64(&mut vals);
                let violations = vals.iter().filter(|&&ms| ms >= FEEDBACK_LIMIT_MS).count();
                total_violations += violations;
                println!("BENCH_FEEDBACK_{}_P95_MS={p95}", cmd.key());
                println!("BENCH_FEEDBACK_{}_MAX_MS={max}", cmd.key());
            }
            println!("BENCH_FEEDBACK_VIOLATIONS={total_violations}");
            cx.quit();
            return;
        }

        let cmd = TimedCommand::ALL[state.cmd_idx];
        let trial = state.trial;
        let hold_500ms = trial == 0;
        let manifest = state.manifest.clone();
        let req_a = state.req_a.clone();
        let req_b = state.req_b.clone();
        state.in_flight = true;
        state.prev_sample_count = self.model.command_feedback_samples().len();

        match cmd {
            TimedCommand::Impact => {
                let target = if trial.is_multiple_of(2) {
                    &req_a
                } else {
                    &req_b
                };
                self.model.select(target);
                let _ = self.model.revise_selected();
                let request = self.model.begin_revision_impact().expect("impact request");
                let op_id = request.progress_id();
                self.schedule_progress_refresh(op_id, cx);
                cx.notify();
                let work = cx.background_executor().spawn(async move {
                    if hold_500ms {
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    request.run()
                });
                cx.spawn_in(window, async move |this, cx| {
                    let result = work.await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.model.finish_revision_impact(result);
                        cx.notify();
                        cx.on_next_frame(window, |this, window, cx| {
                            this.finish_feedback_trial(window, cx);
                        });
                    });
                })
                .detach();
            }
            TimedCommand::TaskStart => {
                let _ = self.model.dispatch(AppCommand::ShowDashboard);
                let task = if trial.is_multiple_of(2) {
                    DashboardTask::ExploreRequirements
                } else {
                    DashboardTask::ReviewFailedRequirements
                };
                let request = self.model.prepare_start_task(task);
                let op_id = request.progress_id();
                self.schedule_progress_refresh(op_id, cx);
                cx.notify();
                let work = cx.background_executor().spawn(async move { request.run() });
                cx.spawn_in(window, async move |this, cx| {
                    let result = work.await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        let _ = this.model.apply_start_task(result);
                        cx.notify();
                        cx.on_next_frame(window, |this, window, cx| {
                            this.finish_feedback_trial(window, cx);
                        });
                    });
                })
                .detach();
            }
            TimedCommand::Open | TimedCommand::Reload | TimedCommand::Retry => {
                let request = match cmd {
                    TimedCommand::Open => self.model.begin_open(&manifest).expect("open request"),
                    TimedCommand::Reload => self.model.begin_reload().expect("reload request"),
                    TimedCommand::Retry => self.model.begin_retry().expect("retry request"),
                    _ => unreachable!(),
                };
                let op_id = request.progress_id();
                self.schedule_progress_refresh(op_id, cx);
                cx.notify();
                let work = cx.background_executor().spawn(async move {
                    if hold_500ms {
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    request.run()
                });
                cx.spawn_in(window, async move |this, cx| {
                    let result = work.await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.model.finish_analysis(result);
                        cx.notify();
                        cx.on_next_frame(window, |this, window, cx| {
                            this.finish_feedback_trial(window, cx);
                        });
                    });
                })
                .detach();
            }
            _ => {
                let mut clipboard = BenchClipboard;
                match cmd {
                    TimedCommand::Select => {
                        let target = if self.model.selected_id() == Some(req_a.as_str()) {
                            &req_b
                        } else {
                            &req_a
                        };
                        self.model.select(target);
                    }
                    TimedCommand::Search => {
                        let query = if self.model.search() == req_a.as_str() {
                            &req_b
                        } else {
                            &req_a
                        };
                        self.model.set_search(query);
                    }
                    TimedCommand::Drilldown => {
                        let cat = if trial.is_multiple_of(2) {
                            HealthCategory::Uncovered
                        } else {
                            HealthCategory::Covered
                        };
                        let _ = self.model.open_category(cat);
                    }
                    TimedCommand::Back => {
                        self.model.select(&req_a);
                        self.model.select(&req_b);
                        self.model.back();
                    }
                    TimedCommand::NewId => {
                        let _ = self.model.new_id();
                    }
                    TimedCommand::Edit => {
                        if self.model.active_draft().is_none() {
                            let _ = self.model.new_id();
                        }
                        self.model.set_draft_title(&format!("Bench edit {trial}"));
                    }
                    TimedCommand::Undo => {
                        if self.model.active_draft().is_none() {
                            let _ = self.model.new_id();
                        }
                        self.model.set_focus(FocusTarget::DraftTitle);
                        self.model.set_draft_title(&format!("Bench undo {trial}"));
                        let _ = self.model.undo_draft();
                    }
                    TimedCommand::Copy => {
                        self.model.select(&req_a);
                        let _ = self.model.copy_id_with(&mut clipboard);
                    }
                    TimedCommand::Resume => {
                        if self.model.last_task_context().is_none() {
                            let _ = self.model.start_task(DashboardTask::ExploreRequirements);
                        }
                        let _ = self.model.dispatch(AppCommand::ShowDashboard);
                        let _ = self.model.resume_task();
                    }
                    TimedCommand::TaskStart
                    | TimedCommand::Open
                    | TimedCommand::Reload
                    | TimedCommand::Retry
                    | TimedCommand::Impact => unreachable!(),
                }
                cx.notify();
                cx.on_next_frame(window, |this, window, cx| {
                    this.finish_feedback_trial(window, cx);
                });
            }
        }
    }

    fn finish_feedback_trial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.model.command_feedback_samples().len();
        let last = self.model.last_command_feedback_sample();
        let Some(BenchState::Feedback(state)) = self.bench.as_mut() else {
            return;
        };
        if count <= state.prev_sample_count {
            cx.on_next_frame(window, |this, window, cx| {
                this.finish_feedback_trial(window, cx);
            });
            return;
        }
        let sample = last.expect("recorded command feedback sample");
        let cmd = TimedCommand::ALL[state.cmd_idx];
        assert_eq!(sample.command, cmd);
        if state.trial == 0
            && matches!(
                cmd,
                TimedCommand::Open | TimedCommand::Reload | TimedCommand::Retry
            )
        {
            assert!(
                sample.feedback_ms >= 100,
                "{:?} 500ms-hold sample {}ms recorded before progress label appeared",
                cmd.key(),
                sample.feedback_ms
            );
        }
        state.samples[state.cmd_idx].push(sample.feedback_ms);
        state.in_flight = false;
        state.trial += 1;
        if state.trial >= TRIALS_PER_COMMAND {
            state.trial = 0;
            state.cmd_idx += 1;
        }
        self.start_next_feedback_trial(window, cx);
    }
}
