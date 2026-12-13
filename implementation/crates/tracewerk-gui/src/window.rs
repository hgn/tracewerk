//! The Market Bell window: toolbar, requirement tree, trace graph or coverage overview,
//! inspector and status bar.
//! No analysis logic lives here. All data comes from `ViewModel`.

use std::path::PathBuf;

use gpui::{
    App, Context, FocusHandle, FontWeight, Hsla, IntoElement, ParentElement, PathPromptOptions,
    Render, SharedString, Styled, Window, div, prelude::*, px, relative, rgb,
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

    fn caption(text: impl Into<SharedString>) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .text_size(size("caption"))
            .text_color(color("ink-muted"))
    }

    fn badge(text: impl Into<SharedString>, fg: &str, bg: &str) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .flex_none()
            .px(size("space-2"))
            .py(px(1.0))
            .rounded(size("radius-sm"))
            .text_size(size("caption"))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color(fg))
            .bg(color(bg))
    }

    /// Foreground and background tokens of a verification state or test outcome.
    fn tone(label: &str) -> (&'static str, &'static str) {
        match label {
            "verified" | "passed" => ("covered", "covered-soft"),
            "failed" | "error" => ("uncovered", "uncovered-soft"),
            "skipped" | "static_only" | "unverified" => ("partial", "partial-soft"),
            _ => ("ink-muted", "bg-3"),
        }
    }

    fn coverage_badge(covered: bool) -> gpui::Div {
        if covered {
            Self::badge("\u{25CF} covered", "covered", "covered-soft")
        } else {
            Self::badge("\u{25CB} uncovered", "uncovered", "uncovered-soft")
        }
    }

    fn state_badge(label: &str) -> gpui::Div {
        let (fg, bg) = Self::tone(label);
        Self::badge(label.to_string(), fg, bg)
    }

    /// A panel heading: title on the left, optional note on the right.
    fn panel_header(title: &str, note: Option<String>) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(size("space-2"))
            .h(size("titlebar-height"))
            .px(size("space-3"))
            .border_b_1()
            .border_color(color("line"))
            .bg(color("bg-1"))
            .child(
                Self::text(TextRole::Ui, title.to_string())
                    .text_size(size("title"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(note.map(Self::caption))
    }

    fn section_title(text: &str) -> gpui::Div {
        Self::text(TextRole::Ui, text.to_string())
            .text_size(size("label"))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color("ink-muted"))
            .pt(size("space-2"))
            .pb(size("space-1"))
            .border_b_1()
            .border_color(color("line"))
    }

    fn search_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.model.search().to_string();
        let empty = text.is_empty();
        let shown = if empty {
            "Search title or ID".to_string()
        } else {
            text
        };
        let ink = if empty { "ink-faint" } else { "ink" };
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
            .flex()
            .flex_1()
            .min_w_0()
            .max_w(px(420.0))
            .items_center()
            .h(size("row-height"))
            .bg(color("bg-0"))
            .border_1()
            .border_color(color("line-strong"))
            .rounded(size("radius-sm"))
            .focus(|s| s.border_color(color("focus")))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(size("space-2"))
                    .text_color(color(ink))
                    .truncate()
                    .child(shown),
            )
            .children((!empty).then(|| {
                Button::new("clear-search")
                    .ghost()
                    .label("Clear")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_search("");
                        cx.notify();
                    }))
            }))
    }

    fn brand() -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size("space-2"))
            .pr(size("space-3"))
            .child(
                div()
                    .size(size("icon-size"))
                    .rounded(size("radius-sm"))
                    .bg(color("accent"))
                    .border_1()
                    .border_color(color("focus")),
            )
            .child(
                Self::text(TextRole::Ui, "Tracewerk")
                    .text_size(size("title"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
    }

    /// A compact toolbar button built from theme tokens. A disabled button gets no
    /// hover or pointer cursor, and the caller adds no click handler.
    fn toolbar_button(
        id: &'static str,
        label: &'static str,
        primary: bool,
        enabled: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let (bg, ink, hover_bg) = if primary {
            (color("accent"), color("accent-ink"), color("accent-soft"))
        } else {
            (color("bg-2"), color("ink"), color("bg-3"))
        };
        let button = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(size("row-height"))
            .px(size("space-3"))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(if primary {
                color("accent")
            } else {
                color("line")
            })
            .bg(bg)
            .text_color(ink)
            .text_size(size("body"))
            .font_weight(FontWeight::SEMIBOLD)
            .child(label);
        if enabled {
            button
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg).border_color(color("accent")))
        } else {
            button.opacity(0.4)
        }
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let can_back = self.model.can_back();
        let mut back = Self::toolbar_button("back", "Back", false, can_back);
        if can_back {
            back = back.on_click(cx.listener(|this, _, _, cx| {
                this.model.back();
                cx.notify();
            }));
        }
        div()
            .flex()
            .items_center()
            .gap(size("space-2"))
            .flex_none()
            .h(size("titlebar-height") + size("space-2"))
            .px(size("space-3"))
            .bg(color("bg-1"))
            .border_b_1()
            .border_color(color("line"))
            .child(Self::brand())
            .child(
                Self::toolbar_button("open", "Open", true, true)
                    .on_click(cx.listener(|this, _, _, cx| this.open_chooser(cx))),
            )
            .child(back)
            .child(
                Self::toolbar_button("reload", "Reload", false, true).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.model.reload();
                        cx.notify();
                    },
                )),
            )
            .child(div().flex_1())
            .child(self.search_box(cx))
    }

    fn status_bar(&self) -> gpui::Div {
        let summary = if self.model.needs_chooser() {
            "Choose a manifest file to start".to_string()
        } else if self.model.error().is_some() {
            "Workspace could not be analyzed".to_string()
        } else {
            format!("Covered {} of {}", self.model.covered(), self.model.total())
        };
        let path = self
            .model
            .manifest_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size("space-4"))
            .h(size("statusbar-height"))
            .px(size("space-3"))
            .bg(color("bg-1"))
            .border_t_1()
            .border_color(color("line"))
            .child(
                Self::text(TextRole::Ui, summary)
                    .flex_none()
                    .text_size(size("caption"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                div().flex().flex_1().min_w_0().justify_end().child(
                    Self::text(TextRole::Path, path)
                        .min_w_0()
                        .truncate()
                        .text_size(size("id-sm"))
                        .text_color(color("ink-muted")),
                ),
            )
    }

    fn inspector(&self) -> Option<gpui::Div> {
        let info = self.model.inspector()?;
        let mut body = div()
            .id("inspector")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(size("space-2"))
            .p(size("space-3"))
            .child(
                Self::text(TextRole::Ui, info.title.clone())
                    .text_size(size("display"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                Self::text(TextRole::Id, info.id.clone())
                    .text_size(size("id"))
                    .text_color(color("ink-muted")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(size("space-2"))
                    .child(Self::coverage_badge(info.covered))
                    .child(Self::state_badge(&info.verification_state))
                    .child(Self::badge(
                        format!("status {}", info.status),
                        "ink-muted",
                        "bg-3",
                    )),
            )
            .child(Self::section_title("COVERAGE"))
            .child(Self::text(
                TextRole::Ui,
                if info.covered {
                    "Covered by linked sources and tests."
                } else {
                    "Not covered yet."
                },
            ))
            .child(Self::section_title("SOURCES"));
        for loc in &info.locations {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .child(Self::caption(loc.kind))
                    .child(
                        Self::text(TextRole::Path, format!("{}:{}", loc.file, loc.line))
                            .text_size(size("id")),
                    ),
            );
        }
        body = body.child(Self::section_title("TESTS"));
        if info.tests.is_empty() {
            body = body.child(Self::caption("No linked tests"));
        }
        for test in &info.tests {
            body = body.child(
                div()
                    .flex()
                    .items_start()
                    .gap(size("space-2"))
                    .child(Self::state_badge(&test.outcome))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(Self::text(TextRole::Ui, test.name.clone()))
                            .child(Self::caption(test.classname.clone())),
                    ),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .min_h_0()
                .w(size("inspector-width"))
                .border_l_1()
                .border_color(color("line"))
                .bg(color("bg-1"))
                .child(Self::panel_header("Inspector", None))
                .child(body),
        )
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
            .w(px(208.0))
            .min_h(px(56.0))
            .px(size("space-3"))
            .py(size("space-2"))
            .gap(size("space-1"))
            .border_1()
            .rounded(size("radius-md"))
            .bg(color(if center { "accent-soft" } else { "bg-2" }))
            .border_color(color(if center {
                "focus"
            } else if clickable {
                "line-strong"
            } else {
                "line"
            }));
        if clickable {
            let id = node.id.clone();
            item = item
                .cursor_pointer()
                .hover(|s| s.bg(color("bg-3")).border_color(color("accent")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.follow(&id);
                    cx.notify();
                }));
        }
        let hint = if clickable { " \u{2192}" } else { "" };
        let label = if node.kind == GraphNodeKind::Requirement {
            Self::text(TextRole::Ui, node.label.clone())
        } else {
            Self::text(TextRole::Path, node.label.clone())
                .min_w_0()
                .truncate()
                .text_size(size("id"))
        };
        item.child(
            Self::text(TextRole::Ui, format!("{tag}{hint}"))
                .text_size(size("caption"))
                .text_color(color(if clickable || center {
                    "accent"
                } else {
                    "ink-muted"
                })),
        )
        .child(label.font_weight(if center {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        }))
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

    fn graph_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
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
        let mut canvas = div()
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
            canvas = canvas.child(Self::band(parents)).child(Self::connector());
        }
        canvas = canvas.child(Self::band(center));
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
            canvas = canvas.child(Self::connector()).child(rail);
        }
        Some(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(Self::panel_header(
                    "Trace graph",
                    Some("Click a parent or child to follow it".to_string()),
                ))
                .child(canvas),
        )
    }

    fn stat_card(label: &str, value: String, fg: &str, bg: &str) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(120.0))
            .gap(size("space-1"))
            .p(size("space-3"))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line"))
            .bg(color(bg))
            .child(
                Self::text(TextRole::Ui, value)
                    .text_size(size("display"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(fg)),
            )
            .child(Self::caption(label.to_string()))
    }

    /// The opening view: live coverage counts and the requirements that need a look.
    /// Nothing is selected here until the user clicks an item.
    fn overview_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut body = div()
            .id("overview")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(size("space-3"))
            .p(size("space-4"))
            .bg(color("bg-0"));
        if let Some(error) = self.model.error() {
            body = body
                .child(
                    Self::text(TextRole::Ui, "The workspace could not be analyzed")
                        .text_size(size("title"))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color("uncovered")),
                )
                .child(Self::text(TextRole::Path, error.to_string()).text_size(size("id")));
        } else if let Some(o) = self.model.overview() {
            let fraction = if o.total == 0 {
                0.0
            } else {
                (o.covered as f32 / o.total as f32).clamp(0.0, 1.0)
            };
            body = body
                .child(
                    Self::text(
                        TextRole::Ui,
                        format!(
                            "{} of {} requirements covered ({:.0}%)",
                            o.covered, o.total, o.coverage_percent
                        ),
                    )
                    .text_size(size("display"))
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    div()
                        .flex_none()
                        .h(size("space-2"))
                        .w_full()
                        .rounded(size("radius-sm"))
                        .bg(color("uncovered-soft"))
                        .child(
                            div()
                                .h_full()
                                .w(relative(fraction))
                                .rounded(size("radius-sm"))
                                .bg(color("covered")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size("space-3"))
                        .child(Self::stat_card(
                            "Requirements",
                            o.total.to_string(),
                            "ink",
                            "bg-1",
                        ))
                        .child(Self::stat_card(
                            "Covered",
                            o.covered.to_string(),
                            "covered",
                            "covered-soft",
                        ))
                        .child(Self::stat_card(
                            "Uncovered",
                            o.uncovered.to_string(),
                            "uncovered",
                            "uncovered-soft",
                        )),
                )
                .child(Self::section_title("VERIFICATION STATES"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size("space-2"))
                        .children(o.states.iter().map(|(label, n)| {
                            let (fg, bg) = Self::tone(label);
                            Self::badge(format!("{label} {n}"), fg, bg)
                        })),
                )
                .child(Self::section_title("NEEDS ATTENTION"));
            if o.attention.is_empty() {
                body = body.child(Self::caption("Every requirement is covered and verified."));
            }
            for item in o.attention {
                let id = item.id.clone();
                body = body.child(
                    div()
                        .id(SharedString::from(format!("attention-{}", item.id)))
                        .flex()
                        .items_center()
                        .gap(size("space-3"))
                        .flex_none()
                        .px(size("space-3"))
                        .py(size("space-2"))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("line-strong"))
                        .bg(color("bg-2"))
                        .cursor_pointer()
                        .hover(|s| s.bg(color("bg-3")).border_color(color("accent")))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.select(&id);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(Self::text(TextRole::Ui, item.title.clone()))
                                .child(
                                    Self::text(TextRole::Id, item.id.clone())
                                        .text_size(size("id-sm"))
                                        .text_color(color("ink-muted")),
                                ),
                        )
                        .child(Self::coverage_badge(item.covered))
                        .child(Self::state_badge(&item.verification_state)),
                );
            }
        } else {
            body = body.child(Self::text(
                TextRole::Ui,
                "Choose a manifest file (tracewerk.toml) with Open to see coverage.",
            ));
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(Self::panel_header("Coverage overview", None))
            .child(body)
    }

    fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = layout::requirement_list()
            .px(size("space-1"))
            .py(size("space-1"));
        let selected = self.model.selected_id().map(str::to_string);
        for row in self.model.visible_rows() {
            let row_id = row.id.clone();
            let is_selected = selected.as_deref() == Some(row.id.as_str());
            list = list.child(
                layout::tree_row(SharedString::from(format!("row-{}", row.id)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.select(&row_id);
                        cx.notify();
                    }))
                    .cursor_pointer()
                    .rounded(size("radius-sm"))
                    .bg(if is_selected {
                        color("accent-soft")
                    } else {
                        color("bg-1")
                    })
                    .hover(|s| s.bg(color("bg-2")))
                    .pl(size("space-2") + size("space-4") * row.depth as f32)
                    .pr(size("space-2"))
                    .text_size(size("body"))
                    .child(
                        Self::text(TextRole::Ui, row.title.clone())
                            .flex_1()
                            .min_w_0()
                            .font_weight(if is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            }),
                    )
                    .child(Self::coverage_badge(row.covered)),
            );
        }
        list
    }

    fn explorer(&self, cx: &mut Context<Self>) -> gpui::Div {
        let note = (!self.model.needs_chooser() && self.model.error().is_none())
            .then(|| format!("{} shown", self.model.visible_rows().len()));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .w(size("inspector-width"))
            .border_r_1()
            .border_color(color("line"))
            .bg(color("bg-1"))
            .child(Self::panel_header("Requirements", note))
            .child(self.rows(cx))
    }
}

impl Render for MarketBell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
