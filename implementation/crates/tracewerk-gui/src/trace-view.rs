//! Layered trace view after reference 02: trace path, five lanes and evidence cards.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{Context, FontWeight, Hsla, SharedString, div, prelude::*};
use gpui_kit::component::tag::Tag;

use tracewerk_core::TraceDepth;
use tracewerk_core::TraceDirection;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{LayeredTraceView, TraceCardView, TraceLane, WorkMode};
use tracewerk_gui::tokens::{ArtifactKind, DisplayScale, Theme};

use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

fn lane_header(lane: TraceLane, count: usize) -> (ArtifactKind, &'static str, String) {
    match lane {
        TraceLane::HlrOrParent => (
            ArtifactKind::Hlr,
            "Upstream / Parent",
            format!("{count} shown"),
        ),
        TraceLane::Req => (
            ArtifactKind::Req,
            "Requirements (Focus)",
            format!("{count} shown"),
        ),
        TraceLane::Arch => (
            ArtifactKind::Arch,
            "Architecture & ADR",
            format!("{count} linked"),
        ),
        TraceLane::Impl => (
            ArtifactKind::Impl,
            "Implementation",
            format!("{count} linked"),
        ),
        TraceLane::Ver => (
            ArtifactKind::Ver,
            "Verification & JUnit",
            format!("{count} runs"),
        ),
    }
}

fn card_kind(card: &TraceCardView) -> ArtifactKind {
    match card.kind.to_ascii_lowercase().as_str() {
        "hlr" => ArtifactKind::Hlr,
        "arch" => ArtifactKind::Arch,
        "adr" => ArtifactKind::Adr,
        "impl" => ArtifactKind::Impl,
        "ver" => ArtifactKind::Ver,
        "junit" | "testcase" => ArtifactKind::Testcase,
        _ => match card.lane {
            TraceLane::HlrOrParent | TraceLane::Req => ArtifactKind::Req,
            TraceLane::Arch => ArtifactKind::Arch,
            TraceLane::Impl => ArtifactKind::Impl,
            TraceLane::Ver => ArtifactKind::Ver,
        },
    }
}

/// Status label and tone token for a trace card.
fn card_status(card: &TraceCardView) -> (&'static str, &'static str) {
    match card.verification_state {
        Some("verified") => ("Verified", "covered"),
        Some("failed") => ("Failed", "uncovered"),
        Some("skipped") => ("Skipped", "partial"),
        Some("transitive") => ("Transitive", "accent"),
        Some("unverified") => ("Unverified", "partial"),
        Some("static_only") => ("Static only", "partial"),
        Some("waived") => ("Waived", "ink-muted"),
        Some("deprecated") => ("Deprecated", "ink-muted"),
        _ => match card.covered {
            Some(true) => ("Covered", "covered"),
            Some(false) => ("Uncovered", "uncovered"),
            None => ("Linked", "covered"),
        },
    }
}

impl TracewerkWindow {
    fn trace_tag(label: impl Into<SharedString>, tone: &str, theme: Theme) -> Tag {
        let clear = gpui::transparent_black();
        Tag::custom(clear, color(tone, theme), clear)
            .rounded_full()
            .child(label.into())
    }

