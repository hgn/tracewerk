//! Coverage matrix after reference 06: KPI header, filter bar, grouped matrix with state
//! pills and the clicked cell evidence drawer.

use gpui::{Context, FontWeight, SharedString, div, prelude::*, relative};

use tracewerk_core::DEFAULT_MATRIX_COLUMNS;
use tracewerk_core::MatrixOrder;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::tokens::{ArtifactKind, DisplayScale, Theme};

use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

fn column_meta(col: &str) -> (&'static str, ArtifactKind) {
    match col {
        "arch" => ("ARCH", ArtifactKind::Arch),
        "impl" => ("IMPL", ArtifactKind::Impl),
        "ver_link" => ("VER LINK", ArtifactKind::Ver),
        _ => ("JUNIT RUN", ArtifactKind::Testcase),
    }
}

fn cell_of<'a>(row: &'a tracewerk_core::MatrixRow, col: &str) -> &'a tracewerk_core::MatrixCell {
    match col {
        "arch" => &row.arch,
        "impl" => &row.impl_cell,
        "ver_link" => &row.ver_link,
        _ => &row.junit_run,
    }
}

/// Pill label and tone for one matrix cell.
fn cell_pill(col: &str, cell: &tracewerk_core::MatrixCell) -> (String, &'static str) {
    let line = cell.locations.first().map(|l| l.line);
    match cell.state.as_str() {
        "present" => match (col, line) {
            ("ver_link", Some(l)) => (format!("● links:{l}"), "covered"),
            _ => ("● Linked".to_string(), "covered"),
        },
        "missing" if col == "ver_link" => ("○ Missing VER".to_string(), "uncovered"),
        "missing" => ("○ Missing".to_string(), "uncovered"),
        "passed" => ("● Pass".to_string(), "covered"),
        "failed" => (
            line.map_or("× Failed".to_string(), |l| format!("× Failed · :{l}")),
            "uncovered",
        ),
        "skipped" => (
            line.map_or("◐ Skipped".to_string(), |l| format!("◐ Skipped · :{l}")),
            "partial",
        ),
        "absent" => ("— No testcase".to_string(), "ink-muted"),
        "suspect" => ("△ Suspect".to_string(), "suspect"),
        other => (other.to_string(), "ink-muted"),
    }
}

fn readiness_pill(readiness: &str) -> (String, &'static str) {
    match readiness {
        "ready" => ("● Ready".to_string(), "covered"),
        "blocked" => ("× Blocked".to_string(), "uncovered"),
        "deferred" => ("◐ Deferred".to_string(), "partial"),
        other => match other.strip_prefix("missing: ") {
            Some(roles) => (format!("◐ {} gap", roles.to_uppercase()), "partial"),
            None => (other.to_string(), "ink-muted"),
        },
    }
}

/// Share of the table width the title column may take, so values stay close to their title.
const TITLE_SHARE: f32 = 0.45;

/// Footer hint for grouped matrix pagination.
const MATRIX_FOOTER_NOTE: &str =
    "Expanded categories list rows from the current page; collapsed ones show roll-ups.";

fn worse_tone(a: &'static str, b: &'static str) -> &'static str {
    let rank = |t: &str| match t {
        "uncovered" => 2,
        "partial" => 1,
        _ => 0,
    };
    if rank(b) > rank(a) { b } else { a }
}

fn open_count_tone(open: usize, failed_count: usize) -> &'static str {
    if open == 0 {
        "covered"
    } else if failed_count > 0 {
        "uncovered"
    } else {
        "partial"
    }
}

fn group_stripe_tone(
    worst_column_tone: &'static str,
    open_tone: &'static str,
    failed_count: usize,
) -> &'static str {
    let worst = worse_tone(worst_column_tone, open_tone);
    if failed_count > 0 {
        worse_tone(worst, "uncovered")
    } else {
        worst
    }
}

fn soft(tone: &str) -> &'static str {
    match tone {
        "uncovered" => "uncovered-soft",
        "partial" => "partial-soft",
        "covered" => "covered-soft",
        "suspect" => "suspect-soft",
        "accent" => "accent-soft",
        _ => "bg-2",
    }
}

