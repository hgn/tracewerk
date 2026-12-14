//! Dedicated Baseline 4 main views for Trace, Repair, Change, Release, and Setup modes.
use gpui::{Context, FontWeight, MouseButton, SharedString, div, prelude::*};

use tracewerk_core::DEFAULT_MATRIX_COLUMNS;
use tracewerk_core::MatrixOrder;
use tracewerk_core::RepairGroupBy;
use tracewerk_core::RepairItem;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::tokens::DisplayScale;

use super::{TracewerkWindow, color, line_height_for, size, size_for};

impl TracewerkWindow {
    fn mode_scroll_container(
        &self,
        id: &'static str,
        title: &str,
        note: Option<String>,
        body: gpui::Div,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let scroll = div()
            .id(id)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(size_for("space-4", scale))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .bg(color("bg-0", theme))
            .child(body);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(Self::panel_header_at(title, note, theme, scale))
            .child(scroll)
    }

    fn repair_search_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let text = self.model.repair_search().to_string();
        let empty = text.is_empty();
        let shown = if empty {
            "Filter by cause, category, source, ID, title, or file".to_string()
        } else {
            text
        };
        let ink = if empty { "ink-faint" } else { "ink" };
        let scale = self.display_scale;
        div()
            .id("repair-search")
            .track_focus(&self.repair_search_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.repair_search_focus.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.control
                    || event.keystroke.modifiers.alt
                    || event.keystroke.modifiers.platform
                    || event.keystroke.key == "escape"
                    || event.keystroke.key == "tab"
                {
                    return;
                }
                let mut text = this.model.repair_search().to_string();
                if event.keystroke.key == "backspace" {
                    text.pop();
                } else if let Some(input) = &event.keystroke.key_char {
                    text.push_str(input);
                } else {
                    return;
                }
                this.model.set_repair_search(Some(&text));
                cx.stop_propagation();
                cx.notify();
            }))
            .flex()
            .items_center()
            .h(size_for("row-height", scale))
            .bg(color("bg-0", theme))
            .border_1()
            .border_color(color("line-strong", theme))
            .rounded(size("radius-sm"))
            .focus(move |s| s.border_color(color("focus", theme)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(size_for("space-2", scale))
                    .text_color(color(ink, theme))
                    .truncate()
                    .child(shown),
            )
            .children((!empty).then(|| {
                Self::toolbar_button_at(
                    "repair-clear-search",
                    Some(IconName::Clear),
                    "Clear",
                    false,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.set_repair_search(None);
                    cx.notify();
                }))
            }))
    }

    fn render_repair_item_card(
        &self,
        id_prefix: &str,
        item_ix: usize,
        item: &RepairItem,
        is_selected: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let border_token = if is_selected { "focus" } else { "line" };
        let mut card = div()
            .id(SharedString::from(format!("{id_prefix}-{item_ix}")))
            .flex()
            .flex_col()
            .gap(size_for("space-1", scale))
            .p(size_for("space-3", scale))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(color(border_token, theme))
            .bg(color("bg-1", theme))
            .child(
                Self::text(
                    TextRole::Ui,
                    format!(
                        "[{}] {} {}",
                        item.code,
                        item.target_id.as_deref().unwrap_or("workspace"),
                        item.title.as_deref().unwrap_or("")
                    ),
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
            .child(Self::caption_at(item.raw_message.clone(), theme, scale))
            .child(Self::caption_at(
                format!("Cause: {}", item.cause),
                theme,
                scale,
            ))
            .child(Self::caption_at(
                format!("Impact: {}", item.impact),
                theme,
                scale,
            ));
        if item.owner.is_some() || item.last_change.is_some() {
            card = card.child(Self::caption_at(
                format!(
                    "Owner: {} | Last change: {}",
                    item.owner.as_deref().unwrap_or("unavailable"),
                    item.last_change.as_deref().unwrap_or("unavailable")
                ),
                theme,
                scale,
            ));
        }
        for (step_ix, step) in item.steps.iter().enumerate() {
            card = card.child(Self::caption_at(
                format!("{}. {}", step_ix + 1, step),
                theme,
                scale,
            ));
        }
        for (loc_ix, loc) in item.locations.iter().enumerate() {
            let actions = tracewerk_gui::model::ViewModel::repair_location_actions(loc);
            let mut loc_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(size_for("space-2", scale))
                .child(Self::caption_at(
                    format!(
                        "{}:{} ({}, {})",
                        loc.file, loc.line, loc.role, loc.editability
                    ),
                    theme,
                    scale,
                ));
            for action in actions {
                let loc_clone = loc.clone();
                match action {
                    tracewerk_gui::model::RepairLocationAction::OpenInEditor => {
                        loc_row = loc_row.child(
                            Self::toolbar_button_at(
                                SharedString::from(format!("{id_prefix}-open-{item_ix}-{loc_ix}")),
                                None,
                                "Open in editor",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.open_repair_location_action(&loc_clone, cx);
                                },
                            )),
                        );
                    }
                    tracewerk_gui::model::RepairLocationAction::InspectReport => {
                        loc_row = loc_row.child(
                            Self::toolbar_button_at(
                                SharedString::from(format!(
                                    "{id_prefix}-inspect-{item_ix}-{loc_ix}"
                                )),
                                None,
                                "Inspect report",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let _ = this.model.inspect_repair_report(&loc_clone);
                                    cx.notify();
                                },
                            )),
                        );
                    }
                    tracewerk_gui::model::RepairLocationAction::CopyPath => {
                        loc_row = loc_row.child(
                            Self::toolbar_button_at(
                                SharedString::from(format!("{id_prefix}-copy-{item_ix}-{loc_ix}")),
                                None,
                                "Copy path",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.copy_repair_location_action(&loc_clone, cx);
                                },
                            )),
                        );
                    }
                }
            }
            card = card.child(loc_row);
        }
        let item_clone = item.clone();
        card.cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.select_repair_item(&item_clone);
                cx.notify();
            }))
    }

    pub(super) fn repair_mode_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let active_filter = self.model.repair_category_filter().map(str::to_string);
        let active_group_by = self.model.repair_group_by();

        let mut group_row = div().flex().flex_wrap().gap(size_for("space-2", scale));
        for (id, label, group_by) in [
            (
                "repair-group-cause",
                "Group: Cause & category",
                RepairGroupBy::CauseCategory,
            ),
            (
                "repair-group-source",
                "Group: Source",
                RepairGroupBy::Source,
            ),
        ] {
            group_row = group_row.child(
                Self::toolbar_button_at(
                    id,
                    None,
                    label,
                    active_group_by == group_by,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.set_repair_group_by(group_by);
                    cx.notify();
                })),
            );
        }

        let mut filter_row = div().flex().flex_wrap().gap(size_for("space-2", scale));
        for (id, label, filter) in [
            ("repair-filter-all", "All", None),
            ("repair-filter-failed", "Failed tests", Some("failed")),
            ("repair-filter-skipped", "Skipped tests", Some("skipped")),
            (
                "repair-filter-missing",
                "Missing evidence",
                Some("missing_evidence"),
            ),
            (
                "repair-filter-findings",
                "Structural findings",
                Some("structural_finding"),
            ),
        ] {
            let is_active = active_filter.as_deref() == filter;
            let next_filter = filter.map(str::to_string);
            filter_row = filter_row.child(
                Self::toolbar_button_at(id, None, label, is_active, true, theme, scale).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.model
                            .set_repair_category_filter(next_filter.as_deref());
                        cx.notify();
                    }),
                ),
            );
        }

        let mut left_pane = div()
            .id("repair-queue-left")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(size_for("space-3", scale))
            .child(self.repair_search_box(cx))
            .child(group_row)
            .child(filter_row);

        let mut right_pane = div()
            .id("repair-details-right")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(size_for("space-3", scale));

        if let Some(view) = self.model.repair_queue_view() {
            let progress_text = match view.position {
                Some(pos) => format!(
                    "{} / {} ({} cleared)",
                    pos, view.total_items, view.cleared_count
                ),
                None => format!("0 / {} ({} cleared)", view.total_items, view.cleared_count),
            };
            left_pane = left_pane.child(Self::caption_at(progress_text.clone(), theme, scale));

            let nav_row = div()
                .flex()
                .items_center()
                .gap(size_for("space-2", scale))
                .child(
                    Self::toolbar_button_at(
                        "repair-prev",
                        None,
                        "Previous",
                        false,
                        view.position.is_some_and(|p| p > 1),
                        theme,
                        scale,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.repair_prev();
                        cx.notify();
                    })),
                )
                .child(
                    Self::toolbar_button_at(
                        "repair-next",
                        None,
                        "Next",
                        false,
                        view.position.is_some_and(|p| p < view.total_items),
                        theme,
                        scale,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.repair_next();
                        cx.notify();
                    })),
                )
                .child(Self::caption_at(progress_text, theme, scale));
            right_pane = right_pane.child(nav_row);

            if let Some(selected) = view.selected_item() {
                right_pane = right_pane
                    .child(
                        Self::text(TextRole::Ui, "Selected repair item")
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(self.render_repair_item_card("repair-selected", 0, selected, true, cx));
            }

            if let Some((loc_label, preview_res)) = &view.report_preview {
                let mut preview_box = div()
                    .id("repair-report-preview")
                    .flex()
                    .flex_col()
                    .gap(size_for("space-1", scale))
                    .p(size_for("space-3", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line-strong", theme))
                    .bg(color("bg-1", theme))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                Self::text(
                                    TextRole::Ui,
                                    format!("Report preview (read-only): {loc_label}"),
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                Self::toolbar_button_at(
                                    "repair-dismiss-preview",
                                    None,
                                    "Close",
                                    false,
                                    true,
                                    theme,
                                    scale,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.model.clear_repair_report_preview();
                                        cx.notify();
                                    },
                                )),
                            ),
                    );
                match preview_res {
                    Ok(snippet) => {
                        for line in snippet.lines() {
                            preview_box =
                                preview_box.child(Self::text(TextRole::Path, line.to_string()));
                        }
                    }
                    Err(err) => {
                        preview_box =
                            preview_box.child(Self::caption_at(err.clone(), theme, scale));
                    }
                }
                right_pane = right_pane.child(preview_box);
            }

            if !view.cleared_items.is_empty() {
                let mut cleared_box = div()
                    .id("repair-cleared-items")
                    .flex()
                    .flex_col()
                    .gap(size_for("space-1", scale))
                    .p(size_for("space-2", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .child(
                        Self::text(
                            TextRole::Ui,
                            format!("Cleared after reload ({})", view.cleared_items.len()),
                        )
                        .font_weight(FontWeight::SEMIBOLD),
                    );
                for cleared in &view.cleared_items {
                    let loc_summary = cleared
                        .locations
                        .first()
                        .map(|l| format!(" at {}:{}", l.file, l.line))
                        .unwrap_or_default();
                    cleared_box = cleared_box.child(Self::caption_at(
                        format!(
                            "[{}] {}{} — cleared",
                            cleared.code,
                            cleared.target_id.as_deref().unwrap_or("workspace"),
                            loc_summary
                        ),
                        theme,
                        scale,
                    ));
                }
                left_pane = left_pane.child(cleared_box);
            }

            if view.items.is_empty() {
                left_pane = left_pane.child(Self::caption_at(
                    "No repair items match the current scope.",
                    theme,
                    scale,
                ));
            }

            let selected_item = view.selected_item();
            let mut item_ix = 0usize;
            for group in &view.groups {
                left_pane = left_pane.child(
                    Self::text(
                        TextRole::Ui,
                        format!("{} ({})", group.label, group.items.len()),
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                );
                for item in &group.items {
                    let is_selected = selected_item == Some(item);
                    left_pane = left_pane.child(self.render_repair_item_card(
                        "repair-item",
                        item_ix,
                        item,
                        is_selected,
                        cx,
                    ));
                    item_ix += 1;
                }
            }
        } else {
            left_pane = left_pane.child(Self::caption_at("No workspace loaded.", theme, scale));
        }

        let split = if scale == DisplayScale::Uhd4k {
            div()
                .id("repair-split")
                .flex()
                .flex_row()
                .items_start()
                .gap(size_for("space-4", scale))
                .child(left_pane)
                .child(right_pane)
        } else {
            div()
                .id("repair-split")
                .flex()
                .flex_col()
                .gap(size_for("space-3", scale))
                .child(left_pane)
                .child(right_pane)
        };
        let body = div().flex().flex_col().child(split);
        self.mode_scroll_container("repair-mode-view", "Repair queue", None, body)
    }

    pub(super) fn change_mode_panel(&self) -> gpui::Div {
        let theme = self.theme;
        let mut body = div().flex().flex_col().gap(size("space-3"));
        if let Some(id) = self.model.selected_id() {
            body = body.child(
                Self::text(TextRole::Ui, format!("Selected requirement: {id}"))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        } else {
            body = body.child(Self::caption(
                "Select a requirement to review its revision and impact.",
                theme,
            ));
        }
        if let Some(panel) = self.revision_impact_panel() {
            body = body.child(panel);
        } else {
            body = body.child(Self::caption(
                "Open a requirement revision or check impact from the inspector.",
                theme,
            ));
        }
        self.mode_scroll_container("change-mode-view", "Revision and impact", None, body)
    }

    pub(super) fn release_mode_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let mut body = div().flex().flex_col().gap(size_for("space-3", scale));
        let Some(view) = self.model.coverage_matrix_view() else {
            body = body.child(Self::caption("No workspace loaded.", theme));
            return self.mode_scroll_container("release-mode-view", "Coverage matrix", None, body);
        };

        let totals = view
            .column_totals
            .iter()
            .map(|(k, v)| format!("{k}: {v}/{}", view.scoped_count))
            .collect::<Vec<_>>()
            .join("  •  ");
        body = body
            .child(Self::caption(
                format!("Scoped rows: {}  •  {}", view.scoped_count, totals),
                theme,
            ))
            .child(Self::section_title("COVERAGE MATRIX", theme));

        // Scope, order, filter, column, and CSV export controls.
        let mut controls = div().flex().flex_row().flex_wrap().gap(size("space-2"));
        if let Some(group) = &view.group_filter {
            controls = controls.child(
                div()
                    .id("matrix-clear-group")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .px(size_for("space-2", scale))
                    .py(size_for("space-1", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_matrix_group(None, true);
                        cx.notify();
                    }))
                    .child(Self::caption_at(format!("Scope: {group}"), theme, scale))
                    .child(Self::lucide_icon(
                        IconName::Clear,
                        "ink-muted",
                        theme,
                        scale,
                    )),
            );
        }

        if !view.available_sites.is_empty() || view.site_filter.is_some() {
            let all_sites_active = view.site_filter.is_none();
            controls = controls.child(
                div()
                    .id("matrix-site-all")
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(if all_sites_active {
                        color("accent", theme)
                    } else {
                        color("line", theme)
                    })
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_matrix_site(None);
                        cx.notify();
                    }))
                    .child(Self::caption("Site: All sites", theme)),
            );
            for site in &view.available_sites {
                let active = view.site_filter.as_deref() == Some(site.as_str());
                let site_owned = site.clone();
                controls = controls.child(
                    div()
                        .id(SharedString::from(format!("matrix-site-{site}")))
                        .px(size("space-2"))
                        .py(size("space-1"))
                        .rounded(size("radius-sm"))
                        .border_1()
                        .border_color(if active {
                            color("accent", theme)
                        } else {
                            color("line", theme)
                        })
                        .bg(color("bg-1", theme))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if active {
                                this.model.set_matrix_site(None);
                            } else {
                                this.model.set_matrix_site(Some(site_owned.clone()));
                            }
                            cx.notify();
                        }))
                        .child(Self::caption(format!("Site: {site}"), theme)),
                );
            }
        }
        if let Some(site) = &view.site_filter {
            controls = controls.child(
                div()
                    .id("matrix-clear-site")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .px(size_for("space-2", scale))
                    .py(size_for("space-1", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_matrix_site(None);
                        cx.notify();
                    }))
                    .child(Self::caption_at(format!("Site: {site}"), theme, scale))
                    .child(Self::lucide_icon(
                        IconName::Clear,
                        "ink-muted",
                        theme,
                        scale,
                    )),
            );
        }

        let gaps_active = view.gaps_only;
        controls = controls.child(
            div()
                .id("matrix-toggle-gaps")
                .px(size("space-2"))
                .py(size("space-1"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(if gaps_active {
                    color("accent", theme)
                } else {
                    color("line", theme)
                })
                .bg(color("bg-1", theme))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.toggle_matrix_gaps_only();
                    cx.notify();
                }))
                .child(Self::caption(
                    if gaps_active {
                        "Gaps only: ON"
                    } else {
                        "Gaps only"
                    },
                    theme,
                )),
        );

        let failed_active = view.failed_only;
        controls = controls.child(
            div()
                .id("matrix-toggle-failed")
                .px(size("space-2"))
                .py(size("space-1"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(if failed_active {
                    color("accent", theme)
                } else {
                    color("line", theme)
                })
                .bg(color("bg-1", theme))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.toggle_matrix_failed_only();
                    cx.notify();
                }))
                .child(Self::caption(
                    if failed_active {
                        "Failed only: ON"
                    } else {
                        "Failed only"
                    },
                    theme,
                )),
        );

        let next_order = match view.order {
            MatrixOrder::GapsFirst => MatrixOrder::Id,
            MatrixOrder::Id => MatrixOrder::GapsFirst,
        };
        controls = controls.child(
            div()
                .id("matrix-toggle-order")
                .px(size("space-2"))
                .py(size("space-1"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-1", theme))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.set_matrix_order(next_order);
                    cx.notify();
                }))
                .child(Self::caption(
                    match view.order {
                        MatrixOrder::GapsFirst => "Order: Gaps first",
                        MatrixOrder::Id => "Order: ID",
                    },
                    theme,
                )),
        );

        for col in DEFAULT_MATRIX_COLUMNS {
            let active = view.columns.iter().any(|c| c == col);
            let col_owned = col.to_string();
            controls = controls.child(
                div()
                    .id(SharedString::from(format!("matrix-col-{col}")))
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(if active {
                        color("accent", theme)
                    } else {
                        color("line", theme)
                    })
                    .bg(color("bg-1", theme))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.toggle_matrix_column(&col_owned);
                        cx.notify();
                    }))
                    .child(Self::caption(
                        format!("{col}: {}", if active { "on" } else { "off" }),
                        theme,
                    )),
            );
        }

        controls = controls.child(
            div()
                .id("matrix-export-csv")
                .px(size("space-2"))
                .py(size("space-1"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-1", theme))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.export_matrix_csv_action(cx);
                }))
                .child(Self::caption("Export Audit CSV", theme)),
        );
        body = body.child(controls);

        // Main split: grouped matrix rows on left, optional evidence drawer on right.
        let mut matrix_list = div().flex().flex_col().flex_1().gap(size("space-2"));
        let mut header_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(size("space-2"))
            .px(size("space-2"))
            .py(size("space-1"))
            .child(
                div()
                    .flex_1()
                    .min_w(size("inspector-width") * 0.6)
                    .child(Self::caption("REQUIREMENT", theme)),
            );
        for col in &view.columns {
            let label = match col.as_str() {
                "arch" => "ARCH",
                "impl" => "IMPL",
                "ver_link" => "VER LINK",
                "junit_run" => "JUNIT RUN",
                other => other,
            };
            header_row = header_row.child(
                div()
                    .w(size("inspector-width") * 0.3)
                    .child(Self::caption(label, theme)),
            );
        }
        header_row = header_row
            .child(
                div()
                    .w(size("inspector-width") * 0.4)
                    .child(Self::caption("READINESS", theme)),
            )
            .child(
                div()
                    .w(size("inspector-width") * 0.3)
                    .child(Self::caption("CHECK", theme)),
            );
        matrix_list = matrix_list.child(header_row);

        if view.has_categories {
            for group in &view.groups {
                let path = group.path.clone();
                let scope_path = group.path.clone();
                let mut group_header = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(size("space-2"))
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "matrix-group-toggle-{}",
                                group.path
                            )))
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_w(size("inspector-width") * 0.6)
                            .items_center()
                            .gap(size("space-2"))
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
                                self.display_scale,
                            ))
                            .child(
                                Self::text(
                                    TextRole::Ui,
                                    format!("{} ({} reqs)", group.path, group.total),
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            ),
                    );
                for col in &view.columns {
                    let col_count = group.column_totals.get(col).copied().unwrap_or(0);
                    group_header = group_header.child(
                        div()
                            .w(size("inspector-width") * 0.3)
                            .child(Self::caption(format!("{col_count}/{}", group.total), theme)),
                    );
                }
                group_header = group_header
                    .child(div().w(size("inspector-width") * 0.4).child(Self::caption(
                        format!(
                            "{} ready · {} gap · {} fail",
                            group.ready_count, group.gap_count, group.failed_count
                        ),
                        theme,
                    )))
                    .child(
                        div().w(size("inspector-width") * 0.3).child(
                            div()
                                .id(SharedString::from(format!(
                                    "matrix-group-scope-{}",
                                    group.path
                                )))
                                .px(size("space-2"))
                                .py(size("space-1"))
                                .rounded(size("radius-sm"))
                                .border_1()
                                .border_color(color("line", theme))
                                .bg(color("bg-0", theme))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.model.set_matrix_group(Some(scope_path.clone()), true);
                                    cx.notify();
                                }))
                                .child(Self::caption("Scope", theme)),
                        ),
                    );
                let mut group_card = div()
                    .id(SharedString::from(format!("matrix-group-{}", group.path)))
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .p(size("space-2"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-1", theme))
                    .child(group_header);

                if group.expanded {
                    for row in &group.rows {
                        group_card = group_card.child(self.matrix_row_card(row, &view.columns, cx));
                    }
                }
                matrix_list = matrix_list.child(group_card);
            }
        } else {
            for row in &view.rows {
                matrix_list = matrix_list.child(self.matrix_row_card(row, &view.columns, cx));
            }
        }

        // Paging controls.
        let current_page = view.page;
        let total_pages = view.total_pages;
        matrix_list = matrix_list.child(
            div()
                .flex()
                .flex_row()
                .gap(size("space-2"))
                .child(
                    div()
                        .id("matrix-prev-page")
                        .px(size("space-2"))
                        .py(size("space-1"))
                        .rounded(size("radius-sm"))
                        .border_1()
                        .border_color(color("line", theme))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if current_page > 1 {
                                this.model.set_matrix_page(current_page - 1);
                                cx.notify();
                            }
                        }))
                        .child(Self::caption("Prev", theme)),
                )
                .child(Self::caption(
                    format!("Page {current_page} of {total_pages}"),
                    theme,
                ))
                .child(
                    div()
                        .id("matrix-next-page")
                        .px(size("space-2"))
                        .py(size("space-1"))
                        .rounded(size("radius-sm"))
                        .border_1()
                        .border_color(color("line", theme))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if current_page < total_pages {
                                this.model.set_matrix_page(current_page + 1);
                                cx.notify();
                            }
                        }))
                        .child(Self::caption("Next", theme)),
                ),
        );

        let mut split = div()
            .flex()
            .flex_row()
            .gap(size("space-3"))
            .child(matrix_list);
        if let Some(drawer) = &view.drawer {
            let mut drawer_panel = div()
                .id("matrix-evidence-drawer")
                .w(size("inspector-width"))
                .flex()
                .flex_col()
                .gap(size("space-2"))
                .p(size("space-3"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-1", theme))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(Self::section_title("EVIDENCE DRAWER", theme))
                        .child(
                            div()
                                .id("matrix-drawer-close")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.model.close_matrix_drawer();
                                    cx.notify();
                                }))
                                .child(Self::caption("Close", theme)),
                        ),
                )
                .child(
                    Self::text(TextRole::Ui, format!("{} — {}", drawer.id, drawer.title))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(Self::caption(
                    format!(
                        "Cell: {} ({})  •  Readiness: {}",
                        drawer.column, drawer.cell.state, drawer.readiness
                    ),
                    theme,
                ));

            if let Some(msg) = &drawer.cell.message {
                drawer_panel = drawer_panel.child(Self::caption(format!("Reason: {msg}"), theme));
            }
            for (idx, loc) in drawer.cell.locations.iter().enumerate() {
                let loc_clone = loc.clone();
                let mut loc_row = div()
                    .id(SharedString::from(format!("matrix-drawer-loc-{idx}")))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .gap(size("space-2"))
                    .child(Self::caption(
                        format!("{}:{} [{}]", loc.file, loc.line, loc.editability),
                        theme,
                    ));
                if loc.editability == "editable" {
                    loc_row = loc_row.child(
                        div()
                            .id(SharedString::from(format!("matrix-drawer-open-{idx}")))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_matrix_location_action(&loc_clone, cx);
                            }))
                            .child(Self::caption("Open", theme)),
                    );
                }
                drawer_panel = drawer_panel.child(loc_row);
            }

            drawer_panel = drawer_panel.child(Self::section_title("FULL ROW EVIDENCE", theme));
            for (label, col_key, cell) in [
                ("ARCH", "arch", &drawer.arch),
                ("IMPL", "impl", &drawer.impl_cell),
                ("VER", "ver_link", &drawer.ver_link),
                ("JUNIT", "junit_run", &drawer.junit_run),
            ] {
                let locs_summary = if cell.locations.is_empty() {
                    "—".to_string()
                } else {
                    cell.locations
                        .iter()
                        .map(|l| format!("{}:{}", l.file, l.line))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let selected_tag = if drawer.column == col_key {
                    " (selected)"
                } else {
                    ""
                };
                drawer_panel = drawer_panel.child(
                    div()
                        .id(SharedString::from(format!("matrix-drawer-row-{col_key}")))
                        .flex()
                        .flex_col()
                        .gap(size("space-1"))
                        .child(Self::caption(
                            format!("{label}: {}{selected_tag} — {locs_summary}", cell.state),
                            theme,
                        )),
                );
            }

            drawer_panel = drawer_panel.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(size("space-2"))
                    .child(
                        div()
                            .id("matrix-drawer-copy-citation")
                            .px(size("space-2"))
                            .py(size("space-1"))
                            .rounded(size("radius-sm"))
                            .border_1()
                            .border_color(color("line", theme))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_matrix_citation_action(cx);
                            }))
                            .child(Self::caption("Copy citation", theme)),
                    )
                    .child(
                        div()
                            .id("matrix-drawer-open-repair")
                            .px(size("space-2"))
                            .py(size("space-1"))
                            .rounded(size("radius-sm"))
                            .border_1()
                            .border_color(color("line", theme))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.open_repair_from_matrix_drawer();
                                cx.notify();
                            }))
                            .child(Self::caption("Open in Repair", theme)),
                    )
                    .child(
                        div()
                            .id("matrix-drawer-open-trace")
                            .px(size("space-2"))
                            .py(size("space-1"))
                            .rounded(size("radius-sm"))
                            .border_1()
                            .border_color(color("line", theme))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.open_trace_from_matrix_drawer();
                                cx.notify();
                            }))
                            .child(Self::caption("Open in Trace", theme)),
                    ),
            );
            split = split.child(drawer_panel);
        }

        body = body.child(split);
        self.mode_scroll_container("release-mode-view", "Coverage matrix", None, body)
    }

    fn matrix_row_card(
        &self,
        row: &tracewerk_core::MatrixRow,
        columns: &[String],
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let id = row.id.clone();
        let mut row_div = div()
            .id(SharedString::from(format!("matrix-row-{}", row.id)))
            .flex()
            .flex_row()
            .items_center()
            .gap(size("space-2"))
            .p(size("space-2"))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.select(&id);
                cx.notify();
            }))
            .child(
                div().flex_1().min_w(size("inspector-width") * 0.6).child(
                    Self::text(TextRole::Ui, format!("{} — {}", row.id, row.title))
                        .font_weight(FontWeight::SEMIBOLD),
                ),
            );
        for col in columns {
            let state = match col.as_str() {
                "arch" => row.arch.state.as_str(),
                "impl" => row.impl_cell.state.as_str(),
                "ver_link" => row.ver_link.state.as_str(),
                "junit_run" => row.junit_run.state.as_str(),
                _ => "",
            };
            let row_id = row.id.clone();
            let col_owned = col.clone();
            let is_missing_impl = col == "impl" && state.eq_ignore_ascii_case("missing");
            row_div = row_div.child(
                div().w(size("inspector-width") * 0.3).child(
                    div()
                        .id(SharedString::from(format!("matrix-cell-{}-{col}", row.id)))
                        .px(size("space-2"))
                        .py(size("space-1"))
                        .rounded(size("radius-sm"))
                        .border_1()
                        .border_color(color("line", theme))
                        .cursor_pointer()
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
                        }))
                        .child(Self::caption(state.to_string(), theme)),
                ),
            );
        }

        row_div
            .child(
                div()
                    .w(size("inspector-width") * 0.4)
                    .child(Self::caption(row.readiness.clone(), theme)),
            )
            .child(div().w(size("inspector-width") * 0.3).child(Self::caption(
                if row.covered { "covered" } else { "uncovered" },
                theme,
            )))
    }

    pub(super) fn setup_mode_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let (manifest_path, group_count, diagnostics) = self.model.setup_summary();
        let sources = self.model.setup_sources();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(size("space-3"))
            .child(Self::section_title("SOURCE CONFIGURATION", theme))
            .child(Self::caption(
                format!(
                    "Manifest: {}",
                    manifest_path.as_deref().unwrap_or("No manifest open")
                ),
                theme,
            ))
            .child(Self::caption(
                format!("Configured category descriptions: {group_count}"),
                theme,
            ));
        if sources.is_empty() {
            body = body.child(Self::caption("No configured sources.", theme));
        } else {
            for src in sources {
                let include_text = if src.include.is_empty() {
                    "*".to_string()
                } else {
                    src.include.join(", ")
                };
                let mut detail = format!(
                    "{} ({})  root: {}  include: {}",
                    src.name, src.kind, src.root, include_text
                );
                if !src.exclude.is_empty() {
                    detail.push_str(&format!("  exclude: {}", src.exclude.join(", ")));
                }
                body = body.child(Self::text(TextRole::Path, detail).text_size(size("id")));
            }
        }
        body = body
            .child(
                div()
                    .flex()
                    .gap(size("space-2"))
                    .child(
                        Self::toolbar_button("setup-open", "Open manifest", false, true, theme)
                            .on_click(cx.listener(|this, _, _, cx| this.open_chooser(cx))),
                    )
                    .child(
                        Self::toolbar_button("setup-retry", "Retry", true, true, theme).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.start_retry(cx);
                            }),
                        ),
                    ),
            )
            .child(Self::section_title("DIAGNOSTICS", theme));
        if diagnostics.is_empty() {
            body = body.child(Self::caption("No workspace load diagnostics.", theme));
        } else {
            for diag in diagnostics {
                body = body.child(Self::text(TextRole::Path, diag).text_size(size("id")));
            }
        }
        self.mode_scroll_container(
            "setup-mode-view",
            "Source configuration and diagnostics",
            None,
            body,
        )
    }

    pub(super) fn global_jump_modal(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        if !self.model.global_jump_open() {
            return None;
        }
        let theme = self.theme;
        let query = self.model.global_jump_query().to_string();
        let empty = query.is_empty();
        let shown = if empty {
            "Jump by Tracewerk ID, OPS code, title, or category path...".to_string()
        } else {
            query
        };
        let ink = if empty { "ink-faint" } else { "ink" };
        let matches = self.model.global_jump_results();
        let first_id = matches.first().map(|m| m.id.clone());

        let input = div()
            .id("global-jump-input")
            .track_focus(&self.global_jump_focus)
            .px(size("space-3"))
            .py(size("space-2"))
            .bg(color("bg-0", theme))
            .border_1()
            .border_color(color("focus", theme))
            .rounded(size("radius-sm"))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.model.close_global_jump();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if event.keystroke.key == "enter" {
                    if let Some(id) = first_id.as_deref() {
                        this.model.activate_global_jump_match(id);
                    }
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if event.keystroke.modifiers.control
                    || event.keystroke.modifiers.alt
                    || event.keystroke.modifiers.platform
                {
                    return;
                }
                let mut text = this.model.global_jump_query().to_string();
                if event.keystroke.key == "backspace" {
                    text.pop();
                } else if let Some(input) = &event.keystroke.key_char {
                    text.push_str(input);
                } else {
                    return;
                }
                this.model.set_global_jump_query(&text);
                cx.stop_propagation();
                cx.notify();
            }))
            .child(Self::text(TextRole::Ui, shown).text_color(color(ink, theme)));

        let mut results_col = div()
            .id("global-jump-results")
            .flex()
            .flex_col()
            .gap(size("space-1"))
            .max_h(size("inspector-width"))
            .overflow_y_scroll();
        if matches.is_empty() {
            results_col = results_col.child(Self::caption("No matching requirements.", theme));
        } else {
            for m in matches {
                let id = m.id.clone();
                let ops = m
                    .ops_code
                    .as_deref()
                    .map(|c| format!("{c} • "))
                    .unwrap_or_default();
                let group = m.group.as_deref().unwrap_or("Uncategorized");
                results_col = results_col.child(
                    div()
                        .id(SharedString::from(format!("jump-match-{}", m.id)))
                        .flex()
                        .flex_col()
                        .gap(size("space-1"))
                        .px(size("space-2"))
                        .py(size("space-1"))
                        .rounded(size("radius-sm"))
                        .border_1()
                        .border_color(color("line", theme))
                        .bg(color("bg-0", theme))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.activate_global_jump_match(&id);
                            cx.notify();
                        }))
                        .child(
                            Self::text(TextRole::Ui, format!("{ops}{} — {}", m.id, m.title))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(Self::caption(
                            format!("{group} • {}", m.verification_state),
                            theme,
                        )),
                );
            }
        }

        let card = div()
            .id("global-jump-palette")
            .flex()
            .flex_col()
            .gap(size("space-2"))
            .w(size("inspector-width") * 2.0)
            .max_w_full()
            .p(size("space-3"))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line-strong", theme))
            .bg(color("bg-1", theme))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_title("GLOBAL JUMP (CTRL+K)", theme))
                    .child(
                        Self::toolbar_button("global-jump-close", "Close", false, true, theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.close_global_jump();
                                cx.notify();
                            })),
                    ),
            )
            .child(input)
            .child(results_col);

        let backdrop = gpui::Hsla {
            a: 0.65,
            ..color("bg-0", theme)
        };
        Some(
            div()
                .id("global-jump-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(size("space-4"))
                .px(size("space-4"))
                .bg(backdrop)
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.model.close_global_jump();
                        cx.notify();
                    }),
                )
                .child(card),
        )
    }
}
