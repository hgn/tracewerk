//! Find & Specify after reference 04: category tree, category header, filters, paged
//! requirement table and the selected requirement preview.

use gpui::{Context, FontWeight, SharedString, div, prelude::*, relative};
use gpui_kit::component::tag::Tag;

use tracewerk_core::CategoryBranch;
use tracewerk_core::LinkRole;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::model::{BrowseMode, WorkMode};
use tracewerk_gui::tokens::{ArtifactKind, DisplayScale, Theme};

use tracewerk_gui::model::SidePane;

use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

/// Counts of (healthy, partial, failed, other) verification states.
fn health_split(states: &std::collections::BTreeMap<String, usize>) -> [usize; 4] {
    let mut out = [0; 4];
    for (state, n) in states {
        let slot = match state.as_str() {
            "verified" => 0,
            "skipped" | "unverified" | "static_only" => 1,
            "failed" => 2,
            _ => 3,
        };
        out[slot] += n;
    }
    out
}

fn health_tone(state: &str) -> (&'static str, &'static str) {
    match state {
        "verified" => ("Verified", "covered"),
        "transitive" => ("Transitive", "covered"),
        "static_only" => ("Static only", "partial"),
        "skipped" => ("Skipped", "partial"),
        "unverified" => ("Unverified", "partial"),
        "failed" => ("Failed", "uncovered"),
        "waived" => ("Waived", "ink-muted"),
        "deprecated" => ("Deprecated", "ink-muted"),
        _ => ("Open", "ink-muted"),
    }
}

fn find_branch<'a>(branches: &'a [CategoryBranch], path: &str) -> Option<&'a CategoryBranch> {
    for b in branches {
        if b.path == path {
            return Some(b);
        }
        if let Some(found) = find_branch(&b.children, path) {
            return Some(found);
        }
    }
    None
}

impl TracewerkWindow {
    fn spec_tag(label: impl Into<SharedString>, tone: &str, active: bool, theme: Theme) -> Tag {
        let soft = match tone {
            "uncovered" => "uncovered-soft",
            "partial" => "partial-soft",
            "covered" => "covered-soft",
            "accent" => "accent-soft",
            _ => "bg-2",
        };
        let (bg, fg) = if active {
            (color(tone, theme), color("accent-ink", theme))
        } else {
            (color(soft, theme), color(tone, theme))
        };
        Tag::custom(bg, fg, color(tone, theme))
            .rounded_full()
            .child(label.into())
    }

