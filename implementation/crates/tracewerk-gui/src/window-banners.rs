//! Error and confirmation banners rendered above the main workspace panes.

use gpui::{Context, FontWeight, div, prelude::*};
use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::ProgressOperation;

use super::{TracewerkWindow, color, line_height_for, size, size_for};

impl TracewerkWindow {
    pub(super) fn id_generation_error_banner(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        self.model.id_generation_error().map(|err| {
            let theme = self.theme;
            let message = format!("ID generation failed: {err}");
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(size("space-3"))
                .py(size("space-2"))
                .bg(color("uncovered-soft", theme))
                .border_b_1()
                .border_color(color("line-strong", theme))
                .child(
                    Self::text(TextRole::Ui, message)
                        .text_color(color("uncovered", theme))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    Self::toolbar_button("retry-new-id", "Retry", true, true, theme).on_click(
                        cx.listener(|this, _, window, cx| {
                            let op_id = this.model.begin_operation(ProgressOperation::Retry);
                            this.schedule_progress_refresh(op_id, cx);
                            cx.notify();
                            cx.on_next_frame(window, move |this, _, cx| {
                                match this.model.retry_new_id() {
                                    Ok(_) => this.model.finish_operation(op_id),
                                    Err(_) => this.model.fail_operation(op_id),
                                }
                                Self::sync_app_menus(&this.model, cx);
                                cx.notify();
                            });
                        }),
                    ),
                )
        })
    }

    pub(super) fn discard_confirmation_banner(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        self.model.discard_confirmation_pending().then(|| {
            let theme = self.theme;
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(size("space-3"))
                .py(size("space-2"))
                .bg(color("uncovered-soft", theme))
                .border_b_1()
                .border_color(color("line-strong", theme))
                .child(Self::text(
                    TextRole::Ui,
                    "Discard draft changes and undo history?",
                ))
                .child(
                    div()
                        .flex()
                        .gap(size("space-2"))
                        .child(
                            Self::toolbar_button("cancel-discard", "Cancel", false, true, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.model.cancel_discard_draft();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Self::toolbar_button("confirm-discard", "Discard", true, true, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.model.confirm_discard_draft();
                                    Self::sync_app_menus(&this.model, cx);
                                    cx.notify();
                                })),
                        ),
                )
        })
    }

    pub(super) fn close_confirmation_banner(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        self.model.close_confirmation_pending().then(|| {
            let theme = self.theme;
            let pending_open = self.model.pending_open_path().is_some();
            let message = if pending_open {
                "Discard active draft changes and open workspace?"
            } else {
                "Discard active draft changes and close workspace?"
            };
            let confirm_label = if pending_open {
                "Open Workspace"
            } else {
                "Close Workspace"
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(size("space-3"))
                .py(size("space-2"))
                .bg(color("uncovered-soft", theme))
                .border_b_1()
                .border_color(color("line-strong", theme))
                .child(Self::text(TextRole::Ui, message))
                .child(
                    div()
                        .flex()
                        .gap(size("space-2"))
                        .child(
                            Self::toolbar_button("cancel-close", "Cancel", false, true, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.model.cancel_close_workspace();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Self::toolbar_button("confirm-close", confirm_label, true, true, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.model.pending_open_path().is_some() {
                                        if let Some(request) = this.model.confirm_open_workspace() {
                                            this.run_analysis(request, cx);
                                        }
                                    } else {
                                        this.model.confirm_close_workspace();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
        })
    }

    pub(super) fn new_id_reload_banner(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let notice = self.model.new_id_reload_notice()?;
        let theme = self.theme;
        let scale = self.display_scale;
        match notice {
            tracewerk_gui::model::NewIdReloadNotice::Pending { id } => Some(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(size_for("space-3", scale))
                    .py(size_for("space-2", scale))
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .bg(color("bg-2", theme))
                    .border_b_1()
                    .border_color(color("line-strong", theme))
                    .child(Self::text(
                        TextRole::Ui,
                        format!(
                            "Pending New ID {id} — paste and save in your editor, then Reload."
                        ),
                    ))
                    .child(
                        Self::toolbar_button_at(
                            "dismiss-pending-new-id",
                            None,
                            "Dismiss",
                            false,
                            true,
                            theme,
                            scale,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.dismiss_new_id_reload_notice();
                            cx.notify();
                        })),
                    ),
            ),
            tracewerk_gui::model::NewIdReloadNotice::Found { id, file, line } => Some(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(size_for("space-3", scale))
                    .py(size_for("space-2", scale))
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .bg(color("bg-2", theme))
                    .border_b_1()
                    .border_color(color("line-strong", theme))
                    .child(Self::text(
                        TextRole::Ui,
                        format!("Indexed New ID {id} at {file}:{line}"),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(size_for("space-2", scale))
                            .child(
                                Self::toolbar_button_at(
                                    "jump-new-id-item",
                                    None,
                                    "Jump to item",
                                    true,
                                    true,
                                    theme,
                                    scale,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.model.jump_to_new_id_item();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                Self::toolbar_button_at(
                                    "dismiss-found-new-id",
                                    None,
                                    "Dismiss",
                                    false,
                                    true,
                                    theme,
                                    scale,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.model.dismiss_new_id_reload_notice();
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            ),
        }
    }
}
