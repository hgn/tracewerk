use gpui::{Context, FontWeight, SharedString, div, prelude::*, px};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::GraphNodeKind;
use tracewerk_gui::tokens::{self, Theme};

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn graph_node(
        &self,
        node: &tracewerk_gui::model::GraphNode,
        tag: &str,
        center: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let clickable = !center;
        let selected_link = self
            .model
            .selected_graph_link()
            .is_some_and(|l| l.kind == node.kind && l.id == node.id);
        let highlighted = center || selected_link;
        let focused = self.model.graph_node_has_focus_ring(&node.id);
        let mut item = div()
            .id(SharedString::from(format!("graph-{tag}-{}", node.id)))
            .flex()
            .flex_col()
            .flex_none()
            .w(size("explorer-width"))
            .min_h(size("rail-width"))
            .px(size("space-3"))
            .py(size("space-2"))
            .gap(size("space-1"))
            .rounded(size("radius-md"))
            .bg(color(
                if highlighted { "accent-soft" } else { "bg-2" },
                theme,
            ))
            .border_color(color(
                if focused {
                    "focus"
                } else if highlighted {
                    "accent"
                } else if clickable {
                    "line-strong"
                } else {
                    "line"
                },
                theme,
            ));
        item = if focused {
            item.border_2()
        } else {
            item.border_1()
        };
        if clickable {
            let id = node.id.clone();
            item = item
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(color("bg-3", theme))
                        .border_color(color("accent", theme))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.activate_graph_node(&id);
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
                .text_color(color(
                    if clickable || center {
                        "accent"
                    } else {
                        "ink-muted"
                    },
                    theme,
                )),
        )
        .child(label.font_weight(if center {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        }))
    }

    pub(super) fn connector(theme: Theme) -> gpui::Div {
        div()
            .flex_none()
            .w(px(tokens::FOCUS_RING_PX))
            .h(size("space-6"))
            .bg(color("line-strong", theme))
    }

    pub(super) fn band(nodes: Vec<gpui::Stateful<gpui::Div>>) -> gpui::Div {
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

    pub(super) fn graph_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.model.overview_shown() {
            return None;
        }
        let theme = self.theme;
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
            .bg(color("bg-0", theme));
        if !parents.is_empty() {
            canvas = canvas
                .child(Self::band(parents))
                .child(Self::connector(theme));
        }
        canvas = canvas.child(Self::band(center));
        let linked: Vec<_> = children.into_iter().chain(links).collect();
        if !linked.is_empty() {
            let mut rail = Self::band(vec![])
                .border_t_2()
                .border_color(color("line-strong", theme));
            for n in linked {
                rail = rail.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(Self::connector(theme))
                        .child(n),
                );
            }
            canvas = canvas.child(Self::connector(theme)).child(rail);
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
                    theme,
                ))
                .child(canvas),
        )
    }
}
