//! Baseline 4 dashboard: header, health cards, coverage flow by stage, priority queue,
//! active context and work modes (baseline 4 reference 01).

use gpui::{Context, FontWeight, Hsla, SharedString, div, prelude::*, relative};
use gpui_kit::base::plot::shape::SankeyLink;
use gpui_kit::component::chart::SankeyChart;
use gpui_kit::component::chart::SankeyLabel;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{OverviewHealthCard, WorkMode};
use tracewerk_gui::tokens::{self, ArtifactKind, DisplayScale, Theme};

use super::toolbar::format_thousands;
use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

/// Display and routing attributes for a single overview health card.
struct HealthCardSpec {
    id: &'static str,
    label: &'static str,
    value: String,
    detail: String,
    link: &'static str,
    accent: &'static str,
    tag: Option<(&'static str, &'static str)>,
    progress: Option<f32>,
    card: OverviewHealthCard,
}

/// One aggregated node of the coverage flow (one stage outcome, not one requirement).
struct StageNode {
    label: String,
    kind: ArtifactKind,
    tone: Option<&'static str>,
}

fn band_count(bands: &[tracewerk_core::OverviewFlowBand], key: &str) -> usize {
    bands.iter().find(|b| b.key == key).map_or(0, |b| b.count)
}

fn state_label(state: &str) -> (&'static str, &'static str, &'static str) {
    match state {
        "failed" => ("Failed", "uncovered", "uncovered-soft"),
        "skipped" => ("Skipped", "partial", "partial-soft"),
        "verified" => ("Verified", "covered", "covered-soft"),
        "transitive" => ("Transitive", "covered", "covered-soft"),
        "waived" => ("Waived", "ink-muted", "bg-2"),
        "deprecated" => ("Deprecated", "ink-muted", "bg-2"),
        "static_only" => ("Static only", "partial", "partial-soft"),
        _ => ("Unverified", "suspect", "suspect-soft"),
    }
}

impl TracewerkWindow {
    fn soft_tag(label: impl Into<SharedString>, fg: &str, bg: &str, theme: Theme) -> Tag {
        Tag::custom(color(bg, theme), color(fg, theme), color(fg, theme))
            .rounded_full()
            .child(label.into())
    }

