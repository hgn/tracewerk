//! The Market Bell window: title bar with Open and Reload, summary line, requirement tree.
//! No analysis logic lives here. All data comes from `ViewModel`.

use std::path::PathBuf;

use gpui::{
    App, Context, FocusHandle, FontWeight, Hsla, IntoElement, ParentElement, PathPromptOptions,
    Render, SharedString, Styled, Window, div, prelude::*, px, rgb,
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
    search_focus: FocusHandle,
}

impl MarketBell {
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

    fn text(role: TextRole, text: impl Into<SharedString>) -> gpui::Div {
        fonts::with_role(div(), role).child(text.into())
    }

    fn search_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.model.search().to_string();
        let shown = if text.is_empty() {
            "Search title or ID".to_string()
        } else {
            text.clone()
        };
        let ink = if text.is_empty() { "ink-faint" } else { "ink" };
        div()
            .id("search")
            .track_focus(&self.search_focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                let mut text = this.model.search().to_string();
                if event.keystroke.key == "backspace" {
                    text.pop();
                } else if let Some(input) = &event.keystroke.key_char
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                {
                    text.push_str(input);
                }
                this.model.set_search(&text);
                cx.notify();
            }))
            .flex_1()
            .h(size("row-height"))
            .px(size("space-2"))
            .flex()
            .items_center()
            .bg(color("bg-2"))
            .border_1()
            .border_color(color("line-strong"))
            .rounded(size("radius-sm"))
            .text_color(color(ink))
            .child(shown)
    }

    fn inspector(&self) -> Option<gpui::Stateful<gpui::Div>> {
        let info = self.model.inspector()?;
        let mut panel = div()
            .id("inspector")
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .overflow_y_scroll()
            .w(size("inspector-width"))
            .gap(size("space-1"))
            .p(size("space-3"))
            .border_l_1()
            .border_color(color("line"))
            .bg(color("bg-1"))
            .child(Self::text(TextRole::Id, format!("ID {}", info.id)))
            .child(Self::text(TextRole::Ui, format!("Title {}", info.title)))
            .child(Self::text(TextRole::Ui, format!("Status {}", info.status)))
            .child(Self::text(
                TextRole::Ui,
                format!("Covered {}", info.covered),
            ))
            .child(Self::text(
                TextRole::Ui,
                format!("Verification {}", info.verification_state),
            ))
            .child(Self::text(TextRole::Ui, "Locations").font_weight(FontWeight::SEMIBOLD));
        for loc in &info.locations {
            panel = panel.child(Self::text(
                TextRole::Path,
                format!("{} {}:{}", loc.kind, loc.file, loc.line),
            ));
        }
        panel = panel.child(Self::text(TextRole::Ui, "Tests").font_weight(FontWeight::SEMIBOLD));
        for test in &info.tests {
            panel = panel.child(Self::text(
                TextRole::Ui,
                format!("{} {} {}", test.classname, test.name, test.outcome),
            ));
        }
        Some(panel)
    }

    fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = layout::requirement_list();
        let selected = self.model.selected_id().map(str::to_string);
        for row in self.model.visible_rows() {
            let row_id = row.id.clone();
            let is_selected = selected.as_deref() == Some(row.id.as_str());
            let badge = if row.covered { "covered" } else { "uncovered" };
            let badge_color = color(if row.covered { "covered" } else { "uncovered" });
            list = list.child(
                div()
                    .id(SharedString::from(format!("row-{}", row.id)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.select(&row_id);
                        cx.notify();
                    }))
                    .bg(if is_selected {
                        color("accent-soft")
                    } else {
                        color("bg-0")
                    })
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
                    )
                    .child(self.search_box(cx)),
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
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.rows(cx))
                    .children(self.inspector()),
            )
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
                cx.new(|cx| MarketBell::new(model, cx))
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
