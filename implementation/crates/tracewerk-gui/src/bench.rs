//! Env-gated desktop executable benchmark harness for `REQ-0117` and `REQ-0118`.
//! Active only when `TRACEWERK_BENCH_STARTUP=1` or `TRACEWERK_BENCH_INTERACTIONS=1` is set.

use std::time::{Duration, Instant};

use gpui::{Context, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, Window};
use tracewerk_gui::model::DashboardTask;

use super::TracewerkWindow;

#[path = "bench-feedback.rs"]
mod feedback;

pub(super) enum BenchState {
    Startup {
        launch_start: Instant,
        scheduled: bool,
    },
    Interactions(Box<InteractionBench>),
    Feedback(Box<feedback::FeedbackBench>),
}

pub(super) struct InteractionBench {
    started: bool,
    phase: InteractionPhase,
    scroll_start: Instant,
    frame_start: Instant,
    offset: usize,
    scroll_intervals: Vec<Duration>,
    req_ids: Vec<String>,
    root_id: String,
    trial: usize,
    setup_done: bool,
    covered_waiting_render: bool,
    covered_rendered: bool,
    action_start: Option<Instant>,
    select_samples: Vec<Duration>,
    collapse_samples: Vec<Duration>,
    expand_samples: Vec<Duration>,
    search_samples: Vec<Duration>,
    covered_samples: Vec<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InteractionPhase {
    EnterTree,
    Scroll,
    Select,
    Collapse,
    Expand,
    Search,
    CoveredDrilldown,
    Done,
}

impl BenchState {
    pub(super) fn from_env(launch_start: Instant) -> Option<Self> {
        if std::env::var_os("TRACEWERK_BENCH_STARTUP").is_some() {
            Some(Self::Startup {
                launch_start,
                scheduled: false,
            })
        } else if std::env::var_os("TRACEWERK_BENCH_INTERACTIONS").is_some() {
            Some(Self::Interactions(Box::new(InteractionBench::new())))
        } else if std::env::var_os("TRACEWERK_BENCH_FEEDBACK").is_some() {
            Some(Self::Feedback(Box::new(feedback::FeedbackBench::new())))
        } else {
            None
        }
    }
}

impl InteractionBench {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started: false,
            phase: InteractionPhase::EnterTree,
            scroll_start: now,
            frame_start: now,
            offset: 0,
            scroll_intervals: Vec::new(),
            req_ids: Vec::new(),
            root_id: String::new(),
            trial: 0,
            setup_done: false,
            covered_waiting_render: false,
            covered_rendered: false,
            action_start: None,
            select_samples: Vec::with_capacity(30),
            collapse_samples: Vec::with_capacity(30),
            expand_samples: Vec::with_capacity(30),
            search_samples: Vec::with_capacity(30),
            covered_samples: Vec::with_capacity(30),
        }
    }
}

fn p95_ms(samples: &mut [Duration]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_unstable();
    let idx = ((samples.len() as f64) * 0.95).ceil() as usize;
    let clamped = idx.saturating_sub(1).min(samples.len().saturating_sub(1));
    samples[clamped].as_secs_f64() * 1000.0
}

