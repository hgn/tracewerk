//! The Tracewerk window: toolbar, requirement tree, trace graph or coverage overview,
//! inspector and status bar.
//! No analysis logic lives here. All data comes from `ViewModel`.

use gpui::{
    App, Context, FocusHandle, Hsla, IntoElement, KeyBinding, Menu, MenuItem, ParentElement,
    Render, ScrollStrategy, Styled, UniformListScrollHandle, Window, div, prelude::*, px, rgb,
};
use gpui_kit::base::GlobalState;
use gpui_kit::component::TitleBar;
use gpui_kit::component::input::{InputEvent, InputState, Paste};

use tracewerk_core::LinkRole;
use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::icons;
use tracewerk_gui::model::{
    ActiveView, AppCommand, BrowseMode, MenuItemId, Shortcut, ViewModel, rendered_menu_sections,
};
use tracewerk_gui::tokens;

#[path = "bench.rs"]
mod bench;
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
#[path = "matrix-view.rs"]
mod matrix_view;
#[path = "mode-views.rs"]
mod mode_views;
#[path = "overview.rs"]
mod overview;
#[path = "overview-baseline4.rs"]
mod overview_baseline4;
#[path = "overview-drilldown.rs"]
mod overview_drilldown;
#[path = "overview-violations.rs"]
mod overview_violations;
#[path = "pane-resize.rs"]
mod pane_resize;
#[path = "refine-graph.rs"]
mod refine_graph;
#[path = "repair-view.rs"]
mod repair_view;
#[path = "revision-view.rs"]
mod revision_view;
#[path = "settings-view.rs"]
mod settings_view;
#[path = "specify-view.rs"]
mod specify_view;
#[path = "toolbar.rs"]
mod toolbar;
#[path = "trace-view.rs"]
mod trace_view;
#[path = "widgets.rs"]
mod widgets;
#[path = "window-banners.rs"]
mod window_banners;
#[path = "window-focus.rs"]
mod window_focus;
#[path = "window-ops.rs"]
mod window_ops;
#[path = "window-rail.rs"]
mod window_rail;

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

fn kind_color(kind: tokens::ArtifactKind, theme: tokens::Theme) -> Hsla {
    let hex = tokens::artifact_kind_color_value(kind, theme);
    rgb(hex).into()
}

fn size(name: &str) -> gpui::Pixels {
    px(tokens::length(name).expect("token exists"))
}

fn size_for(name: &str, scale: tokens::DisplayScale) -> gpui::Pixels {
    px(tokens::length_for(name, scale).expect("token exists"))
}

fn line_height_for(name: &str, scale: tokens::DisplayScale) -> gpui::Pixels {
    px(tokens::line_height_for(name, scale).expect("type token exists"))
}

fn mode_icon(mode: tracewerk_gui::model::WorkMode) -> tracewerk_gui::icons::IconName {
    use tracewerk_gui::icons::IconName;
    use tracewerk_gui::model::WorkMode;
    match mode {
        WorkMode::Specify => IconName::ModeSpecify,
        WorkMode::Trace => IconName::ModeTrace,
        WorkMode::Repair => IconName::ModeRepair,
        WorkMode::Change => IconName::ModeChange,
        WorkMode::Release => IconName::ModeRelease,
        WorkMode::Setup => IconName::ModeSetup,
    }
}

pub(crate) fn apply_theme_font_size_to_theme(
    theme: &mut gpui_kit::component::Theme,
    scale: tokens::DisplayScale,
) {
    if let Some(body) = tokens::length_for("body", scale) {
        theme.font_size = px(body);
    }
}

pub(crate) fn apply_theme_font_size(cx: &mut App, scale: tokens::DisplayScale) {
    apply_theme_font_size_to_theme(gpui_kit::component::Theme::global_mut(cx), scale);
}

pub(crate) fn apply_theme_fonts(cx: &mut App) {
    gpui_kit::component::Theme::update(cx, |theme| {
        theme.font_family = fonts::INTER.into();
        theme.mono_font_family = fonts::JETBRAINS_MONO.into();
    });
}

/// Register the embedded fonts and initialize the toolkit theme so `gpui_kit::init`
/// never probes host fonts (which panics on minimal Linux hosts without the platform default monospace font).
pub(crate) fn init_kit_with_embedded_fonts(cx: &mut App) {
    init_kit_with_embedded_fonts_using(cx, gpui_kit::init);
}

