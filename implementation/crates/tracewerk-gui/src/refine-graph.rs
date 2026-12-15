//! Specify center view: the refinement hierarchy around the selected requirement.
//!
//! Ancestors stand above, the focus in the middle between its siblings, children and
//! grandchildren below. Each card carries status, evidence and test results so the tree
//! reads without the Inspector. Evidence links (ARCH/IMPL/VER) stay clickable below the focus.
use std::collections::BTreeSet;

use std::time::Duration;

use gpui::{Animation, AnimationExt, Context, FontWeight, SharedString, div, prelude::*, relative};
use gpui_kit::component::tag::Tag;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{GraphNodeKind, ReportRequirement};
use tracewerk_gui::tokens::{ArtifactKind, DisplayScale, Theme};

use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

const FOCUS_ANIMATION_MS: u64 = 200;
const MAX_ANCESTORS: usize = 6;
const MAX_SIBLINGS: usize = 4;
const MAX_CHILDREN: usize = 12;
const MAX_GRANDCHILDREN: usize = 4;
const SUBTREE_LIMIT: usize = 5000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Ancestor,
    Focus,
    Sibling,
    Child,
}

fn state_tone(state_label: &str) -> &'static str {
    match state_label {
        "verified" | "transitive" => "covered",
        "failed" | "unverified" => "uncovered",
        "skipped" | "static_only" | "static-only" => "partial",
        _ => "ink-muted",
    }
}

fn soft(tone: &str) -> &'static str {
    match tone {
        "covered" => "covered-soft",
        "uncovered" => "uncovered-soft",
        "partial" => "partial-soft",
        _ => "bg-2",
    }
}

fn kind_of(req: &ReportRequirement) -> ArtifactKind {
    ArtifactKind::from_requirement_kind_attr(req.attributes.get("kind").map(String::as_str))
}

impl TracewerkWindow {
    /// Slides the graph in when the focus changes, unless the user asked for reduced motion.
    fn animate_focus_change(&self, content: gpui::Div, focus_id: &str) -> gpui::AnyElement {
        if self.model.effective_reduced_motion() {
            return content.into_any_element();
        }
        let shift = size_for("space-8", self.display_scale);
        content
            .relative()
            .with_animation(
                SharedString::from(format!("refine-focus-{focus_id}")),
                Animation::new(Duration::from_millis(FOCUS_ANIMATION_MS))
                    .with_easing(gpui::ease_out_quint()),
                move |el, delta| el.opacity(0.35 + 0.65 * delta).top(shift * (1.0 - delta)),
            )
            .into_any_element()
    }

