use gpui::{Context, FontWeight, IntoElement, div, prelude::*};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::toolbar::{Toolbar, ToolbarGroup};
use gpui_kit::component::{Disableable, Sizable, TitleBar};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::{self, IconName};
use tracewerk_gui::layout::LayoutMetrics;
use tracewerk_gui::model::{
    ActiveView, AppCommand, FocusTarget, MenuId, MenuItemId, MenuSection, ViewModel, WorkMode,
    WorkspaceState, rendered_menu_sections,
};
use tracewerk_gui::tokens::DisplayScale;

use super::{TracewerkWindow, color, line_height_for, size, size_for};

pub(super) const fn brand_logo_px(scale: DisplayScale) -> f32 {
    icons::menu_logo_size(scale)
}

pub(super) fn command_bar_menu_sections(model: &ViewModel) -> Vec<MenuSection> {
    let mut sections = rendered_menu_sections(model);
    let tracewerk_items = sections
        .iter()
        .position(|s| s.id == MenuId::Tracewerk)
        .map(|idx| sections.remove(idx).items)
        .unwrap_or_default();
    if let Some(file_section) = sections.iter_mut().find(|s| s.id == MenuId::File) {
        file_section.items.extend(tracewerk_items);
    }
    sections
}

pub(super) fn format_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub(super) fn status_bar_metrics_text(model: &ViewModel) -> String {
    let Some(ov) = model.workspace_overview() else {
        return "No workspace loaded".to_string();
    };
    let reqs = format_thousands(ov.coverage.total);
    // Same measure as the Requirement Coverage card; testcase totals stay separate.
    let verified_pct = ov.coverage.coverage_percent;
    let failed = format_thousands(ov.testcases.failed);
    let skipped = format_thousands(ov.testcases.skipped);
    let violations = format_thousands(ov.findings.violations);
    let synced = model.last_synced_hms().unwrap_or("--:--:--");
    format!(
        "{reqs} reqs · {verified_pct:.1}% verified · {failed} failed · {skipped} skipped · {violations} violations · Synced {synced}"
    )
}

pub(super) fn status_bar_center_text(model: &ViewModel) -> Option<String> {
    if model.workspace_view() == ActiveView::Repair
        && let Some(view) = model.repair_queue_view()
        && view.total_items > 0
    {
        let pos = view.position.unwrap_or(1);
        return Some(format!("Repair queue: item {pos} of {}", view.total_items));
    }
    None
}

fn menu_item_action(id: MenuItemId) -> Box<dyn gpui::Action> {
    match id {
        MenuItemId::Settings => Box::new(super::OpenSettings),
        MenuItemId::ThemeLight => Box::new(super::SetThemeLight),
        MenuItemId::ThemeDark => Box::new(super::SetThemeDark),
        MenuItemId::Quit => Box::new(super::QuitApp),
        MenuItemId::OpenWorkspace => Box::new(super::OpenWorkspace),
        MenuItemId::Reload => Box::new(super::ReloadWorkspace),
        MenuItemId::CloseWorkspace => Box::new(super::CloseWorkspace),
        MenuItemId::NewId => Box::new(super::NewId),
        MenuItemId::Undo => Box::new(super::UndoAction),
        MenuItemId::Redo => Box::new(super::RedoAction),
        MenuItemId::CopyId => Box::new(super::CopyId),
        MenuItemId::CopyDefinition => Box::new(super::CopyDefinition),
        MenuItemId::Find => Box::new(super::FindAction),
        MenuItemId::KeyboardShortcuts => Box::new(super::ShowKeyboardShortcuts),
        MenuItemId::AboutTracewerk => Box::new(super::ShowAbout),
    }
}

