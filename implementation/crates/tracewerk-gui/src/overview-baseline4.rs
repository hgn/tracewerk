//! Baseline 4 workspace overview cards, flow bands, priority queue, and mode shortcuts.

use gpui::{Context, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{OverviewHealthCard, WorkMode};

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn append_baseline4_overview(
        &self,
        mut body: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(ov) = self.model.workspace_overview() else {
            return body;
        };
        let theme = self.theme;
        let cards =
            div()
                .flex()
                .flex_wrap()
                .gap(size("space-2"))
                .child(
                    Self::toolbar_button("ov-card-coverage", "Coverage", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model
                                .open_overview_health_card(OverviewHealthCard::Coverage);
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("ov-card-failed", "Failed tests", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model
                                .open_overview_health_card(OverviewHealthCard::FailedTests);
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("ov-card-skipped", "Skipped tests", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model
                                .open_overview_health_card(OverviewHealthCard::SkippedTests);
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("ov-card-findings", "Findings", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model
                                .open_overview_health_card(OverviewHealthCard::StructuralFindings);
                            cx.notify();
                        })),
                );

        let mut bands_row = div().flex().flex_wrap().gap(size("space-2"));
        for band in &ov.flow.bands {
            let key = band.key.clone();
            let label = format!("{} ({})", band.label, band.count);
            bands_row = bands_row.child(
                div()
                    .id(SharedString::from(format!("ov-band-{}", band.key)))
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_overview_flow_band(&key);
                        cx.notify();
                    }))
                    .child(Self::text(TextRole::Ui, label).text_size(size("caption"))),
            );
        }

        let mut queue_col = div().flex().flex_col().gap(size("space-1"));
        for item in ov.priority_queue.iter().take(5) {
            let id = item.id.clone();
            let label = format!("{} — {} ({})", item.id, item.title, item.reason);
            queue_col = queue_col.child(
                div()
                    .id(SharedString::from(format!("ov-queue-{}", item.id)))
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_overview_priority_item(&id);
                        cx.notify();
                    }))
                    .child(Self::text(TextRole::Ui, label).text_size(size("caption"))),
            );
        }

        let mut modes_row = div().flex().flex_wrap().gap(size("space-2"));
        for mode in WorkMode::ALL {
            modes_row = modes_row.child(
                div()
                    .id(SharedString::from(format!("ov-mode-{}", mode.key())))
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-2", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_work_mode(mode);
                        cx.notify();
                    }))
                    .child(
                        Self::text(
                            TextRole::Ui,
                            format!("{} ({})", mode.label(), mode.shortcut_label()),
                        )
                        .text_size(size("caption")),
                    ),
            );
        }

        body = body
            .child(Self::section_title("WORKSPACE OVERVIEW", theme))
            .child(cards)
            .child(bands_row)
            .child(queue_col)
            .child(modes_row);
        if let Some(ctx) = ov.active_context {
            body = body.child(
                div()
                    .id("ov-active-context")
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.open_overview_active_context();
                        cx.notify();
                    }))
                    .child(
                        Self::text(
                            TextRole::Ui,
                            format!("Active context: {} — {}", ctx.id, ctx.title),
                        )
                        .text_size(size("caption")),
                    ),
            );
        }
        body
    }
}
