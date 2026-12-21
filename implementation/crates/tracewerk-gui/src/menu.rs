//! Headless top menu bar model and command dispatch (`REQ-0113`).

use crate::model::{ArrowDirection, FocusTarget, ViewModel, WorkMode, WorkspaceState};
use crate::tokens::Theme;

/// Top-level menu identifiers in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MenuId {
    Tracewerk,
    File,
    Edit,
    Help,
}

/// Individual menu item identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MenuItemId {
    Settings,
    ThemeLight,
    ThemeDark,
    Quit,
    OpenWorkspace,
    Reload,
    CloseWorkspace,
    NewId,
    Undo,
    Redo,
    CopyId,
    CopyDefinition,
    Find,
    KeyboardShortcuts,
    AboutTracewerk,
}

/// Headless command dispatched by menu items, toolbar buttons, and shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    OpenSettings,
    SetTheme(Theme),
    Quit,
    OpenWorkspace,
    Reload,
    CloseWorkspace,
    ShowDashboard,
    NewId,
    Undo,
    Redo,
    CopyId,
    CopyDefinition,
    Find,
    Back,
    OpenMode(WorkMode),
    OpenGlobalJump,
    ShowKeyboardShortcuts,
    ShowAbout,
}

/// Global and draft-editor keyboard shortcuts (`REQ-0072`, `REQ-0085`, `REQ-0086`, `REQ-0128`, `REQ-0129`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    CtrlN,
    CtrlF,
    CtrlR,
    CtrlK,
    Ctrl1,
    Ctrl2,
    Ctrl3,
    Ctrl4,
    Ctrl5,
    Ctrl6,
    AltLeft,
    CtrlZ,
    CtrlShiftZ,
    CtrlEnter,
    Esc,
    Tab,
    ShiftTab,
    Enter,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
}

/// One menu item in a top-level menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub id: MenuItemId,
    pub label: &'static str,
    pub shortcut: Option<&'static str>,
    pub enabled: bool,
    pub command: AppCommand,
    pub checked: bool,
}

/// One top-level menu section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSection {
    pub id: MenuId,
    pub label: &'static str,
    pub items: Vec<MenuEntry>,
}

/// Outcome of requesting `File -> Close Workspace`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseWorkspaceOutcome {
    Closed,
    ConfirmationRequired,
    NoWorkspace,
}

/// Orders top-level menus for the rendered bar so `File` sits immediately right of the app logo.
pub fn rendered_menu_sections(model: &ViewModel) -> Vec<MenuSection> {
    let mut sections = model.menu_bar();
    if let Some(pos) = sections.iter().position(|s| s.id == MenuId::File) {
        sections.rotate_left(pos);
    }
    sections
}

