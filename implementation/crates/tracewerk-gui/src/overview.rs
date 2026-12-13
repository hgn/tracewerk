use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative};

use tracewerk_gui::fonts::TextRole;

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

    /// The opening view: live coverage counts and the requirements that need a look.
    /// Nothing is selected here until the user clicks an item.
    pub(super) fn overview_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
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
        if let Some(o) = self.model.overview() {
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
                .child(Self::section_title("VIOLATIONS"));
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
            body = body.child(Self::section_title("NEEDS ATTENTION"));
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
}
