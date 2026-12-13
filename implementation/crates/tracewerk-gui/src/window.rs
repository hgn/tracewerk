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

use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::model::{AppCommand, MenuItemId, Shortcut, ViewModel};
use tracewerk_gui::tokens;

#[path = "diagnostics.rs"]
mod diagnostics;
#[path = "explorer.rs"]
mod explorer;
#[path = "graph.rs"]
mod graph;
#[path = "inspector.rs"]
mod inspector;
#[path = "overview.rs"]
mod overview;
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

pub struct TracewerkWindow {
    model: ViewModel,
    theme: tokens::Theme,
    menu_bar: Entity<AppMenuBar>,
    search_focus: FocusHandle,
    tree_scroll: ScrollHandle,
    last_tree_scroll_offset: usize,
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
            tree_scroll: ScrollHandle::new(),
            last_tree_scroll_offset: 0,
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

    fn dispatch_command(&mut self, cmd: AppCommand, window: &mut Window, cx: &mut Context<Self>) {
        let handled = self.model.dispatch(cmd);
        if handled {
            match cmd {
                AppCommand::OpenWorkspace => self.open_chooser(cx),
                AppCommand::Find => self.search_focus.focus(window, cx),
                AppCommand::Quit => cx.quit(),
                AppCommand::SetTheme(_) => self.theme = self.model.theme(),
                _ => {}
            }
            Self::sync_app_menus(&self.model, cx);
            self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            cx.notify();
        }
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
                    this.model.open_path(&path);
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
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.model.handle_shortcut(Shortcut::Esc);
                    cx.notify();
                } else if event.keystroke.modifiers.control
                    && event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("z")
                {
                    this.dispatch_command(AppCommand::Redo, window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "z" {
                    this.dispatch_command(AppCommand::Undo, window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "n" {
                    this.dispatch_command(AppCommand::NewId, window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "r" {
                    this.dispatch_command(AppCommand::Reload, window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "o" {
                    this.dispatch_command(AppCommand::OpenWorkspace, window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "q" {
                    this.dispatch_command(AppCommand::Quit, window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "f" {
                    this.dispatch_command(AppCommand::Find, window, cx);
                } else if event.keystroke.modifiers.alt && event.keystroke.key == "left" {
                    this.dispatch_command(AppCommand::Back, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .bg(color("bg-0", self.theme))
            .text_color(color("ink", self.theme))
            .text_size(size("body"))
            .child(self.menu_bar.clone())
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
                            let _ = this.model.retry_new_id();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        }),
                    ),
                )
        }))
        .children(self.model.draft_form().map(|draft| {
            let theme = self.theme;
            let title_text = if draft.title.is_empty() {
                "Untitled draft".to_string()
            } else {
                draft.title.clone()
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(size("space-3"))
                .py(size("space-2"))
                .bg(color("bg-1", theme))
                .border_b_1()
                .border_color(color("line", theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(size("space-3"))
                        .child(Self::badge(draft.draft_label, "ink-muted", "bg-3", theme))
                        .child(
                            Self::text(TextRole::Ui, title_text).font_weight(FontWeight::SEMIBOLD),
                        )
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
                        .child(
                            Self::toolbar_button(
                                "draft-undo",
                                "Undo",
                                false,
                                draft.can_undo,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.model.undo_draft() {
                                    Self::sync_app_menus(&this.model, cx);
                                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            Self::toolbar_button(
                                "draft-redo",
                                "Redo",
                                false,
                                draft.can_redo,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.model.redo_draft() {
                                    Self::sync_app_menus(&this.model, cx);
                                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            Self::toolbar_button("draft-discard", "Discard", false, true, theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.model.request_discard_draft();
                                    Self::sync_app_menus(&this.model, cx);
                                    this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                                    cx.notify();
                                })),
                        ),
                )
        }))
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
                        .then(|| self.inspector(&metrics))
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
