use gpui::{Context, FocusHandle, FontWeight, MouseButton, div, prelude::*, px};
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::FocusTarget;
use tracewerk_gui::tokens::{self, Theme};

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    fn draft_input_box(
        id: &'static str,
        focus: &FocusHandle,
        theme: Theme,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .track_focus(focus)
            .px(size("space-2"))
            .bg(color("bg-0", theme))
            .border_1()
            .border_color(color("line-strong", theme))
            .rounded(size("radius-sm"))
            .focus(move |s| s.border_color(color("focus", theme)))
    }

    fn draft_history_button(
        &self,
        id: &'static str,
        label: &'static str,
        enabled: bool,
        is_undo: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut button = Self::toolbar_button(id, label, false, enabled, self.theme);
        if enabled {
            button = button.on_click(cx.listener(move |this, _, window, cx| {
                if !this.model.is_draft_focused() {
                    this.draft_title_focus.focus(window, cx);
                    this.model.set_focus(FocusTarget::DraftTitle);
                }
                let changed = if is_undo {
                    this.model.undo_draft()
                } else {
                    this.model.redo_draft()
                };
                if changed {
                    Self::sync_app_menus(&this.model, cx);
                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                    cx.notify();
                }
            }));
        }
        button
    }

    pub(super) fn draft_form_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let draft = self.model.draft_form()?;
        let theme = self.theme;
        let title_empty = draft.title.is_empty();
        let title_shown = if title_empty {
            "Requirement title".to_string()
        } else {
            draft.title.clone()
        };
        let title_ink = if title_empty { "ink-faint" } else { "ink" };

        let desc_empty = draft.description.is_empty();
        let desc_ink = if desc_empty { "ink-faint" } else { "ink" };

        let undo_btn = self.draft_history_button("draft-undo", "Undo", draft.can_undo, true, cx);
        let redo_btn = self.draft_history_button("draft-redo", "Redo", draft.can_redo, false, cx);

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-3"))
                    .child(Self::badge(draft.draft_label, "ink-muted", "bg-3", theme))
                    .child(
                        Self::text(TextRole::Id, draft.id)
                            .text_size(size("id"))
                            .text_color(color("ink-muted", theme)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-2"))
                    .child(undo_btn)
                    .child(redo_btn)
                    .child(
                        Self::toolbar_button("draft-discard", "Discard", false, true, theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.request_discard_draft();
                                Self::sync_app_menus(&this.model, cx);
                                this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                cx.notify();
                            })),
                    ),
            );

        let title_input = Self::draft_input_box("draft-title", &self.draft_title_focus, theme)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.draft_title_focus.focus(window, cx);
                    this.model.set_focus(FocusTarget::DraftTitle);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.control
                    || event.keystroke.modifiers.alt
                    || event.keystroke.modifiers.platform
                    || event.keystroke.key == "escape"
                {
                    return;
                }
                let Some(current) = this.model.draft_form() else {
                    return;
                };
                let mut text = current.title;
                if event.keystroke.key == "backspace" {
                    text.pop();
                } else if let Some(input) = &event.keystroke.key_char
                    && event.keystroke.key != "enter"
                    && event.keystroke.key != "tab"
                    && input != "\n"
                    && input != "\r"
                {
                    text.push_str(input);
                } else {
                    return;
                }
                this.model.set_focus(FocusTarget::DraftTitle);
                this.model.set_draft_title(&text);
                Self::sync_app_menus(&this.model, cx);
                this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                cx.stop_propagation();
                cx.notify();
            }))
            .flex()
            .items_center()
            .h(size("row-height"))
            .text_color(color(title_ink, theme))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title_shown);

        let desc_content = if desc_empty {
            div()
                .text_color(color(desc_ink, theme))
                .child("Multi-line description")
        } else {
            let mut lines = div().flex().flex_col().text_color(color(desc_ink, theme));
            for line in draft.description.split('\n') {
                lines = lines.child(div().min_h(size("icon-size")).child(line.to_string()));
            }
            lines
        };

        let desc_input =
            Self::draft_input_box("draft-description", &self.draft_description_focus, theme)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.draft_description_focus.focus(window, cx);
                        this.model.set_focus(FocusTarget::DraftDescription);
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.modifiers.control
                        || event.keystroke.modifiers.alt
                        || event.keystroke.modifiers.platform
                        || event.keystroke.key == "escape"
                    {
                        return;
                    }
                    let Some(current) = this.model.draft_form() else {
                        return;
                    };
                    let mut text = current.description;
                    if event.keystroke.key == "backspace" {
                        text.pop();
                    } else if event.keystroke.key == "enter" {
                        text.push('\n');
                    } else if let Some(input) = &event.keystroke.key_char
                        && event.keystroke.key != "tab"
                    {
                        text.push_str(input);
                    } else {
                        return;
                    }
                    this.model.set_focus(FocusTarget::DraftDescription);
                    this.model.set_draft_description(&text);
                    Self::sync_app_menus(&this.model, cx);
                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                    cx.stop_propagation();
                    cx.notify();
                }))
                .min_h(px(tokens::length("row-height").expect("token exists") * 2.5))
                .py(size("space-1"))
                .child(desc_content);

        Some(
            div()
                .flex()
                .flex_col()
                .gap(size("space-2"))
                .px(size("space-3"))
                .py(size("space-2"))
                .bg(color("bg-1", theme))
                .border_b_1()
                .border_color(color("line", theme))
                .child(header)
                .child(title_input)
                .child(desc_input),
        )
    }
}