impl ViewModel {
    /// Returns the 4 top-level menus and their items in canonical order.
    pub fn menu_bar(&self) -> Vec<MenuSection> {
        let has_workspace = self.manifest_path().is_some();
        let ready = self.workspace_state() == WorkspaceState::Ready;
        let theme = self.theme();

        vec![
            MenuSection {
                id: MenuId::Tracewerk,
                label: "Tracewerk",
                items: vec![
                    MenuEntry {
                        id: MenuItemId::Settings,
                        label: "Settings",
                        shortcut: None,
                        enabled: true,
                        command: AppCommand::OpenSettings,
                        checked: self.settings_open(),
                    },
                    MenuEntry {
                        id: MenuItemId::ThemeLight,
                        label: "Theme: Light",
                        shortcut: None,
                        enabled: true,
                        command: AppCommand::SetTheme(Theme::Light),
                        checked: theme == Theme::Light,
                    },
                    MenuEntry {
                        id: MenuItemId::ThemeDark,
                        label: "Theme: Dark",
                        shortcut: None,
                        enabled: true,
                        command: AppCommand::SetTheme(Theme::Dark),
                        checked: theme == Theme::Dark,
                    },
                    MenuEntry {
                        id: MenuItemId::Quit,
                        label: "Quit",
                        shortcut: Some("Ctrl+Q"),
                        enabled: true,
                        command: AppCommand::Quit,
                        checked: false,
                    },
                ],
            },
            MenuSection {
                id: MenuId::File,
                label: "File",
                items: vec![
                    MenuEntry {
                        id: MenuItemId::OpenWorkspace,
                        label: "Open Workspace",
                        shortcut: Some("Ctrl+O"),
                        enabled: self.can_open(),
                        command: AppCommand::OpenWorkspace,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::Reload,
                        label: "Reload",
                        shortcut: Some("Ctrl+R"),
                        enabled: self.can_reload(),
                        command: AppCommand::Reload,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::CloseWorkspace,
                        label: "Close Workspace",
                        shortcut: None,
                        enabled: has_workspace,
                        command: AppCommand::CloseWorkspace,
                        checked: false,
                    },
                ],
            },
            MenuSection {
                id: MenuId::Edit,
                label: "Edit",
                items: vec![
                    MenuEntry {
                        id: MenuItemId::NewId,
                        label: "New ID",
                        shortcut: Some("Ctrl+N"),
                        enabled: true,
                        command: AppCommand::NewId,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::Undo,
                        label: "Undo",
                        shortcut: Some("Ctrl+Z"),
                        enabled: self.can_undo(),
                        command: AppCommand::Undo,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::Redo,
                        label: "Redo",
                        shortcut: Some("Ctrl+Shift+Z"),
                        enabled: self.can_redo(),
                        command: AppCommand::Redo,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::CopyId,
                        label: "Copy ID",
                        shortcut: None,
                        enabled: self.can_copy_id(),
                        command: AppCommand::CopyId,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::CopyDefinition,
                        label: "Copy Definition",
                        shortcut: None,
                        enabled: self.can_copy_definition(),
                        command: AppCommand::CopyDefinition,
                        checked: false,
                    },
                    MenuEntry {
                        id: MenuItemId::Find,
                        label: "Find",
                        shortcut: Some("Ctrl+F"),
                        enabled: ready,
                        command: AppCommand::Find,
                        checked: false,
                    },
                ],
            },
            MenuSection {
                id: MenuId::Help,
                label: "Help",
                items: vec![
                    MenuEntry {
                        id: MenuItemId::KeyboardShortcuts,
                        label: "Keyboard Shortcuts",
                        shortcut: None,
                        enabled: true,
                        command: AppCommand::ShowKeyboardShortcuts,
                        checked: self.shortcuts_dialog_open(),
                    },
                    MenuEntry {
                        id: MenuItemId::AboutTracewerk,
                        label: "About Tracewerk",
                        shortcut: None,
                        enabled: true,
                        command: AppCommand::ShowAbout,
                        checked: self.about_dialog_open(),
                    },
                ],
            },
        ]
    }

    /// Dispatches a menu, toolbar, or shortcut command. Returns `false` if disabled.
    pub fn dispatch(&mut self, cmd: AppCommand) -> bool {
        match cmd {
            AppCommand::OpenSettings => {
                self.open_settings();
                true
            }
            AppCommand::SetTheme(theme) => {
                self.set_theme(theme);
                true
            }
            AppCommand::Quit => {
                self.request_quit();
                true
            }
            AppCommand::OpenWorkspace => self.can_open(),
            AppCommand::Reload => {
                if self.can_reload() {
                    self.reload();
                    true
                } else {
                    false
                }
            }
            AppCommand::CloseWorkspace => {
                !matches!(self.close_workspace(), CloseWorkspaceOutcome::NoWorkspace)
            }
            AppCommand::ShowDashboard => {
                if self.is_new_id_modal_open() {
                    return false;
                }
                self.show_dashboard();
                true
            }
            AppCommand::NewId => self.open_new_id_modal().is_ok(),
            AppCommand::Undo => self.undo_draft(),
            AppCommand::Redo => self.redo_draft(),
            AppCommand::CopyId => self.can_copy_id(),
            AppCommand::CopyDefinition => self.can_copy_definition(),
            AppCommand::Find => {
                if self.workspace_state() == WorkspaceState::Ready {
                    self.focus = FocusTarget::Search;
                    self.search_selected = true;
                    true
                } else {
                    false
                }
            }
            AppCommand::Back => {
                if self.can_back() {
                    self.back();
                    true
                } else {
                    false
                }
            }
            AppCommand::OpenMode(mode) => {
                if self.is_new_id_modal_open() {
                    false
                } else {
                    self.open_work_mode(mode)
                }
            }
            AppCommand::OpenGlobalJump => {
                if self.is_new_id_modal_open() {
                    false
                } else {
                    self.open_global_jump()
                }
            }
            AppCommand::ShowKeyboardShortcuts => {
                self.open_shortcuts_dialog();
                true
            }
            AppCommand::ShowAbout => {
                self.open_about_dialog();
                true
            }
        }
    }

