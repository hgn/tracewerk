use std::collections::BTreeMap;

use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative};
use gpui_kit::base::plot::shape::SankeyLink;
use gpui_kit::component::chart::SankeyChart;
use gpui_kit::component::chart::SankeyLabel;

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::layout::LayoutMetrics;
use tracewerk_gui::model::{DashboardCardKind, SankeyColumn, SankeyEdge, SankeyNode};
use tracewerk_gui::tokens::{self, ArtifactKind, DisplayScale, Theme};

use super::overview_drilldown::DrilldownHeader;
use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

impl TracewerkWindow {
    pub(super) fn sankey_ribbon_list(
        edges: &[SankeyEdge],
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        let mut list = div().flex().flex_wrap().gap(size_for("space-2", scale));
        for edge in edges {
            let mut chip = div()
                .flex()
                .items_center()
                .gap(size_for("space-1", scale))
                .px(size_for("space-2", scale))
                .py(size_for("space-1", scale))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-1", theme));
            for &kind in &edge.source_kinds {
                chip = chip.child(Self::kind_chip_at(kind, "bg-2", theme, scale));
            }
            chip = chip
                .child(
                    Self::text(TextRole::Ui, edge.label.clone())
                        .text_size(size_for("caption", scale))
                        .line_height(line_height_for("caption", scale)),
                )
                .child(Self::badge_at(
                    edge.weight.to_string(),
                    "ink-muted",
                    "bg-2",
                    theme,
                    scale,
                ));
            list = list.child(chip);
        }
        list
    }

    pub(super) fn stat_card(
        label: &str,
        value: String,
        fg: &str,
        bg: &str,
        kind: Option<ArtifactKind>,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(size_for("rail-width", scale))
            .gap(size_for("space-1", scale))
            .p(size_for("space-3", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color(bg, theme))
            .child(
                Self::text(TextRole::Ui, value)
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(fg, theme)),
            )
            .child(Self::caption_at(label.to_string(), theme, scale))
            .children(kind.map(|k| Self::kind_chip_at(k, bg, theme, scale)))
    }