    fn subtree_health(
        &self,
        root: &ReportRequirement,
    ) -> Option<(
        usize,
        usize,
        std::collections::BTreeMap<&'static str, usize>,
    )> {
        if root.child_ids.is_empty() {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut stack: Vec<String> = root.child_ids.clone();
        let (mut ok, mut total) = (0, 0);
        let mut states = std::collections::BTreeMap::new();
        while let Some(id) = stack.pop() {
            if total >= SUBTREE_LIMIT || !seen.insert(id.clone()) {
                continue;
            }
            if let Some(r) = self.model.requirement_by_id(&id) {
                total += 1;
                *states.entry(r.verification_state.label()).or_insert(0) += 1;
                if r.covered {
                    ok += 1;
                }
                stack.extend(r.child_ids.iter().cloned());
            }
        }
        Some((ok, total, states))
    }

    fn evidence_dot(
        label: impl Into<SharedString>,
        tone: &str,
        scale: DisplayScale,
        theme: Theme,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(size_for("space-1", scale))
            .child(
                div()
                    .size(size_for("space-2", scale))
                    .rounded_full()
                    .bg(color(tone, theme)),
            )
            .child(Self::caption_at(label, theme, scale))
    }

    fn refine_card(
        &self,
        req: &ReportRequirement,
        role: Role,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let kind = kind_of(req);
        let tone = state_tone(req.verification_state.label());
        let compact = role == Role::Ancestor || role == Role::Sibling;
        let id = req.id.clone();
        let tag = match role {
            Role::Ancestor => "parent",
            Role::Focus => "selected",
            Role::Sibling => "sibling",
            Role::Child => "child",
        };
        let mut card = div()
            .id(SharedString::from(format!("graph-{tag}-{}", req.id)))
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .gap(size_for("space-1", scale))
            .w(size_for("inspector-width", scale) * if role == Role::Focus { 1.4 } else { 1.0 })
            .px(size_for("space-3", scale))
            .py(size_for("space-2", scale))
            .rounded(size("radius-md"))
            .map(|d| {
                if self.model.graph_node_has_focus_ring(&req.id) {
                    d.border_2().border_color(color("focus", theme))
                } else {
                    d.border_1()
                }
            })
            .border_color(if self.model.graph_node_has_focus_ring(&req.id) {
                color("focus", theme)
            } else if role == Role::Focus {
                color("accent", theme)
            } else {
                kind_color(kind, theme)
            })
            .bg(color(
                if role == Role::Focus {
                    "accent-soft"
                } else {
                    "bg-1"
                },
                theme,
            ))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .when(compact, |d| d.opacity(0.85))
            .when(role != Role::Focus, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.border_color(color("accent", theme)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                let direct = this
                    .model
                    .graph()
                    .is_some_and(|g| g.nodes.iter().any(|n| n.id == id));
                if direct {
                    this.model.activate_graph_node(&id);
                } else {
                    this.model.select(&id);
                }
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(size_for("space-1", scale))
                    .rounded(size("radius-sm"))
                    .bg(color(tone, theme)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(Self::kind_chip_at(kind, "bg-0", theme, scale))
                    .child(
                        Self::text(TextRole::Id, req.id.clone())
                            .text_size(size_for("caption", scale))
                            .text_color(color("ink-muted", theme))
                            .truncate()
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(
                        Tag::custom(
                            color(soft(tone), theme),
                            color(tone, theme),
                            color(tone, theme),
                        )
                        .rounded_full()
                        .child(req.verification_state.label().to_string()),
                    ),
            )
            .child(
                Self::text(TextRole::Ui, req.title.clone())
                    .font_weight(if role == Role::Focus {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .when(compact, |d| d.truncate()),
            );
        let link_tone = |empty: bool| if empty { "uncovered" } else { "covered" };
        let (passed, failed, skipped) =
            req.ver_tests
                .iter()
                .fold((0, 0, 0), |(p, f, s), t| match t.outcome {
                    "passed" => (p + 1, f, s),
                    "failed" => (p, f + 1, s),
                    _ => (p, f, s + 1),
                });
        let ver_tone = if failed > 0 {
            "uncovered"
        } else if skipped > 0 || (passed == 0 && !req.ver_static_links.is_empty()) {
            "partial"
        } else if passed > 0 {
            "covered"
        } else {
            "uncovered"
        };
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(size_for("space-3", scale))
                .child(Self::evidence_dot(
                    format!("ARCH {}", req.arch_links.len()),
                    link_tone(req.arch_links.is_empty()),
                    scale,
                    theme,
                ))
                .child(Self::evidence_dot(
                    format!("IMPL {}", req.impl_links.len()),
                    link_tone(req.impl_links.is_empty()),
                    scale,
                    theme,
                ))
                .child(Self::evidence_dot(
                    format!("VER {}", req.ver_static_links.len()),
                    ver_tone,
                    scale,
                    theme,
                ))
                .child(div().flex_1())
                .child(Self::caption_at(
                    format!("✓ {passed}  × {failed}  ◐ {skipped}"),
                    theme,
                    scale,
                )),
        );
        if let Some((ok, total, states)) = self.subtree_health(req) {
            let share = if total == 0 {
                0.0
            } else {
                ok as f32 / total as f32
            };
            let bar_tone = if ok == total {
                "covered"
            } else if share >= 0.8 {
                "partial"
            } else {
                "uncovered"
            };
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(
                        div()
                            .flex_1()
                            .h(size_for("space-1", scale))
                            .rounded_full()
                            .bg(color(soft(bar_tone), theme))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(share))
                                    .bg(color(bar_tone, theme)),
                            ),
                    )
                    .child(Self::caption_at(
                        states
                            .iter()
                            .map(|(state, n)| format!("{n} {state}"))
                            .collect::<Vec<_>>()
                            .join(" · "),
                        theme,
                        scale,
                    )),
            );
        }
        if role == Role::Focus {
            card = card.child(Self::caption_at(
                format!("{}:{}", req.file, req.line),
                theme,
                scale,
            ));
        }
        card
    }

    fn refine_edge(&self, label: &'static str) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w(size_for("space-1", scale) * 0.5)
                    .h(size_for("space-4", scale))
                    .bg(color("line-strong", theme)),
            )
            .child(Self::caption_at(label, theme, scale))
            .child(
                div()
                    .w(size_for("space-1", scale) * 0.5)
                    .h(size_for("space-4", scale))
                    .bg(color("line-strong", theme)),
            )
    }

    fn more_note(
        &self,
        id: &'static str,
        n: usize,
        focus_id: &str,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let theme = self.theme;
        let scale = self.display_scale;
        let focus_id = focus_id.to_string();
        (n > 0).then(|| {
            div()
                .id(id)
                .px(size_for("space-2", scale))
                .py(size_for("space-1", scale))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .cursor_pointer()
                .hover(move |s| s.border_color(color("accent", theme)))
                .child(Self::caption_at(format!("+{n} more"), theme, scale))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.refine_graph_expanded = Some(focus_id.clone());
                    cx.notify();
                }))
        })
    }

    pub(super) fn graph_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.model.overview_shown() {
            return None;
        }
        let theme = self.theme;
        let scale = self.display_scale;
        let graph = self.model.graph()?;
        let focus = self.model.requirement_by_id(&graph.center)?.clone();
        let all = self.refine_graph_expanded.as_deref() == Some(focus.id.as_str());
        let (max_siblings, max_children, max_grandchildren) = if all {
            (usize::MAX, usize::MAX, usize::MAX)
        } else {
            (MAX_SIBLINGS, MAX_CHILDREN, MAX_GRANDCHILDREN)
        };

        let parents: Vec<ReportRequirement> = focus
            .parent_ids
            .iter()
            .filter_map(|id| self.model.requirement_by_id(id).cloned())
            .collect();
        let mut ancestors = Vec::new();
        let mut cursor = parents.first().and_then(|p| p.parent_ids.first().cloned());
        while let Some(pid) = cursor {
            if ancestors.len() >= SUBTREE_LIMIT
                || ancestors.iter().any(|a: &ReportRequirement| a.id == pid)
            {
                break;
            }
            let Some(p) = self.model.requirement_by_id(&pid) else {
                break;
            };
            cursor = p.parent_ids.first().cloned();
            ancestors.push(p.clone());
        }
        ancestors.reverse();
        let ancestor_overflow = if all {
            0
        } else {
            ancestors.len().saturating_sub(MAX_ANCESTORS)
        };
        let ancestors: Vec<ReportRequirement> =
            ancestors.into_iter().skip(ancestor_overflow).collect();

        // Siblings keep their order in the parent so the row matches Left/Right navigation:
        // those before the focus stand left of it, those after stand right.
        let row: Vec<ReportRequirement> = focus
            .parent_ids
            .first()
            .and_then(|pid| self.model.requirement_by_id(pid))
            .map(|p| {
                p.child_ids
                    .iter()
                    .filter_map(|id| self.model.requirement_by_id(id).cloned())
                    .collect()
            })
            .unwrap_or_default();
        let focus_ix = row.iter().position(|r| r.id == focus.id).unwrap_or(0);
        let siblings: Vec<ReportRequirement> =
            row.iter().filter(|r| r.id != focus.id).cloned().collect();
        let side = max_siblings / 2;
        let before = &row[..focus_ix.min(row.len())];
        let after = row.get(focus_ix + 1..).unwrap_or(&[]);
        let left: Vec<_> = before[before.len().saturating_sub(side)..].to_vec();
        let right: Vec<_> = after.iter().take(max_siblings - side).cloned().collect();
        let sibling_overflow = siblings.len().saturating_sub(left.len() + right.len());

        let children: Vec<ReportRequirement> = focus
            .child_ids
            .iter()
            .filter_map(|id| self.model.requirement_by_id(id).cloned())
            .collect();

        let mut canvas = div().flex().flex_col().items_center().w_full();

        canvas = canvas.children(self.more_note(
            "refine-more-ancestors",
            ancestor_overflow,
            &focus.id,
            cx,
        ));
        for (ix, a) in ancestors.iter().enumerate() {
            if ix > 0 {
                canvas = canvas.child(self.refine_edge("refines"));
            }
            canvas = canvas.child(self.refine_card(a, Role::Ancestor, cx));
        }
        if !ancestors.is_empty() {
            canvas = canvas.child(self.refine_edge("refines"));
        }
        if !parents.is_empty() {
            let mut row = div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(size_for("space-4", scale));
            for p in &parents {
                row = row.child(self.refine_card(p, Role::Ancestor, cx));
            }
            canvas = canvas.child(row).child(self.refine_edge("refines"));
        }

        let mut focus_row = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(size_for("space-4", scale));
        for s in &left {
            focus_row = focus_row.child(self.refine_card(s, Role::Sibling, cx));
        }
        focus_row = focus_row.child(self.refine_card(&focus, Role::Focus, cx));
        for s in &right {
            focus_row = focus_row.child(self.refine_card(s, Role::Sibling, cx));
        }
        canvas = canvas.child(focus_row).children(self.more_note(
            "refine-more-siblings",
            sibling_overflow,
            &focus.id,
            cx,
        ));

        let links: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| n.kind != GraphNodeKind::Requirement)
            .collect();
        if !links.is_empty() {
            let mut row = div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(size_for("space-3", scale))
                .mt(size_for("space-4", scale));
            for n in links {
                let tag = match n.kind {
                    GraphNodeKind::Arch => "architecture",
                    GraphNodeKind::Impl => "implementation",
                    _ => "verification",
                };
                row = row.child(self.graph_node(n, tag, false, cx));
            }
            canvas = canvas
                .child(
                    Self::caption_at("EVIDENCE LINKS", theme, scale).mt(size_for("space-4", scale)),
                )
                .child(row);
        }

        if !children.is_empty() {
            canvas = canvas.child(self.refine_edge("refined by"));
            let mut row = div()
                .flex()
                .flex_wrap()
                .justify_center()
                .items_start()
                .gap(size_for("space-4", scale))
                .pt(size_for("space-3", scale))
                .border_t_2()
                .border_color(color("line-strong", theme));
            for child in children.iter().take(max_children) {
                let mut column = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(self.refine_card(child, Role::Child, cx));
                let grandchildren: Vec<_> = child
                    .child_ids
                    .iter()
                    .filter_map(|id| self.model.requirement_by_id(id).cloned())
                    .collect();
                for g in grandchildren.iter().take(max_grandchildren) {
                    column = column.child(self.refine_card(g, Role::Sibling, cx));
                }
                column = column.children(self.more_note(
                    "refine-more-grandchildren",
                    grandchildren.len().saturating_sub(max_grandchildren),
                    &focus.id,
                    cx,
                ));
                row = row.child(column);
            }
            canvas = canvas.child(row).children(self.more_note(
                "refine-more-children",
                children.len().saturating_sub(max_children),
                &focus.id,
                cx,
            ));
        }

        let kinds: Vec<ArtifactKind> = ancestors
            .iter()
            .chain(&parents)
            .chain(std::iter::once(&focus))
            .chain(&siblings)
            .chain(&children)
            .map(kind_of)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let legend = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-4", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-2", scale))
            .border_t_1()
            .border_color(color("line", theme))
            .child(Self::kind_legend_at(&kinds, theme, scale))
            .child(Self::evidence_dot(
                "covered / linked",
                "covered",
                scale,
                theme,
            ))
            .child(Self::evidence_dot(
                "skipped / static only",
                "partial",
                scale,
                theme,
            ))
            .child(Self::evidence_dot(
                "failed / missing",
                "uncovered",
                scale,
                theme,
            ));

        Some(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(Self::panel_header_at(
                    "Refinement graph",
                    Some("Click any card to focus it".to_string()),
                    theme,
                    scale,
                ))
                .child(
                    div()
                        .id("graph")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(size_for("space-6", scale))
                        .bg(color("bg-0", theme))
                        .child(self.animate_focus_change(canvas, &focus.id)),
                )
                .child(legend),
        )
    }
}
