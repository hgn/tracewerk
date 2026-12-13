use gpui::{FontWeight, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::layout::LayoutMetrics;

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn inspector(&self, metrics: &LayoutMetrics) -> Option<gpui::Div> {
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
                .w(gpui::px(metrics.inspector_width))
                .border_l_1()
                .border_color(color("line"))
                .bg(color("bg-1"))
                .child(Self::panel_header("Inspector", None))
                .child(body),
        )
    }
}
