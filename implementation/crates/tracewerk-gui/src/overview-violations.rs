use gpui::{Context, FontWeight, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;

use super::{TracewerkWindow, color, size, size_for};

impl TracewerkWindow {
    pub(super) fn append_overview_violations(
        &self,
        mut body: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        body = body.child(Self::section_title_at("VIOLATIONS", theme, scale));
        let violation_count = self.model.violations().len();
        if violation_count == 0 && !self.model.violations_open() {
            body = body.child(Self::caption_at(
                "The check found no violations.",
                theme,
                scale,
            ));
        } else if !self.model.violations_open() {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::caption_at(
                        format!("{violation_count} violations found"),
                        theme,
                        scale,
                    ))
                    .child(
                        Self::toolbar_button_at(
                            "open-violations",
                            None,
                            "Open Violations",
                            false,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.open_violations();
                            cx.notify();
                        })),
                    ),
            );
        } else if let Some(vp) = self.model.violation_page() {
            let mut prev_btn = Self::toolbar_button_at(
                "violations-prev",
                None,
                "Previous",
                false,
                vp.page.has_prev,
                theme,
                scale,
            );
            if vp.page.has_prev {
                prev_btn = prev_btn.on_click(cx.listener(|this, _, _, cx| {
                    this.model.violations_prev_page();
                    cx.notify();
                }));
            }
            let mut next_btn = Self::toolbar_button_at(
                "violations-next",
                None,
                "Next",
                false,
                vp.page.has_next,
                theme,
                scale,
            );
            if vp.page.has_next {
                next_btn = next_btn.on_click(cx.listener(|this, _, _, cx| {
                    this.model.violations_next_page();
                    cx.notify();
                }));
            }
            let mut fix_btn = Self::toolbar_button_at(
                "next-item-to-fix",
                None,
                "Next item to fix",
                true,
                vp.fixable_count > 0,
                theme,
                scale,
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
                    .gap(size_for("space-2", scale))
                    .child(Self::caption_at(vp.page.range_label(), theme, scale))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(size_for("space-2", scale))
                            .child(prev_btn)
                            .child(next_btn)
                            .child(fix_btn)
                            .child(
                                Self::toolbar_button_at(
                                    "close-violations",
                                    None,
                                    "Close",
                                    false,
                                    true,
                                    theme,
                                    scale,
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
                body = body.child(Self::caption_at(
                    "All references have been fixed (0 remaining).",
                    theme,
                    scale,
                ));
            } else if let Some(fix) = vp.active_fix {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(size_for("space-1", scale))
                        .p(size_for("space-3", scale))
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
                        .child(Self::caption_at(fix.message, theme, scale)),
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
                        .gap(size_for("space-1", scale))
                        .px(size_for("space-3", scale))
                        .py(size_for("space-2", scale))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("line-strong", theme))
                        .bg(color("bg-2", theme))
                        .child(
                            Self::text(TextRole::Id, format!("{} — {loc}", v.code))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(Self::caption_at(v.message, theme, scale)),
                );
            }
        }
        body
    }
}
