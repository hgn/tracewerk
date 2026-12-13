//! The Tracewerk window: toolbar, requirement tree, trace graph or coverage overview,
//! inspector and status bar.
//! No analysis logic lives here. All data comes from `ViewModel`.

use std::path::PathBuf;

use gpui::{
    App, Context, FocusHandle, Hsla, IntoElement, ParentElement, PathPromptOptions, Render, Styled,
    Window, div, prelude::*, px, rgb,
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

fn color(name: &str) -> Hsla {
    let token = tokens::color(name).expect("token exists");
    rgb(token.dark).into()
}

fn size(name: &str) -> gpui::Pixels {
    px(tokens::length(name).expect("token exists"))
}

pub struct TracewerkWindow {
    model: ViewModel,
    search_focus: FocusHandle,
}

impl TracewerkWindow {
    pub fn new(model: ViewModel, cx: &mut Context<Self>) -> Self {
        Self {
            model,
            search_focus: cx.focus_handle(),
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.model.diagnostics().is_empty() {
            return fonts::with_role(div(), TextRole::Ui)
                .flex()
                .flex_col()
                .size_full()
                .bg(color("bg-0"))
                .text_color(color("ink"))
                .text_size(size("body"))
                .child(self.toolbar(cx))
                .child(self.diagnostics_panel(cx))
                .child(self.status_bar());
        }
        let center = match self.graph_panel(cx) {
            Some(graph) => graph,
            None => self.overview_panel(cx),
        };
        fonts::with_role(div(), TextRole::Ui)
            .flex()
            .flex_col()
            .size_full()
            .bg(color("bg-0"))
            .text_color(color("ink"))
            .text_size(size("body"))
            .child(self.toolbar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.explorer(cx))
                    .child(center)
                    .children(self.inspector()),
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
            let auto_open = model.needs_chooser();
            let opened = gpui_kit::open_window(gpui::WindowOptions::default(), cx, move |_, cx| {
                cx.new(|cx| TracewerkWindow::new(model, cx))
            });
            cx.spawn(async move |cx| {
                let Ok((_, view)) = opened.await else {
                    return;
                };
                if auto_open {
                    view.update(cx, |this, cx| this.open_chooser(cx));
                }
            })
            .detach();
        });
}
