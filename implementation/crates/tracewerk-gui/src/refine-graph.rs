//! Specify center view: the refinement hierarchy around the selected requirement.
//!
//! Ancestors stand above, the focus in the middle between its siblings, children and
//! grandchildren below. Each card carries status, evidence and test results so the tree
//! reads without the Inspector. Evidence links (ARCH/IMPL/VER) stay clickable below the focus.
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use gpui::{Animation, AnimationExt, Context, FontWeight, SharedString, div, prelude::*, relative};
use gpui_kit::component::tag::Tag;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{GraphNodeKind, ReportRequirement};
use tracewerk_gui::tokens::{ArtifactKind, DisplayScale, FOCUS_RING_PX, Theme};

use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

#[cfg(all(test, target_os = "linux"))]
#[path = "refine-graph-tests.rs"]
mod tests;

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
    Grandchild,
}

#[derive(Default)]
struct EvidenceBranch {
    refinement: Cell<Option<gpui::Bounds<gpui::Pixels>>>,
    evidence: Cell<Option<gpui::Bounds<gpui::Pixels>>>,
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

pub(super) fn graph_canvas_bg(theme: Theme) -> gpui::Hsla {
    let canvas_bg = color("bg-0", theme);
    match theme {
        Theme::Light => {
            let accent = gpui::Hsla {
                l: 0.46,
                ..color("accent", theme)
            };
            canvas_bg.blend(accent.opacity(0.40))
        }
        Theme::Dark => canvas_bg,
    }
}

pub(super) fn graph_caption_token(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "ink",
        Theme::Dark => "ink-muted",
    }
}

pub(super) fn graph_connector_token(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "ink-muted",
        Theme::Dark => "line-strong",
    }
}

pub(super) fn graph_caption_color(theme: Theme) -> gpui::Hsla {
    color(graph_caption_token(theme), theme)
}

