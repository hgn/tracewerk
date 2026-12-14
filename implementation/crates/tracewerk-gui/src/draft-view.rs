use gpui::{Context, FocusHandle, FontWeight, MouseButton, div, prelude::*, px};
use gpui_kit::component::Disableable;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::model::{
    FocusTarget, NewIdFormat, NewIdMode, RevisionImpact, RevisionState, TitleMatchKind,
};
use tracewerk_gui::tokens::{self, Theme};

use super::{TracewerkWindow, color, line_height_for, size, size_for};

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

    pub(super) fn draft_form_panel(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let draft = self.model.draft_form()?;
        let is_revision = draft.source_file.is_some();
        if !is_revision && !self.model.is_new_id_modal_open() {
            return None;
        }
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

        let md_btn = Self::toolbar_button(
            "draft-format-markdown",
            "Markdown",
            draft.new_id_format == NewIdFormat::Markdown,
            true,
            theme,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model.set_draft_new_id_format(NewIdFormat::Markdown);
            Self::sync_app_menus(&this.model, cx);
            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            cx.notify();
        }));
        let yaml_btn = Self::toolbar_button(
            "draft-format-yaml",
            "YAML",
            draft.new_id_format == NewIdFormat::Yaml,
            true,
            theme,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model.set_draft_new_id_format(NewIdFormat::Yaml);
            Self::sync_app_menus(&this.model, cx);
            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            cx.notify();
        }));
        let id_only_btn = (!is_revision).then(|| {
            Self::toolbar_button(
                "draft-format-id",
                "ID only",
                draft.new_id_format == NewIdFormat::Id,
                true,
                theme,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.set_draft_new_id_format(NewIdFormat::Id);
                Self::sync_app_menus(&this.model, cx);
                this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                cx.notify();
            }))
        });
        let regenerate_btn = (!is_revision && draft.mode != NewIdMode::Evidence).then(|| {
            Self::toolbar_button("draft-regenerate-id", "Regenerate ID", false, true, theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    let _ = this.model.regenerate_draft_ids();
                    Self::sync_app_menus(&this.model, cx);
                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                    cx.notify();
                }))
        });

        let scale = self.display_scale;
        let can_copy_id = draft.can_copy_id;
        let mut copy_id_btn = Self::toolbar_button_at(
            "draft-copy-id",
            Some(IconName::Copy),
            "Copy ID",
            false,
            can_copy_id,
            theme,
            scale,
        );
        if can_copy_id {
            copy_id_btn = copy_id_btn.on_click(cx.listener(|this, _, _, cx| {
                this.copy_id(cx);
            }));
        }

        let copy_def_label = if is_revision {
            "Copy definition"
        } else {
            "Copy Snippet"
        };
        let can_copy_def = draft.copy_definition_blocked_reason.is_none();
        let mut copy_def_btn = Self::toolbar_button_at(
            "draft-copy-definition",
            Some(IconName::Copy),
            copy_def_label,
            false,
            can_copy_def,
            theme,
            scale,
        );
        if can_copy_def {
            copy_def_btn = copy_def_btn.on_click(cx.listener(move |this, _, _, cx| {
                if is_revision {
                    this.copy_definition(cx);
                } else {
                    this.copy_snippet(cx);
                }
            }));
        }
        let copy_and_close_btn = (!is_revision).then(|| {
            let mut btn = Self::toolbar_button_at(
                "draft-copy-and-close",
                Some(IconName::Copy),
                "Copy & Close",
                true,
                can_copy_def,
                theme,
                scale,
            );
            if can_copy_def {
                btn = btn.on_click(cx.listener(|this, _, _, cx| {
                    this.copy_and_close(cx);
                }));
            }
            btn
        });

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
            let link_enabled = if !is_revision && draft.mode == NewIdMode::Evidence {
                draft.can_copy_evidence
                    && matches!(
                        role,
                        tracewerk_core::LinkRole::Arch
                            | tracewerk_core::LinkRole::Impl
                            | tracewerk_core::LinkRole::Ver
                    )
            } else if !is_revision && draft.mode == NewIdMode::Batch {
                false
            } else {
                can_copy_id
            };
            let mut link_btn = Self::toolbar_button(btn_id, role_label, false, link_enabled, theme);
            if link_enabled {
                link_btn = link_btn.on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_link(role, cx);
                }));
            }
            link_buttons = link_buttons.child(link_btn);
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
                        Self::text(TextRole::Id, draft.id.clone())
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
                    .children(id_only_btn)
                    .children(regenerate_btn)
                    .child(copy_id_btn)
                    .child(copy_def_btn)
                    .children(copy_and_close_btn)
                    .children(plain_text_btn)
                    .children(reconcile_btn),
            )
            .child(link_buttons);

        let stale_panel = self.revision_stale_panel(&draft, cx);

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

        let context_strip = draft.context_id.as_ref().map(|ctx_id| {
            let title = draft.context_title.as_deref().unwrap_or("");
            let group = draft.context_group.as_deref().unwrap_or("Uncategorized");
            let parents = if draft.context_parent_ids.is_empty() {
                "None".to_string()
            } else {
                draft.context_parent_ids.join(", ")
            };
            div()
                .flex()
                .flex_col()
                .gap(size("space-1"))
                .p(size("space-2"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-2", theme))
                .child(
                    Self::text(TextRole::Ui, format!("Context: {ctx_id} — {title}"))
                        .text_size(size("caption"))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(Self::caption(
                    format!("Category: {group}  •  Parent: {parents}"),
                    theme,
                ))
        });

        let mode_strip = (!is_revision).then(|| {
            let req_btn = Self::toolbar_button(
                "draft-mode-requirement",
                "New Requirement",
                draft.mode == NewIdMode::Requirement,
                true,
                theme,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.set_draft_mode(NewIdMode::Requirement);
                cx.notify();
            }));
            let ev_btn = Self::toolbar_button(
                "draft-mode-evidence",
                "Link Evidence",
                draft.mode == NewIdMode::Evidence,
                true,
                theme,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.set_draft_mode(NewIdMode::Evidence);
                cx.notify();
            }));
            let batch_btn = Self::toolbar_button(
                "draft-mode-batch",
                "Reserve Batch",
                draft.mode == NewIdMode::Batch,
                true,
                theme,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.set_draft_mode(NewIdMode::Batch);
                cx.notify();
            }));
            div()
                .flex()
                .items_center()
                .gap(size("space-1"))
                .child(req_btn)
                .child(ev_btn)
                .child(batch_btn)
        });

        let clear_context_btn = (!is_revision
            && (draft.parent_id.is_some()
                || draft.category.is_some()
                || draft.context_id.is_some()
                || draft.evidence_target_id.is_some()
                || draft.evidence_role.is_some()))
        .then(|| {
            Self::toolbar_button("draft-clear-context", "Clear context", false, true, theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.clear_new_id_context();
                    cx.notify();
                }))
        });

        let mode_controls = if !is_revision && draft.mode == NewIdMode::Evidence {
            let role_row = div()
                .flex()
                .items_center()
                .gap(size("space-1"))
                .child(Self::caption("Evidence role:", theme))
                .children(
                    [
                        (tracewerk_core::LinkRole::Arch, "ARCH", "draft-ev-arch"),
                        (tracewerk_core::LinkRole::Impl, "IMPL", "draft-ev-impl"),
                        (tracewerk_core::LinkRole::Ver, "VER", "draft-ev-ver"),
                    ]
                    .into_iter()
                    .map(|(role, label, btn_id)| {
                        Self::toolbar_button(
                            btn_id,
                            label,
                            draft.evidence_role == Some(role),
                            true,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.set_draft_evidence_role(role);
                            cx.notify();
                        }))
                    }),
                )
                .children(clear_context_btn);
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .child(role_row)
                    .children(
                        draft
                            .evidence_target_id
                            .as_ref()
                            .map(|target| Self::caption(format!("Target: {target}"), theme)),
                    )
                    .children(
                        draft
                            .evidence_target_prompt
                            .clone()
                            .map(|p| Self::caption(p, theme)),
                    ),
            )
        } else if !is_revision && draft.mode == NewIdMode::Batch {
            let count = draft.batch_count;
            let dec_btn = Self::toolbar_button("draft-batch-dec", "-1", false, count > 2, theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.model.set_draft_batch_count(count.saturating_sub(1));
                    cx.notify();
                }));
            let inc_btn = Self::toolbar_button("draft-batch-inc", "+1", false, count < 20, theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.model.set_draft_batch_count((count + 1).min(20));
                    cx.notify();
                }));
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(size("space-2"))
                    .child(Self::caption(format!("Batch count: {count}"), theme))
                    .child(dec_btn)
                    .child(inc_btn),
            )
        } else if !is_revision {
            let cat_label = draft.category.as_deref().unwrap_or("Uncategorized");
            let parent_label = draft.parent_id.as_deref().unwrap_or("None");
            let mut category_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(size("space-1"))
                .child(Self::caption(format!("Category ({cat_label}):"), theme))
                .child(
                    Self::toolbar_button(
                        "draft-cat-none",
                        "Uncategorized",
                        draft.category.is_none(),
                        true,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_draft_category(None);
                        cx.notify();
                    })),
                );
            for (idx, cat) in draft.available_categories.iter().enumerate() {
                let cat_val = cat.clone();
                let active = draft.category.as_deref() == Some(cat.as_str());
                category_row = category_row.child(
                    Self::toolbar_button(("draft-cat", idx), cat.clone(), active, true, theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.set_draft_category(Some(&cat_val));
                            cx.notify();
                        })),
                );
            }

            let mut parent_choices = div()
                .id("draft-parent-choices")
                .flex()
                .flex_wrap()
                .items_center()
                .gap(size("space-1"))
                .max_h(size("titlebar-height") * 3.0)
                .overflow_y_scroll()
                .child(
                    Self::toolbar_button(
                        "draft-parent-none",
                        "None",
                        draft.parent_id.is_none(),
                        true,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_draft_parent(None);
                        cx.notify();
                    })),
                );
            if let Some(ctx_id) = draft.context_id.as_ref() {
                let ctx_val = ctx_id.clone();
                let active = draft.parent_id.as_deref() == Some(ctx_id.as_str());
                parent_choices = parent_choices.child(
                    Self::toolbar_button(
                        "draft-parent-context",
                        format!("Context: {ctx_id}"),
                        active,
                        true,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_draft_parent(Some(&ctx_val));
                        cx.notify();
                    })),
                );
            }
            for (idx, (pid, ptitle)) in draft.available_parents.iter().enumerate() {
                if draft.context_id.as_deref() == Some(pid.as_str()) {
                    continue;
                }
                let pid_val = pid.clone();
                let active = draft.parent_id.as_deref() == Some(pid.as_str());
                parent_choices = parent_choices.child(
                    Self::toolbar_button(
                        ("draft-parent", idx),
                        format!("{pid} — {ptitle}"),
                        active,
                        true,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.set_draft_parent(Some(&pid_val));
                        cx.notify();
                    })),
                );
            }

            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .child(category_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(size("space-2"))
                            .child(Self::caption(format!("Parent: {parent_label}"), theme))
                            .children(clear_context_btn),
                    )
                    .child(parent_choices),
            )
        } else {
            None
        };

        let title_matches_box = (!is_revision && !draft.title_matches.is_empty()).then(|| {
            let mut list = div()
                .flex()
                .flex_col()
                .gap(size("space-1"))
                .p(size("space-2"))
                .rounded(size("radius-sm"))
                .border_1()
                .border_color(color("line", theme))
                .bg(color("bg-2", theme));
            for (idx, m) in draft.title_matches.iter().enumerate() {
                let kind_label = match m.kind {
                    TitleMatchKind::Exact => "Exact",
                    TitleMatchKind::Similar => "Similar",
                };
                let match_id = m.id.clone();
                let inspect_btn = Self::toolbar_button(
                    match idx {
                        0 => "draft-match-inspect-0",
                        1 => "draft-match-inspect-1",
                        _ => "draft-match-inspect-n",
                    },
                    "Inspect",
                    false,
                    true,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.model.inspect_title_match(&match_id) {
                        Self::sync_app_menus(&this.model, cx);
                        this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                        cx.notify();
                    }
                }));
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(size("space-2"))
                        .child(Self::caption(
                            format!(
                                "[{kind_label}] {} ({}) — {}:{}",
                                m.title, m.id, m.file, m.line
                            ),
                            theme,
                        ))
                        .child(inspect_btn),
                );
            }
            list
        });

        let paste_target_box = (!is_revision).then(|| {
            let text = match &draft.paste_target {
                Some(target) => format!("Where to paste: {}:{}", target.file, target.line),
                None => "Where to paste: Unavailable (Copy ID remains available)".to_string(),
            };
            let has_target = draft.paste_target.is_some();
            let mut open_editor_btn = Self::toolbar_button(
                "draft-open-in-editor",
                "Open in editor",
                false,
                has_target,
                theme,
            );
            if has_target {
                open_editor_btn = open_editor_btn.on_click(cx.listener(|this, _, _, cx| {
                    this.open_new_id_paste_target(cx);
                }));
            }
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(size("space-2"))
                .child(Self::caption(text, theme))
                .child(open_editor_btn)
        });

        let mut panel = div()
            .id("new-id-modal")
            .flex()
            .flex_col()
            .gap(size_for("space-2", scale))
            .w(size("inspector-width") * 2.0)
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .px(size_for("space-4", scale))
            .py(size_for("space-3", scale))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .bg(color("bg-1", theme))
            .border_1()
            .border_color(color("line-strong", theme))
            .rounded(size("radius-md"))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(header)
            .children(mode_strip)
            .children(context_strip)
            .children(mode_controls)
            .children(draft.source_file.map(|file| Self::caption(file, theme)))
            .children(self.revision_impact_panel())
            .children(stale_panel)
            .child(title_input)
            .children(title_matches_box)
            .child(desc_input)
            .child(actions_row)
            .children(paste_target_box)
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

        let backdrop = gpui::Hsla {
            a: 0.72,
            ..color("bg-0", theme)
        };
        Some(
            div()
                .id("new-id-modal-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(size("space-4"))
                .bg(backdrop)
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(panel),
        )
    }
}
