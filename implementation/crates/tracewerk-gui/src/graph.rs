use gpui::{Context, FontWeight, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::GraphNodeKind;

use super::{TracewerkWindow, color, kind_color, size};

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
            .border_color(if focused {
                color("focus", theme)
            } else if highlighted {
                color("accent", theme)
            } else {
                kind_color(node.artifact_kind, theme)
            });
        item = if focused {
            item.border_2()
        } else {
            item.border_1()
        };
        if clickable || self.model.selected_graph_link().is_some() {
            item = item.cursor_pointer().hover(move |s| {
                s.bg(color("bg-3", theme))
                    .border_color(color("accent", theme))
            });
        }
        let id = node.id.clone();
        item = item.on_click(cx.listener(move |this, _, _, cx| {
            this.model.activate_graph_node(&id);
            cx.notify();
        }));
        let hint = if clickable { " \u{2192}" } else { "" };
        let label = if node.kind == GraphNodeKind::Requirement {
            Self::text(TextRole::Ui, node.label.clone())
        } else {
            Self::text(TextRole::Path, node.label.clone())
                .min_w_0()
                .truncate()
                .text_size(size("id"))
        };
        let origin_card_id = format!("{tag}-{}", node.id);
        let origin_icon = node.origin_icon();
        item.child(
            div()
                .flex()
                .items_center()
                .gap(size("space-2"))
                .child(Self::kind_chip(
                    node.artifact_kind,
                    if highlighted { "accent-soft" } else { "bg-2" },
                    theme,
                ))
                .child(div().flex_1().min_w_0())
                .child(Self::origin_icon_element(
                    &origin_card_id,
                    &origin_icon,
                    theme,
                    self.display_scale,
                ))
                .child(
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
                ),
        )
        .child(label.font_weight(if center {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        }))
    }
}