impl TracewerkWindow {
    fn matrix_pill(
        label: impl Into<SharedString>,
        tone: &str,
        scale: DisplayScale,
        theme: Theme,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .justify_center()
            .px(size_for("space-2", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .bg(color(soft(tone), theme))
            .text_color(color(tone, theme))
            .text_size(size_for("caption", scale))
            .line_height(line_height_for("caption", scale))
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
            .child(label.into())
    }

    fn matrix_chip(
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        scale: DisplayScale,
        theme: Theme,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(size_for("space-1", scale))
            .px(size_for("space-3", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(if active {
                color("accent", theme)
            } else {
                color("line", theme)
            })
            .bg(if active {
                color("accent-soft", theme)
            } else {
                color("bg-0", theme)
            })
            .text_color(if active {
                color("accent", theme)
            } else {
                color("ink", theme)
            })
            .cursor_pointer()
            .child(label.into())
    }

    fn matrix_col_w(scale: DisplayScale) -> gpui::Pixels {
        size_for("space-8", scale) * 5.0
    }

    fn matrix_row(
        &self,
        row: &tracewerk_core::MatrixRow,
        columns: &[String],
        selected: Option<(&str, &str)>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let id = row.id.clone();
        let row_selected = selected.is_some_and(|(rid, _)| rid == row.id);
        let mut row_div = div()
            .id(SharedString::from(format!("matrix-row-{}", row.id)))
            .relative()
            .flex()
            .items_center()
            .gap(size_for("space-3", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-2", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .hover(move |s| s.bg(color("bg-1", theme)))
            .when(row_selected, |d| d.bg(color("accent-soft", theme)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.select(&id);
                cx.notify();
            }))
            .when(row_selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(size_for("space-1", scale) * 0.75)
                        .bg(color("accent", theme)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .max_w(relative(TITLE_SHARE))
                    .child(Self::text(TextRole::Ui, row.title.clone()).truncate())
                    .child(
                        Self::text(TextRole::Id, row.id.clone())
                            .text_size(size_for("caption", scale))
                            .text_color(color("ink-muted", theme)),
                    ),
            );
        for col in columns {
            let cell = cell_of(row, col);
            let (label, tone) = cell_pill(col, cell);
            let row_id = row.id.clone();
            let col_owned = col.clone();
            let is_missing_impl = col == "impl" && cell.state.eq_ignore_ascii_case("missing");
            let is_selected = selected == Some((row.id.as_str(), col.as_str()));
            row_div = row_div.child(
                div().flex_none().w(Self::matrix_col_w(scale)).child(
                    Self::matrix_pill(label, tone, scale, theme)
                        .id(SharedString::from(format!("matrix-cell-{}-{col}", row.id)))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if is_selected {
                            color("focus", theme)
                        } else {
                            color(soft(tone), theme)
                        })
                        .hover(|s| s.border_color(color("line-strong", theme)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if is_missing_impl {
                                let _ = this.model.open_new_id_for_missing_evidence(
                                    &row_id,
                                    tracewerk_core::LinkRole::Impl,
                                );
                                this.draft_title_focus.focus(window, cx);
                                cx.stop_propagation();
                            } else {
                                this.model.open_matrix_cell(&row_id, &col_owned);
                            }
                            cx.notify();
                        })),
                ),
            );
        }
        let (ready, tone) = readiness_pill(&row.readiness);
        row_div.child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(size_for("space-1", scale))
                .w(Self::matrix_col_w(scale))
                .child(Self::matrix_pill(ready, tone, scale, theme).rounded_full())
                .child(Self::caption_at(
                    if row.covered { "Covered" } else { "Uncovered" },
                    theme,
                    scale,
                )),
        )
    }

    fn matrix_header_bar(
        &self,
        view: &tracewerk_gui::model::CoverageMatrixView,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let pct = |col: &str| {
            let n = view.header_totals.get(col).copied().unwrap_or(0);
            if view.scoped_count == 0 {
                0.0
            } else {
                n as f64 * 100.0 / view.scoped_count as f64
            }
        };
        let kpi = |label: &str, value: f64, kind: ArtifactKind| {
            let fg = kind_color(kind, theme);
            div()
                .flex()
                .items_center()
                .gap(size_for("space-2", scale))
                .px(size_for("space-4", scale))
                .py(size_for("space-2", scale))
                .rounded(size("radius-sm"))
                .bg(color("bg-1", theme))
                .border_1()
                .border_color(color("line", theme))
                .child(Self::text(TextRole::Id, label.to_string()).text_color(fg))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{value:.1}%")),
                )
        };
        let gaps_active = view.gaps_only;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-4", scale))
            .px(size_for("space-6", scale))
            .py(size_for("space-3", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Self::text(TextRole::Ui, "Coverage Matrix — Release Readiness")
                            .text_size(size_for("title", scale))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(Self::caption_at(
                        format!(
                            "Compare ARCH, IMPL & VER evidence by category · click any cell to \
                             inspect · {} requirements in scope",
                            view.scoped_count
                        ),
                        theme,
                        scale,
                    )),
            )
            .child(kpi("ARCH", pct("arch"), ArtifactKind::Arch))
            .child(kpi("IMPL", pct("impl"), ArtifactKind::Impl))
            .child(kpi("VER", pct("ver_link"), ArtifactKind::Ver))
            .child(kpi("JUnit", pct("junit_run"), ArtifactKind::Testcase))
            .child(
                Self::toolbar_button_at(
                    "matrix-toggle-gaps",
                    None,
                    if gaps_active {
                        "Showing gaps only"
                    } else {
                        "Show gaps only"
                    },
                    gaps_active,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.toggle_matrix_gaps_only();
                    cx.notify();
                })),
            )
            .child(
                Self::toolbar_button_at(
                    "matrix-export-csv",
                    None,
                    "Export Audit CSV",
                    false,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.export_matrix_csv_action(cx);
                })),
            )
    }

    fn matrix_filter_bar(
        &self,
        view: &tracewerk_gui::model::CoverageMatrixView,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-2", scale))
            .p(size_for("space-3", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme));
        if let Some(group) = &view.group_filter {
            bar = bar.child(
                Self::matrix_chip(
                    "matrix-clear-group",
                    format!("Scope: {group}"),
                    true,
                    scale,
                    theme,
                )
                .child(Self::lucide_icon(IconName::Clear, "accent", theme, scale))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.set_matrix_group(None, true);
                    cx.notify();
                })),
            );
        } else {
            bar = bar.child(Self::matrix_chip(
                "matrix-scope-all",
                "Scope: All categories",
                false,
                scale,
                theme,
            ));
        }
        if !view.available_sites.is_empty() || view.site_filter.is_some() {
            bar = bar.child(
                Self::matrix_chip(
                    "matrix-site-all",
                    "Site: All sites",
                    view.site_filter.is_none(),
                    scale,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.set_matrix_site(None);
                    cx.notify();
                })),
            );
            for site in &view.available_sites {
                let active = view.site_filter.as_deref() == Some(site.as_str());
                let site_owned = site.clone();
                bar = bar.child(
                    Self::matrix_chip(
                        SharedString::from(format!("matrix-site-{site}")),
                        site.clone(),
                        active,
                        scale,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if active {
                            this.model.set_matrix_site(None);
                        } else {
                            this.model.set_matrix_site(Some(site_owned.clone()));
                        }
                        cx.notify();
                    })),
                );
            }
        }
        if let Some(site) = &view.site_filter {
            bar = bar.child(
                Self::matrix_chip(
                    "matrix-clear-site",
                    format!("Site: {site}"),
                    true,
                    scale,
                    theme,
                )
                .child(Self::lucide_icon(IconName::Clear, "accent", theme, scale))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.set_matrix_site(None);
                    cx.notify();
                })),
            );
        }
        let next_order = match view.order {
            MatrixOrder::GapsFirst => MatrixOrder::Id,
            MatrixOrder::Id => MatrixOrder::GapsFirst,
        };
        bar = bar
            .child(
                Self::matrix_chip(
                    "matrix-toggle-order",
                    match view.order {
                        MatrixOrder::GapsFirst => "Order: Gaps first",
                        MatrixOrder::Id => "Order: ID",
                    },
                    false,
                    scale,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.set_matrix_order(next_order);
                    cx.notify();
                })),
            )
            .child(
                Self::matrix_chip(
                    "matrix-toggle-failed",
                    "Failed only",
                    view.failed_only,
                    scale,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.toggle_matrix_failed_only();
                    cx.notify();
                })),
            )
            .child(div().w(size_for("space-4", scale)))
            .child(Self::caption_at("COLUMNS:", theme, scale).font_weight(FontWeight::SEMIBOLD));
        for col in DEFAULT_MATRIX_COLUMNS {
            let active = view.columns.iter().any(|c| c == col);
            let col_owned = col.to_string();
            let (label, _) = column_meta(col);
            bar = bar.child(
                Self::matrix_chip(
                    SharedString::from(format!("matrix-col-{col}")),
                    format!("{} {label}", if active { "☑" } else { "☐" }),
                    active,
                    scale,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.toggle_matrix_column(&col_owned);
                    cx.notify();
                })),
            );
        }
        bar.child(div().flex_1()).child(Self::caption_at(
            "● Pass/Linked  ◐ Skipped/Gap  × Failed · click a cell for evidence",
            theme,
            scale,
        ))
    }

    fn matrix_table(
        &self,
        view: &tracewerk_gui::model::CoverageMatrixView,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let selected = view
            .drawer
            .as_ref()
            .map(|d| (d.id.clone(), d.column.clone()));
        let selected_ref = selected.as_ref().map(|(a, b)| (a.as_str(), b.as_str()));
        let mut header = div()
            .flex()
            .items_center()
            .gap(size_for("space-3", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-3", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .child(
                Self::caption_at("REQUIREMENT (GROUPED BY CATEGORY)", theme, scale)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1()
                    .max_w(relative(TITLE_SHARE)),
            );
        for col in &view.columns {
            let (label, kind) = column_meta(col);
            let fg = kind_color(kind, theme);
            header = header.child(
                div().flex_none().w(Self::matrix_col_w(scale)).child(
                    div()
                        .flex()
                        .justify_center()
                        .py(size_for("space-1", scale))
                        .rounded(size("radius-sm"))
                        .border_1()
                        .border_color(fg)
                        .text_color(fg)
                        .text_size(size_for("caption", scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                ),
            );
        }
        header =
            header.child(div().flex_none().w(Self::matrix_col_w(scale)).child(
                Self::caption_at("READINESS", theme, scale).font_weight(FontWeight::SEMIBOLD),
            ));
        let mut table = div()
            .flex()
            .flex_col()
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .overflow_hidden()
            .child(header);
        if view.has_categories {
            for group in &view.groups {
                let path = group.path.clone();
                let scope_path = group.path.clone();
                let open = group.total.saturating_sub(group.ready_count);
                let depth = group.path.matches(':').count();
                let mut group_row = div()
                    .id(SharedString::from(format!("matrix-group-{}", group.path)))
                    .flex()
                    .items_center()
                    .gap(size_for("space-3", scale))
                    .px(size_for("space-4", scale))
                    .py(size_for("space-2", scale))
                    .border_b_1()
                    .border_color(color("line", theme))
                    .bg(if group.expanded {
                        color("bg-1", theme)
                    } else {
                        color("bg-0", theme)
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "matrix-group-toggle-{}",
                                group.path
                            )))
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .max_w(relative(TITLE_SHARE))
                            .pl(size_for("space-6", scale) * depth as f32)
                            .items_center()
                            .gap(size_for("space-2", scale))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.model.toggle_matrix_group_expanded(&path);
                                cx.notify();
                            }))
                            .child(Self::lucide_icon(
                                if group.expanded {
                                    IconName::Collapse
                                } else {
                                    IconName::Expand
                                },
                                "ink-muted",
                                theme,
                                scale,
                            ))
                            .child(
                                Self::text(TextRole::Ui, group.label.clone())
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                Self::text(
                                    TextRole::Id,
                                    format!("{}:* · {} reqs", group.path, group.total),
                                )
                                .truncate()
                                .text_size(size_for("caption", scale))
                                .text_color(color("ink-muted", theme)),
                            ),
                    );
                let mut worst = "covered";
                for col in &view.columns {
                    let n = group.column_totals.get(col).copied().unwrap_or(0);
                    let pct = if group.total == 0 {
                        0.0
                    } else {
                        n as f64 * 100.0 / group.total as f64
                    };
                    let tone = if n == group.total {
                        "covered"
                    } else if pct >= 95.0 {
                        "partial"
                    } else {
                        "uncovered"
                    };
                    worst = worse_tone(worst, tone);
                    group_row = group_row.child(
                        div()
                            .flex_none()
                            .w(Self::matrix_col_w(scale))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(size_for("space-1", scale))
                            .text_color(color(tone, theme))
                            .child(Self::text(TextRole::Id, format!("● {pct:.1}%")))
                            .child(
                                div()
                                    .w(relative(0.7))
                                    .h(size_for("space-1", scale) * 0.75)
                                    .rounded_full()
                                    .bg(color(soft(tone), theme))
                                    .child(
                                        div()
                                            .h_full()
                                            .rounded_full()
                                            .w(relative((pct / 100.0) as f32))
                                            .bg(color(tone, theme)),
                                    ),
                            ),
                    );
                }
                let open_tone = open_count_tone(open, group.failed_count);
                group_row = group_row.child(
                    div()
                        .flex_none()
                        .w(Self::matrix_col_w(scale))
                        .flex()
                        .items_center()
                        .gap(size_for("space-2", scale))
                        .child(
                            Self::caption_at(format!("{open} open"), theme, scale)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color(open_tone, theme)),
                        )
                        .child(
                            Self::matrix_chip(
                                SharedString::from(format!("matrix-group-scope-{}", group.path)),
                                "Scope",
                                false,
                                scale,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.model.set_matrix_group(Some(scope_path.clone()), true);
                                    cx.notify();
                                },
                            )),
                        ),
                );
                let stripe = group_stripe_tone(worst, open_tone, group.failed_count);
                group_row = group_row.relative().child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(size_for("space-1", scale))
                        .bg(color(stripe, theme)),
                );
                table = table.child(group_row);
                if group.expanded {
                    for row in &group.rows {
                        table = table.child(self.matrix_row(row, &view.columns, selected_ref, cx));
                    }
                }
            }
        } else {
            for row in &view.rows {
                table = table.child(self.matrix_row(row, &view.columns, selected_ref, cx));
            }
        }
        let current_page = view.page;
        let total_pages = view.total_pages;
        table.child(
            div()
                .flex()
                .items_center()
                .gap(size_for("space-2", scale))
                .px(size_for("space-4", scale))
                .py(size_for("space-3", scale))
                .child(Self::caption_at(MATRIX_FOOTER_NOTE, theme, scale).flex_1())
                .child(
                    Self::matrix_chip("matrix-prev-page", "‹ Prev", false, scale, theme).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if current_page > 1 {
                                this.model.set_matrix_page(current_page - 1);
                                cx.notify();
                            }
                        }),
                    ),
                )
                .child(Self::caption_at(
                    format!("Page {current_page} of {total_pages}"),
                    theme,
                    scale,
                ))
                .child(
                    Self::matrix_chip("matrix-next-page", "Next ›", false, scale, theme).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if current_page < total_pages {
                                this.model.set_matrix_page(current_page + 1);
                                cx.notify();
                            }
                        }),
                    ),
                ),
        )
    }

    fn matrix_drawer(
        &self,
        drawer: &tracewerk_gui::model::MatrixEvidenceDrawer,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let (col_label, _) = column_meta(&drawer.column);
        let (cell_label, tone) = cell_pill(&drawer.column, &drawer.cell);
        let section = |title: &'static str| {
            Self::caption_at(title, theme, scale)
                .font_weight(FontWeight::SEMIBOLD)
                .pt(size_for("space-2", scale))
        };
        let mut panel = div()
            .id("matrix-evidence-drawer")
            .flex()
            .flex_col()
            .flex_none()
            .w(size_for("inspector-width", scale) * 1.3)
            .min_h_0()
            .overflow_y_scroll()
            .gap(size_for("space-3", scale))
            .p(size_for("space-4", scale))
            .rounded(size("radius-md"))
            .border_2()
            .border_color(color("accent", theme))
            .bg(color("bg-0", theme))
            .child(
                div()
                    .flex()
                    .items_start()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(section("CLICKED CELL EVIDENCE"))
                            .child(
                                Self::text(TextRole::Ui, format!("{} × {col_label}", drawer.id))
                                    .text_size(size_for("title", scale))
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                    )
                    .child(
                        Self::matrix_chip("matrix-drawer-close", "×", false, scale, theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.close_matrix_drawer();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(size_for("space-2", scale))
                    .p(size_for("space-3", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color(tone, theme))
                    .bg(color(soft(tone), theme))
                    .child(Self::matrix_pill(cell_label, tone, scale, theme).rounded_full())
                    .children(drawer.cell.testcase.as_ref().map(|t| {
                        Self::text(TextRole::Id, t.clone()).text_size(size_for("caption", scale))
                    }))
                    .children(
                        drawer
                            .cell
                            .message
                            .as_ref()
                            .map(|m| Self::text(TextRole::Ui, format!("\"{m}\""))),
                    )
                    .child(Self::caption_at(
                        format!("Readiness: {}", drawer.readiness),
                        theme,
                        scale,
                    )),
            )
            .child(section("REQUIREMENT"))
            .child(Self::text(TextRole::Ui, drawer.title.clone()).font_weight(FontWeight::SEMIBOLD))
            .child(
                Self::text(TextRole::Id, format!("TW:DEF:{}", drawer.id))
                    .text_size(size_for("caption", scale))
                    .text_color(color("ink-muted", theme)),
            )
            .child(section("EVIDENCE ARTIFACTS FOR THIS CELL"));
        if drawer.cell.locations.is_empty() {
            panel = panel.child(Self::caption_at(
                "No artifact recorded for this cell.",
                theme,
                scale,
            ));
        }
        for (idx, loc) in drawer.cell.locations.iter().enumerate() {
            let loc_clone = loc.clone();
            let editable = loc.editability == "editable";
            panel = panel.child(
                div()
                    .id(SharedString::from(format!("matrix-drawer-loc-{idx}")))
                    .flex()
                    .items_center()
                    .gap(size_for("space-3", scale))
                    .p(size_for("space-3", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .child(Self::matrix_pill(
                        loc.role.clone(),
                        "ink-muted",
                        scale,
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Self::text(TextRole::Path, format!("{}:{}", loc.file, loc.line))
                                    .truncate()
                                    .text_color(color("accent", theme)),
                            )
                            .child(Self::caption_at(
                                if editable {
                                    "Editable source"
                                } else {
                                    "Generated evidence (read-only)"
                                },
                                theme,
                                scale,
                            )),
                    )
                    .when(editable, |d| {
                        d.child(
                            Self::matrix_chip(
                                SharedString::from(format!("matrix-drawer-open-{idx}")),
                                "Open",
                                false,
                                scale,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.open_matrix_location_action(&loc_clone, cx);
                                },
                            )),
                        )
                    }),
            );
        }
        panel = panel.child(section("FULL ROW EVIDENCE"));
        for (col_key, cell) in [
            ("arch", &drawer.arch),
            ("impl", &drawer.impl_cell),
            ("ver_link", &drawer.ver_link),
            ("junit_run", &drawer.junit_run),
        ] {
            let (label, kind) = column_meta(col_key);
            let (pill, tone) = cell_pill(col_key, cell);
            let loc = if cell.locations.is_empty() {
                "—".to_string()
            } else {
                cell.locations
                    .iter()
                    .map(|l| format!("{}:{}", l.file, l.line))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let selected = drawer.column == col_key;
            panel =
                panel.child(
                    div()
                        .id(SharedString::from(format!("matrix-drawer-row-{col_key}")))
                        .flex()
                        .items_center()
                        .gap(size_for("space-3", scale))
                        .child(div().flex_none().w(size_for("space-8", scale) * 2.5).child(
                            Self::text(TextRole::Id, label).text_color(kind_color(kind, theme)),
                        ))
                        .child(
                            div()
                                .flex_none()
                                .w(size_for("space-8", scale) * 3.5)
                                .text_color(color(tone, theme))
                                .child(pill),
                        )
                        .child(
                            Self::text(
                                TextRole::Path,
                                if selected {
                                    format!("{loc} (selected)")
                                } else {
                                    loc
                                },
                            )
                            .truncate()
                            .text_size(size_for("caption", scale)),
                        ),
                );
        }
        panel.child(
            div()
                .flex()
                .flex_col()
                .gap(size_for("space-2", scale))
                .pt(size_for("space-3", scale))
                .child(
                    Self::toolbar_button_at(
                        "matrix-drawer-open-repair",
                        None,
                        "Open in Verify & Repair Queue →",
                        true,
                        true,
                        theme,
                        scale,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.open_repair_from_matrix_drawer();
                        cx.notify();
                    })),
                )
                .child(
                    div()
                        .flex()
                        .gap(size_for("space-2", scale))
                        .child(
                            Self::toolbar_button_at(
                                "matrix-drawer-open-trace",
                                None,
                                "View Layered Trace",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .flex_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.open_trace_from_matrix_drawer();
                                cx.notify();
                            })),
                        )
                        .child(
                            Self::toolbar_button_at(
                                "matrix-drawer-copy-citation",
                                None,
                                "Copy Audit Citation",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .flex_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_matrix_citation_action(cx);
                            })),
                        ),
                ),
        )
    }

    pub(super) fn release_mode_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let Some(view) = self.model.coverage_matrix_view() else {
            return div()
                .flex_1()
                .p(size_for("space-6", scale))
                .child(Self::caption_at("No workspace loaded.", theme, scale));
        };
        let header = self.matrix_header_bar(&view, cx);
        let filters = self.matrix_filter_bar(&view, cx);
        let table = self.matrix_table(&view, cx);
        let drawer = view.drawer.as_ref().map(|d| self.matrix_drawer(d, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(color("bg-1", theme))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(size_for("space-4", scale))
                    .p(size_for("space-4", scale))
                    .child(
                        div()
                            .id("release-mode-view")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .gap(size_for("space-4", scale))
                            .child(filters)
                            .child(table),
                    )
                    .children(drawer),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{MATRIX_FOOTER_NOTE, group_stripe_tone, open_count_tone};

    #[test]
    fn group_stripe_includes_readiness_open_tone_for_issue_214_f1() {
        // Case from issue #214 F1: arch column is 100% ("covered"), 1 open gap, 0 failed tests.
        let open_tone = open_count_tone(1, 0);
        assert_eq!(open_tone, "partial");
        assert_eq!(group_stripe_tone("covered", open_tone, 0), "partial");

        assert_eq!(
            group_stripe_tone("covered", open_count_tone(0, 0), 0),
            "covered"
        );
        assert_eq!(
            group_stripe_tone("covered", open_count_tone(1, 1), 1),
            "uncovered"
        );
        assert_eq!(
            group_stripe_tone("uncovered", open_count_tone(1, 0), 0),
            "uncovered"
        );
        assert_eq!(
            group_stripe_tone("covered", open_count_tone(0, 1), 1),
            "uncovered"
        );
    }

    #[test]
    fn matrix_footer_notes_current_page_rows_for_issue_214_f2() {
        assert!(
            MATRIX_FOOTER_NOTE.contains("current page"),
            "footer must clarify expanded categories show rows from the current page: {MATRIX_FOOTER_NOTE}"
        );
        assert!(
            !MATRIX_FOOTER_NOTE.contains("all their rows"),
            "footer must not claim expanded categories list all their rows: {MATRIX_FOOTER_NOTE}"
        );
    }
}
