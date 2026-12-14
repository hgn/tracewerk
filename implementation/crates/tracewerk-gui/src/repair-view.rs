//! Repair mode main view: grouped queue on the left, actionable detail on the right
//! (baseline 4 reference 03).

use gpui::{Context, FontWeight, SharedString, div, prelude::*, relative};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;

use tracewerk_core::RepairGroupBy;
use tracewerk_core::RepairItem;
use tracewerk_core::RepairLocation;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::RepairLocationAction;
use tracewerk_gui::tokens::{ArtifactKind, Theme};

use super::{TracewerkWindow, color, line_height_for, size, size_for};

/// Rows shown per group before the list asks the user to narrow the scope.
const ROWS_PER_GROUP: usize = 12;

/// Tone token and label for a repair category key.
fn category_tone(category: &str) -> (&'static str, &'static str) {
    match category {
        "failed" => ("uncovered", "Failed"),
        "skipped" => ("partial", "Skipped"),
        "missing_evidence" => ("suspect", "Missing evidence"),
        "structural_finding" => ("suspect", "Finding"),
        _ => ("ink-muted", "Open"),
    }
}

fn item_kind(item: &RepairItem) -> ArtifactKind {
    match item.category.as_str() {
        "failed" | "skipped" => ArtifactKind::Ver,
        "missing_evidence" => match item.missing_role.as_deref() {
            Some("ver") | Some("VER") => ArtifactKind::Ver,
            _ => ArtifactKind::Impl,
        },
        _ => ArtifactKind::Req,
    }
}

fn location_kind(loc: &RepairLocation) -> ArtifactKind {
    match loc.role.as_str() {
        "junit" | "junit-report" | "report" => ArtifactKind::JunitReport,
        "testcase" | "test" | "ver" => ArtifactKind::Ver,
        "impl" | "code" => ArtifactKind::Impl,
        "arch" => ArtifactKind::Arch,
        _ => ArtifactKind::Req,
    }
}

impl TracewerkWindow {
    fn repair_tag(label: impl Into<SharedString>, tone: &str, theme: Theme) -> Tag {
        let soft = match tone {
            "uncovered" => "uncovered-soft",
            "partial" => "partial-soft",
            "covered" => "covered-soft",
            "suspect" => "suspect-soft",
            "accent" => "accent-soft",
            _ => "bg-2",
        };
        Tag::custom(color(soft, theme), color(tone, theme), color(tone, theme))
            .rounded_full()
            .child(label.into())
    }

    fn repair_header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let Some(view) = self.model.repair_queue_view() else {
            return div();
        };
        let active_group_by = self.model.repair_group_by();
        let active_filter = self.model.repair_category_filter().map(str::to_string);
        let count = |key: &str| view.items.iter().filter(|i| i.category == key).count();

