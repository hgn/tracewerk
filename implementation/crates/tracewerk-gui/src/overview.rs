use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::layout::LayoutMetrics;

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn stat_card(label: &str, value: String, fg: &str, bg: &str) -> gpui::Div {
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

    /// The opening view: live workspace health counts, 8 health categories, and drilldown.
    /// When no workspace is open, shows "No workspace open" and an enabled Open action.
    pub(super) fn overview_panel(
        &self,
        cx: &mut Context<Self>,
        metrics: &LayoutMetrics,
    ) -> gpui::Div {
        let mut body = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(metrics.dashboard_width))
            .mx_auto()
            .gap(px(metrics.group_gap));
        if let Some(d) = self.model.dashboard() {
            let fraction = if d.total == 0 {
                0.0
            } else {
                (d.covered as f32 / d.total as f32).clamp(0.0, 1.0)
            };
            let active_cat = self.model.active_category();
            body = body
                .child(
                    Self::text(
                        TextRole::Ui,
                        format!(
                            "{} of {} requirements covered ({:.0}%)",
                            d.covered, d.total, d.coverage_percent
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
                            d.total.to_string(),
                            "ink",
                            "bg-1",
                        ))
                        .child(Self::stat_card(
                            "Covered",
                            d.covered.to_string(),
                            "covered",
                            "covered-soft",
                        ))
                        .child(Self::stat_card(
                            "Uncovered",
                            d.uncovered.to_string(),
                            "uncovered",
                            "uncovered-soft",
                        )),
                )
                .child(Self::section_title("HEALTH CATEGORIES"))
                .child(div().flex().flex_wrap().gap(size("space-2")).children(
                    d.categories.into_iter().map(|entry| {
                        let cat = entry.category;
                        let is_active = active_cat == Some(cat);
                        let (fg, bg) = Self::tone(cat.key());
                        div()
                            .id(SharedString::from(format!("cat-{}", cat.key())))
                            .flex()
                            .items_center()
                            .gap(size("space-2"))
                            .px(size("space-3"))
                            .py(size("space-2"))
                            .rounded(size("radius-md"))
                            .border_1()
                            .border_color(if is_active {
                                color("focus")
                            } else {
                                color("line-strong")
                            })
                            .bg(if is_active {
                                color("accent-soft")
                            } else {
                                color("bg-2")
                            })
                            .cursor_pointer()
                            .hover(|s| s.bg(color("bg-3")).border_color(color("accent")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.model.open_category(cat);
                                cx.notify();
                            }))
                            .child(
                                Self::text(TextRole::Ui, entry.label)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(Self::badge(entry.count.to_string(), fg, bg))
                    }),
                ));
            if let Some(dd) = self.model.category_drilldown() {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(Self::section_title(&format!("{} ({})", dd.label, dd.count)))
                        .child(
                            Self::toolbar_button("close-category", "Close", false, true).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.model.close_category();
                                    cx.notify();
                                }),
                            ),
                        ),
                );
                if let Some(msg) = dd.empty_message {
                    body = body.child(Self::caption(msg));
                } else {
                    for item in dd.items {
                        let id = item.id.clone();
                        body = body.child(
                            div()
                                .id(SharedString::from(format!("drilldown-{}", item.id)))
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
                                    this.model.select_from_category(&id);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .child(Self::text(TextRole::Ui, item.title))
                                        .child(
                                            Self::text(TextRole::Id, item.id)
                                                .text_size(size("id-sm"))
                                                .text_color(color("ink-muted")),
                                        ),
                                )
                                .child(Self::coverage_badge(item.covered))
                                .child(Self::state_badge(&item.verification_state)),
                        );
                    }
                }
            }
            body = body.child(Self::section_title("VIOLATIONS"));
            if self.model.violations().is_empty() {
                body = body.child(Self::caption("The check found no violations."));
            }
            for v in self.model.violations() {
                let place = if v.file.is_empty() {
                    v.code.clone()
                } else {
                    format!("{} {}:{}", v.code, v.file, v.line)
                };
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .px(size("space-3"))
                        .py(size("space-2"))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("line-strong"))
                        .bg(color("uncovered-soft"))
                        .child(Self::text(TextRole::Ui, v.message.clone()))
                        .child(
                            Self::text(TextRole::Path, place)
                                .text_size(size("id-sm"))
                                .text_color(color("ink-muted")),
                        ),
                );
            }
        } else {
            body = body
                .child(
                    Self::text(
                        TextRole::Ui,
                        self.model
                            .no_workspace_message()
                            .unwrap_or("No workspace open"),
                    )
                    .text_size(size("display"))
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(Self::caption(
                    "Choose a manifest file (tracewerk.toml) with Open to see workspace health.",
                ))
                .child(
                    div().flex().child(
                        Self::toolbar_button("dashboard-open", "Open", true, true)
                            .on_click(cx.listener(|this, _, _, cx| this.open_chooser(cx))),
                    ),
                );
        }
        let scroll_body = div()
            .id("overview")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(size("space-4"))
            .bg(color("bg-0"))
            .child(body);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(Self::panel_header("Dashboard", None))
            .child(scroll_body)
    }
}