pub(super) fn graph_connector_color(theme: Theme) -> gpui::Hsla {
    color(graph_connector_token(theme), theme)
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
        let compact = matches!(role, Role::Ancestor | Role::Sibling | Role::Grandchild);
        let id = req.id.clone();
        let tag = match role {
            Role::Ancestor => "parent",
            Role::Focus => "selected",
            Role::Sibling => "sibling",
            Role::Child => "child",
            Role::Grandchild => "grandchild",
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
        if role == Role::Grandchild {
            if let Some((_, total, states)) = self.subtree_health(req) {
                card = card.child(Self::caption_at(
                    format!(
                        "\u{25be} {total} deeper \u{b7} {}",
                        states
                            .iter()
                            .map(|(state, n)| format!("{n} {state}"))
                            .collect::<Vec<_>>()
                            .join(" \u{b7} ")
                    ),
                    theme,
                    scale,
                ));
            }
        } else if let Some((ok, total, states)) = self.subtree_health(req) {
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
            let summary = div()
                .flex()
                .flex_wrap()
                .items_center()
                .min_w_0()
                .w_full()
                .gap(size_for("space-2", scale))
                .child(
                    div()
                        .flex_1()
                        .min_w(size_for("space-8", scale))
                        .max_w_full()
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
                .child(
                    Self::caption_at(
                        states
                            .iter()
                            .map(|(state, n)| format!("{n} {state}"))
                            .collect::<Vec<_>>()
                            .join(" · "),
                        theme,
                        scale,
                    )
                    .whitespace_normal()
                    .min_w_0()
                    .max_w_full()
                    .map(|caption| {
                        #[cfg(all(test, target_os = "linux"))]
                        let caption = tests::observe(caption, "summary text", 0);
                        caption
                    }),
                );
            #[cfg(all(test, target_os = "linux"))]
            let summary = tests::observe(div().w_full().child(summary), "summary", 0);
            card = card.child(summary);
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

    fn vline(&self, height: &str) -> gpui::Div {
        div()
            .h(size_for(height, self.display_scale))
            .border_l_1()
            .border_color(graph_connector_color(self.theme))
    }

    fn refine_edge(&self, label: &'static str) -> gpui::Div {
        let caption_color = graph_caption_color(self.theme);
        let edge = div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .items_center()
            .child(self.vline("space-4"))
            .child(
                Self::caption_at(label, self.theme, self.display_scale).text_color(caption_color),
            )
            .child(self.vline("space-4").flex_grow(1.0));
        #[cfg(all(test, target_os = "linux"))]
        let edge = edge.on_children_prepainted(move |_, _, cx| {
            tests::record_color("caption", caption_color, cx);
        });
        #[cfg(all(test, target_os = "linux"))]
        let edge = match label {
            "refined by" => {
                tests::observe_children(edge, &[("refined by", 0), ("refinement end", 2)])
            }
            "evidence" => {
                tests::observe_children(edge, &[("evidence edge", 0), ("evidence edge end", 2)])
            }
            _ => edge,
        };
        edge
    }

    /// One child of an org-chart rail: the top connector (two rail halves and a stub) over the
    /// content. Cells sit edge to edge, so the halves join into one rail from the first to the
    /// last center. A fixed `width` keeps rows of different tiers aligned column by column.
    fn rail_cell(
        &self,
        content: gpui::AnyElement,
        first: bool,
        last: bool,
        width: Option<gpui::Pixels>,
    ) -> gpui::Div {
        let scale = self.display_scale;
        let rail = graph_connector_color(self.theme);
        let half = |draw: bool| {
            let h = div().flex_1().h_full();
            if draw {
                h.border_t_1().border_color(rail)
            } else {
                h
            }
        };
        let connector = div()
            .flex()
            .w_full()
            .h(size_for("space-4", scale))
            .child(half(!first))
            .child(div().h_full().border_l_1().border_color(rail))
            .child(half(!last));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .map(|d| match width {
                Some(w) => d.w(w),
                None => d,
            })
            .child(connector)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .px(size_for("space-2", scale))
                    .child(content),
            )
    }

    fn rail_row(
        &self,
        items: Vec<gpui::AnyElement>,
        branch: Option<&Rc<EvidenceBranch>>,
    ) -> gpui::Div {
        let n = items.len();
        let row = div().flex().items_stretch().children(
            items
                .into_iter()
                .enumerate()
                .map(|(i, el)| self.rail_cell(el, i == 0, i + 1 == n, None)),
        );
        let branch = branch.cloned();
        row.on_children_prepainted(move |children, _, _cx| {
            if let Some(branch) = &branch {
                branch.evidence.set(children.first().copied());
            }
            #[cfg(all(test, target_os = "linux"))]
            tests::record_bounds("evidence", children[0], _cx);
        })
    }

    /// A row of the graph: depth caption in the left gutter, the cards in the content area.
    fn tier(&self, label: Option<gpui::Div>, railed: bool, content: gpui::Div) -> gpui::Div {
        let scale = self.display_scale;
        let lift = size_for("space-3", scale)
            + if railed {
                size_for("space-4", scale)
            } else {
                gpui::Pixels::ZERO
            };
        div()
            .flex()
            .w_full()
            .child(
                div()
                    .flex_none()
                    .w(size_for("space-8", scale) * 2.0)
                    .pt(lift)
                    .children(label),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow(1.0)
                    .flex_shrink_0()
                    .items_center()
                    .child(content),
            )
    }

    fn depth_label(&self, depth: usize) -> gpui::Div {
        let label = if depth == 0 {
            "L0 HLR".to_string()
        } else {
            format!("L{depth}")
        };
        Self::caption_at(label, self.theme, self.display_scale)
            .text_color(graph_caption_color(self.theme))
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
                .child(
                    Self::caption_at(format!("+{n} more"), theme, scale)
                        .text_color(graph_caption_color(theme)),
                )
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
        let canvas_bg = graph_canvas_bg(theme);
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
        let ancestor_total = ancestors.len();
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
        let links: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| n.kind != GraphNodeKind::Requirement)
            .collect();
        let evidence_branch =
            (!children.is_empty() && !links.is_empty()).then(|| Rc::new(EvidenceBranch::default()));
        let branch_gap = size_for("space-4", scale);

        let card_w = size_for("inspector-width", scale);
        let pad = size_for("space-2", scale);
        let cell_w = card_w + pad * 2.0;
        let parent_depth = ancestor_total;
        let focus_depth = ancestor_total + usize::from(!parents.is_empty());

        let mut canvas = div()
            .flex()
            .flex_col()
            .self_start()
            .min_w_full()
            .flex_none()
            .when(evidence_branch.is_some(), |d| d.pr(branch_gap));
        #[cfg(all(test, target_os = "linux"))]
        {
            canvas = canvas.on_children_prepainted(move |_, _, cx| {
                tests::record_color("canvas bg", canvas_bg, cx);
            });
        }

        if let Some(note) =
            self.more_note("refine-more-ancestors", ancestor_overflow, &focus.id, cx)
        {
            canvas = canvas.child(self.tier(None, false, div().child(note)));
        }
        for (ix, a) in ancestors.iter().enumerate() {
            let depth = ancestor_overflow + ix;
            if ix > 0 {
                canvas = canvas.child(self.tier(None, false, self.refine_edge("refines")));
            }
            canvas = canvas.child(self.tier(
                Some(self.depth_label(depth)),
                false,
                div().child(self.refine_card(a, Role::Ancestor, cx)),
            ));
        }
        if !ancestors.is_empty() {
            canvas = canvas.child(self.tier(None, false, self.refine_edge("refines")));
        }
        if !parents.is_empty() {
            let mut row = div().flex().gap(size_for("space-4", scale));
            for p in &parents {
                row = row.child(self.refine_card(p, Role::Ancestor, cx));
            }
            canvas = canvas
                .child(self.tier(Some(self.depth_label(parent_depth)), false, row))
                .child(self.tier(None, false, self.refine_edge("refines")));
        }

        // The focus card stays centered: the shorter side is padded with empty slots.
        let slots = left.len().max(right.len());
        let spacer = |n: usize| div().flex_none().w(cell_w * n as f32);
        let mut cards: Vec<gpui::AnyElement> = Vec::new();
        let focus_pos = left.len();
        for s in &left {
            cards.push(self.refine_card(s, Role::Sibling, cx).into_any_element());
        }
        let outgoing_edge = if !children.is_empty() {
            Some(self.refine_edge("refined by"))
        } else if !links.is_empty() {
            Some(self.refine_edge("evidence"))
        } else {
            None
        };
        let focus_body = div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .items_center()
            .child(self.refine_card(&focus, Role::Focus, cx))
            .children(outgoing_edge);
        #[cfg(all(test, target_os = "linux"))]
        let focus_body = tests::observe(focus_body, "focus card", 0);
        cards.push(focus_body.into_any_element());
        for s in &right {
            cards.push(self.refine_card(s, Role::Sibling, cx).into_any_element());
        }
        let n = cards.len();
        let focus_row = div()
            .flex()
            .items_stretch()
            .child(spacer(slots - left.len()))
            .children(cards.into_iter().enumerate().map(|(i, el)| {
                let width = (i != focus_pos).then_some(cell_w);
                if parents.is_empty() {
                    let cell = div().flex().justify_center().flex_none().px(pad);
                    match width {
                        Some(w) => cell.w(w).child(el),
                        None => cell.child(el),
                    }
                } else {
                    self.rail_cell(el, i == 0, i + 1 == n, width)
                }
            }))
            .child(spacer(slots - right.len()));
        #[cfg(all(test, target_os = "linux"))]
        let focus_row = tests::stretch_focus_row(focus_row, cx);
        let focus_label = self.depth_label(focus_depth).children(self.more_note(
            "refine-more-siblings",
            sibling_overflow,
            &focus.id,
            cx,
        ));
        let focus_tier = self.tier(Some(focus_label), !parents.is_empty(), focus_row);
        canvas = canvas.child(focus_tier);

        if let Some(branch) = evidence_branch.clone() {
            let junction = div().child(self.vline("space-4")).on_children_prepainted(
                move |children, _, _cx| {
                    branch.refinement.set(children.first().copied());
                    #[cfg(all(test, target_os = "linux"))]
                    tests::record_bounds("refinement end", children[0], _cx);
                },
            );
            canvas = canvas.child(self.tier(None, false, junction));
        }

        if !children.is_empty() {
            let shown: Vec<&ReportRequirement> = children.iter().take(max_children).collect();
            let grand: Vec<Vec<ReportRequirement>> = shown
                .iter()
                .map(|c| {
                    c.child_ids
                        .iter()
                        .filter_map(|id| self.model.requirement_by_id(id).cloned())
                        .collect()
                })
                .collect();
            let widths: Vec<gpui::Pixels> = grand
                .iter()
                .map(|g| cell_w * g.len().min(max_grandchildren).max(1) as f32)
                .collect();
            let count = shown.len();
            let mut child_cells = Vec::new();
            for (i, child) in shown.iter().enumerate() {
                let mut body = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .flex_1()
                    .child(self.refine_card(child, Role::Child, cx));
                if !grand[i].is_empty() {
                    body = body.child(
                        div()
                            .flex_1()
                            .border_l_1()
                            .border_color(graph_connector_color(theme)),
                    );
                }
                child_cells.push(self.rail_cell(
                    body.into_any_element(),
                    i == 0,
                    i + 1 == count,
                    Some(widths[i]),
                ));
            }
            let child_row = div().flex().items_stretch().children(child_cells);
            #[cfg(all(test, target_os = "linux"))]
            let child_row = tests::observe(child_row, "child rail", 0);
            canvas =
                canvas.child(self.tier(Some(self.depth_label(focus_depth + 1)), true, child_row));
            if let Some(note) = self.more_note(
                "refine-more-children",
                children.len().saturating_sub(max_children),
                &focus.id,
                cx,
            ) {
                canvas = canvas.child(self.tier(None, false, div().child(note)));
            }
            if grand.iter().any(|g| !g.is_empty()) {
                let mut columns = Vec::new();
                for (i, g) in grand.iter().enumerate() {
                    let mut column = div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .flex_none()
                        .w(widths[i]);
                    if !g.is_empty() {
                        let shown_g: Vec<_> = g.iter().take(max_grandchildren).collect();
                        let m = shown_g.len();
                        column = column.child(div().flex().children(
                            shown_g.into_iter().enumerate().map(|(j, gc)| {
                                self.rail_cell(
                                    self.refine_card(gc, Role::Grandchild, cx)
                                        .into_any_element(),
                                    j == 0,
                                    j + 1 == m,
                                    Some(cell_w),
                                )
                            }),
                        ));
                        column = column.children(self.more_note(
                            "refine-more-grandchildren",
                            g.len().saturating_sub(max_grandchildren),
                            &focus.id,
                            cx,
                        ));
                    }
                    columns.push(column);
                }
                canvas = canvas.child(self.tier(
                    Some(self.depth_label(focus_depth + 2)),
                    false,
                    div().flex().items_start().children(columns),
                ));
            }
        }

        if !links.is_empty() {
            let items = links
                .into_iter()
                .map(|n| {
                    let tag = match n.kind {
                        GraphNodeKind::Arch => "architecture",
                        GraphNodeKind::Impl => "implementation",
                        _ => "verification",
                    };
                    self.graph_node(n, tag, false, cx).into_any_element()
                })
                .collect();
            if evidence_branch.is_some() {
                canvas = canvas.child(div().h(branch_gap));
            }
            canvas = canvas.child(
                self.tier(
                    Some(
                        Self::caption_at("EVIDENCE", theme, scale)
                            .text_color(graph_caption_color(theme)),
                    ),
                    true,
                    self.rail_row(items, evidence_branch.as_ref()),
                ),
            );
        }

        if let Some(branch) = evidence_branch {
            let stroke = graph_connector_color(theme);
            canvas = canvas.child(
                gpui::canvas(
                    move |bounds, _, _| {
                        let junction = branch.refinement.get()?.center();
                        let evidence = branch.evidence.get()?;
                        let side = bounds.right() - branch_gap / 2.0;
                        let turn = evidence.top() - branch_gap / 2.0;
                        // Branch before the child rail and route around the descendant rows.
                        Some([
                            junction,
                            gpui::point(side, junction.y),
                            gpui::point(side, turn),
                            gpui::point(evidence.center().x, turn),
                            gpui::point(evidence.center().x, evidence.top()),
                        ])
                    },
                    move |_, points, window, _cx| {
                        if let Some(points) = points {
                            let mut path = gpui::PathBuilder::stroke(gpui::px(FOCUS_RING_PX * 0.5));
                            path.move_to(points[0]);
                            for &corner in &points[1..] {
                                path.line_to(corner);
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, stroke);
                                #[cfg(all(test, target_os = "linux"))]
                                tests::record_color("connector", stroke, _cx);
                                #[cfg(all(test, target_os = "linux"))]
                                tests::observe_evidence_path(&points, _cx);
                            }
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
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
                        .overflow_scroll()
                        .p(size_for("space-6", scale))
                        .bg(canvas_bg)
                        .child(self.animate_focus_change(canvas, &focus.id)),
                )
                .child(legend),
        )
    }
}