    fn health_bar(split: [usize; 4], scale: DisplayScale, theme: Theme) -> gpui::Div {
        let total = split.iter().sum::<usize>().max(1) as f32;
        let mut bar = div()
            .flex()
            .flex_none()
            .w(size_for("space-8", scale) * 2.5)
            .h(size_for("space-1", scale))
            .rounded_full()
            .overflow_hidden()
            .bg(color("bg-3", theme));
        for (n, tone) in split
            .into_iter()
            .zip(["covered", "partial", "uncovered", "ink-faint"])
        {
            if n > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(n as f32 / total))
                        .bg(color(tone, theme)),
                );
            }
        }
        bar
    }

    fn spec_card(theme: Theme, scale: DisplayScale) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .p(size_for("space-4", scale))
            .gap(size_for("space-3", scale))
    }

    fn spec_tree_rows(
        &self,
        branches: &[CategoryBranch],
        depth: usize,
        cx: &mut Context<Self>,
        out: &mut Vec<gpui::AnyElement>,
    ) {
        let theme = self.theme;
        let scale = self.display_scale;
        let selected = self.model.selected_category().map(str::to_string);
        for branch in branches {
            let expanded = self.model.is_category_expanded(&branch.path);
            let is_selected = selected.as_deref() == Some(branch.path.as_str());
            let toggle_path = branch.path.clone();
            let select_path = branch.path.clone();
            let has_children = !branch.children.is_empty();
            let toggle = div()
                .id(SharedString::from(format!("cat-toggle-{}", branch.path)))
                .flex_none()
                .w(size_for("space-4", scale))
                .when(has_children, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.toggle_category_expanded(&toggle_path);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(Self::lucide_icon(
                            if expanded {
                                IconName::Collapse
                            } else {
                                IconName::Expand
                            },
                            "ink-muted",
                            theme,
                            scale,
                        ))
                });
            let sub = (depth == 0 && has_children).then(|| {
                let labels: Vec<&str> = branch
                    .children
                    .iter()
                    .take(3)
                    .map(|c| c.label.as_str())
                    .collect();
                let more = branch.children.len().saturating_sub(3);
                let mut text = labels.join(" · ");
                if more > 0 {
                    text.push_str(&format!(" ({more} more)"));
                }
                text
            });
            let row = div()
                .id(SharedString::from(format!("cat-branch-{}", branch.path)))
                .relative()
                .flex()
                .items_center()
                .gap(size_for("space-2", scale))
                .pl(size_for("space-2", scale) + size_for("space-4", scale) * depth as f32)
                .pr(size_for("space-3", scale))
                .py(size_for("space-2", scale))
                .rounded(size("radius-sm"))
                .cursor_pointer()
                .when(is_selected, |d| d.bg(color("accent-soft", theme)))
                .when(!is_selected, |d| d.hover(|s| s.bg(color("bg-2", theme))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.select_category(Some(&select_path));
                    if !this.model.is_category_expanded(&select_path) {
                        this.model.expand_category(&select_path);
                    }
                    cx.notify();
                }))
                .when(is_selected, |d| {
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
                .child(toggle)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            Self::text(TextRole::Ui, branch.label.clone())
                                .truncate()
                                .when(depth == 0 || is_selected, |d| {
                                    d.font_weight(FontWeight::SEMIBOLD)
                                })
                                .text_color(if is_selected {
                                    color("accent", theme)
                                } else {
                                    color("ink", theme)
                                }),
                        )
                        .children(sub.map(|s| Self::caption_at(s, theme, scale).truncate())),
                )
                .child(
                    Self::text(TextRole::Id, branch.member_count.to_string())
                        .text_size(size_for("caption", scale))
                        .text_color(color("ink-muted", theme)),
                )
                .child(Self::health_bar(
                    health_split(&branch.verification_states),
                    scale,
                    theme,
                ))
                .into_any_element();
            out.push(row);
            if expanded && has_children {
                self.spec_tree_rows(&branch.children, depth + 1, cx, out);
            }
        }
    }

    /// Left category tree for Find & Specify, replacing the narrow explorer list.
    pub(super) fn specify_category_tree(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let branches = self.model.category_branches();
        let total = self.model.requirements().len();
        let mut root_states = std::collections::BTreeMap::new();
        for req in self.model.requirements() {
            *root_states
                .entry(req.verification_state.label().to_string())
                .or_insert(0) += 1;
        }
        let root_selected = self.model.selected_category().is_none();
        let mut rows = Vec::new();
        self.spec_tree_rows(&branches, 0, cx, &mut rows);
        let mode_toggle =
            |id: &'static str, label: &'static str, mode: BrowseMode, cx: &mut Context<Self>| {
                let active = self.model.browse_mode() == mode;
                div()
                    .id(id)
                    .px(size_for("space-3", scale))
                    .py(size_for("space-1", scale))
                    .rounded(size("radius-sm"))
                    .cursor_pointer()
                    .when(active, |d| {
                        d.bg(color("bg-0", theme))
                            .border_1()
                            .border_color(color("line", theme))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |d| d.text_color(color("ink-muted", theme)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_browse_mode(mode);
                        cx.notify();
                    }))
                    .child(label)
            };
        let legend = [
            ArtifactKind::Hlr,
            ArtifactKind::Req,
            ArtifactKind::Arch,
            ArtifactKind::Impl,
            ArtifactKind::Ver,
        ]
        .into_iter()
        .map(|k| {
            div()
                .flex()
                .items_center()
                .gap(size_for("space-1", scale))
                .child(
                    div()
                        .size(size_for("space-2", scale))
                        .rounded_full()
                        .bg(kind_color(k, theme)),
                )
                .child(Self::caption_at(k.label(), theme, scale))
        })
        .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .relative()
            .map(
                |d| match self.model.pane_width_override(SidePane::Explorer) {
                    Some(_) => d.w(gpui::px(self.model.layout().explorer_width)),
                    None => d
                        .w(relative(0.24))
                        .min_w(size_for("inspector-width", scale)),
                },
            )
            .border_r_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(size_for("space-3", scale))
                    .p(size_for("space-4", scale))
                    .border_b_1()
                    .border_color(color("line", theme))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(size_for("space-2", scale))
                            .child(
                                Self::text(TextRole::Ui, "Categories")
                                    .text_size(size_for("title", scale))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(Self::caption_at(format!("{total} items"), theme, scale))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .flex()
                                    .gap(size_for("space-1", scale))
                                    .p(size_for("space-1", scale))
                                    .rounded(size("radius-md"))
                                    .bg(color("bg-2", theme))
                                    .child(mode_toggle(
                                        "browse-mode-categories",
                                        "Categories",
                                        BrowseMode::Categories,
                                        cx,
                                    ))
                                    .child(mode_toggle(
                                        "browse-mode-refinements",
                                        "Refinements",
                                        BrowseMode::Refinements,
                                        cx,
                                    )),
                            ),
                    )
                    .child(Self::caption_at(
                        "Category path is browse-only (no effect on REF coverage)",
                        theme,
                        scale,
                    )),
            )
            .child(
                div()
                    .id("category-tree-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(size_for("space-1", scale))
                    .p(size_for("space-3", scale))
                    .child(
                        div()
                            .id("cat-branch-all")
                            .flex()
                            .items_center()
                            .gap(size_for("space-2", scale))
                            .px(size_for("space-3", scale))
                            .py(size_for("space-2", scale))
                            .rounded(size("radius-sm"))
                            .cursor_pointer()
                            .bg(if root_selected {
                                color("accent-soft", theme)
                            } else {
                                color("bg-1", theme)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.select_category(None);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("All Requirements"),
                            )
                            .child(
                                Self::text(TextRole::Id, total.to_string())
                                    .text_size(size_for("caption", scale))
                                    .text_color(color("ink-muted", theme)),
                            )
                            .child(Self::health_bar(health_split(&root_states), scale, theme)),
                    )
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(size_for("space-4", scale))
                    .px(size_for("space-4", scale))
                    .py(size_for("space-3", scale))
                    .border_t_1()
                    .border_color(color("line", theme))
                    .children(legend),
            )
            .child(Self::pane_resize_handle(
                SidePane::Explorer,
                theme,
                scale,
                cx,
            ))
    }

    fn specify_header_card(
        &self,
        branches: &[CategoryBranch],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let total = self.model.requirements().len();
        let selected = self.model.selected_category().map(str::to_string);
        let mut crumbs = vec![format!("All Requirements ({total})")];
        let mut titles = Vec::new();
        let mut states = std::collections::BTreeMap::new();
        if let Some(path) = selected.as_deref() {
            let parts: Vec<&str> = path.split(':').collect();
            for i in 0..parts.len() {
                let prefix = parts[..=i].join(":");
                if let Some(b) = find_branch(branches, &prefix) {
                    crumbs.push(format!("{} ({})", b.label, b.member_count));
                    titles.push(b.label.clone());
                    if prefix == path {
                        states = b.verification_states.clone();
                    }
                }
            }
        } else {
            for req in self.model.requirements() {
                *states
                    .entry(req.verification_state.label().to_string())
                    .or_insert(0) += 1;
            }
            titles.push("All Requirements".to_string());
        }
        let split = health_split(&states);
        let members = split.iter().sum::<usize>();
        let pct = if members == 0 {
            0.0
        } else {
            split[0] as f64 * 100.0 / members as f64
        };
        let new_id_path = selected.clone();
        Self::spec_card(theme, scale)
            .child(Self::caption_at(crumbs.join(" › "), theme, scale))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-4", scale))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(size_for("space-1", scale))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(size_for("space-3", scale))
                                    .child(
                                        Self::text(TextRole::Ui, titles.join(" › "))
                                            .text_size(size_for("display", scale))
                                            .line_height(line_height_for("display", scale))
                                            .font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .children(selected.as_ref().map(|p| {
                                        Self::text(TextRole::Id, p.clone())
                                            .text_size(size_for("caption", scale))
                                            .text_color(color("accent", theme))
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(size_for("space-3", scale))
                                    .child(
                                        Self::caption_at(
                                            format!("● {} Verified ({pct:.1}%)", split[0]),
                                            theme,
                                            scale,
                                        )
                                        .text_color(color("covered", theme)),
                                    )
                                    .child(
                                        Self::caption_at(
                                            format!(
                                                "◐ {} Skipped, static only or unverified",
                                                split[1]
                                            ),
                                            theme,
                                            scale,
                                        )
                                        .text_color(color("partial", theme)),
                                    )
                                    .child(
                                        Self::caption_at(
                                            format!("× {} Failed", split[2]),
                                            theme,
                                            scale,
                                        )
                                        .text_color(color("uncovered", theme)),
                                    ),
                            ),
                    )
                    .child(
                        Self::health_bar(split, scale, theme)
                            .w(size_for("inspector-width", scale) * 0.6),
                    )
                    .children(new_id_path.map(|path| {
                        Self::toolbar_button_at(
                            SharedString::from(format!("cat-new-id-{path}")),
                            None,
                            "+ New ID in this category",
                            true,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                let _ = this.model.open_new_id_for_category(&path);
                                this.draft_title_focus.focus(window, cx);
                                cx.notify();
                            },
                        ))
                    })),
            )
    }

    fn specify_filter_card(&self, states_total: usize, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let desc_active = self.model.category_include_descendants();
        let active_health = self.model.category_health_filter().map(str::to_string);
        let active_kind = self.model.category_kind_filter().map(str::to_string);
        let page_size = self.model.category_table_page_size();
        let mut health = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-2", scale))
            .child(Self::caption_at("HEALTH:", theme, scale).font_weight(FontWeight::SEMIBOLD));
        for (label, value, tone) in [
            ("All", None, "accent"),
            ("Verified", Some("verified"), "covered"),
            ("Passed", Some("passed"), "covered"),
            ("Skipped", Some("skipped"), "partial"),
            ("Failed", Some("failed"), "uncovered"),
            ("Uncovered", Some("uncovered"), "uncovered"),
            ("Unverified", Some("unverified"), "partial"),
            ("Static only", Some("static_only"), "partial"),
            ("Transitive", Some("transitive"), "covered"),
        ] {
            let is_active = active_health.as_deref() == value;
            let next = if is_active { None } else { value };
            health = health.child(
                div()
                    .id(SharedString::from(format!("cat-health-{label}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_category_health_filter(next);
                        cx.notify();
                    }))
                    .child(Self::spec_tag(label, tone, is_active, theme)),
            );
        }
        health = health
            .child(div().w(size_for("space-4", scale)))
            .child(Self::caption_at("KIND:", theme, scale).font_weight(FontWeight::SEMIBOLD));
        for (label, value, kind) in [
            ("HLR", Some("HLR"), ArtifactKind::Hlr),
            ("REQ", Some("REQ"), ArtifactKind::Req),
        ] {
            let is_active = active_kind.as_deref() == value;
            let next = if is_active { None } else { value };
            let fg = kind_color(kind, theme);
            health = health.child(
                div()
                    .id(SharedString::from(format!("cat-kind-{label}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_category_kind_filter(next);
                        cx.notify();
                    }))
                    .child(
                        Tag::custom(
                            if is_active { fg } else { color("bg-0", theme) },
                            if is_active {
                                color("accent-ink", theme)
                            } else {
                                fg
                            },
                            fg,
                        )
                        .rounded_full()
                        .child(if is_active {
                            format!("✓ {label}")
                        } else {
                            label.to_string()
                        }),
                    ),
            );
        }
        health = health.child(div().flex_1()).child(Self::caption_at(
            format!("Paged view ({page_size} / page) · {states_total} in branch"),
            theme,
            scale,
        ));
        Self::spec_card(theme, scale)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-3", scale))
                    .child(self.category_search_box(cx, theme))
                    .child(
                        div()
                            .id("cat-descendants-toggle")
                            .flex()
                            .items_center()
                            .gap(size_for("space-2", scale))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.model.set_category_include_descendants(!desc_active);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(size_for("space-4", scale))
                                    .rounded(size("radius-sm"))
                                    .border_1()
                                    .border_color(color("accent", theme))
                                    .when(desc_active, |d| {
                                        d.bg(color("accent", theme))
                                            .text_color(color("accent-ink", theme))
                                            .child("✓")
                                    }),
                            )
                            .child("Include descendants"),
                    )
                    .child(
                        Self::toolbar_button_at(
                            "cat-clear-filters",
                            None,
                            "Clear filters",
                            false,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.set_category_health_filter(None);
                            this.model.set_category_kind_filter(None);
                            this.model.set_category_search("");
                            cx.notify();
                        })),
                    ),
            )
            .child(health)
    }

    fn evidence_chip(
        kind: ArtifactKind,
        mark: &'static str,
        tone: &str,
        scale: DisplayScale,
        theme: Theme,
    ) -> gpui::Div {
        let fg = kind_color(kind, theme);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-1", scale))
            .px(size_for("space-2", scale))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(color("line", theme))
            .text_size(size_for("caption", scale))
            .child(Self::text(TextRole::Id, kind.label()).text_color(fg))
            .child(div().text_color(color(tone, theme)).child(mark))
    }

    fn specify_table(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let view = self.model.category_view();
        let selected_id = self.model.selected_id().map(str::to_string);
        let page = view.page.max(1);
        let page_size = view.page_size.max(1);
        let total_pages = view.total_rows.max(1).div_ceil(page_size);
        let col = |w: f32| {
            div()
                .flex_none()
                .w(size_for("space-8", scale) * w)
                .min_w_0()
        };
        let header = div()
            .flex()
            .items_center()
            .gap(size_for("space-3", scale))
            .px(size_for("space-4", scale))
            .py(size_for("space-2", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .children(
                [
                    ("KIND", Some(2.0)),
                    ("REQUIREMENT TITLE & CATEGORY", None),
                    ("TRACEWERK ID", Some(5.0)),
                    ("LINKED EVIDENCE", Some(6.5)),
                    ("HEALTH", Some(3.5)),
                    ("SOURCE LOCATION", Some(6.0)),
                    ("ACTION", Some(2.5)),
                ]
                .into_iter()
                .map(|(label, w)| {
                    let cell = match w {
                        Some(w) => col(w),
                        None => div().flex_1().min_w_0(),
                    };
                    cell.child(
                        Self::caption_at(label, theme, scale).font_weight(FontWeight::SEMIBOLD),
                    )
                }),
            );
        let mut table = div()
            .flex()
            .flex_col()
            .rounded(size("radius-md"))
            .border_1()
            .border_color(color("line", theme))
            .bg(color("bg-0", theme))
            .overflow_hidden()
            .child(header);
        for row in &view.rows {
            let is_selected = selected_id.as_deref() == Some(row.id.as_str());
            let req = self.model.requirement_by_id(&row.id);
            let (state_label, tone) = health_tone(row.verification_state.label());
            let mark = |has: bool| {
                if has {
                    ("●", "covered")
                } else {
                    ("–", "ink-faint")
                }
            };
            let (arch_mark, arch_tone) = mark(req.is_some_and(|r| !r.arch_links.is_empty()));
            let (impl_mark, impl_tone) = mark(req.is_some_and(|r| !r.impl_links.is_empty()));
            let (ver_mark, ver_tone) = match req {
                Some(r) if r.ver_tests.iter().any(|t| t.outcome == "failed") => ("×", "uncovered"),
                Some(r) if r.ver_tests.iter().any(|t| t.outcome == "skipped") => ("◐", "partial"),
                Some(r) if !r.ver_tests.is_empty() || !r.ver_static_links.is_empty() => {
                    ("●", "covered")
                }
                _ => ("–", "ink-faint"),
            };
            let sub = match (req.and_then(|r| r.parent_ids.first()), row.group.as_ref()) {
                (Some(parent), _) => format!("Parent: {parent}"),
                (None, Some(group)) => group.clone(),
                (None, None) => String::new(),
            };
            let select_id = row.id.clone();
            let trace_id = row.id.clone();
            let fix = tone == "uncovered";
            let kind = if row.kind.eq_ignore_ascii_case("hlr") {
                ArtifactKind::Hlr
            } else {
                ArtifactKind::Req
            };
            table = table.child(
                div()
                    .id(SharedString::from(format!("cat-row-{}", row.id)))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(size_for("space-3", scale))
                    .px(size_for("space-4", scale))
                    .py(size_for("space-2", scale))
                    .border_b_1()
                    .border_color(color("line", theme))
                    .cursor_pointer()
                    .when(is_selected, |d| d.bg(color("accent-soft", theme)))
                    .when(!is_selected, |d| d.hover(|s| s.bg(color("bg-1", theme))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.select(&select_id);
                        cx.notify();
                    }))
                    .when(is_selected, |d| {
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
                    .child(col(2.0).child(Self::kind_chip_at(kind, "bg-0", theme, scale)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Self::text(TextRole::Ui, row.title.clone())
                                    .truncate()
                                    .when(is_selected, |d| d.font_weight(FontWeight::SEMIBOLD)),
                            )
                            .when(!sub.is_empty(), |d| {
                                d.child(Self::caption_at(sub, theme, scale).truncate())
                            }),
                    )
                    .child(
                        col(5.0).child(
                            Self::text(TextRole::Id, row.id.clone())
                                .text_size(size_for("caption", scale)),
                        ),
                    )
                    .child(
                        col(6.5).child(
                            div()
                                .flex()
                                .gap(size_for("space-1", scale))
                                .child(Self::evidence_chip(
                                    ArtifactKind::Arch,
                                    arch_mark,
                                    arch_tone,
                                    scale,
                                    theme,
                                ))
                                .child(Self::evidence_chip(
                                    ArtifactKind::Impl,
                                    impl_mark,
                                    impl_tone,
                                    scale,
                                    theme,
                                ))
                                .child(Self::evidence_chip(
                                    ArtifactKind::Ver,
                                    ver_mark,
                                    ver_tone,
                                    scale,
                                    theme,
                                )),
                        ),
                    )
                    .child(col(3.5).child(Self::spec_tag(state_label, tone, false, theme)))
                    .child(
                        col(6.0).child(
                            Self::text(TextRole::Path, format!("{}:{}", row.file, row.line))
                                .truncate()
                                .text_size(size_for("caption", scale))
                                .text_color(color("accent", theme)),
                        ),
                    )
                    .child(
                        col(2.5).child(
                            div()
                                .id(SharedString::from(format!("cat-trace-{}", row.id)))
                                .cursor_pointer()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if tone == "uncovered" {
                                    color("uncovered", theme)
                                } else {
                                    color("accent", theme)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.model.select(&trace_id);
                                    this.model.open_work_mode(if fix {
                                        WorkMode::Repair
                                    } else {
                                        WorkMode::Trace
                                    });
                                    cx.stop_propagation();
                                    cx.notify();
                                }))
                                .child(if tone == "uncovered" {
                                    "Fix →"
                                } else {
                                    "Trace →"
                                }),
                        ),
                    ),
            );
        }
        if view.rows.is_empty() {
            table = table.child(div().p(size_for("space-6", scale)).child(Self::caption_at(
                "No requirements match the filters.",
                theme,
                scale,
            )));
        }
        let first = if view.total_rows == 0 {
            0
        } else {
            (page - 1) * page_size + 1
        };
        let last = (page * page_size).min(view.total_rows);
        let scope = self
            .model
            .selected_category()
            .unwrap_or("all requirements")
            .to_string();
        let page_button = |id: SharedString,
                           label: String,
                           active: bool,
                           target: Option<usize>,
                           cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .min_w(size_for("row-height", scale))
                .h(size_for("row-height", scale))
                .px(size_for("space-2", scale))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(if active {
                    color("accent", theme)
                } else {
                    color("line", theme)
                })
                .bg(if active {
                    color("accent", theme)
                } else {
                    color("bg-0", theme)
                })
                .text_color(if active {
                    color("accent-ink", theme)
                } else if target.is_some() {
                    color("ink", theme)
                } else {
                    color("ink-faint", theme)
                })
                .when_some(target, |d, p| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.set_category_table_page(p);
                            cx.notify();
                        }))
                })
                .child(label)
        };
        let mut pager = div().flex().items_center().gap(size_for("space-1", scale));
        for size_opt in [10usize, 25, 50] {
            pager = pager.child(
                div()
                    .id(SharedString::from(format!("cat-pagesize-{size_opt}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_category_table_page_size(size_opt);
                        cx.notify();
                    }))
                    .child(Self::spec_tag(
                        format!("{size_opt} / pg"),
                        "accent",
                        page_size == size_opt,
                        theme,
                    )),
            );
        }
        pager = pager.child(div().w(size_for("space-4", scale)));
        pager = pager.child(page_button(
            "cat-page-prev".into(),
            "‹".into(),
            false,
            (page > 1).then(|| page - 1),
            cx,
        ));
        let mut shown: Vec<usize> = (1..=total_pages.min(3)).collect();
        if page > 3 && page < total_pages {
            shown.push(page);
        }
        if total_pages > 3 {
            shown.push(total_pages);
        }
        shown.dedup();
        let mut prev = 0;
        for p in shown {
            if p > prev + 1 {
                pager = pager.child(Self::caption_at("…", theme, scale));
            }
            pager = pager.child(page_button(
                SharedString::from(format!("cat-page-{p}")),
                p.to_string(),
                p == page,
                (p != page).then_some(p),
                cx,
            ));
            prev = p;
        }
        pager = pager.child(page_button(
            "cat-page-next".into(),
            "›".into(),
            false,
            (page < total_pages).then_some(page + 1),
            cx,
        ));
        table.child(
            div()
                .flex()
                .items_center()
                .gap(size_for("space-3", scale))
                .px(size_for("space-4", scale))
                .py(size_for("space-3", scale))
                .child(
                    Self::caption_at(
                        format!("Showing {first}–{last} of {} in {scope}", view.total_rows),
                        theme,
                        scale,
                    )
                    .flex_1(),
                )
                .child(pager),
        )
    }

    fn specify_preview(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let scale = self.display_scale;
        let req = self.model.selected_requirement()?;
        let parent = req.parent_ids.first().cloned();
        let last_run = req
            .ver_tests
            .first()
            .map(|t| format!("{}::{} ({})", t.classname, t.name, t.outcome));
        let mut facts = vec![format!("Source: {}:{}", req.file, req.line)];
        if let Some(p) = parent {
            facts.insert(0, format!("Parent: {p}"));
        }
        if let Some(run) = last_run {
            facts.push(format!("Last run: {run}"));
        }
        let note = req.note.clone();
        Some(
            Self::spec_card(theme, scale)
                .relative()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(size_for("space-1", scale))
                        .bg(color("accent", theme)),
                )
                .child(
                    Self::caption_at(
                        "SELECTED REQUIREMENT PREVIEW · PRESERVED ACROSS BACK & RELOAD",
                        theme,
                        scale,
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(size_for("space-3", scale))
                        .child(
                            Self::text(TextRole::Ui, req.title.clone())
                                .text_size(size_for("title", scale))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            Self::text(TextRole::Id, format!("TW:DEF:{}", req.id))
                                .text_size(size_for("caption", scale))
                                .text_color(color("accent", theme)),
                        ),
                )
                .when(!note.is_empty(), |d| {
                    d.child(Self::text(TextRole::Ui, note))
                })
                .child(Self::caption_at(facts.join(" · "), theme, scale))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(size_for("space-2", scale))
                        .child(
                            Self::toolbar_button_at(
                                "cat-preview-open-trace",
                                None,
                                "Open Layered Trace →",
                                true,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.open_work_mode(WorkMode::Trace);
                                cx.notify();
                            })),
                        )
                        .child(
                            Self::toolbar_button_at(
                                "cat-preview-copy-link",
                                None,
                                "Copy Typed Link",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(
                                cx.listener(|this, _, _, cx| this.copy_link(LinkRole::Ref, cx)),
                            ),
                        )
                        .child(
                            Self::toolbar_button_at(
                                "cat-preview-trace",
                                None,
                                "Show refinements",
                                false,
                                true,
                                theme,
                                scale,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.trace_selected();
                                cx.notify();
                            })),
                        ),
                ),
        )
    }

    /// Center pane of Find & Specify while browsing by category.
    pub(super) fn specify_center_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let branches = self.model.category_branches();
        let in_branch = self.model.category_view().total_rows;
        div().flex().flex_1().min_w_0().min_h_0().child(
            div()
                .id("specify-center")
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .gap(size_for("space-4", scale))
                .p(size_for("space-4", scale))
                .bg(color("bg-1", theme))
                .text_size(size_for("body", scale))
                .line_height(line_height_for("body", scale))
                .child(self.specify_header_card(&branches, cx))
                .child(self.specify_filter_card(in_branch, cx))
                .child(self.specify_table(cx))
                .children(self.specify_preview(cx)),
        )
    }
}