    /// The opening view: live workspace health counts, 8 health categories, and drilldown.
    /// When no workspace is open, shows "No workspace open" and an enabled Open action.
    pub(super) fn overview_panel(
        &self,
        cx: &mut Context<Self>,
        metrics: &LayoutMetrics,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let mut body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .w_full()
            .p(size_for("space-6", scale))
            .gap(px(metrics.group_gap))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale));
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
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    div()
                        .flex_none()
                        .h(size_for("space-2", scale))
                        .w_full()
                        .rounded(size("radius-sm"))
                        .bg(color("uncovered-soft", theme))
                        .child(
                            div()
                                .h_full()
                                .w(relative(fraction))
                                .rounded(size("radius-sm"))
                                .bg(color("covered", theme)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-3", scale))
                        .child(Self::stat_card(
                            "Requirements",
                            d.total.to_string(),
                            "ink",
                            "bg-1",
                            Some(ArtifactKind::Req),
                            theme,
                            scale,
                        ))
                        .child(Self::stat_card(
                            "Covered",
                            d.covered.to_string(),
                            "covered",
                            "covered-soft",
                            None,
                            theme,
                            scale,
                        ))
                        .child(Self::stat_card(
                            "Uncovered",
                            d.uncovered.to_string(),
                            "uncovered",
                            "uncovered-soft",
                            None,
                            theme,
                            scale,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-3", scale))
                        .children(d.cards.iter().enumerate().map(|(ix, card)| {
                            let kind = card.kind;
                            let is_primary = ix == 0;
                            let (fg, bg) = match kind {
                                DashboardCardKind::Uncovered
                                | DashboardCardKind::Failed
                                | DashboardCardKind::Violations => ("uncovered", "uncovered-soft"),
                                DashboardCardKind::ArchitectureLinks => ("ink", "bg-1"),
                            };
                            div()
                                .id(SharedString::from(format!("focus-card-{}", kind.key())))
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(size_for("rail-width", scale))
                                .gap(size_for("space-1", scale))
                                .p(size_for("space-3", scale))
                                .rounded(size("radius-md"))
                                .border_1()
                                .border_color(if is_primary {
                                    color("accent", theme)
                                } else {
                                    color("line", theme)
                                })
                                .bg(color(bg, theme))
                                .cursor_pointer()
                                .hover(move |s| {
                                    s.bg(color("bg-3", theme))
                                        .border_color(color("accent", theme))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.model.activate_dashboard_card(kind);
                                    cx.notify();
                                }))
                                .child(
                                    Self::text(TextRole::Ui, card.count.to_string())
                                        .text_size(size_for("display", scale))
                                        .line_height(line_height_for("display", scale))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color(fg, theme)),
                                )
                                .child(Self::caption_at(card.label.to_string(), theme, scale))
                                .child(Self::kind_chip_at(card.artifact_kind, bg, theme, scale))
                        })),
                )
                .children(d.resume.map(|entry| {
                    div()
                        .id("task-resume")
                        .flex()
                        .items_center()
                        .px(size_for("space-3", scale))
                        .py(size_for("space-2", scale))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("accent", theme))
                        .bg(color("bg-2", theme))
                        .cursor_pointer()
                        .hover(move |s| {
                            s.bg(color("bg-3", theme))
                                .border_color(color("accent", theme))
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.model.resume_task().is_some() {
                                this.restore_tree_scroll_to_handle();
                                this.sync_focus(window, cx);
                                Self::sync_app_menus(&this.model, cx);
                                cx.notify();
                            }
                        }))
                        .child(
                            Self::text(TextRole::Ui, format!("Resume: {}", entry.label))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                }))
                .child(Self::section_title_at("TASKS", theme, scale))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-2", scale))
                        .children(d.tasks.into_iter().map(|entry| {
                            let task = entry.task;
                            div()
                                .id(SharedString::from(format!("task-{}", task.key())))
                                .flex()
                                .items_center()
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
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.start_dashboard_task(task, window, cx);
                                }))
                                .child(
                                    Self::text(TextRole::Ui, entry.label)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                        })),
                )
                .children(self.model.task_message().map(|msg| {
                    div()
                        .flex()
                        .items_center()
                        .px(size_for("space-3", scale))
                        .py(size_for("space-2", scale))
                        .rounded(size("radius-md"))
                        .border_1()
                        .border_color(color("line-strong", theme))
                        .bg(color("uncovered-soft", theme))
                        .child(
                            Self::text(TextRole::Ui, msg.to_string())
                                .text_color(color("uncovered", theme))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                }))
                .child(Self::section_title_at("HEALTH CATEGORIES", theme, scale))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-2", scale))
                        .children(d.categories.into_iter().map(|entry| {
                            let cat = entry.category;
                            let is_active = active_cat == Some(cat);
                            let (fg, bg) = Self::tone(cat.key());
                            let mut cat_btn = div()
                                .id(SharedString::from(format!("cat-{}", cat.key())))
                                .flex()
                                .items_center()
                                .gap(size_for("space-2", scale))
                                .px(size_for("space-3", scale))
                                .py(size_for("space-2", scale))
                                .rounded(size("radius-md"))
                                .border_1()
                                .border_color(if is_active {
                                    color("focus", theme)
                                } else {
                                    color("line-strong", theme)
                                })
                                .bg(if is_active {
                                    color("accent-soft", theme)
                                } else {
                                    color("bg-2", theme)
                                })
                                .cursor_pointer()
                                .hover(move |s| {
                                    s.bg(color("bg-3", theme))
                                        .border_color(color("accent", theme))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.model.activate_category(cat);
                                    cx.notify();
                                }))
                                .child(Self::kind_chip_at(
                                    entry.artifact_kind,
                                    if is_active { "accent-soft" } else { "bg-2" },
                                    theme,
                                    scale,
                                ))
                                .child(
                                    Self::text(TextRole::Ui, entry.label)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(Self::badge_at(
                                    entry.count.to_string(),
                                    fg,
                                    bg,
                                    theme,
                                    scale,
                                ));
                            if cat == tracewerk_gui::model::HealthCategory::Covered
                                && self.bench.is_some()
                            {
                                let cell = self.covered_button_bounds.clone();
                                cat_btn = cat_btn.relative().child(
                                    gpui::canvas(
                                        move |bounds, _, _| cell.set(Some(bounds)),
                                        |_, (), _, _| {},
                                    )
                                    .absolute()
                                    .inset_0()
                                    .size_full(),
                                );
                            }
                            cat_btn
                        })),
                );
            if let Some(flow) = self.model.sankey_flow() {
                let mut index_by_key: BTreeMap<(SankeyColumn, String), usize> = BTreeMap::new();
                for (ix, node) in flow.nodes.iter().enumerate() {
                    index_by_key.insert((node.column, node.id.clone()), ix);
                }
                let links: Vec<SankeyLink> = flow
                    .edges
                    .iter()
                    .filter_map(|e| {
                        let src = *index_by_key.get(&(e.source_column, e.source_id.clone()))?;
                        let dst = *index_by_key.get(&(e.target_column, e.target_id.clone()))?;
                        Some(SankeyLink::new(src, dst, e.weight as f64))
                    })
                    .collect();
                let appear = !self.model.effective_reduced_motion();
                let legend = flow.legend.clone();
                let edges = flow.edges.clone();
                let chart = SankeyChart::new(flow.nodes, links)
                    .id("dashboard-sankey")
                    .accessibility_label("Requirement traceability flow")
                    .appear(appear)
                    .interactive(tokens::SANKEY_CHART_INTERACTIVE)
                    .link_opacity(tokens::SANKEY_RIBBON_OPACITY)
                    .labels(move |n: &SankeyNode, _| {
                        let mut lines: Vec<SankeyLabel> = n
                            .mark_labels()
                            .into_iter()
                            .map(|(kind, mark)| {
                                SankeyLabel::new(mark).color(kind_color(kind, theme))
                            })
                            .collect();
                        lines.push(
                            SankeyLabel::new(n.label.clone()).color(color("ink-muted", theme)),
                        );
                        lines
                    })
                    .node_color(move |n: &SankeyNode| kind_color(n.primary_kind(), theme));
                body = body
                    .child(Self::section_title_at("TRACEABILITY FLOW", theme, scale))
                    .child(
                        div()
                            .h(size("inspector-width"))
                            .w_full()
                            .p(size_for("space-3", scale))
                            .rounded(size("radius-md"))
                            .border_1()
                            .border_color(color("line", theme))
                            .bg(color("bg-1", theme))
                            .child(chart),
                    )
                    .child(Self::kind_legend_at(&legend, theme, scale))
                    .child(Self::sankey_ribbon_list(&edges, theme, scale));
            }
            if let Some(dd) = self.model.category_drilldown() {
                body = body.child(Self::drilldown_header(
                    DrilldownHeader {
                        title: &format!("{} ({})", dd.label, dd.count),
                        range_label: dd.page.range_label(),
                        has_prev: dd.page.has_prev,
                        has_next: dd.page.has_next,
                        prev_id: "category-prev",
                        next_id: "category-next",
                        close_id: "close-category",
                        on_prev: |this| this.model.step_category_prev(),
                        on_next: |this| this.model.step_category_next(),
                        on_close: |this| this.model.close_category(),
                    },
                    theme,
                    scale,
                    cx,
                ));
                if let Some(msg) = dd.empty_message {
                    body = body.child(Self::caption_at(msg, theme, scale));
                } else {
                    for item in dd.items {
                        body = body.child(Self::drilldown_item_row(
                            item,
                            "drilldown",
                            theme,
                            scale,
                            cx,
                        ));
                    }
                }
                if dd.category == tracewerk_gui::model::HealthCategory::Covered
                    && self.bench.is_some()
                {
                    self.covered_results_rendered.set(true);
                }
            }
            if let Some(ad) = self.model.arch_links_drilldown() {
                body = body.child(Self::drilldown_header(
                    DrilldownHeader {
                        title: &format!("{} ({})", ad.label, ad.count),
                        range_label: ad.page.range_label(),
                        has_prev: ad.page.has_prev,
                        has_next: ad.page.has_next,
                        prev_id: "arch-links-prev",
                        next_id: "arch-links-next",
                        close_id: "close-arch-links",
                        on_prev: |this| this.model.step_arch_links_prev(),
                        on_next: |this| this.model.step_arch_links_next(),
                        on_close: |this| this.model.close_arch_links(),
                    },
                    theme,
                    scale,
                    cx,
                ));
                if let Some(msg) = ad.empty_message {
                    body = body.child(Self::caption_at(msg, theme, scale));
                } else {
                    for item in ad.items {
                        body = body.child(Self::drilldown_item_row(
                            item,
                            "arch-drilldown",
                            theme,
                            scale,
                            cx,
                        ));
                    }
                }
            }
            body = self.append_baseline4_overview(body, cx);
            body = self.append_overview_violations(body, cx);
        } else {
            body = body
                .child(
                    Self::text(
                        TextRole::Ui,
                        self.model
                            .no_workspace_message()
                            .unwrap_or("No workspace open"),
                    )
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(Self::caption_at(
                    "Choose a manifest file (tracewerk.toml) with Open to see workspace health.",
                    theme,
                    scale,
                ))
                .child(
                    div().flex().child(
                        Self::toolbar_button_at(
                            "dashboard-open",
                            None,
                            "Open",
                            true,
                            true,
                            theme,
                            scale,
                        )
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
            .bg(color("bg-0", theme))
            .child(body);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(Self::panel_header_at("Dashboard", None, theme, scale))
            .child(scroll_body)
    }
}
