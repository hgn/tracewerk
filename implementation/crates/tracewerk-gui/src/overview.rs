use std::collections::BTreeMap;

use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative};
use gpui_kit::base::plot::shape::SankeyLink;
use gpui_kit::component::chart::SankeyChart;
use gpui_kit::component::chart::SankeyLabel;

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::layout::LayoutMetrics;
use tracewerk_gui::model::{CategoryItem, DashboardCardKind, SankeyColumn, SankeyEdge, SankeyNode};
use tracewerk_gui::tokens::{self, ArtifactKind, Theme};

use super::{TracewerkWindow, color, kind_color, size};

struct DrilldownHeader<'a, FPrev, FNext, FClose> {
    title: &'a str,
    range_label: String,
    has_prev: bool,
    has_next: bool,
    prev_id: &'static str,
    next_id: &'static str,
    close_id: &'static str,
    on_prev: FPrev,
    on_next: FNext,
    on_close: FClose,
}

impl TracewerkWindow {
    pub(super) fn sankey_ribbon_list(edges: &[SankeyEdge], theme: Theme) -> gpui::Div {
        let mut list = div().flex().flex_wrap().gap(size("space-2"));
        for edge in edges {
            let mut chip = div()
                .flex()
                .items_center()
                .gap(size("space-1"))
                .px(size("space-2"))
                .py(size("space-1"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-1", theme));
            for &kind in &edge.source_kinds {
                chip = chip.child(Self::kind_chip(kind, "bg-2", theme));
            }
            chip = chip
                .child(Self::text(TextRole::Ui, edge.label.clone()).text_size(size("caption")))
                .child(Self::badge(
                    edge.weight.to_string(),
                    "ink-muted",
                    "bg-2",
                    theme,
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
    ) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(size("rail-width"))
            .gap(size("space-1"))
            .p(size("space-3"))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color(bg, theme))
            .child(
                Self::text(TextRole::Ui, value)
                    .text_size(size("display"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(fg, theme)),
            )
            .child(Self::caption(label.to_string(), theme))
            .children(kind.map(|k| Self::kind_chip(k, bg, theme)))
    }

    fn drilldown_header<FPrev, FNext, FClose>(
        spec: DrilldownHeader<'_, FPrev, FNext, FClose>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Div
    where
        FPrev: Fn(&mut Self, &mut Context<Self>) + 'static,
        FNext: Fn(&mut Self, &mut Context<Self>) + 'static,
        FClose: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        let on_prev = spec.on_prev;
        let on_next = spec.on_next;
        let on_close = spec.on_close;
        let mut prev_btn =
            Self::toolbar_button(spec.prev_id, "Previous", false, spec.has_prev, theme);
        if spec.has_prev {
            prev_btn = prev_btn.on_click(cx.listener(move |this, _, _, cx| {
                on_prev(this, cx);
                cx.notify();
            }));
        }
        let mut next_btn = Self::toolbar_button(spec.next_id, "Next", false, spec.has_next, theme);
        if spec.has_next {
            next_btn = next_btn.on_click(cx.listener(move |this, _, _, cx| {
                on_next(this, cx);
                cx.notify();
            }));
        }
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(Self::section_title(spec.title, theme))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-2"))
                    .child(prev_btn)
                    .child(Self::caption(spec.range_label, theme))
                    .child(next_btn)
                    .child(
                        Self::toolbar_button(spec.close_id, "Close", false, true, theme).on_click(
                            cx.listener(move |this, _, _, cx| {
                                on_close(this, cx);
                                cx.notify();
                            }),
                        ),
                    ),
            )
    }

    fn drilldown_item_row(
        item: CategoryItem,
        id_prefix: &str,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = item.id.clone();
        div()
            .id(SharedString::from(format!("{id_prefix}-{}", item.id)))
            .flex()
            .items_center()
            .gap(size("space-3"))
            .flex_none()
            .px(size("space-3"))
            .py(size("space-2"))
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
            .child(Self::kind_chip(item.artifact_kind, "bg-2", theme))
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
                            .text_color(color("ink-muted", theme)),
                    ),
            )
            .child(Self::coverage_badge(item.covered, theme))
            .child(Self::state_badge(&item.verification_state, theme))
    }

    /// The opening view: live workspace health counts, 8 health categories, and drilldown.
    /// When no workspace is open, shows "No workspace open" and an enabled Open action.
    pub(super) fn overview_panel(
        &self,
        cx: &mut Context<Self>,
        metrics: &LayoutMetrics,
    ) -> gpui::Div {
        let theme = self.theme;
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
                        .gap(size("space-3"))
                        .child(Self::stat_card(
                            "Requirements",
                            d.total.to_string(),
                            "ink",
                            "bg-1",
                            Some(ArtifactKind::Req),
                            theme,
                        ))
                        .child(Self::stat_card(
                            "Covered",
                            d.covered.to_string(),
                            "covered",
                            "covered-soft",
                            None,
                            theme,
                        ))
                        .child(Self::stat_card(
                            "Uncovered",
                            d.uncovered.to_string(),
                            "uncovered",
                            "uncovered-soft",
                            None,
                            theme,
                        )),
                )
                .child(div().flex().flex_wrap().gap(size("space-3")).children(
                    d.cards.iter().enumerate().map(|(ix, card)| {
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
                            .min_w(size("rail-width"))
                            .gap(size("space-1"))
                            .p(size("space-3"))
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
                                    .text_size(size("display"))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color(fg, theme)),
                            )
                            .child(Self::caption(card.label.to_string(), theme))
                            .child(Self::kind_chip(card.artifact_kind, bg, theme))
                    }),
                ))
                .children(d.resume.map(|entry| {
                    div()
                        .id("task-resume")
                        .flex()
                        .items_center()
                        .px(size("space-3"))
                        .py(size("space-2"))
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
                                this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                cx.notify();
                            }
                        }))
                        .child(
                            Self::text(TextRole::Ui, format!("Resume: {}", entry.label))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                }))
                .child(Self::section_title("TASKS", theme))
                .child(div().flex().flex_wrap().gap(size("space-2")).children(
                    d.tasks.into_iter().map(|entry| {
                        let task = entry.task;
                        div()
                            .id(SharedString::from(format!("task-{}", task.key())))
                            .flex()
                            .items_center()
                            .px(size("space-3"))
                            .py(size("space-2"))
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
                    }),
                ))
                .children(self.model.task_message().map(|msg| {
                    div()
                        .flex()
                        .items_center()
                        .px(size("space-3"))
                        .py(size("space-2"))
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
                .child(Self::section_title("HEALTH CATEGORIES", theme))
                .child(div().flex().flex_wrap().gap(size("space-2")).children(
                    d.categories.into_iter().map(|entry| {
                        let cat = entry.category;
                        let is_active = active_cat == Some(cat);
                        let (fg, bg) = Self::tone(cat.key());
                        let mut cat_btn = div()
                            .id(SharedString::from(format!("cat-{}", cat.key())))
                            .flex()
                            .items_center()
                            .gap(size("space-2"))
                            .px(size("space-3"))
                            .py(size("space-2"))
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
                            .child(Self::kind_chip(
                                entry.artifact_kind,
                                if is_active { "accent-soft" } else { "bg-2" },
                                theme,
                            ))
                            .child(
                                Self::text(TextRole::Ui, entry.label)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(Self::badge(entry.count.to_string(), fg, bg, theme));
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
                    }),
                ));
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
                    .child(Self::section_title("TRACEABILITY FLOW", theme))
                    .child(
                        div()
                            .h(size("inspector-width"))
                            .w_full()
                            .p(size("space-3"))
                            .rounded(size("radius-md"))
                            .border_1()
                            .border_color(color("line", theme))
                            .bg(color("bg-1", theme))
                            .child(chart),
                    )
                    .child(Self::kind_legend(&legend, theme))
                    .child(Self::sankey_ribbon_list(&edges, theme));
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
                        on_prev: |this: &mut Self, _| this.model.step_category_prev(),
                        on_next: |this: &mut Self, _| this.model.step_category_next(),
                        on_close: |this: &mut Self, _| this.model.close_category(),
                    },
                    theme,
                    cx,
                ));
                if let Some(msg) = dd.empty_message {
                    body = body.child(Self::caption(msg, theme));
                } else {
                    for item in dd.items {
                        body = body.child(Self::drilldown_item_row(item, "drilldown", theme, cx));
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
                        on_prev: |this: &mut Self, _| this.model.step_arch_links_prev(),
                        on_next: |this: &mut Self, _| this.model.step_arch_links_next(),
                        on_close: |this: &mut Self, _| this.model.close_arch_links(),
                    },
                    theme,
                    cx,
                ));
                if let Some(msg) = ad.empty_message {
                    body = body.child(Self::caption(msg, theme));
                } else {
                    for item in ad.items {
                        body =
                            body.child(Self::drilldown_item_row(item, "arch-drilldown", theme, cx));
                    }
                }
            }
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
                    .text_size(size("display"))
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(Self::caption(
                    "Choose a manifest file (tracewerk.toml) with Open to see workspace health.",
                    theme,
                ))
                .child(
                    div().flex().child(
                        Self::toolbar_button("dashboard-open", "Open", true, true, theme)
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
            .bg(color("bg-0", theme))
            .child(body);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(Self::panel_header("Dashboard", None, theme))
            .child(scroll_body)
    }
}
