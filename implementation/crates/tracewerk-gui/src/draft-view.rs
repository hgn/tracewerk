use gpui::{Context, FocusHandle, FontWeight, MouseButton, Window, div, prelude::*, px};
use gpui_kit::component::Disableable;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{DraftFormat, FocusTarget, RevisionImpact, RevisionState};
use tracewerk_gui::tokens::{self, Theme};

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    fn request_revision_impact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = self.model.begin_revision_impact() else {
            return;
        };
        cx.notify();
        // Give the loading state a frame before a fast query can replace it with a large list.
        cx.on_next_frame(window, move |_, _, cx| {
            let work = cx.background_executor().spawn(async move { request.run() });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                let _ = this.update(cx, |this, cx| {
                    this.model.finish_revision_impact(result);
                    cx.notify();
                });
            })
            .detach();
        });
    }

    fn revision_impact_panel(&self) -> Option<gpui::Stateful<gpui::Div>> {
        let theme = self.theme;
        let mut panel = div()
            .id("revision-impact-report")
            .max_h(size("row-height") * 7.0)
            .flex_none()
            .overflow_y_scroll()
            .child(Self::section_title("Impact", theme));
        let report = match self.model.revision_impact()? {
            RevisionImpact::Loading => {
                return Some(panel.child(Self::caption("Checking impact…", theme)));
            }
            RevisionImpact::Failed(reason) => {
                return Some(panel.child(Self::caption(reason.clone(), theme)));
            }
            RevisionImpact::Ready(report) => report,
        };
        for (heading, requirements) in [
            ("Upstream", &report.upstream),
            ("Downstream", &report.downstream),
        ] {
            panel = panel.child(Self::section_title(heading, theme));
            if requirements.is_empty() {
                panel = panel.child(Self::caption("None", theme));
            }
            for requirement in requirements {
                panel = panel.child(Self::caption(
                    format!("{} {}", requirement.id, requirement.title),
                    theme,
                ));
            }
        }
        for (heading, links) in [
            ("ARCH links", &report.arch_links),
            ("IMPL links", &report.impl_links),
        ] {
            panel = panel.child(Self::section_title(heading, theme));
            if links.is_empty() {
                panel = panel.child(Self::caption("None", theme));
            }
            for link in links {
                panel = panel.child(Self::caption(
                    format!("{} {}:{}", link.target_id, link.file, link.line),
                    theme,
                ));
            }
        }
        panel = panel.child(Self::section_title("VER links", theme));
        if report.ver_links.is_empty() {
            panel = panel.child(Self::caption("None", theme));
        }
        for link in &report.ver_links {
            let location = format!("{} {}:{}", link.target_id, link.file, link.line);
            let text = if let (Some(class), Some(name), Some(outcome)) =
                (&link.classname, &link.name, link.outcome)
            {
                format!("{location} {class}/{name} ({outcome})")
            } else {
                location
            };
            panel = panel.child(Self::caption(text, theme));
        }
        Some(panel)
    }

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
        let is_revision = draft.source_file.is_some();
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

        let md_btn = Self::toolbar_button(
            "draft-format-markdown",
            "Markdown",
            draft.format == DraftFormat::Markdown,
            true,
            theme,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model.set_draft_format(DraftFormat::Markdown);
            Self::sync_app_menus(&this.model, cx);
            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            cx.notify();
        }));
        let yaml_btn = Self::toolbar_button(
            "draft-format-yaml",
            "YAML",
            draft.format == DraftFormat::Yaml,
            true,
            theme,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model.set_draft_format(DraftFormat::Yaml);
            Self::sync_app_menus(&this.model, cx);
            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            cx.notify();
        }));

        let can_copy_id = self.model.can_copy_id();
        let mut copy_id_btn =
            Self::toolbar_button("draft-copy-id", "Copy ID", false, can_copy_id, theme);
        if can_copy_id {
            copy_id_btn = copy_id_btn.on_click(cx.listener(|this, _, _, cx| {
                this.copy_id(cx);
            }));
        }

        let can_copy_def = draft.copy_definition_blocked_reason.is_none();
        let mut copy_def_btn = Self::toolbar_button(
            "draft-copy-definition",
            "Copy definition",
            false,
            can_copy_def,
            theme,
        );
        if can_copy_def {
            copy_def_btn = copy_def_btn.on_click(cx.listener(|this, _, _, cx| {
                this.copy_definition(cx);
            }));
        }

        let mut link_buttons = div()
            .flex()
            .items_center()
            .gap(size("space-1"))
            .child(Self::caption("Copy link:", theme));
        for &role in self.model.copy_link_roles() {
            let role_label = Self::link_role_label(role);
            let btn_id: &'static str = match role {
                tracewerk_core::LinkRole::Ref => "draft-copy-link-ref",
                tracewerk_core::LinkRole::Arch => "draft-copy-link-arch",
                tracewerk_core::LinkRole::Impl => "draft-copy-link-impl",
                tracewerk_core::LinkRole::Ver => "draft-copy-link-ver",
                tracewerk_core::LinkRole::Def => "draft-copy-link-def",
            };
            link_buttons = link_buttons.child(
                Self::toolbar_button(btn_id, role_label, false, can_copy_id, theme).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.copy_link(role, cx);
                    }),
                ),
            );
        }

        let state_badge = draft.revision_state.map(|state| {
            let label = match state {
                RevisionState::Pending => "Pending",
                RevisionState::Applied => "Applied",
                RevisionState::Stale => "Stale",
                RevisionState::Missing => "Missing",
            };
            Self::badge(label, "ink-muted", "bg-3", theme)
        });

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
                    .children(state_badge)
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
                    .children(is_revision.then(|| {
                        Button::new("revision-impact")
                            .outline()
                            .small()
                            .label("Impact")
                            .disabled(matches!(
                                self.model.revision_impact(),
                                Some(RevisionImpact::Loading)
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.request_revision_impact(window, cx);
                            }))
                    }))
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

        let plain_text_btn = draft.can_copy_plain_text.then(|| {
            Self::toolbar_button("draft-copy-text", "Copy text", false, true, theme).on_click(
                cx.listener(|this, _, _, cx| {
                    this.copy_plain_text(cx);
                }),
            )
        });

        let reconcile_btn = (draft.can_reconcile
            && draft.revision_state != Some(RevisionState::Stale))
        .then(|| {
            Self::toolbar_button("revision-reconcile", "Reconcile", false, true, theme).on_click(
                cx.listener(|this, _, _, cx| {
                    let _ = this.model.reconcile_revision();
                    Self::sync_app_menus(&this.model, cx);
                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                    cx.notify();
                }),
            )
        });

        let actions_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(size("space-2"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-1"))
                    .child(md_btn)
                    .child(yaml_btn)
                    .child(copy_id_btn)
                    .child(copy_def_btn)
                    .children(plain_text_btn)
                    .children(reconcile_btn),
            )
            .child(link_buttons);

        let stale_panel = if draft.revision_state == Some(RevisionState::Stale)
            && let Some(workspace) = &draft.workspace_version
        {
            let controls = div()
                .flex()
                .items_center()
                .gap(size("space-1"))
                .child(
                    Self::toolbar_button("revision-keep", "Keep draft", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.keep_revision_draft();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("revision-refresh", "Refresh", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let _ = this.model.refresh_revision();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("revision-reconcile", "Reconcile", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let _ = this.model.reconcile_revision();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("revision-discard", "Discard draft", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.request_discard_draft();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                );
            let columns = div()
                .flex()
                .gap(size("space-2"))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(size("space-1"))
                        .child(Self::section_title("Draft", theme))
                        .child(Self::caption(draft.title.clone(), theme))
                        .child(Self::caption(draft.description.clone(), theme)),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(size("space-1"))
                        .child(Self::section_title("Workspace version", theme))
                        .child(Self::caption(workspace.title.clone(), theme))
                        .child(Self::caption(workspace.description.clone(), theme))
                        .children(
                            (!workspace.note.is_empty())
                                .then(|| Self::caption(format!("note: {}", workspace.note), theme)),
                        ),
                );
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .px(size("space-2"))
                    .py(size("space-1"))
                    .bg(color("bg-2", theme))
                    .border_1()
                    .border_color(color("line-strong", theme))
                    .rounded(size("radius-sm"))
                    .child(columns)
                    .child(controls),
            )
        } else {
            None
        };

        let preview_box = if let Some(reason) = &draft.copy_definition_blocked_reason {
            div()
                .px(size("space-2"))
                .py(size("space-1"))
                .bg(color("bg-2", theme))
                .border_1()
                .border_color(color("line", theme))
                .rounded(size("radius-sm"))
                .child(Self::caption(reason.clone(), theme))
        } else {
            let preview_text = draft.preview.unwrap_or_default();
            let mut lines = div()
                .flex()
                .flex_col()
                .px(size("space-2"))
                .py(size("space-1"))
                .bg(color("bg-0", theme))
                .border_1()
                .border_color(color("line", theme))
                .rounded(size("radius-sm"));
            for line in preview_text.split('\n') {
                lines = lines.child(
                    Self::text(TextRole::Id, line.to_string())
                        .text_size(size("id"))
                        .text_color(color("ink-muted", theme)),
                );
            }
            lines
        };

        let mut panel = div()
            .flex()
            .flex_col()
            .gap(size("space-2"))
            .px(size("space-3"))
            .py(size("space-2"))
            .bg(color("bg-1", theme))
            .border_b_1()
            .border_color(color("line", theme))
            .child(header)
            .children(draft.source_file.map(|file| Self::caption(file, theme)))
            .children(self.revision_impact_panel())
            .children(stale_panel)
            .child(title_input)
            .child(desc_input)
            .child(actions_row)
            .child(preview_box);

        if let Some(err) = self.model.copy_error() {
            let mut banner = div()
                .flex()
                .items_center()
                .justify_between()
                .gap(size("space-2"))
                .px(size("space-2"))
                .py(size("space-1"))
                .bg(color("bg-2", theme))
                .border_1()
                .border_color(color("line-strong", theme))
                .rounded(size("radius-sm"))
                .child(Self::caption(err.to_string(), theme));
            if self.model.can_retry_copy() {
                banner = banner.child(
                    Self::toolbar_button("draft-copy-retry", "Retry", false, true, theme).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.retry_copy(cx);
                        }),
                    ),
                );
            }
            panel = panel.child(banner);
        }

        Some(panel)
    }
}