impl TracewerkWindow {
    pub(super) fn maybe_drive_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bench) = self.bench.as_mut() else {
            return;
        };
        match bench {
            BenchState::Startup {
                launch_start,
                scheduled,
            } => {
                if !*scheduled && self.model.dashboard_shown() && self.model.report().is_some() {
                    *scheduled = true;
                    let start = *launch_start;
                    cx.on_next_frame(window, move |this, _, cx| {
                        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
                        let analysis_ms = this
                            .model
                            .last_analysis_duration()
                            .map_or(0.0, |d| d.as_secs_f64() * 1000.0);
                        let m = this.model.metrics();
                        println!("BENCH_STARTUP_MS={elapsed_ms:.3}");
                        println!("BENCH_ANALYSIS_MS={analysis_ms:.3}");
                        println!(
                            "BENCH_METRICS tree_rows={} drilldown={} violation={} detail={}",
                            m.tree_rows_built,
                            m.drilldown_rows_built,
                            m.violation_rows_built,
                            m.detail_builds
                        );
                        cx.quit();
                    });
                }
            }
            BenchState::Interactions(state) => {
                if !state.started && self.model.report().is_some() {
                    state.started = true;
                    state.req_ids = self
                        .model
                        .requirements()
                        .iter()
                        .take(30)
                        .map(|r| r.id.clone())
                        .collect();
                    state.root_id = self
                        .model
                        .root_ids()
                        .first()
                        .map(|s| (*s).to_string())
                        .unwrap_or_default();
                    self.model.start_task(DashboardTask::ExploreRequirements);
                    cx.notify();
                    cx.on_next_frame(window, |this, window, cx| {
                        this.step_interaction_bench(window, cx);
                    });
                }
            }
            BenchState::Feedback(_) => {
                self.drive_feedback_bench(window, cx);
            }
        }
    }

    pub(super) fn finish_covered_render_bench(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.covered_results_rendered.replace(false) {
            return;
        }
        let Some(BenchState::Interactions(state)) = self.bench.as_mut() else {
            return;
        };
        if state.covered_waiting_render {
            state.covered_waiting_render = false;
            state.covered_rendered = true;
            cx.on_next_frame(window, |this, window, cx| {
                this.step_interaction_bench(window, cx);
            });
        }
    }

    fn step_interaction_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BenchState::Interactions(state)) = self.bench.as_mut() else {
            return;
        };

        let scroll_duration = if cfg!(debug_assertions) {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(10)
        };
        let total = self.model.visible_row_count().max(1);

        match state.phase {
            InteractionPhase::EnterTree => {
                state.phase = InteractionPhase::Scroll;
                state.scroll_start = Instant::now();
                state.frame_start = Instant::now();
            }
            InteractionPhase::Scroll => {
                state.scroll_intervals.push(state.frame_start.elapsed());
                if state.scroll_start.elapsed() >= scroll_duration {
                    state.phase = InteractionPhase::Select;
                    state.trial = 0;
                    state.action_start = None;
                } else {
                    state.offset = (state.offset + 7) % total;
                    self.model.set_tree_scroll_offset(state.offset);
                    state.frame_start = Instant::now();
                    self.restore_tree_scroll_to_handle();
                    cx.notify();
                    cx.on_next_frame(window, |this, window, cx| {
                        this.step_interaction_bench(window, cx);
                    });
                    return;
                }
            }
            InteractionPhase::Select => {
                if let Some(start) = state.action_start.take() {
                    state.select_samples.push(start.elapsed());
                    state.trial += 1;
                }
                if state.trial >= 30 {
                    state.phase = InteractionPhase::Collapse;
                    state.trial = 0;
                    state.setup_done = false;
                }
            }
            InteractionPhase::Collapse => {
                if let Some(start) = state.action_start.take() {
                    state.collapse_samples.push(start.elapsed());
                    state.trial += 1;
                    state.setup_done = false;
                }
                if state.trial >= 30 {
                    state.phase = InteractionPhase::Expand;
                    state.trial = 0;
                    state.setup_done = false;
                }
            }
            InteractionPhase::Expand => {
                if let Some(start) = state.action_start.take() {
                    state.expand_samples.push(start.elapsed());
                    state.trial += 1;
                    state.setup_done = false;
                }
                if state.trial >= 30 {
                    state.phase = InteractionPhase::Search;
                    state.trial = 0;
                    state.setup_done = false;
                }
            }
            InteractionPhase::Search => {
                if let Some(start) = state.action_start.take() {
                    state.search_samples.push(start.elapsed());
                    state.trial += 1;
                }
                if state.trial >= 30 {
                    state.phase = InteractionPhase::CoveredDrilldown;
                    state.trial = 0;
                    state.setup_done = false;
                }
            }
            InteractionPhase::CoveredDrilldown => {
                if state.covered_rendered {
                    state.covered_rendered = false;
                    if let Some(start) = state.action_start.take() {
                        state.covered_samples.push(start.elapsed());
                        state.trial += 1;
                    }
                }
                if state.trial >= 30 {
                    state.phase = InteractionPhase::Done;
                }
            }
            InteractionPhase::Done => {}
        }

        let Some(BenchState::Interactions(state)) = self.bench.as_mut() else {
            return;
        };
        match state.phase {
            InteractionPhase::Scroll => {
                state.frame_start = Instant::now();
                cx.notify();
                cx.on_next_frame(window, |this, window, cx| {
                    this.step_interaction_bench(window, cx);
                });
            }
            InteractionPhase::Select => {
                let id = state.req_ids[state.trial % state.req_ids.len()].clone();
                state.action_start = Some(Instant::now());
                self.model.select(&id);
                cx.notify();
                cx.on_next_frame(window, |this, window, cx| {
                    this.step_interaction_bench(window, cx);
                });
            }
            InteractionPhase::Collapse => {
                let root_id = state.root_id.clone();
                if !state.setup_done {
                    state.setup_done = true;
                    self.model.expand(&root_id);
                } else {
                    state.action_start = Some(Instant::now());
                    self.model.collapse(&root_id);
                }
                cx.notify();
                cx.on_next_frame(window, |this, window, cx| {
                    this.step_interaction_bench(window, cx);
                });
            }
            InteractionPhase::Expand => {
                let root_id = state.root_id.clone();
                if !state.setup_done {
                    state.setup_done = true;
                    self.model.collapse(&root_id);
                } else {
                    state.action_start = Some(Instant::now());
                    self.model.expand(&root_id);
                }
                cx.notify();
                cx.on_next_frame(window, |this, window, cx| {
                    this.step_interaction_bench(window, cx);
                });
            }
            InteractionPhase::Search => {
                let query = if state.trial % 2 == 0 { "REQ" } else { "" };
                state.action_start = Some(Instant::now());
                self.model.set_search(query);
                cx.notify();
                cx.on_next_frame(window, |this, window, cx| {
                    this.step_interaction_bench(window, cx);
                });
            }
            InteractionPhase::CoveredDrilldown => {
                if !state.setup_done {
                    state.setup_done = true;
                    self.model.show_dashboard();
                    cx.notify();
                    cx.on_next_frame(window, |this, window, cx| {
                        this.step_interaction_bench(window, cx);
                    });
                } else if self.model.active_category().is_some() {
                    self.model.close_category();
                    cx.notify();
                    cx.on_next_frame(window, |this, window, cx| {
                        this.step_interaction_bench(window, cx);
                    });
                } else if let Some(bounds) = self.covered_button_bounds.get() {
                    let center = bounds.center();
                    let entity = cx.entity().clone();
                    window.on_next_frame(move |window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseDown(MouseDownEvent {
                                button: MouseButton::Left,
                                position: center,
                                modifiers: Modifiers::default(),
                                click_count: 1,
                                first_mouse: false,
                            }),
                            cx,
                        );
                        entity.update(cx, |this, _| {
                            if let Some(BenchState::Interactions(s)) = this.bench.as_mut() {
                                s.action_start = Some(Instant::now());
                                s.covered_waiting_render = true;
                            }
                        });
                        window.dispatch_event(
                            PlatformInput::MouseUp(MouseUpEvent {
                                button: MouseButton::Left,
                                position: center,
                                modifiers: Modifiers::default(),
                                click_count: 1,
                            }),
                            cx,
                        );
                    });
                } else {
                    cx.notify();
                    cx.on_next_frame(window, |this, window, cx| {
                        this.step_interaction_bench(window, cx);
                    });
                }
            }
            InteractionPhase::Done => {
                let scroll_p95 = p95_ms(&mut state.scroll_intervals);
                let select_p95 = p95_ms(&mut state.select_samples);
                let collapse_p95 = p95_ms(&mut state.collapse_samples);
                let expand_p95 = p95_ms(&mut state.expand_samples);
                let search_p95 = p95_ms(&mut state.search_samples);
                let covered_p95 = p95_ms(&mut state.covered_samples);
                println!("BENCH_SCROLL_P95_MS={scroll_p95:.3}");
                println!("BENCH_SELECT_P95_MS={select_p95:.3}");
                println!("BENCH_COLLAPSE_P95_MS={collapse_p95:.3}");
                println!("BENCH_EXPAND_P95_MS={expand_p95:.3}");
                println!("BENCH_SEARCH_P95_MS={search_p95:.3}");
                println!("BENCH_COVERED_P95_MS={covered_p95:.3}");
                cx.quit();
            }
            InteractionPhase::EnterTree => {}
        }
    }
}
