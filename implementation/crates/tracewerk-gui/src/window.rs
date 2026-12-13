//! The Tracewerk window: toolbar, requirement tree, trace graph or coverage overview,
//! inspector and status bar.
//! No analysis logic lives here. All data comes from `ViewModel`.

use std::path::PathBuf;

use gpui::{
    App, Context, FocusHandle, Hsla, IntoElement, ParentElement, PathPromptOptions, Render,
    ScrollHandle, Styled, Window, div, prelude::*, px, rgb,
};

use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::model::ViewModel;
use tracewerk_gui::tokens;

#[path = "diagnostics.rs"]
mod diagnostics;
#[path = "explorer.rs"]
mod explorer;
#[path = "graph.rs"]
mod graph;
#[path = "inspector.rs"]
mod inspector;
#[path = "overview.rs"]
mod overview;
#[path = "toolbar.rs"]
mod toolbar;
#[path = "widgets.rs"]
mod widgets;

fn color(name: &str, theme: tokens::Theme) -> Hsla {
    let hex = tokens::color_value(name, theme).expect("token exists");
    rgb(hex).into()
}

fn size(name: &str) -> gpui::Pixels {
    px(tokens::length(name).expect("token exists"))
}

pub struct TracewerkWindow {
    model: ViewModel,
    theme: tokens::Theme,
    search_focus: FocusHandle,
    tree_scroll: ScrollHandle,
    last_tree_scroll_offset: usize,
}

impl TracewerkWindow {
    pub fn new(model: ViewModel, cx: &mut Context<Self>) -> Self {
        Self {
            model,
            theme: tokens::Theme::Light,
            search_focus: cx.focus_handle(),
            tree_scroll: ScrollHandle::new(),
            last_tree_scroll_offset: 0,
        }
    }

    fn open_chooser(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose the manifest file (tracewerk.toml)".into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen: Option<PathBuf> = match receiver.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            if let Some(path) = chosen {
                this.update(cx, |this, cx| {
                    this.model.open_path(&path);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}

impl Render for TracewerkWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_dark = matches!(
            window.appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        self.theme = tokens::Theme::from_system_dark(is_dark);
        let viewport = window.viewport_size();
        let metrics = tracewerk_gui::layout::compute_layout(
            f32::from(viewport.width),
            f32::from(viewport.height),
        );
        let offset = self.model.tree_scroll_offset();
        if offset != self.last_tree_scroll_offset {
            self.tree_scroll.scroll_to_item(offset);
            self.last_tree_scroll_offset = offset;
        }
        if !self.model.diagnostics().is_empty() {
            return fonts::with_role(div(), TextRole::Ui)
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.modifiers.control && event.keystroke.key == "r" {
                        this.model.handle_ctrl_r();
                        cx.notify();
                    }
                }))
                .flex()
                .flex_col()
                .size_full()
                .bg(color("bg-0", self.theme))
                .text_color(color("ink", self.theme))
                .text_size(size("body"))
                .child(self.toolbar(cx, &metrics))
                .child(self.diagnostics_panel(cx))
                .child(self.status_bar());
        }
        let center = match self.graph_panel(cx) {
            Some(graph) => graph,
            None => self.overview_panel(cx, &metrics),
        };
        fonts::with_role(div(), TextRole::Ui)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.control && event.keystroke.key == "r" {
                    this.model.handle_ctrl_r();
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .bg(color("bg-0", self.theme))
            .text_color(color("ink", self.theme))
            .text_size(size("body"))
            .child(self.toolbar(cx, &metrics))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .children(metrics.panes.explorer.then(|| self.explorer(cx, &metrics)))
                    .child(center)
                    .children(
                        metrics
                            .panes
                            .inspector
                            .then(|| self.inspector(&metrics))
                            .flatten(),
                    ),
            )
            .child(self.status_bar())
    }
}

pub fn run(model: ViewModel) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            cx.text_system()
                .add_fonts(
                    fonts::embedded_fonts()
                        .into_iter()
                        .map(std::borrow::Cow::Borrowed)
                        .collect(),
                )
                .expect("embedded fonts load");
            cx.activate(true);
            let opened = gpui_kit::open_window(gpui::WindowOptions::default(), cx, move |_, cx| {
                cx.new(|cx| TracewerkWindow::new(model, cx))
            });
            cx.spawn(async move |_| opened.await.map(|_| ()))
                .detach_and_log_err(cx);
        });
}