    fn trace_segment(
        id: SharedString,
        label: &'static str,
        active: bool,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .px(size_for("space-3", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .cursor_pointer()
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .when(active, |d| {
                d.bg(color("bg-0", theme))
                    .text_color(color("ink", theme))
                    .font_weight(FontWeight::SEMIBOLD)
                    .border_1()
                    .border_color(color("line", theme))
            })
            .when(!active, |d| d.text_color(color("ink-muted", theme)))
            .child(label)
    }

    fn trace_segment_group(scale: DisplayScale, theme: Theme) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-1", scale))
            .p(size_for("space-1", scale))
            .rounded(size("radius-md"))
            .bg(color("bg-2", theme))
    }

    fn trace_top_bar(&self, view: &LayeredTraceView, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let titles: BTreeMap<&str, (&str, ArtifactKind)> = view
            .lanes
            .iter()
            .flat_map(|l| l.cards.iter())
            .map(|c| (c.id.as_str(), (c.title.as_str(), card_kind(c))))
            .collect();
        let mut path = div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-2", scale))
            .child(
                Self::text(TextRole::Ui, "TRACE PATH:")
                    .text_size(size_for("caption", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color("ink-muted", theme)),
            );
        for (idx, crumb) in view.breadcrumbs.iter().enumerate() {
            let is_last = idx + 1 == view.breadcrumbs.len();
            if idx > 0 {
                path = path.child(Self::caption_at("›", theme, scale));
            }
            let (title, kind) = titles
                .get(crumb.as_str())
                .copied()
                .unwrap_or(("", ArtifactKind::Req));
            let fg = kind_color(kind, theme);
            let mut chip = div()
                .id(SharedString::from(format!("trace-crumb-{idx}")))
                .flex()
                .items_center()
                .gap(size_for("space-2", scale))
                .px(size_for("space-3", scale))
                .py(size_for("space-1", scale))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(if is_last {
                    color("accent", theme)
                } else {
                    color("line", theme)
                })
                .bg(if is_last {
                    color("accent-soft", theme)
                } else {
                    color("bg-1", theme)
                })
                .text_size(size_for("body", scale))
                .line_height(line_height_for("body", scale))
                .child(
                    div()
                        .flex_none()
                        .size(size_for("space-2", scale))
                        .rounded_full()
                        .bg(fg),
                )
                .when(!title.is_empty(), |d| {
                    d.child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_string()),
                    )
                })
                .child(
                    Self::text(TextRole::Id, crumb.clone())
                        .text_size(size_for("caption", scale))
                        .text_color(color("ink-muted", theme)),
                );
            if !is_last {
                chip = chip
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.return_to_trace_breadcrumb(idx);
                        cx.notify();
                    }));
            }
            path = path.child(chip);
        }

        let mut depth = Self::trace_segment_group(scale, theme);
        for (id, label, d) in [
            ("trace-depth-1", "1 hop", TraceDepth::One),
            ("trace-depth-2", "2 hops", TraceDepth::Two),
            ("trace-depth-all", "All", TraceDepth::All),
        ] {
            depth = depth.child(
                Self::trace_segment(id.into(), label, view.depth == d, theme, scale).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.model.set_trace_depth(d);
                        cx.notify();
                    }),
                ),
            );
        }
        let mut direction = Self::trace_segment_group(scale, theme);
        for (id, label, d) in [
            ("trace-dir-up", "Upstream", TraceDirection::Upstream),
            ("trace-dir-down", "Downstream", TraceDirection::Downstream),
            (
                "trace-dir-both",
                "Upstream + Downstream",
                TraceDirection::Both,
            ),
        ] {
            direction = direction.child(
                Self::trace_segment(id.into(), label, view.direction == d, theme, scale).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.model.set_trace_direction(d);
                        cx.notify();
                    }),
                ),
            );
        }
        let link_id = view.focus_id.clone();
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-3", scale))
            .child(Self::caption_at("Depth:", theme, scale))
            .child(depth)
            .child(direction)
            .when(view.hidden_upstream + view.hidden_downstream > 0, |d| {
                d.child(Self::caption_at(
                    format!(
                        "{} hidden upstream · {} hidden downstream",
                        view.hidden_upstream, view.hidden_downstream
                    ),
                    theme,
                    scale,
                ))
            })
            .child(
                Self::toolbar_button_at(
                    "trace-open-matrix",
                    None,
                    "Open as Matrix →",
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
                    "trace-copy-link",
                    None,
                    "Copy Link",
                    false,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.select(&link_id);
                    this.copy_link(tracewerk_core::LinkRole::Ref, cx);
                })),
            );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-3", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-3", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .child(path)
            .child(controls)
    }

    fn trace_card(
        &self,
        card: &TraceCardView,
        selected: bool,
        card_bounds: &Rc<RefCell<BTreeMap<String, gpui::Bounds<gpui::Pixels>>>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let scale = self.display_scale;
        let kind = card_kind(card);
        let (status, tone) = card_status(card);
        let card_id = card.id.clone();
        let hover_id = card.id.clone();
        let expand_id = card.id.clone();
        let follow_id = card.id.clone();
        let mut body = div()
            .id(SharedString::from(format!("trace-card-{}", card.id)))
            .relative()
            .flex()
            .flex_col()
            .gap(size_for("space-2", scale))
            .p(size_for("space-3", scale))
            .rounded(size("radius-md"))
            .when(card.is_focused, |d| {
                d.border_2().border_color(color("focus", theme))
            })
            .when(!card.is_focused, |d| {
                d.border_1().border_color(color("line", theme))
            })
            .bg(if card.is_active_path && !selected {
                color("bg-1", theme)
            } else {
                color("bg-0", theme)
            })
            .cursor_pointer()
            .hover(|s| s.bg(color("bg-1", theme)))
            .when(selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(size_for("space-1", scale))
                        .top(size_for("space-2", scale))
                        .bottom(size_for("space-2", scale))
                        .w(size_for("space-1", scale) * 0.5)
                        .rounded_full()
                        .bg(color("accent", theme)),
                )
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.model
                    .hover_trace_card(hovered.then_some(hover_id.as_str()));
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.focus_trace_card(&card_id);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(Self::kind_chip_at(kind, "bg-0", theme, scale))
                    .child(
                        Self::text(TextRole::Id, card.id.clone())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(size_for("caption", scale))
                            .text_color(color("ink-muted", theme)),
                    )
                    .child(Self::origin_icon_element(
                        &card.id,
                        &card.origin_icon(),
                        theme,
                        scale,
                    ))
                    .child(Self::trace_tag(status, tone, theme)),
            )
            .child(
                Self::text(TextRole::Ui, card.title.clone())
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        if let Some(desc) = card.description.as_ref().filter(|d| !d.is_empty()) {
            body = body.child(Self::caption_at(desc.clone(), theme, scale).line_clamp(2));
        }
        let mut meta = div()
            .flex()
            .flex_col()
            .gap(size_for("space-1", scale))
            .pt(size_for("space-2", scale));
        let mut has_meta = false;
        if let Some(loc) = card
            .primary_location
            .as_ref()
            .filter(|l| !l.file.is_empty())
        {
            has_meta = true;
            meta = meta.child(
                Self::text(TextRole::Path, format!("{}:{}", loc.file, loc.line))
                    .text_size(size_for("caption", scale))
                    .text_color(color("accent", theme))
                    .truncate(),
            );
        }
        let who: Vec<String> = card
            .owner
            .iter()
            .map(|o| format!("@{}", o.trim_start_matches('@')))
            .chain(card.last_change.iter().cloned())
            .collect();
        if !who.is_empty() {
            has_meta = true;
            meta = meta.child(Self::caption_at(who.join(" · "), theme, scale));
        }
        if has_meta {
            body = body.child(meta);
        }
        if card.is_requirement {
            let mut actions = div()
                .flex()
                .flex_wrap()
                .gap(size_for("space-1", scale))
                .child(
                    Self::pill_button_at(
                        SharedString::from(format!("trace-expand-{}", card.id)),
                        if card.is_expanded {
                            "Collapse"
                        } else {
                            "Expand"
                        },
                        card.is_expanded,
                        theme,
                        scale,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.toggle_trace_branch(&expand_id);
                        cx.stop_propagation();
                        cx.notify();
                    })),
                );
            if !card.is_focus {
                actions = actions.child(
                    Self::pill_button_at(
                        SharedString::from(format!("trace-follow-{}", card.id)),
                        "Follow",
                        false,
                        theme,
                        scale,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.follow_trace_node(&follow_id);
                        cx.stop_propagation();
                        cx.notify();
                    })),
                );
            }
            body = body.child(actions);
        }
        let bounds_map = card_bounds.clone();
        let bounds_id = card.id.clone();
        body.child(
            gpui::canvas(
                move |bounds, _, _| {
                    bounds_map.borrow_mut().insert(bounds_id.clone(), bounds);
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
    }

    fn trace_preview(&self, view: &LayeredTraceView, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let preview = view.preview.as_ref()?;
        let pin_id = preview.id.clone();
        let kind = view
            .lanes
            .iter()
            .flat_map(|l| l.cards.iter())
            .find(|c| c.id == preview.id)
            .map_or(ArtifactKind::Req, card_kind);
        let row = |label: &'static str, value: gpui::Div| {
            div()
                .flex()
                .items_baseline()
                .gap(size_for("space-2", scale))
                .child(Self::caption_at(label, theme, scale).w(size_for("space-8", scale) * 3.0))
                .child(value)
        };
        let mut card = div()
            .id("trace-preview")
            .flex()
            .flex_col()
            .gap(size_for("space-2", scale))
            .p(size_for("space-4", scale))
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line-strong", theme))
            .bg(color("bg-0", theme))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .pb(size_for("space-2", scale))
                    .child(Self::kind_chip_at(kind, "bg-0", theme, scale))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(size_for("body", scale))
                            .child(format!(
                                "{} · {}",
                                if preview.is_pinned {
                                    "Pinned"
                                } else {
                                    "Card preview"
                                },
                                preview.title
                            )),
                    )
                    .when(preview.is_active_path, |d| {
                        d.child(Self::trace_tag("Active path", "accent", theme))
                    }),
            )
            .child(row(
                "Token:",
                Self::text(TextRole::Id, preview.id.clone()).text_size(size_for("caption", scale)),
            ));
        if let Some(desc) = preview.description.as_ref().filter(|d| !d.is_empty()) {
            card = card.child(
                Self::text(TextRole::Ui, desc.clone())
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale)),
            );
        }
        if let Some(loc) = preview
            .primary_location
            .as_ref()
            .filter(|l| !l.file.is_empty())
        {
            card = card.child(row(
                "Source:",
                Self::text(
                    TextRole::Path,
                    format!("{}:{} ({})", loc.file, loc.line, loc.editability),
                )
                .text_size(size_for("caption", scale))
                .text_color(color("accent", theme)),
            ));
        }
        let who: Vec<String> = preview
            .owner
            .iter()
            .map(|o| format!("@{}", o.trim_start_matches('@')))
            .chain(preview.last_change.iter().cloned())
            .collect();
        if !who.is_empty() {
            card = card.child(row(
                "Last change:",
                Self::caption_at(who.join(" · "), theme, scale),
            ));
        }
        let mut actions = div()
            .flex()
            .flex_wrap()
            .gap(size_for("space-2", scale))
            .pt(size_for("space-2", scale));
        if preview.can_open_source {
            actions = actions.child(
                Self::toolbar_button_at(
                    "trace-open-source",
                    None,
                    "Open source",
                    true,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_trace_card_source(cx))),
            );
        }
        actions = actions.child(
            Self::toolbar_button_at("trace-copy-id", None, "Copy ID", false, true, theme, scale)
                .on_click(cx.listener(|this, _, _, cx| this.copy_trace_card_id(cx))),
        );
        if preview.can_show_impact {
            actions = actions.child(
                Self::toolbar_button_at(
                    "trace-show-impact",
                    None,
                    "Show impact",
                    false,
                    true,
                    theme,
                    scale,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.open_trace_card_impact();
                    cx.notify();
                })),
            );
        }
        actions = actions.child(
            Self::toolbar_button_at(
                "trace-pin-card",
                None,
                "Pin inspector",
                false,
                true,
                theme,
                scale,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.pin_trace_card(&pin_id);
                cx.notify();
            })),
        );
        Some(div().child(card.child(actions)))
    }

    fn trace_legend(&self) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let sample = |stroke: Hsla, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(size_for("space-2", scale))
                .child(
                    div()
                        .w(size_for("space-6", scale))
                        .h(size_for("space-1", scale) * 0.5)
                        .bg(stroke),
                )
                .child(Self::caption_at(label, theme, scale).text_color(color("ink", theme)))
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-6", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-3", scale))
            .rounded(size("radius-md"))
            .bg(color("bg-0", theme))
            .child(sample(color("accent", theme), "Active path"))
            .child(sample(color("line-strong", theme), "Linked neighbor"))
            .child(
                Self::caption_at("Failed verification", theme, scale)
                    .text_color(color("uncovered", theme)),
            )
            .child(div().flex_1())
            .child(Self::caption_at(
                "Keyboard: ←/→ Lanes · ↑/↓ Cards · Space Hover card · Enter Pin in inspector",
                theme,
                scale,
            ))
    }

    pub(super) fn trace_mode_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let Some(view) = self.model.layered_trace_view() else {
            return div()
                .flex_1()
                .p(size_for("space-6", scale))
                .child(Self::caption_at(
                    "Select a requirement to inspect its layered trace.",
                    theme,
                    scale,
                ));
        };
        let card_bounds: Rc<RefCell<BTreeMap<String, gpui::Bounds<gpui::Pixels>>>> =
            Rc::new(RefCell::new(BTreeMap::new()));
        let mut lanes_row = div()
            .relative()
            .flex()
            .flex_row()
            .items_stretch()
            .gap(size_for("space-6", scale))
            .w_full()
            .min_h(size_for("row-height", scale) * 24.0);
        // Paint lane fills, then connectors, then cards so the fills cannot hide any links.
        let lane_bounds = Rc::new(RefCell::new(BTreeMap::new()));
        let lanes_for_paint = lane_bounds.clone();
        let lane_fill = color("bg-2", theme);
        let lane_radius = size("radius-md");
        let lane_gap = size_for("space-6", scale);
        let edges_for_paint = view.edges.clone();
        let bounds_for_paint = card_bounds.clone();
        let active_stroke = color("accent", theme);
        let inactive_stroke = color("line-strong", theme);
        let pill_bg = color("bg-1", theme);
        let active_pill_bg = color("accent-soft", theme);
        let label_fg = color("ink", theme);
        let active_label_fg = color("accent", theme);
        let label_size = size_for("caption", scale);
        lanes_row = lanes_row.child(
            gpui::canvas(
                |_, _, _| {},
                move |_, (), window, cx| {
                    for &bounds in lanes_for_paint.borrow().values() {
                        window.paint_quad(gpui::fill(bounds, lane_fill).corner_radii(lane_radius));
                    }
                    let map = bounds_for_paint.borrow();
                    let label_font = window.text_style().font();
                    for edge in &edges_for_paint {
                        let (Some(src), Some(dst)) = (map.get(&edge.source), map.get(&edge.target))
                        else {
                            continue;
                        };
                        let src_center_x = src.origin.x + src.size.width * 0.5;
                        let dst_center_x = dst.origin.x + dst.size.width * 0.5;
                        let src_y = src.origin.y + src.size.height * 0.5;
                        let dst_y = dst.origin.y + dst.size.height * 0.5;
                        let same_col =
                            (src_center_x - dst_center_x).abs() < size_for("space-2", scale);
                        let (start, end, ctrl_a, ctrl_b, label_pos) = if same_col {
                            let x = src.origin.x;
                            let bow = size_for("space-4", scale);
                            let start = gpui::point(x, src_y);
                            let end = gpui::point(x, dst_y);
                            let ctrl_a = gpui::point(x - bow, src_y);
                            let ctrl_b = gpui::point(x - bow, dst_y);
                            let mid = gpui::point(x - bow, (src_y + dst_y) * 0.5);
                            (start, end, ctrl_a, ctrl_b, mid)
                        } else if src_center_x < dst_center_x {
                            let start = gpui::point(src.origin.x + src.size.width, src_y);
                            let end = gpui::point(dst.origin.x, dst_y);
                            let mid_x = (start.x + end.x) * 0.5;
                            let ctrl_a = gpui::point(mid_x, start.y);
                            let ctrl_b = gpui::point(mid_x, end.y);
                            let gutter = gpui::point(end.x - lane_gap * 0.5, end.y);
                            (start, end, ctrl_a, ctrl_b, gutter)
                        } else {
                            let start = gpui::point(src.origin.x, src_y);
                            let end = gpui::point(dst.origin.x + dst.size.width, dst_y);
                            let mid_x = (start.x + end.x) * 0.5;
                            let ctrl_a = gpui::point(mid_x, start.y);
                            let ctrl_b = gpui::point(mid_x, end.y);
                            let gutter = gpui::point(end.x + lane_gap * 0.5, end.y);
                            (start, end, ctrl_a, ctrl_b, gutter)
                        };

                        let stroke_w = if edge.active_path {
                            gpui::px(tracewerk_gui::tokens::FOCUS_RING_PX)
                        } else {
                            gpui::px(tracewerk_gui::tokens::FOCUS_RING_PX * 0.5)
                        };
                        let stroke_color = if edge.active_path {
                            active_stroke
                        } else {
                            inactive_stroke
                        };
                        let mut pb = gpui::PathBuilder::stroke(stroke_w);
                        pb.move_to(start);
                        pb.cubic_bezier_to(end, ctrl_a, ctrl_b);
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, stroke_color);
                        }

                        let label = SharedString::from(edge.role.clone());
                        let fg = if edge.active_path {
                            active_label_fg
                        } else {
                            label_fg
                        };
                        let bg = if edge.active_path {
                            active_pill_bg
                        } else {
                            pill_bg
                        };
                        let run = gpui::TextRun {
                            len: label.len(),
                            font: label_font.clone(),
                            color: fg,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let shaped =
                            window
                                .text_system()
                                .shape_line(label, label_size, &[run], None);
                        let pad_x = size_for("space-1", scale);
                        let pad_y = size_for("space-1", scale) * 0.25;
                        let line_h = label_size + size_for("space-1", scale);
                        let pill_w = shaped.width + pad_x * 2.0;
                        let pill_h = line_h + pad_y * 2.0;
                        let pill_origin =
                            gpui::point(label_pos.x - pill_w * 0.5, label_pos.y - pill_h * 0.5);
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(pill_origin, gpui::size(pill_w, pill_h)),
                            bg,
                        ));
                        let _ = shaped.paint(
                            gpui::point(pill_origin.x + pad_x, pill_origin.y + pad_y),
                            line_h,
                            gpui::TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        );

        let selected_id = view.pinned_card_id.as_deref().unwrap_or(&view.focus_id);
        for col in &view.lanes {
            let (kind, title, count) = lane_header(col.lane, col.cards.len());
            let accent = kind_color(kind, theme);
            let bounds = lane_bounds.clone();
            let label = col.label;
            let mut lane = div()
                .id(SharedString::from(format!("trace-lane-{}", col.label)))
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(size_for("space-3", scale))
                .p(size_for("space-3", scale))
                .pt(size_for("space-4", scale))
                .child(
                    gpui::canvas(
                        move |lane, _, _| {
                            bounds.borrow_mut().insert(label, lane);
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(size_for("space-1", scale))
                        .rounded_t(size("radius-md"))
                        .bg(accent),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(size_for("space-2", scale))
                        .pb(size_for("space-2", scale))
                        .child(Self::kind_chip_at(kind, "bg-0", theme, scale))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(size_for("body", scale))
                                .child(title),
                        )
                        .child(Self::caption_at(count, theme, scale)),
                );
            if col.cards.is_empty() {
                lane = lane.child(Self::caption_at("No linked items", theme, scale));
            }
            for card in &col.cards {
                lane = lane.child(self.trace_card(card, card.id == selected_id, &card_bounds, cx));
            }
            lanes_row = lanes_row.child(lane);
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap(size_for("space-4", scale))
            .p(size_for("space-4", scale))
            .child(lanes_row);
        if let Some(preview) = self.trace_preview(&view, cx) {
            body = body.child(preview);
        }
        body = body.child(self.trace_legend());
        let top = self.trace_top_bar(&view, cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(color("bg-1", theme))
            .child(top)
            .child(
                div()
                    .id("trace-mode-view")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .child(body),
            )
    }
}
