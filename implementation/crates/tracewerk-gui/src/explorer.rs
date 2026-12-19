use gpui::{
    Context, FontWeight, IntoElement, MouseButton, SharedString, div, prelude::*, uniform_list,
};

use tracewerk_core::CategoryBranch;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::layout::{self, LayoutMetrics};
use tracewerk_gui::model::{ActiveView, BrowseMode};
use tracewerk_gui::tokens::Theme;

use super::{TracewerkWindow, color, line_height_for, size, size_for};

impl TracewerkWindow {
    pub(super) fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let row_count = self.model.visible_row_count();
        uniform_list(
            "requirement-list",
            row_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let theme = this.theme;
                let scale = this.display_scale;
                let selected = this.model.selected_id().map(str::to_string);
                let first_index = range.start;
                this.model
                    .visible_rows_in_range(range)
                    .into_iter()
                    .enumerate()
                    .map(|(offset, row)| {
                        // GPUI state belongs to this occurrence in the list.
                        let index = first_index + offset;
                        let element_key = format!("{index}-{}", row.id);
                        let row_id = row.id.clone();
                        let toggle_id = row.id.clone();
                        let hover_id = row.id.clone();
                        let is_selected = selected.as_deref() == Some(row.id.as_str());
                        let toggle = if row.has_children {
                            let icon = if this.model.is_collapsed(&row.id) {
                                IconName::Expand
                            } else {
                                IconName::Collapse
                            };
                            div()
                                .id(SharedString::from(format!("toggle-{element_key}")))
                                .flex_none()
                                .px(size_for("space-1", scale))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.model.toggle_collapsed(&toggle_id);
                                    cx.stop_propagation();
                                    cx.notify();
                                }))
                                .child(Self::lucide_icon(icon, "ink-muted", theme, scale))
                                .into_any_element()
                        } else {
                            // An invisible toggle keeps a leaf exactly one level right of its parent.
                            div()
                                .flex_none()
                                .px(size_for("space-1", scale))
                                .opacity(0.0)
                                .child(Self::lucide_icon(
                                    IconName::Collapse,
                                    "ink-muted",
                                    theme,
                                    scale,
                                ))
                                .into_any_element()
                        };
                        layout::tree_row_for(
                            SharedString::from(format!("row-{element_key}")),
                            scale,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.select(&row_id);
                            cx.notify();
                        }))
                        .on_hover(cx.listener(move |this, hovered: &bool, _, _cx| {
                            if *hovered {
                                this.model.set_hovered_tree_row(Some(hover_id.clone()));
                            } else if this.model.hovered_tree_row() == Some(hover_id.as_str()) {
                                this.model.set_hovered_tree_row(None);
                            }
                        }))
                        .cursor_pointer()
                        .rounded(size("radius-sm"))
                        .bg(if is_selected {
                            color("accent-soft", theme)
                        } else {
                            color("bg-1", theme)
                        })
                        .hover(move |s| s.bg(color("bg-2", theme)))
                        .pl(size_for("space-2", scale)
                            + size_for("space-4", scale) * row.depth as f32)
                        .pr(size_for("space-2", scale))
                        .text_size(size_for("body", scale))
                        .line_height(line_height_for("body", scale))
                        .child(toggle)
                        .child(Self::kind_chip_at(
                            row.artifact_kind,
                            if is_selected { "accent-soft" } else { "bg-1" },
                            theme,
                            scale,
                        ))
                        .child(
                            Self::text(TextRole::Ui, row.title)
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(if is_selected {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                }),
                        )
                        .children(
                            row.draft_label.map(|label| {
                                Self::badge_at(label, "ink-muted", "bg-3", theme, scale)
                            }),
                        )
                        .child(Self::coverage_badge_at(row.covered, theme, scale).flex_none())
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.tree_scroll)
        .flex_1()
        .min_h_0()
        .px(size("space-1"))
        .py(size("space-1"))
    }

    fn category_branch_rows(
        &self,
        branches: &[CategoryBranch],
        depth: usize,
        theme: Theme,
        cx: &mut Context<Self>,
        out: &mut Vec<gpui::AnyElement>,
    ) {
        let selected = self.model.selected_category().map(str::to_string);
        let scale = self.display_scale;
        for branch in branches {
            let expanded = self.model.is_category_expanded(&branch.path);
            let is_selected = selected.as_deref() == Some(branch.path.as_str());
            let toggle_path = branch.path.clone();
            let select_path = branch.path.clone();
            let has_children = !branch.children.is_empty();
            let toggle = if has_children {
                let icon = if expanded {
                    IconName::Collapse
                } else {
                    IconName::Expand
                };
                div()
                    .id(SharedString::from(format!("cat-toggle-{}", branch.path)))
                    .flex_none()
                    .px(size_for("space-1", scale))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.toggle_category_expanded(&toggle_path);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(Self::lucide_icon(icon, "ink-muted", theme, scale))
                    .into_any_element()
            } else {
                div()
                    .w(size_for("space-3", scale))
                    .flex_none()
                    .into_any_element()
            };

            let cat_new_id_path = branch.path.clone();
            let row = div()
                .id(SharedString::from(format!("cat-branch-{}", branch.path)))
                .flex()
                .items_center()
                .gap(size("space-1"))
                .pl(size("space-2") + size("space-3") * depth as f32)
                .pr(size("space-2"))
                .py(size("space-1"))
                .rounded(size("radius-sm"))
                .cursor_pointer()
                .bg(if is_selected {
                    color("accent-soft", theme)
                } else {
                    color("bg-1", theme)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.select_category(Some(&select_path));
                    cx.notify();
                }))
                .child(toggle)
                .child(
                    Self::text(TextRole::Ui, branch.label.clone())
                        .flex_1()
                        .min_w_0(),
                )
                .child(
                    Self::toolbar_button(
                        SharedString::from(format!("cat-new-id-{}", branch.path)),
                        "New ID",
                        false,
                        true,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let _ = this.model.open_new_id_for_category(&cat_new_id_path);
                        this.draft_title_focus.focus(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    })),
                )
                .child(Self::badge(
                    format!("{}", branch.member_count),
                    "ink-muted",
                    "bg-2",
                    theme,
                ))
                .into_any_element();
            out.push(row);
            if expanded && has_children {
                self.category_branch_rows(&branch.children, depth + 1, theme, cx, out);
            }
        }
    }

    fn tree_search_box(&self, cx: &mut Context<Self>, theme: Theme) -> impl IntoElement {
        let text = self.model.search().to_string();
        let empty = text.is_empty();
        let shown = if empty {
            "Filter tree by ID or title (Ctrl+F)".to_string()
        } else {
            text
        };
        let ink = if empty { "ink-faint" } else { "ink" };
        let scale = self.display_scale;
        div()
            .id("tree-search")
            .track_focus(&self.search_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.search_focus.focus(window, cx);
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
                let mut text = this.model.search().to_string();
                if event.keystroke.key == "backspace" {
                    text.pop();
                } else if let Some(input) = &event.keystroke.key_char {
                    text.push_str(input);
                } else {
                    return;
                }
                this.model.set_search(&text);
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
                div()
                    .id("tree-clear-search")
                    .cursor_pointer()
                    .px(size_for("space-1", scale))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_search("");
                        cx.notify();
                    }))
                    .child(Self::badge_at("Clear", "ink-muted", "bg-2", theme, scale))
            }))
    }

    pub(super) fn category_search_box(
        &self,
        cx: &mut Context<Self>,
        theme: Theme,
    ) -> impl IntoElement {
        let scale = self.display_scale;
        let text = self.model.category_search().to_string();
        let empty = text.is_empty();
        let shown = if empty {
            "Search titles, OPS code, or IDs in this category".to_string()
        } else {
            text
        };
        let ink = if empty { "ink-faint" } else { "ink" };
        div()
            .id("cat-search")
            .track_focus(&self.category_search_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.category_search_focus.focus(window, cx);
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
                let mut text = this.model.category_search().to_string();
                if event.keystroke.key == "backspace" {
                    text.pop();
                } else if let Some(input) = &event.keystroke.key_char {
                    text.push_str(input);
                } else {
                    return;
                }
                this.model.set_category_search(&text);
                cx.stop_propagation();
                cx.notify();
            }))
            .flex()
            .flex_1()
            .min_w(size_for("explorer-width", scale) * 0.5)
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
                    .px(size_for("space-3", scale))
                    .text_color(color(ink, theme))
                    .truncate()
                    .child(shown),
            )
            .children((!empty).then(|| {
                div()
                    .id("cat-clear-search")
                    .cursor_pointer()
                    .px(size("space-1"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_category_search("");
                        cx.notify();
                    }))
                    .child(Self::badge("Clear", "ink-muted", "bg-2", theme))
            }))
    }

    fn category_view_panel(&self, cx: &mut Context<Self>, theme: Theme) -> gpui::Div {
        let nav_branches = self.model.category_branches();
        let view = self.model.category_view();
        let mut branch_elems = Vec::new();
        self.category_branch_rows(&nav_branches, 0, theme, cx, &mut branch_elems);

        let desc_active = self.model.category_include_descendants();
        let active_health = self.model.category_health_filter().map(str::to_string);
        let active_kind = self.model.category_kind_filter().map(str::to_string);
        let page = self.model.category_table_page();
        let page_size = self.model.category_table_page_size();
        let total_pages = view.total_rows.max(1).div_ceil(page_size.max(1));
        let selected_id = self.model.selected_id().map(str::to_string);

        let scale = self.display_scale;
        let table_rows: Vec<_> = view
            .rows
            .iter()
            .map(|row| {
                let row_id = row.id.clone();
                let is_selected = selected_id.as_deref() == Some(row.id.as_str());
                layout::tree_row_for(SharedString::from(format!("cat-row-{}", row.id)), scale)
                    .cursor_pointer()
                    .rounded(size("radius-sm"))
                    .bg(if is_selected {
                        color("accent-soft", theme)
                    } else {
                        color("bg-1", theme)
                    })
                    .px(size_for("space-2", scale))
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.select(&row_id);
                        cx.notify();
                    }))
                    .child(Self::badge_at(
                        row.kind.clone(),
                        "ink-muted",
                        "bg-2",
                        theme,
                        scale,
                    ))
                    .child(
                        Self::text(TextRole::Ui, row.title.clone())
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(Self::coverage_badge_at(row.covered, theme, scale))
            })
            .collect();

        let preview = self.model.selected_requirement().map(|req| {
            div()
                .flex()
                .items_center()
                .gap(size("space-2"))
                .px(size("space-2"))
                .py(size("space-1"))
                .border_t_1()
                .border_color(color("line", theme))
                .bg(color("bg-2", theme))
                .child(Self::text(TextRole::Id, req.id.clone()))
                .child(
                    Self::text(TextRole::Ui, req.title.clone())
                        .flex_1()
                        .min_w_0(),
                )
                .child(
                    div()
                        .id("cat-preview-trace")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.trace_selected();
                            cx.notify();
                        }))
                        .child(Self::badge("Trace", "ink", "accent-soft", theme)),
                )
        });

        let health_chips = [
            ("All", None),
            ("Uncovered", Some("uncovered")),
            ("Verified", Some("verified")),
            ("Passed", Some("passed")),
            ("Failed", Some("failed")),
            ("Skipped", Some("skipped")),
            ("Static only", Some("static_only")),
            ("Unverified", Some("unverified")),
            ("Transitive", Some("transitive")),
        ]
        .into_iter()
        .map(|(label, value)| {
            let is_active = active_health.as_deref() == value;
            let next_value = if is_active { None } else { value };
            div()
                .id(SharedString::from(format!("cat-health-{label}")))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.set_category_health_filter(next_value);
                    cx.notify();
                }))
                .child(Self::badge(
                    label,
                    "ink",
                    if is_active { "accent-soft" } else { "bg-2" },
                    theme,
                ))
        })
        .collect::<Vec<_>>();

        let kind_chips = [("All", None), ("HLR", Some("HLR")), ("REQ", Some("REQ"))]
            .into_iter()
            .map(|(label, value)| {
                let is_active = active_kind.as_deref() == value;
                let next_value = if is_active { None } else { value };
                div()
                    .id(SharedString::from(format!("cat-kind-{label}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_category_kind_filter(next_value);
                        cx.notify();
                    }))
                    .child(Self::badge(
                        label,
                        "ink",
                        if is_active { "accent-soft" } else { "bg-2" },
                        theme,
                    ))
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .border_b_1()
                    .border_color(color("line", theme))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(size("space-1"))
                            .child(self.category_search_box(cx, theme))
                            .child(
                                div()
                                    .id("cat-descendants-toggle")
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.model.set_category_include_descendants(!desc_active);
                                        cx.notify();
                                    }))
                                    .child(Self::badge(
                                        if desc_active {
                                            "Descendants: On"
                                        } else {
                                            "Descendants: Off"
                                        },
                                        "ink",
                                        if desc_active { "accent-soft" } else { "bg-2" },
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .id("cat-pagesize-10")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.model.set_category_table_page_size(10);
                                        cx.notify();
                                    }))
                                    .child(Self::badge(
                                        "10",
                                        "ink",
                                        if page_size == 10 {
                                            "accent-soft"
                                        } else {
                                            "bg-2"
                                        },
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .id("cat-pagesize-25")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.model.set_category_table_page_size(25);
                                        cx.notify();
                                    }))
                                    .child(Self::badge(
                                        "25",
                                        "ink",
                                        if page_size == 25 {
                                            "accent-soft"
                                        } else {
                                            "bg-2"
                                        },
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .id("cat-page-prev")
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if page > 1 {
                                            this.model.set_category_table_page(page - 1);
                                            cx.notify();
                                        }
                                    }))
                                    .child(Self::badge("Prev", "ink-muted", "bg-2", theme)),
                            )
                            .child(Self::text(TextRole::Ui, format!("{page}/{total_pages}")))
                            .child(
                                div()
                                    .id("cat-page-next")
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if page < total_pages {
                                            this.model.set_category_table_page(page + 1);
                                            cx.notify();
                                        }
                                    }))
                                    .child(Self::badge("Next", "ink-muted", "bg-2", theme)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(size("space-1"))
                            .child(Self::text(TextRole::Ui, "Health:"))
                            .children(health_chips)
                            .child(Self::text(TextRole::Ui, "Kind:"))
                            .children(kind_chips),
                    ),
            )
            .child(
                div()
                    .id("category-tree-scroll")
                    .flex()
                    .flex_col()
                    .flex_none()
                    .max_h(size("row-height") * 8.0)
                    .overflow_y_scroll()
                    .border_b_1()
                    .border_color(color("line", theme))
                    .children(branch_elems),
            )
            .child(
                div()
                    .id("category-table-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(table_rows),
            )
            .children(preview)
    }

    pub(super) fn explorer(&self, cx: &mut Context<Self>, metrics: &LayoutMetrics) -> gpui::Div {
        let theme = self.theme;
        if self.model.workspace_view() == ActiveView::Tree
            && metrics.panes.explorer
            && self.model.has_categories()
            && self.model.browse_mode() == BrowseMode::Categories
        {
            return self.specify_category_tree(cx);
        }
        let has_categories = self.model.has_categories();
        let browse_mode = self.model.browse_mode();
        let note = (!self.model.needs_chooser() && self.model.error().is_none()).then(|| {
            if has_categories && browse_mode == BrowseMode::Categories {
                format!("{} scoped", self.model.category_view().total_rows)
            } else {
                format!("{} shown", self.model.visible_row_count())
            }
        });
        let mode_bar = has_categories.then(|| {
            div()
                .flex()
                .items_center()
                .gap(size("space-1"))
                .px(size("space-2"))
                .py(size("space-1"))
                .border_b_1()
                .border_color(color("line", theme))
                .child(
                    div()
                        .id("browse-mode-categories")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.set_browse_mode(BrowseMode::Categories);
                            cx.notify();
                        }))
                        .child(Self::badge(
                            "Categories",
                            "ink",
                            if browse_mode == BrowseMode::Categories {
                                "accent-soft"
                            } else {
                                "bg-2"
                            },
                            theme,
                        )),
                )
                .child(
                    div()
                        .id("browse-mode-refinements")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.set_browse_mode(BrowseMode::Refinements);
                            cx.notify();
                        }))
                        .child(Self::badge(
                            "Refinements",
                            "ink",
                            if browse_mode == BrowseMode::Refinements {
                                "accent-soft"
                            } else {
                                "bg-2"
                            },
                            theme,
                        )),
                )
        });

        let scale = self.display_scale;
        let body = if has_categories && browse_mode == BrowseMode::Categories {
            self.category_view_panel(cx, theme).into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .px(size_for("space-2", scale))
                        .py(size_for("space-1", scale))
                        .border_b_1()
                        .border_color(color("line", theme))
                        .child(self.tree_search_box(cx, theme)),
                )
                .child(self.rows(cx))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .relative()
            .w(gpui::px(metrics.explorer_width))
            .border_r_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .child(Self::panel_header("Requirements", note, theme))
            .children(mode_bar)
            .child(body)
            .child(Self::pane_resize_handle(
                tracewerk_gui::model::SidePane::Explorer,
                theme,
                self.display_scale,
                cx,
            ))
    }
}

#[cfg(test)]
#[path = "explorer-tests.rs"]
mod widget_audit;