    fn dash_card(theme: Theme, scale: DisplayScale) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(size_for("space-3", scale))
            .p(size_for("space-4", scale))
            .rounded(size("radius-lg"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
    }

    fn dash_eyebrow(text: impl Into<SharedString>, theme: Theme, scale: DisplayScale) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .text_size(size_for("caption", scale))
            .line_height(line_height_for("caption", scale))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color("ink-muted", theme))
    }

    fn overview_health_card_button(
        &self,
        spec: HealthCardSpec,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let card = spec.card;
        let mut value_row = div()
            .flex()
            .items_center()
            .gap(size_for("space-2", scale))
            .child(
                Self::text(TextRole::Ui, spec.value)
                    .text_size(size_for("display", scale))
                    .line_height(line_height_for("display", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color("ink", theme)),
            );
        if let Some((label, tone)) = spec.tag {
            let soft = format!("{tone}-soft");
            value_row = value_row.child(Self::soft_tag(label, tone, &soft, theme));
        }
        div()
            .id(spec.id)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(size_for("space-2", scale))
            .p(size_for("space-4", scale))
            .rounded(size("radius-lg"))
            .relative()
            .overflow_hidden()
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(size_for("space-1", scale))
                    .bg(color(spec.accent, theme)),
            )
            .cursor_pointer()
            .focus(move |s| s.border_2().border_color(color("focus", theme)))
            .hover(move |s| s.bg(color("bg-2", theme)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.open_overview_health_card(card);
                cx.notify();
            }))
            .child(Self::dash_eyebrow(spec.label, theme, scale))
            .child(value_row)
            .child(Self::caption_at(spec.detail, theme, scale))
            .children(spec.progress.map(|value| {
                Progress::new(SharedString::from(format!("{}-progress", spec.id)))
                    .value(value)
                    .color(color("covered", theme))
            }))
            .child(
                Self::text(TextRole::Ui, spec.link)
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color("accent", theme)),
            )
    }

    fn coverage_flow_card(
        &self,
        ov: &tracewerk_core::OverviewResult,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let bands = &ov.flow.bands;
        let reqs = band_count(bands, "requirements").max(ov.flow.total_requirements);
        let arch = band_count(bands, "arch_impl_links").min(reqs);
        let passed = band_count(bands, "junit_passed");
        let skipped = band_count(bands, "junit_skipped");
        let failed = band_count(bands, "junit_failed");
        let ver = band_count(bands, "ver_links").min(reqs);

        let mut nodes = vec![StageNode {
            label: format!("{} requirements", format_thousands(reqs)),
            kind: ArtifactKind::Req,
            tone: None,
        }];
        let mut links = Vec::new();
        let push = |nodes: &mut Vec<StageNode>,
                    links: &mut Vec<SankeyLink>,
                    from: usize,
                    value: usize,
                    node: StageNode| {
            if value > 0 {
                nodes.push(node);
                links.push(SankeyLink::new(from, nodes.len() - 1, value as f64));
                Some(nodes.len() - 1)
            } else {
                None
            }
        };
        // Core reports stage totals independently. Route VER links through both the linked
        // and the unlinked ARCH & IMPL node so no total is lost.
        let ver_via_linked = ver.min(arch);
        let ver_via_missing = ver - ver_via_linked;
        let linked = push(
            &mut nodes,
            &mut links,
            0,
            arch,
            StageNode {
                label: format!("{} ARCH & IMPL linked", format_thousands(arch)),
                kind: ArtifactKind::Impl,
                tone: None,
            },
        );
        let missing_impl = push(
            &mut nodes,
            &mut links,
            0,
            reqs - arch,
            StageNode {
                label: format!("{} missing ARCH & IMPL", format_thousands(reqs - arch)),
                kind: ArtifactKind::Impl,
                tone: Some("uncovered"),
            },
        );
        let ver_node = nodes.len();
        if ver > 0 {
            nodes.push(StageNode {
                label: format!("{} VER linked", format_thousands(ver)),
                kind: ArtifactKind::Ver,
                tone: None,
            });
        }
        let missing_ver = nodes.len();
        if reqs > ver {
            nodes.push(StageNode {
                label: format!("{} missing VER", format_thousands(reqs - ver)),
                kind: ArtifactKind::Ver,
                tone: Some("uncovered"),
            });
        }
        for (from, to_ver, to_missing) in [
            (linked, ver_via_linked, arch - ver_via_linked),
            (
                missing_impl,
                ver_via_missing,
                (reqs - arch) - ver_via_missing,
            ),
        ] {
            let Some(from) = from else { continue };
            if to_ver > 0 {
                links.push(SankeyLink::new(from, ver_node, to_ver as f64));
            }
            if to_missing > 0 {
                links.push(SankeyLink::new(from, missing_ver, to_missing as f64));
            }
        }
        // Count each JUnit outcome by whether one of its requirements has verification evidence
        // (static VER link or linked JUnit testcase), deduplicated per testcase like core totals.
        let mut linked_by_test: std::collections::BTreeMap<(&str, &str), (&str, bool)> =
            std::collections::BTreeMap::new();
        for req in self.model.requirements() {
            let has_link = !req.ver_static_links.is_empty() || !req.ver_tests.is_empty();
            for tc in &req.ver_tests {
                let entry = linked_by_test
                    .entry((tc.classname.as_str(), tc.name.as_str()))
                    .or_insert((tc.outcome, false));
                entry.1 |= has_link;
            }
        }
        let mut split = [[0usize; 2]; 3];
        for (outcome, linked) in linked_by_test.values() {
            let slot = match *outcome {
                "passed" => 0,
                "skipped" => 1,
                _ => 2,
            };
            split[slot][usize::from(!*linked)] += 1;
        }
        let pct = if reqs == 0 {
            0.0
        } else {
            passed as f64 * 100.0 / reqs as f64
        };
        let mut ver_budget = ver;
        for ((value, label, tone), [from_ver, from_missing]) in [
            (
                passed,
                format!("{} Passed ({pct:.1}%)", format_thousands(passed)),
                "covered",
            ),
            (
                skipped,
                format!("{} Skipped", format_thousands(skipped)),
                "partial",
            ),
            (
                failed,
                format!("{} Failed", format_thousands(failed)),
                "uncovered",
            ),
        ]
        .into_iter()
        .zip(split)
        {
            if value == 0 || from_ver + from_missing == 0 {
                continue;
            }
            ver_budget = ver_budget.saturating_sub(from_ver);
            nodes.push(StageNode {
                label,
                kind: ArtifactKind::Testcase,
                tone: Some(tone),
            });
            let target = nodes.len() - 1;
            if from_ver > 0 && ver > 0 {
                links.push(SankeyLink::new(ver_node, target, from_ver as f64));
            }
            if from_missing > 0 && reqs > ver {
                links.push(SankeyLink::new(missing_ver, target, from_missing as f64));
            }
        }
        push(
            &mut nodes,
            &mut links,
            ver_node,
            ver_budget,
            StageNode {
                label: format!("{} No JUnit result", format_thousands(ver_budget)),
                kind: ArtifactKind::Testcase,
                tone: Some("ink-muted"),
            },
        );

        let node_color = move |n: &StageNode| -> Hsla {
            n.tone
                .map_or_else(|| kind_color(n.kind, theme), |t| color(t, theme))
        };
        let chart = SankeyChart::new(nodes, links)
            .id("dashboard-stage-flow")
            .accessibility_label("Workspace coverage flow by stage")
            .appear(!self.model.effective_reduced_motion())
            .interactive(tokens::SANKEY_CHART_INTERACTIVE)
            .link_opacity(tokens::SANKEY_RIBBON_OPACITY)
            .min_link_width(3.0)
            .labels(move |n: &StageNode, _| {
                vec![
                    SankeyLabel::new(n.label.clone())
                        .color(color("ink", theme))
                        .font_size(15.0),
                ]
            })
            .node_color(node_color);

        let mut stages = div().flex().flex_wrap().gap(size_for("space-2", scale));
        for band in bands {
            let key = band.key.clone();
            stages = stages.child(
                div()
                    .id(SharedString::from(format!("ov-band-{}", band.key)))
                    .flex()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .px(size_for("space-2", scale))
                    .py(size_for("space-1", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-0", theme))
                    .cursor_pointer()
                    .hover(move |s| s.border_color(color("accent", theme)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_overview_flow_band(&key);
                        cx.notify();
                    }))
                    .child(Self::caption_at(band.label.to_uppercase(), theme, scale))
                    .child(
                        Self::text(TextRole::Ui, format_thousands(band.count))
                            .text_size(size_for("caption", scale))
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            );
        }
        Self::dash_card(theme, scale)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_title_at(
                        "WORKSPACE COVERAGE FLOW",
                        theme,
                        scale,
                    ))
                    .child(Self::kind_legend_at(
                        &[ArtifactKind::Req, ArtifactKind::Impl, ArtifactKind::Ver],
                        theme,
                        scale,
                    )),
            )
            .child(div().h(size("inspector-width")).w_full().child(chart))
            .child(stages)
    }

    fn priority_queue_card(
        &self,
        ov: &tracewerk_core::OverviewResult,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let head = |text: &'static str, w: f32| {
            div()
                .w(relative(w))
                .min_w_0()
                .child(Self::dash_eyebrow(text, theme, scale))
        };
        let mut table = div()
            .flex()
            .flex_col()
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .child(
                div()
                    .flex()
                    .gap(size_for("space-3", scale))
                    .px(size_for("space-3", scale))
                    .py(size_for("space-2", scale))
                    .bg(color("bg-2", theme))
                    .child(head("ISSUE & AFFECTED REQUIREMENT", 0.38))
                    .child(head("CATEGORY", 0.17))
                    .child(head("EVIDENCE LOCATION", 0.2))
                    .child(head("OUTCOME", 0.1))
                    .child(head("NEXT STEP", 0.15)),
            );
        for (ix, item) in ov.priority_queue.iter().take(5).enumerate() {
            let id = item.id.clone();
            let (state, fg, bg) = state_label(item.verification_state.label());
            let kind = if matches!(item.verification_state.label(), "failed" | "skipped") {
                ArtifactKind::Ver
            } else {
                ArtifactKind::Req
            };
            let ops = item.ops_code.clone().unwrap_or_default();
            let category = item.group.clone();
            let row = div()
                .id(SharedString::from(format!("ov-queue-{}", item.id)))
                .flex()
                .items_center()
                .gap(size_for("space-3", scale))
                .px(size_for("space-3", scale))
                .py(size_for("space-2", scale))
                .border_t_1()
                .border_color(color("line", theme))
                .when(ix == 0, |r| {
                    r.relative().bg(color("accent-soft", theme)).child(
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
                    this.model.open_overview_priority_item(&id);
                    cx.notify();
                }))
                .child(
                    div()
                        .w(relative(0.38))
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(size_for("space-2", scale))
                                .child(Self::kind_chip_at(kind, "bg-1", theme, scale))
                                .child(
                                    Self::text(TextRole::Ui, item.title.clone())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate(),
                                ),
                        )
                        .child(Self::caption_at(
                            format!("{} · {} · {}", item.id, ops, item.reason),
                            theme,
                            scale,
                        )),
                )
                .child(
                    div().w(relative(0.17)).min_w_0().child(match category {
                        Some(group) => Self::text(TextRole::Id, group)
                            .text_size(size_for("caption", scale))
                            .truncate(),
                        None => Self::text(TextRole::Ui, "Uncategorized")
                            .text_size(size_for("caption", scale))
                            .text_color(color("partial", theme)),
                    }),
                )
                .child(
                    div().w(relative(0.2)).min_w_0().child(
                        Self::text(TextRole::Path, format!("{}:{}", item.file, item.line))
                            .text_size(size_for("caption", scale))
                            .text_color(color("accent", theme))
                            .truncate(),
                    ),
                )
                .child(
                    div()
                        .w(relative(0.1))
                        .child(Self::soft_tag(state, fg, bg, theme)),
                )
                .child(div().w(relative(0.15)).child(Self::toolbar_button_at(
                    SharedString::from(format!("ov-queue-fix-{}", item.id)),
                    None,
                    if ix == 0 { "Fix Guide →" } else { "Inspect" },
                    ix == 0,
                    true,
                    theme,
                    scale,
                )));
            table = table.child(row);
        }
        let total = self.model.repair_queue_view().map_or(0, |v| v.total_items);
        Self::dash_card(theme, scale)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(Self::section_title_at(
                                "PRIORITY REPAIR QUEUE",
                                theme,
                                scale,
                            ))
                            .child(Self::caption_at(
                                "Failed tests first, then skipped tests and structural findings",
                                theme,
                                scale,
                            )),
                    )
                    .child(
                        div()
                            .id("ov-queue-all")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.open_work_mode(WorkMode::Repair);
                                cx.notify();
                            }))
                            .child(
                                Self::text(TextRole::Ui, format!("View all {total} items →"))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color("accent", theme)),
                            ),
                    ),
            )
            .child(table)
    }

    fn active_context_card(
        &self,
        ov: &tracewerk_core::OverviewResult,
        extras: Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let mut card = Self::dash_card(theme, scale).child(Self::dash_eyebrow(
            "ACTIVE SESSION CONTEXT · RESUME WHERE YOU LEFT OFF",
            theme,
            scale,
        ));
        if let Some(ctx) = &ov.active_context {
            let (state, fg, bg) = state_label(ctx.verification_state.label());
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(size_for("space-2", scale))
                        .child(Self::kind_chip_at(ArtifactKind::Req, "bg-1", theme, scale))
                        .child(
                            Self::text(TextRole::Ui, ctx.title.clone())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(size_for("title", scale)),
                        ),
                )
                .child(
                    Self::text(
                        TextRole::Id,
                        format!(
                            "{} · {} · {}:{}",
                            ctx.id,
                            ctx.ops_code.clone().unwrap_or_default(),
                            ctx.file,
                            ctx.line
                        ),
                    )
                    .text_size(size_for("caption", scale))
                    .text_color(color("ink-muted", theme)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-1", scale))
                        .child(Self::soft_tag(state, fg, bg, theme))
                        .child(Self::soft_tag(
                            if ctx.covered { "Covered" } else { "Uncovered" },
                            if ctx.covered { "covered" } else { "uncovered" },
                            if ctx.covered {
                                "covered-soft"
                            } else {
                                "uncovered-soft"
                            },
                            theme,
                        ))
                        .children(
                            ctx.group
                                .clone()
                                .map(|g| Self::soft_tag(g, "ink-muted", "bg-2", theme)),
                        ),
                )
                .child({
                    let copy_id = ctx.id.clone();
                    let loc = tracewerk_core::RepairLocation {
                        file: ctx.file.clone(),
                        line: ctx.line,
                        role: "req".into(),
                        editability: "editable".into(),
                        owner: None,
                        last_change: None,
                    };
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-2", scale))
                        .child(
                            Self::toolbar_button_at(
                                "ov-active-context",
                                None,
                                "Open Layered Trace",
                                true,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.open_overview_active_context();
                                cx.notify();
                            })),
                        )
                        .child(
                            Self::toolbar_button_at(
                                "ov-copy-link",
                                None,
                                "Copy Typed Link",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.model.select(&copy_id);
                                    this.copy_link(tracewerk_core::LinkRole::Ref, cx);
                                },
                            )),
                        )
                        .child(
                            Self::toolbar_button_at(
                                "ov-open-editor",
                                None,
                                "Open in Editor",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.open_repair_location_action(&loc, cx);
                                },
                            )),
                        )
                });
        } else {
            card = card.child(Self::caption_at(
                "No active requirement yet. Select one in Specify or Trace.",
                theme,
                scale,
            ));
        }
        card.children(extras)
    }

    fn work_modes_card(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let active = self.model.active_work_mode();
        let mut card = Self::dash_card(theme, scale)
            .child(Self::section_title_at(
                "SIX WORK MODES IN THE LEFT RAIL",
                theme,
                scale,
            ))
            .child(Self::caption_at(
                "Each mode opens its own main view; selection and filters are kept.",
                theme,
                scale,
            ));
        for (ix, mode) in WorkMode::ALL.into_iter().enumerate() {
            let is_active = active == Some(mode);
            card = card.child(
                div()
                    .id(SharedString::from(format!("ov-mode-{}", mode.key())))
                    .flex()
                    .items_center()
                    .gap(size_for("space-3", scale))
                    .px(size_for("space-3", scale))
                    .py(size_for("space-2", scale))
                    .rounded(size("radius-md"))
                    .border_1()
                    .border_color(if is_active {
                        color("accent", theme)
                    } else {
                        color("line", theme)
                    })
                    .bg(if is_active {
                        color("accent-soft", theme)
                    } else {
                        color("bg-0", theme)
                    })
                    .cursor_pointer()
                    .hover(move |s| s.border_color(color("accent", theme)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_work_mode(mode);
                        cx.notify();
                    }))
                    .child(
                        Self::text(TextRole::Ui, format!("{}", ix + 1))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color("accent", theme)),
                    )
                    .child(div().flex_1().child(
                        Self::text(TextRole::Ui, mode.label()).font_weight(FontWeight::SEMIBOLD),
                    ))
                    .child(Kbd::label(mode.shortcut_label())),
            );
        }
        card
    }

    /// Builds the Baseline 4 dashboard body. `side_extras` (health categories, tasks) keep
    /// their existing actions and go into the right column.
    pub(super) fn append_baseline4_overview(
        &self,
        body: gpui::Div,
        side_extras: Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(ov) = self.model.workspace_overview() else {
            return body.children(side_extras);
        };
        let theme = self.theme;
        let scale = self.display_scale;
        let workspace = self
            .model
            .manifest_path()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent().filter(|_| p.ends_with("workspace")).or(Some(p)))
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_uppercase())
            .unwrap_or_default();
        let repair_total = self.model.repair_queue_view().map_or(0, |v| v.total_items);
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(size_for("space-4", scale))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(size_for("space-1", scale))
                    .child(Self::dash_eyebrow(
                        format!("WORKSPACE DASHBOARD · {workspace} · TAILORED TO ACTIVE MODE"),
                        theme,
                        scale,
                    ))
                    .child(
                        Self::text(TextRole::Ui, "Workspace Overview")
                            .text_size(size_for("display", scale))
                            .line_height(line_height_for("display", scale))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(Self::caption_at(
                        "Coverage, failing evidence and structural findings at a glance.",
                        theme,
                        scale,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(size_for("space-2", scale))
                    .child(
                        Self::toolbar_button_at(
                            "ov-open-matrix",
                            None,
                            "Open Coverage Matrix",
                            false,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.open_work_mode(WorkMode::Release);
                            cx.notify();
                        })),
                    )
                    .child(
                        Self::toolbar_button_at(
                            "ov-start-repair",
                            None,
                            format!("Start Repair Queue ({repair_total}) →"),
                            true,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.open_work_mode(WorkMode::Repair);
                            cx.notify();
                        })),
                    ),
            );

        let pct = ov.coverage.coverage_percent as f32;
        let tc_total = format_thousands(ov.testcases.total);
        let cards = div()
            .flex()
            .gap(size_for("space-3", scale))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-coverage",
                    label: "REQUIREMENT COVERAGE (STATE)",
                    value: format!("{pct:.1}%"),
                    detail: format!(
                        "{} / {} requirements covered",
                        format_thousands(ov.coverage.covered),
                        format_thousands(ov.coverage.total)
                    ),
                    link: "Open coverage →",
                    accent: "covered",
                    tag: None,
                    progress: Some(pct),
                    card: OverviewHealthCard::Coverage,
                },
                cx,
            ))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-failed",
                    label: "FAILED TESTS (JUNIT OUTCOMES)",
                    value: format_thousands(ov.testcases.failed),
                    detail: format!("of {tc_total} testcases"),
                    link: "Open failed queue →",
                    accent: "uncovered",
                    tag: Some(("Priority", "uncovered")),
                    progress: None,
                    card: OverviewHealthCard::FailedTests,
                },
                cx,
            ))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-skipped",
                    label: "SKIPPED TESTS",
                    value: format_thousands(ov.testcases.skipped),
                    detail: format!("of {tc_total} testcases"),
                    link: "Open skipped tests →",
                    accent: "partial",
                    tag: Some(("Deferred", "partial")),
                    progress: None,
                    card: OverviewHealthCard::SkippedTests,
                },
                cx,
            ))
            .child(self.overview_health_card_button(
                HealthCardSpec {
                    id: "ov-card-findings",
                    label: "LINK & SOURCE VIOLATIONS",
                    value: format_thousands(ov.findings.total),
                    detail: format!(
                        "structural findings · {} violations · {} warnings",
                        ov.findings.violations, ov.findings.warnings
                    ),
                    link: "Review diagnostics →",
                    accent: "suspect",
                    tag: None,
                    progress: None,
                    card: OverviewHealthCard::StructuralFindings,
                },
                cx,
            ));

        let left = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(size_for("space-4", scale))
            .child(self.coverage_flow_card(&ov, cx))
            .child(self.priority_queue_card(&ov, cx));
        let right = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(relative(0.3))
            .min_w(size("inspector-width"))
            .gap(size_for("space-4", scale))
            .child(self.active_context_card(&ov, side_extras, cx))
            .child(self.work_modes_card(cx));

        body.child(header).child(cards).child(
            div()
                .flex()
                .items_start()
                .gap(size_for("space-4", scale))
                .child(left)
                .child(right),
        )
    }
}
