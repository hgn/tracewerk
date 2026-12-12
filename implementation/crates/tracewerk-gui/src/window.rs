//! The Market Bell window: title bar with Open and Reload, summary line, requirement tree.
//! No analysis logic lives here. All data comes from `ViewModel`.

use std::path::PathBuf;

use gpui::{
    App, Context, FontWeight, Hsla, IntoElement, ParentElement, PathPromptOptions, Render,
    SharedString, Styled, Window, div, prelude::*, px, rgb,
};
use gpui_kit::component::button::{Button, ButtonVariants};

use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::layout;
use tracewerk_gui::model::ViewModel;
use tracewerk_gui::tokens;

fn color(name: &str) -> Hsla {
    let token = tokens::color(name).expect("token exists");
    rgb(token.dark).into()
}

fn size(name: &str) -> gpui::Pixels {
    px(tokens::length(name).expect("token exists"))
}

pub struct MarketBell {
    model: ViewModel,
}

impl MarketBell {
    pub fn new(model: ViewModel) -> Self {
        Self { model }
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

    fn text(role: TextRole, text: impl Into<SharedString>) -> gpui::Div {
        fonts::with_role(div(), role).child(text.into())
    }

    fn rows(&self) -> impl IntoElement {
        let mut list = layout::requirement_list();
        for row in self.model.tree_rows() {
            let badge = if row.covered { "covered" } else { "uncovered" };
            let badge_color = color(if row.covered { "covered" } else { "uncovered" });
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-2"))
                    .flex_none()
                    .h(size("row-height"))
                    .pl(size("space-3") + size("space-4") * row.depth as f32)
                    .pr(size("space-3"))
                    .border_b_1()
                    .border_color(color("line"))
                    .text_size(size("body"))
                    .child(
                        Self::text(TextRole::Id, row.id.clone())
                            .text_size(size("id"))
                            .text_color(color("ink-muted")),
                    )
                    .child(Self::text(TextRole::Ui, row.title.clone()).flex_1())
                    .child(
                        Self::text(TextRole::Ui, badge)
                            .text_size(size("caption"))
                            .text_color(badge_color),
                    )
                    .child(
                        Self::text(TextRole::Ui, row.verification_state.clone())
                            .text_size(size("caption"))
                            .text_color(color("ink-muted")),
                    ),
            );
        }
        list
    }
}

impl Render for MarketBell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let summary = if self.model.needs_chooser() {
            "Choose a manifest file to start".to_string()
        } else if let Some(error) = self.model.error() {
            error.to_string()
        } else {
            format!("covered {} of {}", self.model.covered(), self.model.total())
        };
        let path = self
            .model
            .manifest_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        fonts::with_role(div(), TextRole::Ui)
            .flex()
            .flex_col()
            .size_full()
            .bg(color("bg-0"))
            .text_color(color("ink"))
            .text_size(size("body"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-2"))
                    .flex_none()
                    .h(size("titlebar-height"))
                    .px(size("space-3"))
                    .bg(color("bg-1"))
                    .border_b_1()
                    .border_color(color("line"))
                    .child(
                        Button::new("open")
                            .primary()
                            .label("Open")
                            .on_click(cx.listener(|this, _, _, cx| this.open_chooser(cx))),
                    )
                    .child(Button::new("reload").label("Reload").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.model.reload();
                            cx.notify();
                        },
                    )))
                    .child(
                        Self::text(TextRole::Path, path)
                            .text_size(size("id"))
                            .text_color(color("ink-muted")),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .h(size("row-height"))
                    .px(size("space-3"))
                    .flex()
                    .items_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(summary),
            )
            .child(self.rows())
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
                cx.new(|_| MarketBell::new(model))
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
