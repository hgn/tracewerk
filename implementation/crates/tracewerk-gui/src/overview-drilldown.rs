//! Drilldown header and item row helpers for the dashboard overview.

use gpui::{Context, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::CategoryItem;
use tracewerk_gui::tokens::{DisplayScale, Theme};

use super::{TracewerkWindow, color, line_height_for, size, size_for};

pub(super) struct DrilldownHeader<'a> {
    pub(super) title: &'a str,
    pub(super) range_label: String,
    pub(super) has_prev: bool,
    pub(super) has_next: bool,
    pub(super) prev_id: &'static str,
    pub(super) next_id: &'static str,
    pub(super) close_id: &'static str,
    pub(super) on_prev: fn(&mut TracewerkWindow),
    pub(super) on_next: fn(&mut TracewerkWindow),
    pub(super) on_close: fn(&mut TracewerkWindow),
}

impl TracewerkWindow {
    pub(super) fn drilldown_header(
        spec: DrilldownHeader<'_>,
        theme: Theme,
        scale: DisplayScale,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let on_prev = spec.on_prev;
        let on_next = spec.on_next;
        let on_close = spec.on_close;
        let mut prev_btn = Self::toolbar_button_at(
            spec.prev_id,
            None,
            "Previous",
            false,
            spec.has_prev,
            theme,
            scale,
        );
        if spec.has_prev {
            prev_btn = prev_btn.on_click(cx.listener(move |this, _, _, cx| {
                on_prev(this);
                cx.notify();
            }));
        }
        let mut next_btn = Self::toolbar_button_at(
            spec.next_id,
            None,
            "Next",
            false,
            spec.has_next,
            theme,
            scale,
        );
        if spec.has_next {
            next_btn = next_btn.on_click(cx.listener(move |this, _, _, cx| {
                on_next(this);
                cx.notify();
            }));
        }
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(Self::section_title_at(spec.title, theme, scale))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(prev_btn)
                    .child(Self::caption_at(spec.range_label, theme, scale))
                    .child(next_btn)
                    .child(
                        Self::toolbar_button_at(
                            spec.close_id,
                            None,
                            "Close",
                            false,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            on_close(this);
                            cx.notify();
                        })),
                    ),
            )
    }

    pub(super) fn drilldown_item_row(
        item: CategoryItem,
        id_prefix: &str,
        theme: Theme,
        scale: DisplayScale,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = item.id.clone();
        div()
            .id(SharedString::from(format!("{id_prefix}-{}", item.id)))
            .flex()
            .items_center()
            .gap(size_for("space-3", scale))
            .flex_none()
            .px(size_for("space-3", scale))
            .py(size_for("space-2", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line-strong", theme))
            .bg(color("bg-2", theme))
            .cursor_pointer()
            .hover(move |s| {
                s.bg(color("bg-3", theme))
                    .border_color(color("accent", theme))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.select_from_category(&id);
                cx.notify();
            }))
            .child(Self::kind_chip_at(item.artifact_kind, "bg-2", theme, scale))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(Self::text(TextRole::Ui, item.title))
                    .child(
                        Self::text(TextRole::Id, item.id)
                            .text_size(size_for("id-sm", scale))
                            .line_height(line_height_for("id-sm", scale))
                            .text_color(color("ink-muted", theme)),
                    ),
            )
            .child(Self::coverage_badge(item.covered, theme))
            .child(Self::state_badge(&item.verification_state, theme))
    }
}
