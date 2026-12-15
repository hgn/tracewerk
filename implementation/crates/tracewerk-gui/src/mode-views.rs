//! Dedicated Baseline 4 main views for Trace, Repair, Change, Release, and Setup modes.
use gpui::{Context, FontWeight, MouseButton, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;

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

    pub(super) fn repair_search_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
