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
use tracewerk_gui::model::{GraphNodeKind, ViewModel};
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

    fn graph_row() -> gpui::Div {
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(size("space-1"))
    }

    /// A short vertical line that joins two rows of the graph.
    fn graph_edge() -> gpui::Div {
        div()
            .w(size("space-1") / 4.0)
            .h(size("space-3"))
            .mx_auto()
            .bg(color("line"))
    }

    fn graph_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let graph = self.model.graph()?;
        let mut panel = div()
            .id("graph")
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
            .bg(color("bg-1"));
        let parents = self
            .model
            .selected_requirement()
            .map(|r| r.parent_ids.clone())
            .unwrap_or_default();
        // Parents above, the selection in the center, children below, links last.
        let mut parent_row = Self::graph_row();
        let mut center_row = Self::graph_row();
        let mut child_row = Self::graph_row();
        let mut link_row = Self::graph_row();
        let (mut has_parents, mut has_children, mut has_links) = (false, false, false);
        for node in graph.nodes {
            let tag = match node.kind {
                GraphNodeKind::Requirement if node.id == graph.center => "selected",
                GraphNodeKind::Requirement if parents.contains(&node.id) => "parent",
                GraphNodeKind::Requirement => "child",
                GraphNodeKind::Arch => "architecture",
                GraphNodeKind::Impl => "implementation",
                GraphNodeKind::Ver => "verification",
            };
            let text = format!("{tag} {}", node.label);
            let mut item = div()
                .id(SharedString::from(format!("graph-{tag}-{}", node.id)))
                .p(size("space-1"))
                .border_1()
                .border_color(color("line"))
                .rounded(size("radius-sm"));
            if node.kind == GraphNodeKind::Requirement && node.id != graph.center {
                let id = node.id.clone();
                item = item.on_click(cx.listener(move |this, _, _, cx| {
                    this.model.follow(&id);
                    cx.notify();
                }));
            } else if node.id == graph.center {
                item = item.bg(color("accent-soft")).border_color(color("ink"));
            }
            let item = item.child(Self::text(TextRole::Ui, text));
            match tag {
                "selected" => center_row = center_row.child(item),
                "parent" => {
                    has_parents = true;
                    parent_row = parent_row.child(item);
                }
                "child" => {
                    has_children = true;
                    child_row = child_row.child(item);
                }
                _ => {
                    has_links = true;
                    link_row = link_row.child(item);
                }
            }
        }
        if has_parents {
            panel = panel.child(parent_row).child(Self::graph_edge());
        }
        panel = panel.child(center_row);
        if has_children {
            panel = panel.child(Self::graph_edge()).child(child_row);
        }
        if has_links {
            panel = panel.child(Self::graph_edge()).child(link_row);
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
                    .child({
                        let mut back = Button::new("back")
                            .label("Back")
                            .disabled(!self.model.can_back());
                        if self.model.can_back() {
                            back = back.on_click(cx.listener(|this, _, _, cx| {
                                this.model.back();
                                cx.notify();
                            }));
                        }
                        back
                    })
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
                    .children(self.graph_panel(cx))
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