fn init_kit_with_embedded_fonts_using(cx: &mut App, init_kit: impl FnOnce(&mut App)) {
    cx.text_system()
        .add_fonts(
            fonts::embedded_fonts()
                .into_iter()
                .map(std::borrow::Cow::Borrowed)
                .collect(),
        )
        .expect("embedded fonts load");
    let mut theme = gpui_kit::component::Theme::default();
    theme.font_family = fonts::INTER.into();
    theme.mono_font_family = fonts::JETBRAINS_MONO.into();
    cx.set_global(theme);
    init_kit(cx);
    let (light_theme, dark_theme) = {
        let registry = gpui_kit::component::ThemeRegistry::global(cx);
        (
            registry.default_light_theme().clone(),
            registry.default_dark_theme().clone(),
        )
    };
    gpui_kit::component::Theme::update(cx, |theme| {
        theme.light_theme = light_theme;
        theme.dark_theme = dark_theme;
    });
    gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
    apply_theme_font_size(cx, tokens::DisplayScale::Standard);
}

pub struct TracewerkWindow {
    model: ViewModel,
    theme: tokens::Theme,
    display_scale: tokens::DisplayScale,
    rem_size_initialized: bool,
    root_focus: FocusHandle,
    search_focus: FocusHandle,
    global_jump_input: Option<(gpui::Entity<InputState>, gpui::Subscription)>,
    category_search_focus: FocusHandle,
    repair_search_focus: FocusHandle,
    draft_title_focus: FocusHandle,
    draft_category_focus: FocusHandle,
    draft_description_focus: FocusHandle,
    analysis_focus: window_focus::AnalysisControlFocus,
    tree_scroll: UniformListScrollHandle,
    last_tree_scroll_offset: usize,
    saved_tree_scroll_px: Option<(usize, gpui::Point<gpui::Pixels>)>,
    /// Focus ID whose refinement graph shows all cards instead of the capped set.
    refine_graph_expanded: Option<String>,
    revision_error: Option<(String, String)>,
    bench: Option<bench::BenchState>,
    covered_button_bounds: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    covered_results_rendered: std::rc::Rc<std::cell::Cell<bool>>,
}

