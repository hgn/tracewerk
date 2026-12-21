use gpui::{Context, FontWeight, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::layout::LayoutMetrics;

use super::{TracewerkWindow, color, line_height_for, size, size_for};

impl TracewerkWindow {
    pub(super) fn inspector(
        &self,
        metrics: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let info = self.model.inspector()?;
        let mut body = div()
            .id("inspector")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(size_for("space-2", scale))
            .p(size_for("space-3", scale))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .child(
                Self::text(TextRole::Ui, info.title.clone())
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                Self::text(TextRole::Id, info.id.clone())
                    .text_size(size_for("id", scale))
                    .line_height(line_height_for("id", scale))
                    .text_color(color("ink-muted", theme)),
            )
            .child({
                let mut actions = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .child(
                        Self::toolbar_button_at(
                            "inspector-copy-id",
                            Some(IconName::Copy),
                            "Copy ID",
                            false,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_id(cx);
                        })),
                    );
                for &role in self.model.copy_link_roles() {
                    let role_label = Self::link_role_label(role);
                    let btn_id: &'static str = match role {
                        tracewerk_core::LinkRole::Ref => "inspector-copy-link-ref",
                        tracewerk_core::LinkRole::Arch => "inspector-copy-link-arch",
                        tracewerk_core::LinkRole::Impl => "inspector-copy-link-impl",
                        tracewerk_core::LinkRole::Ver => "inspector-copy-link-ver",
                        tracewerk_core::LinkRole::Def => "inspector-copy-link-def",
                    };
                    actions = actions.child(
                        Self::toolbar_button(btn_id, role_label, false, true, theme).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.copy_link(role, cx);
                            }),
                        ),
                    );
                }
                actions
            })
            .children(self.copy_error_banner("inspector-copy-retry", cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(size("space-2"))
                    .child(Self::kind_chip(info.artifact_kind, "bg-1", theme))
                    .children(
                        info.draft_label
                            .map(|label| Self::badge(label, "ink-muted", "bg-3", theme)),
                    )
                    .child(Self::coverage_badge(info.covered, theme))
                    .child(Self::state_badge(&info.verification_state, theme))
                    .child(Self::badge(
                        format!("status {}", info.status),
                        "ink-muted",
                        "bg-3",
                        theme,
                    )),
            )
            .child(Self::section_title("COVERAGE", theme))
            .child(Self::text(
                TextRole::Ui,
                if info.covered {
                    "Covered by linked sources and tests."
                } else {
                    "Not covered yet."
                },
            ))
            .child(Self::section_title("SOURCES", theme));
        for loc in &info.locations {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(size("space-2"))
                            .child(Self::kind_chip(loc.artifact_kind, "bg-1", theme))
                            .child(Self::caption(loc.kind, theme)),
                    )
                    .child(
                        Self::text(TextRole::Path, format!("{}:{}", loc.file, loc.line))
                            .text_size(size("id")),
                    ),
            );
        }
        body = body.child(Self::section_title("TESTS", theme));
        if info.tests.is_empty() {
            body = body.child(Self::caption("No linked tests", theme));
        }
        for test in &info.tests {
            body = body.child(
                div()
                    .flex()
                    .items_start()
                    .gap(size("space-2"))
                    .child(Self::kind_chip(test.artifact_kind, "bg-1", theme))
                    .child(Self::state_badge(&test.outcome, theme))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(Self::text(TextRole::Ui, test.name.clone()))
                            .child(Self::caption(test.classname.clone(), theme)),
                    ),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .min_h_0()
                .relative()
                .w(gpui::px(metrics.inspector_width))
                .border_l_1()
                .border_color(color("line", theme))
                .bg(color("bg-1", theme))
                .child(Self::panel_header_at("Inspector", None, theme, scale))
                .child(body)
                .child(Self::pane_resize_handle(
                    tracewerk_gui::model::SidePane::Inspector,
                    theme,
                    scale,
                    cx,
                )),
        )
    }
}
