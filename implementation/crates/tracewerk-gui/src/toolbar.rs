use gpui::{Context, FontWeight, IntoElement, MouseButton, div, prelude::*, px};
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::layout::LayoutMetrics;
use tracewerk_gui::model::{
    AppCommand, DashboardTask, FocusTarget, TaskStartOutcome, WorkspaceState,
};
use tracewerk_gui::tokens::{self, DisplayScale};

use super::{TracewerkWindow, color, line_height_for, size, size_for};

impl TracewerkWindow {
    pub(super) fn search_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let scale = self.display_scale;
        let text = self.model.search().to_string();
        let empty = text.is_empty();
        let shown = if empty {
            "Search title or ID".to_string()
        } else {
            text
        };
        let ink = if empty { "ink-faint" } else { "ink" };
        div()
            .id("search")
            .track_focus(&self.search_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.search_focus.focus(window, cx);
                    this.model.set_focus(FocusTarget::Search);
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
                this.model.set_focus(FocusTarget::Search);
                this.model.set_search(&text);
                cx.stop_propagation();
                cx.notify();
            }))
            .flex()
            .flex_1()
            .min_w_0()
            .max_w(size("inspector-width"))
            .items_center()
            .gap(size_for("space-1", scale))
            .pl(size_for("space-2", scale))
            .h(size_for("row-height", scale))
            .bg(color("bg-0", theme))
            .border_1()
            .border_color(color("line-strong", theme))
            .rounded(size("radius-sm"))
            .focus(move |s| s.border_2().border_color(color("focus", theme)))
            .child(Self::lucide_icon(
                IconName::Search,
                "ink-muted",
                theme,
                scale,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(size_for("space-1", scale))
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .text_color(color(ink, theme))
                    .truncate()
                    .child(shown),
            )
            .children((!empty).then(|| {
                Button::new("clear-search")
                    .ghost()
                    .label("Clear")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.set_search("");
                        cx.notify();
                    }))
            }))
    }

    pub(super) fn brand(
        _theme: tracewerk_gui::tokens::Theme,
        scale: DisplayScale,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let logo_px = tokens::length_for("icon-size", scale).unwrap_or(18.0);
        div()
            .id("app-logo")
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-2", scale))
            .pr(size_for("space-3", scale))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.sync_tree_scroll_from_handle();
                this.model.click_app_logo();
                cx.notify();
            }))
            .child(Self::app_logo(logo_px))
            .child(
                Self::text(TextRole::Ui, "Tracewerk")
                    .text_size(size_for("title", scale))
                    .line_height(line_height_for("title", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            )
    }

    /// A compact toolbar button built from theme tokens. A disabled button gets no
    /// hover or pointer cursor, and the caller adds no click handler.
    pub(super) fn toolbar_button(
        id: impl Into<gpui::ElementId>,
        label: impl Into<gpui::SharedString>,
        primary: bool,
        enabled: bool,
        theme: tracewerk_gui::tokens::Theme,
    ) -> gpui::Stateful<gpui::Div> {
        Self::toolbar_button_at(
            id,
            None,
            label,
            primary,
            enabled,
            theme,
            DisplayScale::Standard,
        )
    }

    pub(super) fn toolbar_button_at(
        id: impl Into<gpui::ElementId>,
        icon: Option<IconName>,
        label: impl Into<gpui::SharedString>,
        primary: bool,
        enabled: bool,
        theme: tracewerk_gui::tokens::Theme,
        scale: DisplayScale,
    ) -> gpui::Stateful<gpui::Div> {
        let (bg, ink_token, hover_bg) = if primary {
            ("accent", "accent-ink", "accent-soft")
        } else {
            ("bg-2", "ink", "bg-3")
        };
        let ink = color(ink_token, theme);
        let button = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(size_for("space-1", scale))
            .h(size_for("row-height", scale))
            .px(size_for("space-3", scale))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(if primary {
                color("accent", theme)
            } else {
                color("line", theme)
            })
            .bg(color(bg, theme))
            .text_color(ink)
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .font_weight(FontWeight::SEMIBOLD)
            .focus(move |s| s.border_2().border_color(color("focus", theme)))
            .children(icon.map(|ic| Self::lucide_icon(ic, ink_token, theme, scale)))
            .child(label.into());
        if enabled {
            button.cursor_pointer().hover(move |s| {
                s.bg(color(hover_bg, theme))
                    .border_color(color("accent", theme))
            })
        } else {
            button.opacity(0.4)
        }
    }

    pub(super) fn toolbar(&self, cx: &mut Context<Self>, metrics: &LayoutMetrics) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let can_back = self.model.can_back();
        let mut back = Self::toolbar_button_at(
            "back",
            Some(IconName::Back),
            "Back",
            false,
            can_back,
            theme,
            scale,
        );
        if can_back {
            back = back.on_click(cx.listener(|this, _, window, cx| {
                this.dispatch_command(AppCommand::Back, window, cx);
            }));
        }
        let can_reload = self.model.can_reload();
        let mut reload = Self::toolbar_button_at(
            "reload",
            Some(IconName::Reload),
            "Reload",
            false,
            can_reload,
            theme,
            scale,
        )
        .track_focus(self.focus_handle_for(FocusTarget::Reload));
        if can_reload {
            reload = reload.on_click(cx.listener(|this, _, window, cx| {
                this.dispatch_command(AppCommand::Reload, window, cx);
            }));
        }
        let can_new_id = true;
        let mut new_id = Self::toolbar_button_at(
            "new-id",
            Some(IconName::NewId),
            "New ID",
            false,
            can_new_id,
            theme,
            scale,
        );
        new_id = new_id.on_click(cx.listener(|this, _, window, cx| {
            this.dispatch_command(AppCommand::NewId, window, cx);
        }));
        let can_jump = self.model.workspace_state() == WorkspaceState::Ready;
        let mut jump = Self::toolbar_button_at(
            "global-jump",
            Some(IconName::Search),
            "Jump (Ctrl+K)",
            false,
            can_jump,
            theme,
            scale,
        );
        if can_jump {
            jump = jump.on_click(cx.listener(|this, _, window, cx| {
                this.dispatch_command(AppCommand::OpenGlobalJump, window, cx);
            }));
        }
        let controls = div()
            .flex()
            .items_center()
            .gap(size_for("space-2", scale))
            .w_full()
            .max_w(px(metrics.header_control_width))
            .mx_auto()
            .child(Self::brand(theme, scale, cx))
            .child(
                Self::toolbar_button_at(
                    "open",
                    Some(IconName::Open),
                    "Open",
                    self.model.needs_chooser(),
                    self.model.can_open(),
                    theme,
                    scale,
                )
                .track_focus(self.focus_handle_for(FocusTarget::Open))
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.model.dispatch(AppCommand::OpenWorkspace) {
                        this.open_chooser(cx);
                    }
                })),
            )
            .child(back)
            .child(
                Self::toolbar_button_at(
                    "dashboard",
                    Some(IconName::Dashboard),
                    "Dashboard",
                    false,
                    true,
                    theme,
                    scale,
                )
                .track_focus(self.focus_handle_for(FocusTarget::Dashboard))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.sync_tree_scroll_from_handle();
                    this.model.dispatch(AppCommand::ShowDashboard);
                    cx.notify();
                })),
            )
            .child(reload)
            .child(new_id)
            .child(jump)
            .children(
                (!self.model.dashboard_shown() && self.model.selected_requirement().is_some())
                    .then(|| {
                        Button::new("revise")
                            .outline()
                            .small()
                            .label("Revise")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.revision_error =
                                    match this.model.start_task(DashboardTask::ReviseRequirement) {
                                        TaskStartOutcome::Opened(_) => {
                                            this.draft_title_focus.focus(window, cx);
                                            Self::sync_app_menus(&this.model, cx);
                                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                            None
                                        }
                                        TaskStartOutcome::Failed(reason)
                                        | TaskStartOutcome::SelectionRequired(reason) => this
                                            .model
                                            .selected_id()
                                            .map(|id| (id.to_string(), reason)),
                                        TaskStartOutcome::Superseded => None,
                                    };
                                cx.notify();
                            }))
                    }),
            )
            .child(div().flex_1())
            .child(self.search_box(cx));
        div()
            .flex()
            .items_center()
            .flex_none()
            .h(size_for("titlebar-height", scale) + size_for("space-2", scale))
            .px(size_for("space-3", scale))
            .bg(color("bg-1", theme))
            .border_b_1()
            .border_color(color("line", theme))
            .child(controls)
    }

    pub(super) fn status_bar(&self) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let summary = if self.model.needs_chooser() {
            "Choose a manifest file to start".to_string()
        } else if self.model.error().is_some() {
            "Workspace could not be analyzed".to_string()
        } else {
            format!("Covered {} of {}", self.model.covered(), self.model.total())
        };
        let scope = self.model.status_scope_label();
        let path = self
            .model
            .manifest_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let progress = self.model.progress();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-4", scale))
            .h(size_for("statusbar-height", scale))
            .px(size_for("space-3", scale))
            .bg(color("bg-1", theme))
            .border_t_1()
            .border_color(color("line", theme))
            .child(
                Self::text(TextRole::Ui, summary)
                    .flex_none()
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                Self::text(TextRole::Ui, scope)
                    .flex_none()
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .text_color(color("ink-muted", theme)),
            )
            .children(progress.map(|indicator| {
                let text = if indicator.animated {
                    format!("{}...", indicator.label)
                } else {
                    indicator.label.to_string()
                };
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .px(size_for("space-2", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("accent", theme))
                    .bg(color("accent-soft", theme))
                    .child(
                        Self::text(TextRole::Ui, text)
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color("accent", theme))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
            }))
            .child(
                div().flex().flex_1().min_w_0().justify_end().child(
                    Self::text(TextRole::Path, path)
                        .min_w_0()
                        .truncate()
                        .text_size(size_for("caption", scale))
                        .line_height(line_height_for("caption", scale))
                        .text_color(color("ink-muted", theme)),
                ),
            )
    }
}