impl TracewerkWindow {
    fn focus_global_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.model.global_jump_query().to_owned();
        let (input, _) = self.global_jump_input.get_or_insert_with(|| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(query.clone())
                    .placeholder("Jump by Tracewerk ID, OPS code, title, or category path...")
            });
            let subscription = cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) && this.model.global_jump_open() {
                    this.model
                        .set_global_jump_query(input.read(cx).value().as_ref());
                    cx.notify();
                }
            });
            (input, subscription)
        });
        input.update(cx, |input, cx| {
            if input.value().as_ref() != query {
                input.set_value(query, window, cx);
            }
            input.focus(window, cx);
        });
    }

    /// GPUI-Kit components (menus, key chips, buttons) read the kit theme, not our tokens,
    /// so its mode follows ours. Only switch on a change: switching refreshes every window.
    fn sync_kit_theme(theme: tokens::Theme, cx: &mut App) {
        use gpui_kit::component::theme::{Theme as KitTheme, ThemeMode};
        let dark = matches!(theme, tokens::Theme::Dark);
        let mode_matches =
            cx.has_global::<KitTheme>() && KitTheme::global(cx).mode.is_dark() == dark;
        if !mode_matches {
            let mode = if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            KitTheme::change(mode, None, cx);
        }
        let current = KitTheme::global(cx);
        if current.font_family.as_ref() != fonts::INTER
            || current.mono_font_family.as_ref() != fonts::JETBRAINS_MONO
        {
            apply_theme_fonts(cx);
        }
    }

    pub fn new(
        mut model: ViewModel,
        initial_manifest: Option<std::path::PathBuf>,
        launch_start: std::time::Instant,
        cx: &mut Context<Self>,
    ) -> Self {
        if ViewModel::detect_os_reduced_motion() {
            model.set_os_reduced_motion(true);
        }
        model.restore_pane_widths();
        let theme = model.theme();
        Self::sync_app_menus(&model, cx);
        cx.bind_keys([KeyBinding::new(
            "ctrl-shift-v",
            Paste,
            Some("GlobalJump > Input"),
        )]);
        let mut window = Self {
            model,
            theme,
            display_scale: tokens::DisplayScale::Standard,
            rem_size_initialized: false,
            root_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            global_jump_input: None,
            category_search_focus: cx.focus_handle(),
            repair_search_focus: cx.focus_handle(),
            draft_title_focus: cx.focus_handle(),
            draft_category_focus: cx.focus_handle(),
            draft_description_focus: cx.focus_handle(),
            analysis_focus: window_focus::AnalysisControlFocus::new(cx),
            tree_scroll: UniformListScrollHandle::new(),
            last_tree_scroll_offset: 0,
            saved_tree_scroll_px: None,
            refine_graph_expanded: None,
            revision_error: None,
            bench: bench::BenchState::from_env(launch_start),
            covered_button_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            covered_results_rendered: std::rc::Rc::new(std::cell::Cell::new(false)),
        };
        if let Some(path) = initial_manifest
            && let Some(request) = window.model.begin_open(&path)
        {
            window.run_analysis(request, cx);
        }
        window
    }

    fn sync_app_menus(model: &ViewModel, cx: &mut App) {
        let menus: Vec<Menu> = rendered_menu_sections(model)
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

    pub(super) fn sync_tree_scroll_from_handle(&mut self) {
        if self.model.dashboard_shown() {
            return;
        }
        let Some(top) = first_visible_tree_row(&self.tree_scroll, self.model.visible_row_count())
        else {
            return;
        };
        let exact_offset = {
            let state = self.tree_scroll.0.borrow();
            state
                .deferred_scroll_to_item
                .is_none()
                .then(|| state.base_handle.offset())
        };
        if let Some(px_offset) = exact_offset {
            self.saved_tree_scroll_px = Some((top, px_offset));
        } else if self
            .saved_tree_scroll_px
            .is_some_and(|(saved_row, _)| saved_row != top)
        {
            self.saved_tree_scroll_px = None;
        }
        if top != self.last_tree_scroll_offset {
            self.model.set_tree_scroll_offset(top);
            self.last_tree_scroll_offset = top;
        }
    }

    pub(super) fn restore_tree_scroll_to_handle(&mut self) {
        let offset = self.model.tree_scroll_offset();
        apply_tree_scroll(&self.tree_scroll, offset, &mut self.saved_tree_scroll_px);
        self.last_tree_scroll_offset = offset;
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
}

impl Render for TracewerkWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.model.should_record_feedback() {
            cx.on_next_frame(window, |this, _, _| {
                let _ = this.model.record_feedback_presented();
            });
        }
        self.maybe_drive_bench(window, cx);
        self.theme = self.model.theme();
        Self::sync_kit_theme(self.theme, cx);
        let viewport = window.viewport_size();
        let metrics = self
            .model
            .resize(f32::from(viewport.width), f32::from(viewport.height));
        if !self.rem_size_initialized || metrics.display_scale != self.display_scale {
            self.display_scale = metrics.display_scale;
            self.rem_size_initialized = true;
            apply_theme_font_size(cx, self.display_scale);
            window.set_rem_size(size_for("body", self.display_scale));
        }
        let scale = self.display_scale;
        let offset = self.model.tree_scroll_offset();
        if offset != self.last_tree_scroll_offset {
            apply_tree_scroll(&self.tree_scroll, offset, &mut self.saved_tree_scroll_px);
            self.last_tree_scroll_offset = offset;
        } else {
            self.sync_tree_scroll_from_handle();
        }
        let root = fonts::with_role(div(), TextRole::Ui)
            .track_focus(&self.root_focus)
            .on_drag_move(cx.listener(Self::on_pane_drag_move))
            .on_drop(
                cx.listener(|this, _: &tracewerk_gui::model::SidePane, _, _| {
                    this.model.save_pane_widths();
                }),
            )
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
                let ctrl = event.keystroke.modifiers.control;
                if ctrl
                    && event.keystroke.key.as_str() == "enter"
                    && this.model.is_new_id_modal_open()
                {
                    this.copy_and_close(cx);
                    return;
                }
                let shortcut = match event.keystroke.key.as_str() {
                    "1" if ctrl => Some(Shortcut::Ctrl1),
                    "2" if ctrl => Some(Shortcut::Ctrl2),
                    "3" if ctrl => Some(Shortcut::Ctrl3),
                    "4" if ctrl => Some(Shortcut::Ctrl4),
                    "5" if ctrl => Some(Shortcut::Ctrl5),
                    "6" if ctrl => Some(Shortcut::Ctrl6),
                    "k" if ctrl => Some(Shortcut::CtrlK),
                    "escape" => Some(Shortcut::Esc),
                    "tab" if event.keystroke.modifiers.shift => Some(Shortcut::ShiftTab),
                    "tab" => Some(Shortcut::Tab),
                    "enter" => Some(Shortcut::Enter),
                    "space"
                        if this.model.active_view() == ActiveView::Trace
                            && !this.model.global_jump_open()
                            && !this.model.settings_open()
                            && !this.model.shortcuts_dialog_open()
                            && !this.model.about_dialog_open()
                            && !this.model.close_confirmation_pending()
                            && !this.model.discard_confirmation_pending()
                            && !this.search_focus.is_focused(window)
                            && !this.category_search_focus.is_focused(window)
                            && !this.repair_search_focus.is_focused(window)
                            && !this.draft_title_focus.is_focused(window)
                            && !this.draft_category_focus.is_focused(window)
                            && !this.draft_description_focus.is_focused(window) =>
                    {
                        Some(Shortcut::Space)
                    }
                    "up" => Some(Shortcut::ArrowUp),
                    "down" => Some(Shortcut::ArrowDown),
                    "left" => Some(Shortcut::ArrowLeft),
                    "right" => Some(Shortcut::ArrowRight),
                    _ => None,
                };
                if let Some(shortcut) = shortcut
                    && this.model.handle_shortcut(shortcut)
                {
                    if shortcut == Shortcut::CtrlK && this.model.global_jump_open() {
                        this.focus_global_jump(window, cx);
                    } else {
                        this.sync_focus(window, cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(color("bg-0", self.theme))
            .text_color(color("ink", self.theme))
            .text_size(size_for("body", scale))
            .line_height(line_height_for("body", scale))
            .child(self.command_bar(cx, &metrics));

        if self.model.settings_open() {
            return root.child(self.settings_panel(cx)).child(self.status_bar());
        }

        if !self.model.diagnostics().is_empty() {
            return root
                .child(self.diagnostics_panel(cx))
                .child(self.status_bar());
        }

        let background_view = self.model.workspace_view();
        let graph = match background_view {
            ActiveView::Tree => self.graph_panel(cx),
            ActiveView::NoWorkspace
            | ActiveView::Dashboard
            | ActiveView::FailedList
            | ActiveView::NewId
            | ActiveView::Revision
            | ActiveView::Trace
            | ActiveView::Repair
            | ActiveView::Release
            | ActiveView::Setup => None,
        };
        let specify_by_category = background_view == ActiveView::Tree
            && metrics.panes.explorer
            && self.model.has_categories()
            && self.model.browse_mode() == BrowseMode::Categories;
        let center = if specify_by_category {
            self.specify_center_panel(cx)
        } else {
            match (
                center_content(background_view, metrics.panes.explorer, graph.is_some()),
                graph,
            ) {
                (CenterContent::Overview, _) => self.overview_panel(cx, &metrics),
                (CenterContent::LayeredTrace, _) => self.trace_mode_panel(cx),
                (CenterContent::RepairQueue, _) => self.repair_mode_panel(cx),
                (CenterContent::RevisionAndImpact, _) => self.change_mode_panel(),
                (CenterContent::CoverageMatrix, _) => self.release_mode_panel(cx),
                (CenterContent::SourceSetup, _) => self.setup_mode_panel(cx),
                (CenterContent::ExplorerAboveGraph, Some(graph)) => div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(
                        self.explorer(cx, &metrics)
                            .flex_1()
                            .w_full()
                            .border_r_0()
                            .border_b_1(),
                    )
                    .child(graph),
                (CenterContent::ExplorerOnly, _) | (CenterContent::ExplorerAboveGraph, None) => {
                    self.explorer(cx, &metrics).flex_1().w_full().border_r_0()
                }
                (CenterContent::GraphOnly, Some(graph)) => graph,
                (CenterContent::EmptyTreePrompt, _) | (CenterContent::GraphOnly, None) => div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_center()
                    .justify_center()
                    .bg(color("bg-0", self.theme))
                    .child(Self::caption_at(
                        "Select a requirement from the tree",
                        self.theme,
                        scale,
                    )),
            }
        };
        self.finish_covered_render_bench(window, cx);
        root.children(self.id_generation_error_banner(cx))
            .children(self.revision_error.as_ref().and_then(|(id, reason)| {
                (self.model.selected_id() == Some(id.as_str())).then(|| {
                    Self::caption_at(reason.clone(), self.theme, scale)
                        .px(size_for("space-3", scale))
                })
            }))
            .children(self.discard_confirmation_banner(cx))
            .children(self.close_confirmation_banner(cx))
            .children(self.new_id_reload_banner(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.work_mode_rail(cx))
                    .children(
                        should_render_explorer(background_view, metrics.panes.explorer)
                            .then(|| self.explorer(cx, &metrics)),
                    )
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
            .children(self.global_jump_modal(cx))
            .children(self.draft_form_panel(cx))
    }
}

pub fn run_with_start(
    model: ViewModel,
    initial_manifest: Option<std::path::PathBuf>,
    launch_start: std::time::Instant,
) {
    gpui_kit::application()
        .with_assets(tracewerk_gui::icons::TracewerkAssets)
        .run(move |cx: &mut App| {
            init_kit_with_embedded_fonts(cx);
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
            cx.activate(true);
            let mut options = gpui::WindowOptions {
                app_id: Some(icons::APP_ID.to_string()),
                icon: window_app_icon(),
                ..TitleBar::window_options()
            };
            if let Some(titlebar) = options.titlebar.as_mut() {
                titlebar.title = Some("Tracewerk".into());
            }
            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                let view =
                    cx.new(|cx| TracewerkWindow::new(model, initial_manifest, launch_start, cx));
                // Without an initial focus, key bindings such as Ctrl+1..6 do not fire until
                // the user clicks into the window.
                let root_focus = view.read(cx).root_focus.clone();
                root_focus.focus(window, cx);
                view
            });
            cx.spawn(async move |_| opened.await.map(|_| ()))
                .detach_and_log_err(cx);
        });
}

fn window_app_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(icons::TracewerkAssets));
    // gpui::SvgRenderer::render_single_frame multiplies scale_factor by SMOOTH_SVG_SCALE_FACTOR (2.0).
    let rendered = renderer
        .render_single_frame(icons::APP_ICON_LIGHT_SVG, 0.5)
        .ok()?;
    let size = rendered.size(0);
    let bgra = rendered.as_bytes(0)?;
    let width = u32::try_from(size.width.0).ok()?;
    let height = u32::try_from(size.height.0).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let mut rgba = Vec::with_capacity(bgra.len());
    for px in bgra.as_chunks::<4>().0 {
        rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    image::RgbaImage::from_raw(width, height, rgba).map(std::sync::Arc::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CenterContent {
    Overview,
    ExplorerOnly,
    ExplorerAboveGraph,
    GraphOnly,
    EmptyTreePrompt,
    LayeredTrace,
    RepairQueue,
    RevisionAndImpact,
    CoverageMatrix,
    SourceSetup,
}

fn center_content(
    active_view: ActiveView,
    has_separate_explorer: bool,
    has_graph: bool,
) -> CenterContent {
    match active_view {
        ActiveView::NoWorkspace | ActiveView::Dashboard | ActiveView::FailedList => {
            CenterContent::Overview
        }
        ActiveView::Trace => CenterContent::LayeredTrace,
        ActiveView::Repair => CenterContent::RepairQueue,
        ActiveView::Revision => CenterContent::RevisionAndImpact,
        ActiveView::Release => CenterContent::CoverageMatrix,
        ActiveView::Setup => CenterContent::SourceSetup,
        ActiveView::Tree | ActiveView::NewId => match (has_separate_explorer, has_graph) {
            (false, true) => CenterContent::ExplorerAboveGraph,
            (false, false) => CenterContent::ExplorerOnly,
            (true, true) => CenterContent::GraphOnly,
            (true, false) => CenterContent::EmptyTreePrompt,
        },
    }
}

fn should_render_explorer(active_view: ActiveView, pane_enabled: bool) -> bool {
    pane_enabled
        && matches!(
            active_view,
            ActiveView::Tree | ActiveView::NewId | ActiveView::Revision
        )
}

fn first_visible_tree_row(scroll: &UniformListScrollHandle, row_count: usize) -> Option<usize> {
    let state = scroll.0.borrow();
    let laid_out = f32::from(state.base_handle.bounds().size.height) > 0.0
        || state
            .last_item_size
            .is_some_and(|item_size| f32::from(item_size.item.height) > 0.0);
    if !laid_out {
        return None;
    }
    if let Some(deferred) = state.deferred_scroll_to_item.as_ref() {
        return Some(deferred.item_index);
    }
    if row_count == 0 {
        return Some(0);
    }
    let last_size = state.last_item_size?;
    let content_height = f32::from(last_size.contents.height);
    if content_height <= 0.0 {
        return Some(0);
    }
    let row_height = content_height / row_count as f32;
    let scroll_top = (-f32::from(state.base_handle.offset().y)).max(0.0);
    let idx = (scroll_top / row_height).floor() as usize;
    Some(idx.min(row_count.saturating_sub(1)))
}

fn apply_tree_scroll(
    scroll: &UniformListScrollHandle,
    offset: usize,
    saved_px: &mut Option<(usize, gpui::Point<gpui::Pixels>)>,
) {
    if let Some((saved_row, px_offset)) = *saved_px
        && saved_row == offset
    {
        let mut state = scroll.0.borrow_mut();
        state.deferred_scroll_to_item = None;
        state.base_handle.set_offset(px_offset);
        return;
    }
    *saved_px = None;
    scroll.scroll_to_item(offset, ScrollStrategy::Top);
}

#[cfg(test)]
#[path = "window-tests.rs"]
mod tests;
