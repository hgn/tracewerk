//! Baseline 4 workspace overview cards, flow bands, priority queue, and mode shortcuts.

use gpui::{Context, FontWeight, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{OverviewHealthCard, WorkMode};

use super::{TracewerkWindow, color, line_height_for, size, size_for};

/// Display and routing attributes for a single overview health card button.
struct HealthCardSpec {
    id: &'static str,
    label: &'static str,
    value: String,
    fg: &'static str,
    bg: &'static str,
    card: OverviewHealthCard,
}

impl TracewerkWindow {
    fn overview_health_card_button(
        &self,
        spec: HealthCardSpec,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let card = spec.card;
        div()
            .id(spec.id)
            .flex()
            .flex_col()
            .flex_1()
            .min_w(size_for("rail-width", scale))
            .gap(size_for("space-1", scale))
            .p(size_for("space-3", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color(spec.bg, theme))
            .cursor_pointer()
            .focus(move |s| s.border_2().border_color(color("focus", theme)))
            .hover(move |s| s.border_color(color("accent", theme)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.open_overview_health_card(card);
                cx.notify();
            }))
            .child(
                Self::text(TextRole::Ui, spec.value)
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(spec.fg, theme)),
            )
            .child(Self::caption_at(spec.label, theme, scale))
    }

    pub(super) fn append_baseline4_overview(
        &self,
        mut body: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(ov) = self.model.workspace_overview() else {
            return body;
        };
        let theme = self.theme;
        let cards = div()
            .flex()
            .flex_wrap()
            .gap(size("space-2"))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-coverage",
                    label: "Coverage",
                    value: format!(
                        "{}/{} ({:.0}%)",
                        ov.coverage.covered, ov.coverage.total, ov.coverage.coverage_percent
                    ),
                    fg: "covered",
                    bg: "covered-soft",
                    card: OverviewHealthCard::Coverage,
                },
                cx,
            ))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-failed",
                    label: "Failed tests",
                    value: ov.testcases.failed.to_string(),
                    fg: "uncovered",
                    bg: "uncovered-soft",
                    card: OverviewHealthCard::FailedTests,
                },
                cx,
            ))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-skipped",
                    label: "Skipped tests",
                    value: ov.testcases.skipped.to_string(),
                    fg: "ink",
                    bg: "bg-1",
                    card: OverviewHealthCard::SkippedTests,
                },
                cx,
            ))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-findings",
                    label: "Findings",
                    value: ov.findings.total.to_string(),
                    fg: "ink",
                    bg: "bg-1",
                    card: OverviewHealthCard::StructuralFindings,
                },
                cx,
            ));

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