impl TracewerkWindow {
    pub(super) fn brand(
        _theme: tracewerk_gui::tokens::Theme,
        scale: DisplayScale,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let logo_px = brand_logo_px(scale);
        div()
            .id("app-logo")
            .flex()
            .flex_none()
            .items_center()
            .pr(size_for("space-1", scale))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.sync_tree_scroll_from_handle();
                this.model.click_app_logo();
                cx.notify();
            }))
            .child(Self::app_logo(logo_px))
    }

    fn command_bar_menu_button(id: &'static str, section: MenuSection) -> impl IntoElement {
        let label = section.label;
        let items = section.items;
        Button::new(id)
            .ghost()
            .small()
            .child(label)
            .dropdown_menu(move |mut menu, _, _| {
                for entry in &items {
                    if entry.id == MenuItemId::Settings {
                        menu = menu.separator();
                    }
                    menu = menu.menu_with_check_and_disabled(
                        entry.label,
                        entry.checked,
                        menu_item_action(entry.id),
                        !entry.enabled,
                    );
                }
                menu
            })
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

    fn workspace_selector(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let scale = self.display_scale;
        let ready = self.model.workspace_state() == WorkspaceState::Ready;
        let can_reload = self.model.can_reload();
        let has_manifest = self.model.manifest_path().is_some();
        let workspace_name = self
            .model
            .manifest_path()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| "No workspace".to_string());
        let manifest_file = self
            .model
            .manifest_path()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let dot_color = if ready {
            color("covered", theme)
        } else {
            color("ink-faint", theme)
        };
        Button::new("workspace-selector")
            .ghost()
            .small()
            .track_focus(self.focus_handle_for(FocusTarget::Open))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(
                        div()
                            .size(size_for("space-2", scale))
                            .rounded_full()
                            .bg(dot_color),
                    )
                    .child(
                        Self::text(TextRole::Ui, workspace_name)
                            .text_size(size_for("body", scale))
                            .line_height(line_height_for("body", scale))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .children((!manifest_file.is_empty()).then(|| {
                        Self::text(TextRole::Path, manifest_file)
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color("ink-muted", theme))
                    }))
                    .child(Self::lucide_icon(
                        IconName::ChevronDown,
                        "ink-muted",
                        theme,
                        scale,
                    )),
            )
            .dropdown_menu(move |menu, _, _| {
                menu.menu("Open workspace...", Box::new(super::OpenWorkspace))
                    .menu_with_disabled("Reload", Box::new(super::ReloadWorkspace), !can_reload)
                    .menu_with_disabled(
                        "Close workspace",
                        Box::new(super::CloseWorkspace),
                        !has_manifest,
                    )
            })
    }

    fn focus_chip(&self) -> Tag {
        let theme = self.theme;
        let active_mode = self.model.active_work_mode();
        let label = format!(
            "Focus: {}",
            active_mode.map_or("Overview", |mode| mode.short_label())
        );
        let (bg, fg, border) = if active_mode.is_some() {
            (
                color("accent-soft", theme),
                color("accent", theme),
                color("accent", theme),
            )
        } else {
            (
                color("bg-2", theme),
                color("ink-muted", theme),
                color("line", theme),
            )
        };
        Tag::custom(bg, fg, border).small().child(label)
    }

    fn global_jump_trigger(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let scale = self.display_scale;
        let can_jump = self.model.workspace_state() == WorkspaceState::Ready;
        let trigger = div()
            .id("global-jump")
            .test_support()
            .flex()
            .flex_1()
            .min_w(size("inspector-width") + size("titlebar-height") * 3.0)
            .items_center()
            .gap(size_for("space-2", scale))
            .h(size_for("row-height", scale))
            .px(size_for("space-2", scale))
            .bg(color("bg-0", theme))
            .border_1()
            .border_color(color("line-strong", theme))
            .rounded(size("radius-sm"))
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
                    .truncate()
                    .text_size(size_for("body", scale))
                    .line_height(line_height_for("body", scale))
                    .text_color(color("ink-faint", theme))
                    .child("Jump by Tracewerk ID, OPS code, category, or title..."),
            )
            .child(Kbd::label("Ctrl+K"));
        if can_jump {
            trigger
                .cursor_pointer()
                .hover(move |s| s.border_color(color("accent", theme)))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.dispatch_command(AppCommand::OpenGlobalJump, window, cx);
                }))
        } else {
            trigger.opacity(0.5)
        }
    }

    pub(super) fn command_bar(&self, cx: &mut Context<Self>, _metrics: &LayoutMetrics) -> TitleBar {
        let theme = self.theme;
        let scale = self.display_scale;
        let can_back = self.model.can_back();
        let can_reload = self.model.can_reload();
        let active_mode = self.model.active_work_mode();
        let mut menu_sections = command_bar_menu_sections(&self.model).into_iter();
        let file_section = menu_sections.next();
        let edit_section = menu_sections.next();
        let help_section = menu_sections.next();
        let entity_for_modes = cx.entity().clone();

        let back_btn = Button::new("back")
            .ghost()
            .disabled(!can_back)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .child(Self::lucide_icon(IconName::Back, "ink", theme, scale))
                    .child("Back"),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.dispatch_command(AppCommand::Back, window, cx);
            }));

        let reload_btn = Button::new("reload")
            .outline()
            .disabled(!can_reload)
            .track_focus(self.focus_handle_for(FocusTarget::Reload))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .child(Self::lucide_icon(IconName::Reload, "ink", theme, scale))
                    .child("Reload")
                    .child(Kbd::label("Ctrl+R")),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.dispatch_command(AppCommand::Reload, window, cx);
            }));

        let new_id_btn = Button::new("new-id")
            .primary()
            .outline()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .child(Self::lucide_icon(IconName::NewId, "accent", theme, scale))
                    .child("New ID")
                    .child(Kbd::label("Ctrl+N")),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.dispatch_command(AppCommand::NewId, window, cx);
            }));

        let modes_btn = Button::new("modes-menu")
            .ghost()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-1", scale))
                    .child("Modes")
                    .child(Self::lucide_icon(
                        IconName::ChevronDown,
                        "ink-muted",
                        theme,
                        scale,
                    )),
            )
            .dropdown_menu(move |mut menu, _, _| {
                let entity_dash = entity_for_modes.clone();
                menu = menu.item(
                    PopupMenuItem::new("Overview (Dashboard)")
                        .checked(active_mode.is_none())
                        .on_click(move |_, _, cx| {
                            entity_dash.update(cx, |this, cx| {
                                this.sync_tree_scroll_from_handle();
                                this.model.click_app_logo();
                                cx.notify();
                            });
                        }),
                );
                menu = menu.separator();
                for mode in WorkMode::ALL {
                    let entity = entity_for_modes.clone();
                    let label = format!("{} ({})", mode.label(), mode.shortcut_label());
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(active_mode == Some(mode))
                            .on_click(move |_, _, cx| {
                                entity.update(cx, |this, cx| {
                                    this.model.open_work_mode(mode);
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            });

        let actions = Toolbar::new("command-bar-actions").child(
            ToolbarGroup::new("command-bar-group")
                .label("Workspace actions")
                .child(back_btn)
                .child(reload_btn)
                .child(new_id_btn)
                .content(modes_btn),
        );

        TitleBar::new()
            .h(size_for("titlebar-height", scale) + size_for("space-2", scale))
            .px(size_for("space-3", scale))
            .bg(color("bg-1", theme))
            .border_b_1()
            .border_color(color("line", theme))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(
                        Self::brand(theme, scale, cx)
                            .track_focus(self.focus_handle_for(FocusTarget::Dashboard)),
                    )
                    .children(file_section.map(|s| Self::command_bar_menu_button("menu-file", s)))
                    .children(edit_section.map(|s| Self::command_bar_menu_button("menu-edit", s)))
                    .children(help_section.map(|s| Self::command_bar_menu_button("menu-help", s)))
                    .child(self.workspace_selector(cx))
                    .child(self.focus_chip())
                    .child(self.global_jump_trigger(cx))
                    .child(actions),
            )
    }

    pub(super) fn status_bar(&self) -> StatusBar {
        let theme = self.theme;
        let scale = self.display_scale;
        let ready = self.model.workspace_state() == WorkspaceState::Ready;
        let dot_color = if ready {
            color("covered", theme)
        } else if self.model.error().is_some() {
            color("uncovered", theme)
        } else {
            color("ink-faint", theme)
        };
        let path = self
            .model
            .manifest_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "No workspace open".to_string());
        let sources = self.model.source_file_names().join(", ");
        let center_text = status_bar_center_text(&self.model);
        let progress = self.model.progress();
        let right_metrics = status_bar_metrics_text(&self.model);

        StatusBar::new()
            .h(size_for("statusbar-height", scale))
            .px(size_for("space-3", scale))
            .bg(color("bg-1", theme))
            .border_color(color("line", theme))
            .text_size(size_for("caption", scale))
            .line_height(line_height_for("caption", scale))
            .left(
                div()
                    .flex()
                    .items_center()
                    .gap(size_for("space-2", scale))
                    .child(
                        div()
                            .size(size_for("space-2", scale))
                            .rounded_full()
                            .bg(dot_color),
                    )
                    .child(
                        Self::text(TextRole::Path, path)
                            .truncate()
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color("ink", theme)),
                    )
                    .child(
                        Self::text(
                            TextRole::Ui,
                            "Read-only GUI (changes saved in external editor)",
                        )
                        .text_size(size_for("caption", scale))
                        .line_height(line_height_for("caption", scale))
                        .text_color(color("ink-muted", theme)),
                    )
                    .children((!sources.is_empty()).then(|| {
                        Self::text(TextRole::Path, sources)
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color("ink-faint", theme))
                    })),
            )
            .children(center_text.map(|text| {
                Self::text(TextRole::Ui, text)
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .text_color(color("ink", theme))
                    .font_weight(FontWeight::SEMIBOLD)
            }))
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
            .right(
                Self::text(TextRole::Ui, right_metrics)
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .text_color(color("ink-muted", theme)),
            )
    }
}
