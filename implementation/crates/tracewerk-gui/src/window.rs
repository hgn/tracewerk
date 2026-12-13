//! The Tracewerk window: toolbar, requirement tree, trace graph or coverage overview,
//! inspector and status bar.
//! No analysis logic lives here. All data comes from `ViewModel`.

use std::path::PathBuf;

use gpui::{
    App, Context, Entity, FocusHandle, FontWeight, Hsla, IntoElement, KeyBinding, Menu, MenuItem,
    ParentElement, PathPromptOptions, Render, ScrollHandle, Styled, Window, div, prelude::*, px,
    rgb,
};
use gpui_kit::base::GlobalState;
use gpui_kit::component::menu::AppMenuBar;

use tracewerk_core::LinkRole;
use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::model::{
    AppCommand, Clipboard, MenuItemId, ProgressOperation, Shortcut, ViewModel,
};
use tracewerk_gui::tokens;

#[path = "diagnostics.rs"]
mod diagnostics;
#[path = "draft-view.rs"]
mod draft_view;
#[path = "explorer.rs"]
mod explorer;
#[path = "graph.rs"]
mod graph;
#[path = "inspector.rs"]
mod inspector;
#[path = "overview.rs"]
mod overview;
#[path = "revision-view.rs"]
mod revision_view;
#[path = "settings-view.rs"]
mod settings_view;
#[path = "toolbar.rs"]
mod toolbar;
#[path = "widgets.rs"]
mod widgets;

gpui_kit::actions!(
    tracewerk_menu,
    [
        OpenSettings,
        SetThemeLight,
        SetThemeDark,
        QuitApp,
        OpenWorkspace,
        ReloadWorkspace,
        CloseWorkspace,
        NewId,
        UndoAction,
        RedoAction,
        CopyId,
        CopyDefinition,
        FindAction,
        BackAction,
        ShowKeyboardShortcuts,
        ShowAbout
    ]
);

fn color(name: &str, theme: tokens::Theme) -> Hsla {
    let hex = tokens::color_value(name, theme).expect("token exists");
    rgb(hex).into()
}

fn size(name: &str) -> gpui::Pixels {
    px(tokens::length(name).expect("token exists"))
}

struct GpuiClipboard<'a, 'b> {
    cx: &'a mut Context<'b, TracewerkWindow>,
}

impl Clipboard for GpuiClipboard<'_, '_> {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.cx
            .write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
        Ok(())
    }
}

pub struct TracewerkWindow {
    model: ViewModel,
    theme: tokens::Theme,
    menu_bar: Entity<AppMenuBar>,
    search_focus: FocusHandle,
    draft_title_focus: FocusHandle,
    draft_description_focus: FocusHandle,
    tree_scroll: ScrollHandle,
    last_tree_scroll_offset: usize,
    revision_error: Option<(String, String)>,
}

impl TracewerkWindow {
    pub fn new(model: ViewModel, cx: &mut Context<Self>) -> Self {
        let theme = model.theme();
        Self::sync_app_menus(&model, cx);
        let menu_bar = AppMenuBar::new(cx);
        Self {
            model,
            theme,
            menu_bar,
            search_focus: cx.focus_handle(),
            draft_title_focus: cx.focus_handle(),
            draft_description_focus: cx.focus_handle(),
            tree_scroll: ScrollHandle::new(),
            last_tree_scroll_offset: 0,
            revision_error: None,
        }
    }

    fn sync_app_menus(model: &ViewModel, cx: &mut App) {
        let menus: Vec<Menu> = model
            .menu_bar()
            .into_iter()
            .map(|section| {
                let items: Vec<gpui::MenuItem> = section
                    .items
                    .into_iter()
                    .map(|entry| {
                        let action: Box<dyn gpui::Action> = match entry.id {
                            MenuItemId::Settings => Box::new(OpenSettings),
                            MenuItemId::ThemeLight => Box::new(SetThemeLight),
                            MenuItemId::ThemeDark => Box::new(SetThemeDark),
                            MenuItemId::Quit => Box::new(QuitApp),
                            MenuItemId::OpenWorkspace => Box::new(OpenWorkspace),
                            MenuItemId::Reload => Box::new(ReloadWorkspace),
                            MenuItemId::CloseWorkspace => Box::new(CloseWorkspace),
                            MenuItemId::NewId => Box::new(NewId),
                            MenuItemId::Undo => Box::new(UndoAction),
                            MenuItemId::Redo => Box::new(RedoAction),
                            MenuItemId::CopyId => Box::new(CopyId),
                            MenuItemId::CopyDefinition => Box::new(CopyDefinition),
                            MenuItemId::Find => Box::new(FindAction),
                            MenuItemId::KeyboardShortcuts => Box::new(ShowKeyboardShortcuts),
                            MenuItemId::AboutTracewerk => Box::new(ShowAbout),
                        };
                        MenuItem::Action {
                            name: entry.label.into(),
                            action,
                            os_action: None,
                            checked: entry.checked,
                            disabled: !entry.enabled,
                        }
                    })
                    .collect();
                Menu::new(section.label).items(items)
            })
            .collect();
        let owned = menus.into_iter().map(Menu::owned).collect();
        GlobalState::global_mut(cx).set_app_menus(owned);
    }

