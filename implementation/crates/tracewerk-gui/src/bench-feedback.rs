//! Env-gated Northline release feedback benchmark for `REQ-0122` and `REQ-0088`.
//! Active only when `TRACEWERK_BENCH_FEEDBACK=1` is set.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, Window};
use tracewerk_gui::model::{FEEDBACK_LIMIT_MS, ProgressOperation};

use super::super::TracewerkWindow;
use super::BenchState;

const TRIALS_PER_COMMAND: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FeedbackCommand {
    Open,
    Reload,
    Retry,
    Impact,
}

impl FeedbackCommand {
    const ALL: [Self; 4] = [Self::Open, Self::Reload, Self::Retry, Self::Impact];

    fn key(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Reload => "RELOAD",
            Self::Retry => "RETRY",
            Self::Impact => "IMPACT",
        }
    }
}

pub(in crate::window) struct FeedbackBench {
    started: bool,
    in_flight: bool,
    manifest: PathBuf,
    req_id: String,
    cmd_idx: usize,
    trial: usize,
    prev_sample_count: usize,
    samples: [Vec<u64>; 4],
}

impl FeedbackBench {
    pub(super) fn new() -> Self {
        Self {
            started: false,
            in_flight: false,
            manifest: PathBuf::new(),
            req_id: String::new(),
            cmd_idx: 0,
            trial: 0,
            prev_sample_count: 0,
            samples: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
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
        let Some(req_id) = self.model.requirements().first().map(|r| r.id.clone()) else {
            return;
        };
        state.started = true;
        state.manifest = manifest;
        state.req_id = req_id;
        state.prev_sample_count = self.model.feedback_samples().len();
        self.start_next_feedback_trial(window, cx);
    }

    fn start_next_feedback_trial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BenchState::Feedback(state)) = self.bench.as_mut() else {
            return;
        };
        if state.in_flight {
            return;
        }
        if state.cmd_idx >= FeedbackCommand::ALL.len() {
            let mut total_violations = 0usize;
            for (idx, cmd) in FeedbackCommand::ALL.iter().enumerate() {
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

        let cmd = FeedbackCommand::ALL[state.cmd_idx];
        let hold_500ms = state.trial == 0;
        let manifest = state.manifest.clone();
        let req_id = state.req_id.clone();
        state.in_flight = true;
        state.prev_sample_count = self.model.feedback_samples().len();

        if cmd == FeedbackCommand::Impact {
            self.model.select(&req_id);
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
        } else {
            let request = match cmd {
                FeedbackCommand::Open => self.model.begin_open(&manifest),
                FeedbackCommand::Reload => self.model.begin_reload().expect("reload request"),
                FeedbackCommand::Retry => self.model.begin_retry().expect("retry request"),
                FeedbackCommand::Impact => unreachable!(),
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
    }

    fn finish_feedback_trial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.model.feedback_samples().len();
        let last = self.model.last_feedback_sample();
        let Some(BenchState::Feedback(state)) = self.bench.as_mut() else {
            return;
        };
        if count <= state.prev_sample_count {
            cx.on_next_frame(window, |this, window, cx| {
                this.finish_feedback_trial(window, cx);
            });
            return;
        }
        let sample = last.expect("recorded feedback sample");
        let cmd = FeedbackCommand::ALL[state.cmd_idx];
        let expected_op = match cmd {
            FeedbackCommand::Open => ProgressOperation::Open,
            FeedbackCommand::Reload => ProgressOperation::Reload,
            FeedbackCommand::Retry => ProgressOperation::Retry,
            FeedbackCommand::Impact => ProgressOperation::Impact,
        };
        assert_eq!(sample.operation, expected_op);
        if state.trial == 0 && cmd != FeedbackCommand::Impact {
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