        let mut segmented = div()
            .flex()
            .p(size_for("space-1", scale))
            .gap(size_for("space-1", scale))
            .rounded(size("radius-md"))
            .bg(color("bg-2", theme));
        for (id, label, group_by) in [
            (
                "repair-group-cause",
                "Cause + Cat.",
                RepairGroupBy::CauseCategory,
            ),
            ("repair-group-source", "Source", RepairGroupBy::Source),
        ] {
            let active = active_group_by == group_by;
            segmented = segmented.child(
                div()
                    .id(id)
                    .px(size_for("space-3", scale))
                    .py(size_for("space-1", scale))
                    .rounded(size("radius-sm"))
                    .when(active, |d| d.bg(color("bg-0", theme)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_repair_group_by(group_by);
                        cx.notify();
                    }))
                    .child(
                        Self::text(TextRole::Ui, label)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(if active { "ink" } else { "ink-muted" }, theme)),
                    ),
            );
        }

        let mut filters = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-2", scale));
        for (id, label, filter) in [
            ("repair-filter-all", "All", None),
            ("repair-filter-failed", "Failed tests", Some("failed")),
            ("repair-filter-skipped", "Skipped", Some("skipped")),
            (
                "repair-filter-missing",
                "Missing evidence",
                Some("missing_evidence"),
            ),
            (
                "repair-filter-findings",
                "Findings",
                Some("structural_finding"),
            ),
        ] {
            let is_active = active_filter.as_deref() == filter;
            let (tone, _) = filter.map_or(("accent", ""), category_tone);
            let text = match filter {
                Some(key) => format!("{label} · {}", count(key)),
                None => format!("{label} · {}", view.items.len()),
            };
            let next = filter.map(str::to_string);
            filters = filters.child(
                div()
                    .id(id)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_repair_category_filter(next.as_deref());
                        cx.notify();
                    }))
                    .child(if is_active {
                        Self::repair_tag(text, tone, theme)
                    } else {
                        Self::repair_tag(text, "ink-muted", theme)
                    }),
            );
        }

        let pos = view.position.unwrap_or(0);
        let total = view.total_items.max(1);
        let progress = div()
            .flex()
            .flex_col()
            .gap(size_for("space-1", scale))
            .w(size("inspector-width"))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(Self::caption_at(
                        format!("Repair progress: {pos} of {}", view.total_items),
                        theme,
                        scale,
                    ))
                    .child(
                        Self::text(TextRole::Ui, format!("{} cleared", view.cleared_count))
                            .text_size(size_for("caption", scale))
                            .text_color(color("covered", theme)),
                    ),
            )
            .child(
                Progress::new("repair-progress")
                    .value(pos as f32 * 100.0 / total as f32)
                    .color(color("covered", theme)),
            );

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-4", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-3", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .child(
                Self::text(TextRole::Ui, "Actionable Violations & Test Failures")
                    .text_size(size_for("title", scale))
                    .line_height(line_height_for("title", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(segmented)
            .child(filters)
            .child(div().flex_1())
            .child(progress)
            .child(
                Self::toolbar_button_at(
                    "repair-prev",
                    None,
                    "←",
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
                    format!(
                        "Next item to fix ({} of {}) →",
                        (pos + 1).min(view.total_items),
                        view.total_items
                    ),
                    true,
                    view.position.is_some_and(|p| p < view.total_items),
                    theme,
                    scale,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.repair_next();
                    cx.notify();
                })),
            )
    }

    fn repair_row(
        &self,
        item_ix: usize,
        item: &RepairItem,
        is_selected: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let (tone, state) = category_tone(&item.category);
        let location = item
            .locations
            .first()
            .map(|l| format!("{}:{}", l.file, l.line))
            .unwrap_or_default();
        let item_clone = item.clone();
        div()
            .id(SharedString::from(format!("repair-item-{item_ix}")))
            .relative()
            .flex()
            .flex_col()
            .gap(size_for("space-1", scale))
            .px(size_for("space-3", scale))
            .py(size_for("space-2", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color(
                if is_selected { "accent-soft" } else { "bg-0" },
                theme,
            ))
            .when(is_selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(size_for("space-1", scale))
                        .bg(color("accent", theme)),
                )
            })
            .cursor_pointer()
            .hover(move |s| s.bg(color("bg-2", theme)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.select_repair_item(&item_clone);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(Self::kind_chip_at(item_kind(item), "bg-0", theme, scale))
                    .child(
                        Self::text(
                            TextRole::Id,
                            item.target_id.clone().unwrap_or_else(|| "workspace".into()),
                        )
                        .text_size(size_for("caption", scale))
                        .text_color(color("ink-muted", theme)),
                    )
                    .child(div().flex_1())
                    .child(Self::repair_tag(state, tone, theme)),
            )
            .child(
                Self::text(
                    TextRole::Ui,
                    item.title.clone().unwrap_or_else(|| item.code.clone()),
                )
                .font_weight(FontWeight::SEMIBOLD)
                .truncate(),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Self::caption_at(item.cause.clone(), theme, scale).truncate()),
                    )
                    .child(
                        Self::text(TextRole::Path, location)
                            .text_size(size_for("caption", scale))
                            .text_color(color("accent", theme)),
                    ),
            )
    }

    fn repair_location_row(
        &self,
        loc_ix: usize,
        loc: &RepairLocation,
        first_editable: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let generated = loc.editability == "generated";
        let mut row = div()
            .flex()
            .items_center()
            .gap(size_for("space-3", scale))
            .px(size_for("space-3", scale))
            .py(size_for("space-2", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color(
                if generated { "partial-soft" } else { "bg-0" },
                theme,
            ))
            .child(Self::kind_chip_at(location_kind(loc), "bg-0", theme, scale))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Self::text(TextRole::Path, format!("{}:{}", loc.file, loc.line))
                            .text_color(color("accent", theme))
                            .truncate(),
                    )
                    .child(Self::caption_at(
                        format!(
                            "{}{}",
                            loc.role,
                            loc.owner
                                .as_ref()
                                .map(|o| format!(" · owner {o}"))
                                .unwrap_or_default()
                        ),
                        theme,
                        scale,
                    )),
            )
            .child(if generated {
                Self::repair_tag("Generated CI report, do not edit", "partial", theme)
            } else {
                Self::repair_tag("Editable source", "covered", theme)
            });
        for action in RepairLocationAction::for_location(loc) {
            let loc_clone = loc.clone();
            row = row.child(match action {
                RepairLocationAction::OpenInEditor => Self::toolbar_button_at(
                    SharedString::from(format!("repair-selected-open-0-{loc_ix}")),
                    None,
                    "Open in editor",
                    first_editable,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_repair_location_action(&loc_clone, cx);
                })),
                RepairLocationAction::InspectReport => Self::toolbar_button_at(
                    SharedString::from(format!("repair-selected-inspect-0-{loc_ix}")),
                    None,
                    "Open CI report",
                    false,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.model.inspect_repair_report(&loc_clone);
                    cx.notify();
                })),
                RepairLocationAction::CopyPath => Self::toolbar_button_at(
                    SharedString::from(format!("repair-selected-copy-0-{loc_ix}")),
                    None,
                    "Copy path",
                    false,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_repair_location_action(&loc_clone, cx);
                })),
            });
        }
        row
    }

    fn repair_detail(&self, item: &RepairItem, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let (tone, state) = category_tone(&item.category);
        let section = |text: &'static str| {
            Self::text(TextRole::Ui, text)
                .text_size(size_for("caption", scale))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color("ink-muted", theme))
        };
        let subject = item
            .testcase
            .clone()
            .or_else(|| item.target_id.clone())
            .unwrap_or_else(|| "workspace".into());
        let headline = div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap(size_for("space-2", scale))
            .child(
                Self::text(TextRole::Ui, item.cause.clone())
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        let meta = item
            .report_reason
            .clone()
            .unwrap_or_else(|| item.raw_message.clone());

        let mut steps = div().flex().flex_col().gap(size_for("space-2", scale));
        for (ix, step) in item.steps.iter().enumerate() {
            steps = steps.child(
                div()
                    .flex()
                    .items_start()
                    .gap(size_for("space-3", scale))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(size_for("row-height", scale))
                            .rounded_full()
                            .bg(color("accent-soft", theme))
                            .child(
                                Self::text(TextRole::Ui, format!("{}", ix + 1))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color("accent", theme)),
                            ),
                    )
                    .child(div().flex_1().child(Self::text(TextRole::Ui, step.clone()))),
            );
        }

        let mut locations = div().flex().flex_col().gap(size_for("space-2", scale));
        let first_editable = item
            .locations
            .iter()
            .position(|l| l.editability != "generated");
        for (ix, loc) in item.locations.iter().enumerate() {
            locations =
                locations.child(self.repair_location_row(ix, loc, first_editable == Some(ix), cx));
        }

        div()
            .flex()
            .flex_col()
            .gap(size_for("space-4", scale))
            .p(size_for("space-6", scale))
            .rounded(size("radius-lg"))
            .border_1()
            .border_t_4()
            .border_color(color(tone, theme))
            .bg(color("bg-1", theme))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(Self::repair_tag(state, tone, theme))
                    .children(
                        item.locations
                            .iter()
                            .find(|l| l.editability == "generated")
                            .map(|l| Self::repair_tag(l.role.clone(), "partial", theme)),
                    )
                    .children(
                        item.group
                            .clone()
                            .map(|g| Self::repair_tag(g, "ink-muted", theme)),
                    )
                    .child(div().flex_1())
                    .child(Self::caption_at(
                        format!("Code: {}", item.code),
                        theme,
                        scale,
                    )),
            )
            .child(headline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(
                        Self::text(TextRole::Id, subject)
                            .text_color(color("uncovered", theme))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(Self::caption_at(meta, theme, scale)),
            )
            .child(section("WHAT THIS MEANS FOR THE REQUIREMENT"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(size_for("space-2", scale))
                    .p(size_for("space-4", scale))
                    .rounded(size("radius-md"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-0", theme))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(size_for("space-2", scale))
                            .child(Self::kind_chip_at(ArtifactKind::Req, "bg-0", theme, scale))
                            .child(
                                Self::text(
                                    TextRole::Ui,
                                    item.title.clone().unwrap_or_else(|| item.code.clone()),
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .children(item.target_id.clone().map(|id| {
                                Self::text(TextRole::Id, id)
                                    .text_size(size_for("caption", scale))
                                    .text_color(color("ink-muted", theme))
                            })),
                    )
                    .child(Self::text(TextRole::Ui, item.impact.clone()))
                    .child(
                        div()
                            .px(size_for("space-3", scale))
                            .py(size_for("space-2", scale))
                            .rounded(size("radius-sm"))
                            .bg(color("uncovered-soft", theme))
                            .child(
                                Self::text(TextRole::Path, item.raw_message.clone())
                                    .text_size(size_for("caption", scale))
                                    .text_color(color("uncovered", theme)),
                            ),
                    ),
            )
            .child(section("STEP-BY-STEP FIX HINT"))
            .child(steps)
            .child(section(
                "WHERE TO FIX · CLICKABLE LOCATIONS (EDITABLE SOURCE VS GENERATED EVIDENCE)",
            ))
            .child(locations)
            .child(section("RAW DIAGNOSTIC DETAILS"))
            .child(
                Self::text(
                    TextRole::Path,
                    format!(
                        "code={} category={} target={} testcase={} owner={} last_change={}",
                        item.code,
                        item.category,
                        item.target_id.as_deref().unwrap_or("-"),
                        item.testcase.as_deref().unwrap_or("-"),
                        item.owner.as_deref().unwrap_or("-"),
                        item.last_change.as_deref().unwrap_or("-"),
                    ),
                )
                .text_size(size_for("caption", scale))
                .text_color(color("ink-muted", theme)),
            )
    }

    fn repair_report_preview(
        &self,
        loc_label: &str,
        preview: &Result<String, String>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let mut preview_box = div()
            .id("repair-report-preview")
            .flex()
            .flex_col()
            .gap(size_for("space-1", scale))
            .p(size_for("space-3", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("partial", theme))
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
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.clear_repair_report_preview();
                            cx.notify();
                        })),
                    ),
            );
        match preview {
            Ok(snippet) => {
                for line in snippet.lines() {
                    preview_box = preview_box.child(Self::text(TextRole::Path, line.to_string()));
                }
            }
            Err(err) => {
                preview_box = preview_box.child(Self::caption_at(err.clone(), theme, scale))
            }
        }
        preview_box
    }

    pub(super) fn repair_mode_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let mut list = div()
            .id("repair-queue-left")
            .flex()
            .flex_col()
            .flex_none()
            .w(relative(0.38))
            .min_h_0()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .child(
                div()
                    .p(size_for("space-3", scale))
                    .border_b_1()
                    .border_color(color("line", theme))
                    .child(self.repair_search_box(cx)),
            );
        let mut detail = div()
            .id("repair-details-right")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .gap(size_for("space-4", scale))
            .p(size_for("space-6", scale))
            .bg(color("bg-0", theme));

        if let Some(view) = self.model.repair_queue_view() {
            let selected_item = view.selected_item();
            let mut item_ix = 0usize;
            for group in &view.groups {
                let tone = group
                    .items
                    .first()
                    .map_or("ink-muted", |i| category_tone(&i.category).0);
                let cause = group
                    .items
                    .first()
                    .map(|i| i.cause.clone())
                    .unwrap_or_default();
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(size_for("space-2", scale))
                        .px(size_for("space-3", scale))
                        .py(size_for("space-2", scale))
                        .border_b_1()
                        .border_color(color("line", theme))
                        .bg(color("bg-2", theme))
                        .child(
                            Self::text(
                                TextRole::Ui,
                                format!("{} ({})", group.label, group.items.len()),
                            )
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(tone, theme)),
                        )
                        .child(Self::caption_at(cause, theme, scale).truncate()),
                );
                let selected_pos = group.items.iter().position(|i| selected_item == Some(i));
                for (pos, item) in group.items.iter().enumerate() {
                    let visible = pos < ROWS_PER_GROUP || selected_pos == Some(pos);
                    if visible {
                        let is_selected = selected_item == Some(item);
                        list = list.child(self.repair_row(item_ix, item, is_selected, cx));
                    }
                    item_ix += 1;
                }
                if group.items.len() > ROWS_PER_GROUP {
                    list = list.child(
                        div()
                            .px(size_for("space-3", scale))
                            .py(size_for("space-2", scale))
                            .border_b_1()
                            .border_color(color("line", theme))
                            .child(Self::caption_at(
                                format!(
                                    "{} more in this group: use Next, a filter or search",
                                    group.items.len() - ROWS_PER_GROUP
                                ),
                                theme,
                                scale,
                            )),
                    );
                }
            }
            for cleared in &view.cleared_items {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(size_for("space-2", scale))
                        .px(size_for("space-3", scale))
                        .py(size_for("space-2", scale))
                        .border_b_1()
                        .border_color(color("line", theme))
                        .bg(color("covered-soft", theme))
                        .child(Self::repair_tag("Cleared", "covered", theme))
                        .child(Self::caption_at(
                            format!(
                                "[{}] {}",
                                cleared.code,
                                cleared.target_id.as_deref().unwrap_or("workspace")
                            ),
                            theme,
                            scale,
                        )),
                );
            }
            if view.items.is_empty() {
                list = list.child(div().p(size_for("space-3", scale)).child(Self::caption_at(
                    "No repair items match the current scope.",
                    theme,
                    scale,
                )));
            }
            list = list.child(div().p(size_for("space-3", scale)).child(Self::caption_at(
                "Queue filters and scroll stay pinned across editor handoff and Reload.",
                theme,
                scale,
            )));
            if let Some((loc_label, preview)) = &view.report_preview {
                detail = detail.child(self.repair_report_preview(loc_label, preview, cx));
            }
            match view.selected_item() {
                Some(item) => detail = detail.child(self.repair_detail(item, cx)),
                None => {
                    detail = detail.child(Self::caption_at(
                        "Select an item in the queue to see what it means and how to fix it.",
                        theme,
                        scale,
                    ))
                }
            }
        } else {
            list = list.child(Self::caption_at("No workspace loaded.", theme, scale));
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .child(self.repair_header(cx))
            .child(
                div()
                    .id("repair-split")
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(detail),
            )
    }
}