    pub(super) fn dispatch_command(
        &mut self,
        cmd: AppCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let progress_id = matches!(cmd, AppCommand::Reload)
            .then(|| self.model.begin_operation(ProgressOperation::Reload));
        let handled = self.model.dispatch(cmd);
        if let Some(op_id) = progress_id {
            if handled && self.model.error().is_none() {
                self.model.finish_operation(op_id);
            } else {
                self.model.fail_operation(op_id);
            }
        }
        if handled {
            match cmd {
                AppCommand::OpenWorkspace => self.open_chooser(cx),
                AppCommand::Find => self.search_focus.focus(window, cx),
                AppCommand::NewId => self.draft_title_focus.focus(window, cx),
                AppCommand::CopyId => self.copy_id(cx),
                AppCommand::CopyDefinition => self.copy_definition(cx),
                AppCommand::Quit => cx.quit(),
                AppCommand::SetTheme(_) => self.theme = self.model.theme(),
                _ => {}
            }
            Self::sync_app_menus(&self.model, cx);
            self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            cx.notify();
        }
    }

    pub(super) fn link_role_label(role: LinkRole) -> &'static str {
        match role {
            LinkRole::Ref => "REF",
            LinkRole::Arch => "ARCH",
            LinkRole::Impl => "IMPL",
            LinkRole::Ver => "VER",
            LinkRole::Def => "DEF",
        }
    }

    pub(super) fn copy_id(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_id_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
        cx.notify();
    }

    pub(super) fn copy_definition(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_definition_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
        cx.notify();
    }

    pub(super) fn copy_plain_text(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_plain_text_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
        cx.notify();
    }

    pub(super) fn copy_link(&mut self, role: LinkRole, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_link_with(role, &mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
        cx.notify();
    }

    pub(super) fn retry_copy(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.retry_copy_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
        cx.notify();
    }

    fn open_chooser(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose the manifest file (tracewerk.toml)".into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen: Option<PathBuf> = match receiver.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            if let Some(path) = chosen {
                this.update(cx, |this, cx| {
                    let op_id = this.model.begin_operation(ProgressOperation::Open);
                    this.model.open_path(&path);
                    if this.model.error().is_some() {
                        this.model.fail_operation(op_id);
                    } else {
                        this.model.finish_operation(op_id);
                    }
                    Self::sync_app_menus(&this.model, cx);
                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}

impl Render for TracewerkWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.theme = self.model.theme();
        let viewport = window.viewport_size();
        let metrics = tracewerk_gui::layout::compute_layout(
            f32::from(viewport.width),
            f32::from(viewport.height),
        );
        let offset = self.model.tree_scroll_offset();
        if offset != self.last_tree_scroll_offset {
            self.tree_scroll.scroll_to_item(offset);
            self.last_tree_scroll_offset = offset;
        }
        let root = fonts::with_role(div(), TextRole::Ui)
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.dispatch_command(AppCommand::OpenSettings, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SetThemeLight, window, cx| {
                this.dispatch_command(AppCommand::SetTheme(tokens::Theme::Light), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SetThemeDark, window, cx| {
                this.dispatch_command(AppCommand::SetTheme(tokens::Theme::Dark), window, cx);
            }))
            .on_action(cx.listener(|this, _: &QuitApp, window, cx| {
                this.dispatch_command(AppCommand::Quit, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenWorkspace, window, cx| {
                this.dispatch_command(AppCommand::OpenWorkspace, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ReloadWorkspace, window, cx| {
                this.dispatch_command(AppCommand::Reload, window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseWorkspace, window, cx| {
                this.dispatch_command(AppCommand::CloseWorkspace, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewId, window, cx| {
                this.dispatch_command(AppCommand::NewId, window, cx);
            }))
            .on_action(cx.listener(|this, _: &UndoAction, window, cx| {
                this.dispatch_command(AppCommand::Undo, window, cx);
            }))
            .on_action(cx.listener(|this, _: &RedoAction, window, cx| {
                this.dispatch_command(AppCommand::Redo, window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopyId, window, cx| {
                this.dispatch_command(AppCommand::CopyId, window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopyDefinition, window, cx| {
                this.dispatch_command(AppCommand::CopyDefinition, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FindAction, window, cx| {
                this.dispatch_command(AppCommand::Find, window, cx);
            }))
            .on_action(cx.listener(|this, _: &BackAction, window, cx| {
                this.dispatch_command(AppCommand::Back, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowKeyboardShortcuts, window, cx| {
                this.dispatch_command(AppCommand::ShowKeyboardShortcuts, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowAbout, window, cx| {
                this.dispatch_command(AppCommand::ShowAbout, window, cx);
            }))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.model.handle_shortcut(Shortcut::Esc);
                    cx.stop_propagation();
                    cx.notify();
                } else if event.keystroke.key == "tab" {
                    this.model.handle_shortcut(Shortcut::Tab);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .bg(color("bg-0", self.theme))
            .text_color(color("ink", self.theme))
            .text_size(size("body"))
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h(size("titlebar-height"))
                    .px(size("space-2"))
                    .bg(color("bg-1", self.theme))
                    .border_b_1()
                    .border_color(color("line", self.theme))
                    .child(self.menu_bar.clone()),
            )
            .child(self.toolbar(cx, &metrics));

        if self.model.settings_open() {
            return root.child(self.settings_panel(cx)).child(self.status_bar());
        }

        if !self.model.diagnostics().is_empty() {
            return root
                .child(self.diagnostics_panel(cx))
                .child(self.status_bar());
        }

        let center = match self.graph_panel(cx) {
            Some(graph) => graph,
            None => self.overview_panel(cx, &metrics),
        };
        root.children(self.model.id_generation_error().map(|err| {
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
                        cx.listener(|this, _, _, cx| {
                            let op_id = this.model.begin_operation(ProgressOperation::Retry);
                            match this.model.retry_new_id() {
                                Ok(_) => this.model.finish_operation(op_id),
                                Err(_) => this.model.fail_operation(op_id),
                            }
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        }),
                    ),
                )
        }))
        .children(self.revision_error.as_ref().and_then(|(id, reason)| {
            (self.model.selected_id() == Some(id.as_str()))
                .then(|| Self::caption(reason.clone(), self.theme).px(size("space-3")))
        }))
        .children(self.draft_form_panel(cx))
        .children(self.model.discard_confirmation_pending().then(|| {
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
                                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                    cx.notify();
                                })),
                        ),
                )
        }))
        .children(self.model.close_confirmation_pending().then(|| {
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
                    "Discard active draft changes and close workspace?",
                ))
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
                            Self::toolbar_button(
                                "confirm-close",
                                "Close Workspace",
                                true,
                                true,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.confirm_close_workspace();
                                cx.notify();
                            })),
                        ),
                )
        }))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .children(metrics.panes.explorer.then(|| self.explorer(cx, &metrics)))
                .child(center)
                .children(
                    metrics
                        .panes
                        .inspector
                        .then(|| self.inspector(&metrics, cx))
                        .flatten(),
                ),
        )
        .child(self.status_bar())
    }
}

pub fn run(model: ViewModel) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-q", QuitApp, None),
                KeyBinding::new("ctrl-o", OpenWorkspace, None),
                KeyBinding::new("ctrl-r", ReloadWorkspace, None),
                KeyBinding::new("ctrl-n", NewId, None),
                KeyBinding::new("ctrl-z", UndoAction, None),
                KeyBinding::new("ctrl-shift-z", RedoAction, None),
                KeyBinding::new("ctrl-f", FindAction, None),
                KeyBinding::new("alt-left", BackAction, None),
            ]);
            cx.text_system()
                .add_fonts(
                    fonts::embedded_fonts()
                        .into_iter()
                        .map(std::borrow::Cow::Borrowed)
                        .collect(),
                )
                .expect("embedded fonts load");
            cx.activate(true);
            let opened = gpui_kit::open_window(gpui::WindowOptions::default(), cx, move |_, cx| {
                cx.new(|cx| TracewerkWindow::new(model, cx))
            });
            cx.spawn(async move |_| opened.await.map(|_| ()))
                .detach_and_log_err(cx);
        });
}
