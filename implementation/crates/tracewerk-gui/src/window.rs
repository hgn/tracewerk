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

    fn graph_node(
        &self,
        node: &tracewerk_gui::model::GraphNode,
        tag: &str,
        center: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let clickable = node.kind == GraphNodeKind::Requirement && !center;
        let mut item = div()
            .id(SharedString::from(format!("graph-{tag}-{}", node.id)))
            .flex()
            .flex_col()
            .flex_none()
            .max_w(size("explorer-width"))
            .px(size("space-3"))
            .py(size("space-2"))
            .gap(size("space-1"))
            .border_1()
            .rounded(size("radius-md"))
            .bg(color(if center { "accent-soft" } else { "bg-2" }))
            .border_color(color(if center {
                "accent"
            } else if clickable {
                "line-strong"
            } else {
                "line"
            }));
        if clickable {
            let id = node.id.clone();
            item = item
                .cursor_pointer()
                .hover(|s| s.bg(color("bg-3")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.follow(&id);
                    cx.notify();
                }));
        }
        let hint = if clickable { " \u{2192}" } else { "" };
        item.child(
            Self::text(TextRole::Ui, format!("{tag}{hint}"))
                .text_size(size("caption"))
                .text_color(color(if clickable { "accent" } else { "ink-muted" })),
        )
        .child(
            Self::text(
                if node.kind == GraphNodeKind::Requirement {
                    TextRole::Ui
                } else {
                    TextRole::Path
                },
                node.label.clone(),
            )
            .text_size(size("body"))
            .font_weight(if center {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            }),
        )
    }

    fn connector() -> gpui::Div {
        div()
            .flex_none()
            .w(px(2.0))
            .h(size("space-6"))
            .bg(color("line-strong"))
    }

    fn band(nodes: Vec<gpui::Stateful<gpui::Div>>) -> gpui::Div {
        let mut row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .justify_center()
            .gap(size("space-3"));
        for n in nodes {
            row = row.child(n);
        }
        row
    }

    fn graph_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let graph = self.model.graph()?;
        let (mut parents, mut center, mut children, mut links) = (vec![], vec![], vec![], vec![]);
        let parent_ids = self
            .model
            .selected_requirement()
            .map(|r| r.parent_ids.clone())
            .unwrap_or_default();
        for node in &graph.nodes {
            match node.kind {
                GraphNodeKind::Requirement if node.id == graph.center => {
                    center.push(self.graph_node(node, "selected", true, cx))
                }
                GraphNodeKind::Requirement if parent_ids.contains(&node.id) => {
                    parents.push(self.graph_node(node, "parent", false, cx))
                }
                GraphNodeKind::Requirement => {
                    children.push(self.graph_node(node, "child", false, cx))
                }
                GraphNodeKind::Arch => links.push(self.graph_node(node, "architecture", false, cx)),
                GraphNodeKind::Impl => {
                    links.push(self.graph_node(node, "implementation", false, cx))
                }
                GraphNodeKind::Ver => links.push(self.graph_node(node, "verification", false, cx)),
            }
        }
        let mut panel = div()
            .id("graph")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .items_center()
            .justify_center()
            .p(size("space-4"))
            .bg(color("bg-0"));
        if !parents.is_empty() {
            panel = panel.child(Self::band(parents)).child(Self::connector());
        }
        panel = panel.child(Self::band(center));
        let linked: Vec<_> = children.into_iter().chain(links).collect();
        if !linked.is_empty() {
            let mut rail = Self::band(vec![])
                .border_t_2()
                .border_color(color("line-strong"));
            for n in linked {
                rail = rail.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(Self::connector())
                        .child(n),
                );
            }
            panel = panel.child(Self::connector()).child(rail);
        }
        Some(panel)
    }

    fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = layout::requirement_list();
        let selected = self.model.selected_id().map(str::to_string);
        let has_sel = selected.is_some();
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
                    .children((!has_sel).then(|| {
                        Self::text(TextRole::Id, row.id.clone())
                            .text_size(size("id"))
                            .text_color(color("ink-muted"))
                    }))
                    .child(if has_sel {
                        Self::text(TextRole::Ui, row.title.clone())
                            .flex_1()
                            .min_w_0()
                    } else {
                        Self::text(TextRole::Ui, row.title.clone())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                    })
                    .child(
                        Self::text(TextRole::Ui, badge)
                            .text_size(size("caption"))
                            .text_color(badge_color),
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
                        let mut back = Button::new("back").label("Back");
                        let can_back = self.model.can_back();
                        if can_back {
                            back = back.on_click(cx.listener(|this, _, _, cx| {
                                this.model.back();
                                cx.notify();
                            }));
                        }
                        div().opacity(if can_back { 1.0 } else { 0.35 }).child(back)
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
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .min_h_0()
                            .w(if self.model.selected_id().is_some() {
                                size("inspector-width")
                            } else {
                                size("explorer-width")
                            })
                            .border_r_1()
                            .border_color(color("line"))
                            .child(self.rows(cx)),
                    )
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