    /// Dispatches a keyboard shortcut through the same command path as buttons and menus (`REQ-0085`).
    pub fn handle_shortcut(&mut self, shortcut: Shortcut) -> bool {
        struct HeadlessClipboard;
        impl crate::model::Clipboard for HeadlessClipboard {
            fn write(&mut self, _text: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let mut clipboard = HeadlessClipboard;
        self.handle_shortcut_with_clipboard(shortcut, &mut clipboard)
    }

    /// Dispatches a keyboard shortcut with an explicit clipboard port (`REQ-0085`, `REQ-0152`).
    pub fn handle_shortcut_with_clipboard(
        &mut self,
        shortcut: Shortcut,
        clipboard: &mut dyn crate::model::Clipboard,
    ) -> bool {
        if self.is_new_id_modal_open()
            && matches!(
                shortcut,
                Shortcut::CtrlK
                    | Shortcut::Ctrl1
                    | Shortcut::Ctrl2
                    | Shortcut::Ctrl3
                    | Shortcut::Ctrl4
                    | Shortcut::Ctrl5
                    | Shortcut::Ctrl6
                    | Shortcut::Space
                    | Shortcut::ArrowUp
                    | Shortcut::ArrowDown
                    | Shortcut::ArrowLeft
                    | Shortcut::ArrowRight
            )
        {
            return false;
        }
        match shortcut {
            Shortcut::CtrlN => self.dispatch(AppCommand::NewId),
            Shortcut::CtrlF => self.dispatch(AppCommand::Find),
            Shortcut::CtrlR => self.dispatch(AppCommand::Reload),
            Shortcut::CtrlK => self.dispatch(AppCommand::OpenGlobalJump),
            Shortcut::Ctrl1 => self.dispatch(AppCommand::OpenMode(WorkMode::Specify)),
            Shortcut::Ctrl2 => self.dispatch(AppCommand::OpenMode(WorkMode::Trace)),
            Shortcut::Ctrl3 => self.dispatch(AppCommand::OpenMode(WorkMode::Repair)),
            Shortcut::Ctrl4 => self.dispatch(AppCommand::OpenMode(WorkMode::Change)),
            Shortcut::Ctrl5 => self.dispatch(AppCommand::OpenMode(WorkMode::Release)),
            Shortcut::Ctrl6 => self.dispatch(AppCommand::OpenMode(WorkMode::Setup)),
            Shortcut::AltLeft => self.dispatch(AppCommand::Back),
            Shortcut::CtrlZ => self.dispatch(AppCommand::Undo),
            Shortcut::CtrlShiftZ => self.dispatch(AppCommand::Redo),
            Shortcut::CtrlEnter => {
                if self.is_new_id_modal_open() {
                    self.copy_and_close_with(clipboard).is_ok()
                } else {
                    false
                }
            }
            Shortcut::Esc => {
                self.handle_escape();
                true
            }
            Shortcut::Tab => self.handle_tab(),
            Shortcut::ShiftTab => self.handle_shift_tab(),
            Shortcut::Enter => self.handle_enter(),
            Shortcut::Space => self.handle_space(),
            Shortcut::ArrowUp => self.handle_arrow(ArrowDirection::Up),
            Shortcut::ArrowDown => self.handle_arrow(ArrowDirection::Down),
            Shortcut::ArrowLeft => self.handle_arrow(ArrowDirection::Left),
            Shortcut::ArrowRight => self.handle_arrow(ArrowDirection::Right),
        }
    }

    /// Closes the current workspace, asking for confirmation if an edited draft exists.
    pub fn close_workspace(&mut self) -> CloseWorkspaceOutcome {
        if self.manifest_path().is_none() {
            return CloseWorkspaceOutcome::NoWorkspace;
        }
        if self.has_dirty_draft() {
            self.set_pending_open_path(None);
            self.set_close_confirmation_pending(true);
            return CloseWorkspaceOutcome::ConfirmationRequired;
        }
        self.clear_workspace();
        CloseWorkspaceOutcome::Closed
    }

    /// Confirms closing the workspace and discards any active draft.
    pub fn confirm_close_workspace(&mut self) {
        self.set_close_confirmation_pending(false);
        self.set_pending_open_path(None);
        self.clear_workspace();
    }

    /// Cancels closing or switching the workspace, keeping the workspace and draft intact.
    pub fn cancel_close_workspace(&mut self) {
        self.set_close_confirmation_pending(false);
        self.set_pending_open_path(None);
    }
}
