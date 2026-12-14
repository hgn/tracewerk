use gpui::{Context, FontWeight, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn append_overview_violations(
        &self,
        mut body: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        body = body.child(Self::section_title("VIOLATIONS", theme));
        let violation_count = self.model.violations().len();
        if violation_count == 0 && !self.model.violations_open() {
            body = body.child(Self::caption("The check found no violations.", theme));
        } else if !self.model.violations_open() {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::caption(
                        format!("{violation_count} violations found"),
                        theme,
                    ))
                    .child(
                        Self::toolbar_button(
                            "open-violations",
                            "Open Violations",
                            false,
                            true,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.open_violations();
                            cx.notify();
                        })),
                    ),
            );
        } else if let Some(vp) = self.model.violation_page() {
            let mut prev_btn = Self::toolbar_button(
                "violations-prev",
                "Previous",
                false,
                vp.page.has_prev,
                theme,
            );
            if vp.page.has_prev {
                prev_btn = prev_btn.on_click(cx.listener(|this, _, _, cx| {
                    this.model.violations_prev_page();
                    cx.notify();
                }));
            }
            let mut next_btn =
                Self::toolbar_button("violations-next", "Next", false, vp.page.has_next, theme);
            if vp.page.has_next {
                next_btn = next_btn.on_click(cx.listener(|this, _, _, cx| {
                    this.model.violations_next_page();
                    cx.notify();
                }));
            }
            let mut fix_btn = Self::toolbar_button(
                "next-item-to-fix",
                "Next item to fix",
                true,
                vp.fixable_count > 0,
                theme,
            );
            if vp.fixable_count > 0 {
                fix_btn = fix_btn.on_click(cx.listener(|this, _, _, cx| {
                    this.model.next_reference_to_fix();
                    cx.notify();
                }));
            }
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(size("space-2"))
                    .child(Self::caption(vp.page.range_label(), theme))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(size("space-2"))
                            .child(prev_btn)
                            .child(next_btn)
                            .child(fix_btn)
                            .child(
                                Self::toolbar_button(
                                    "close-violations",
                                    "Close",
                                    false,
                                    true,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.model.close_violations();
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            );
            if vp.fix_complete {
                body = body.child(Self::caption(
                    "All references have been fixed (0 remaining).",
                    theme,
                ));
            } else if let Some(fix) = vp.active_fix {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(size("space-1"))
                        .p(size("space-3"))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("accent", theme))
                        .bg(color("accent-soft", theme))
                        .child(
                            Self::text(
                                TextRole::Id,
                                format!("{} — {}:{}", fix.target_id, fix.file, fix.line),
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(Self::caption(fix.message, theme)),
                );
            }
            for (ix, v) in vp.items.into_iter().enumerate() {
                let target = v.target_id.unwrap_or_default();
                let loc = if target.is_empty() {
                    format!("{}:{}", v.file, v.line)
                } else {
                    format!("{}:{} ({target})", v.file, v.line)
                };
                body = body.child(
                    div()
                        .id(SharedString::from(format!(
                            "violation-{}-{ix}",
                            vp.page.start
                        )))
                        .flex()
                        .flex_col()
                        .gap(size("space-1"))
                        .px(size("space-3"))
                        .py(size("space-2"))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("line-strong", theme))
                        .bg(color("bg-2", theme))
                        .child(
                            Self::text(TextRole::Id, format!("{} — {loc}", v.code))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(Self::caption(v.message, theme)),
                );
            }
        }
        body
    }
}
