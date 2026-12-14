//! The Tracewerk window: toolbar, requirement tree, trace graph or coverage overview,
//! inspector and status bar.
//! No analysis logic lives here. All data comes from `ViewModel`.

use gpui::{
    App, Context, Entity, FocusHandle, Hsla, IntoElement, KeyBinding, Menu, MenuItem,
    ParentElement, Render, ScrollStrategy, Styled, UniformListScrollHandle, Window, div,
    prelude::*, px, rgb,
};
use gpui_kit::base::GlobalState;
use gpui_kit::component::menu::AppMenuBar;

use tracewerk_core::LinkRole;
use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::model::{ActiveView, AppCommand, MenuItemId, Shortcut, ViewModel, WorkMode};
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
#[path = "overview.rs"]
mod overview;
#[path = "overview-violations.rs"]
mod overview_violations;
#[path = "revision-view.rs"]
mod revision_view;
#[path = "settings-view.rs"]
mod settings_view;
#[path = "toolbar.rs"]
mod toolbar;
#[path = "widgets.rs"]
mod widgets;
#[path = "window-banners.rs"]
mod window_banners;
#[path = "window-focus.rs"]
mod window_focus;
#[path = "window-ops.rs"]
mod window_ops;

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

pub struct TracewerkWindow {
    model: ViewModel,
    theme: tokens::Theme,
    menu_bar: Entity<AppMenuBar>,
    root_focus: FocusHandle,
    search_focus: FocusHandle,
    category_search_focus: FocusHandle,
    draft_title_focus: FocusHandle,
    draft_description_focus: FocusHandle,
    analysis_focus: window_focus::AnalysisControlFocus,
    tree_scroll: UniformListScrollHandle,
    last_tree_scroll_offset: usize,
    revision_error: Option<(String, String)>,
    bench: Option<bench::BenchState>,
    covered_button_bounds: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    covered_results_rendered: std::rc::Rc<std::cell::Cell<bool>>,
}

impl TracewerkWindow {
    pub fn new(
        mut model: ViewModel,
        initial_manifest: Option<std::path::PathBuf>,
        launch_start: std::time::Instant,
        cx: &mut Context<Self>,
    ) -> Self {
        if ViewModel::detect_os_reduced_motion() {
            model.set_os_reduced_motion(true);
        }
        let theme = model.theme();
        Self::sync_app_menus(&model, cx);
        let menu_bar = AppMenuBar::new(cx);
        let mut window = Self {
            model,
            theme,
            menu_bar,
            root_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            category_search_focus: cx.focus_handle(),
            draft_title_focus: cx.focus_handle(),
            draft_description_focus: cx.focus_handle(),
            analysis_focus: window_focus::AnalysisControlFocus::new(cx),
            tree_scroll: UniformListScrollHandle::new(),
            last_tree_scroll_offset: 0,
            revision_error: None,
            bench: bench::BenchState::from_env(launch_start),
            covered_button_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            covered_results_rendered: std::rc::Rc::new(std::cell::Cell::new(false)),
        };
        if let Some(path) = initial_manifest {
            let request = window.model.begin_open(&path);
            window.run_analysis(request, cx);
        }
        window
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

    pub(super) fn sync_tree_scroll_from_handle(&mut self) {
        if self.model.dashboard_shown() {
            return;
        }
        let Some(top) = first_visible_tree_row(&self.tree_scroll, self.model.visible_row_count())
        else {
            return;
        };
        if top != self.last_tree_scroll_offset {
            self.model.set_tree_scroll_offset(top);
            self.last_tree_scroll_offset = top;
        }
    }

    pub(super) fn restore_tree_scroll_to_handle(&mut self) {
        let offset = self.model.tree_scroll_offset();
        self.tree_scroll.scroll_to_item(offset, ScrollStrategy::Top);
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
        let viewport = window.viewport_size();
        let metrics = self
            .model
            .resize(f32::from(viewport.width), f32::from(viewport.height));
        let offset = self.model.tree_scroll_offset();
        if offset != self.last_tree_scroll_offset {
            self.tree_scroll.scroll_to_item(offset, ScrollStrategy::Top);
            self.last_tree_scroll_offset = offset;
        } else {
            self.sync_tree_scroll_from_handle();
        }
        let root = fonts::with_role(div(), TextRole::Ui)
            .track_focus(&self.root_focus)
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
                    "up" => Some(Shortcut::ArrowUp),
                    "down" => Some(Shortcut::ArrowDown),
                    "left" => Some(Shortcut::ArrowLeft),
                    "right" => Some(Shortcut::ArrowRight),
                    _ => None,
                };
                if let Some(shortcut) = shortcut
                    && this.model.handle_shortcut(shortcut)
                {
                    this.sync_focus(window, cx);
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

        let graph = match self.model.active_view() {
            ActiveView::Tree
            | ActiveView::NewId
            | ActiveView::Revision
            | ActiveView::Trace
            | ActiveView::Repair
            | ActiveView::Release => self.graph_panel(cx),
            ActiveView::NoWorkspace
            | ActiveView::Dashboard
            | ActiveView::FailedList
            | ActiveView::Setup => None,
        };
        let center = match (
            center_content(
                self.model.active_view(),
                metrics.panes.explorer,
                graph.is_some(),
            ),
            graph,
        ) {
            (CenterContent::Overview, _) => self.overview_panel(cx, &metrics),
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
                .child(Self::caption(
                    "Select a requirement from the tree",
                    self.theme,
                )),
        };
        self.finish_covered_render_bench(window, cx);
        root.children(self.id_generation_error_banner(cx))
            .children(self.revision_error.as_ref().and_then(|(id, reason)| {
                (self.model.selected_id() == Some(id.as_str()))
                    .then(|| Self::caption(reason.clone(), self.theme).px(size("space-3")))
            }))
            .children(self.draft_form_panel(cx))
            .children(self.discard_confirmation_banner(cx))
            .children(self.close_confirmation_banner(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.work_mode_rail(cx))
                    .children(
                        should_render_explorer(self.model.active_view(), metrics.panes.explorer)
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
    }
}

pub fn run_with_start(
    model: ViewModel,
    initial_manifest: Option<std::path::PathBuf>,
    launch_start: std::time::Instant,
) {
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
                cx.new(|cx| TracewerkWindow::new(model, initial_manifest, launch_start, cx))
            });
            cx.spawn(async move |_| opened.await.map(|_| ()))
                .detach_and_log_err(cx);
        });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CenterContent {
    Overview,
    ExplorerOnly,
    ExplorerAboveGraph,
    GraphOnly,
    EmptyTreePrompt,
}

fn center_content(
    active_view: ActiveView,
    has_separate_explorer: bool,
    has_graph: bool,
) -> CenterContent {
    match active_view {
        ActiveView::NoWorkspace
        | ActiveView::Dashboard
        | ActiveView::FailedList
        | ActiveView::Setup => CenterContent::Overview,
        ActiveView::Tree
        | ActiveView::NewId
        | ActiveView::Revision
        | ActiveView::Trace
        | ActiveView::Repair
        | ActiveView::Release => match (has_separate_explorer, has_graph) {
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
            ActiveView::Tree
                | ActiveView::NewId
                | ActiveView::Revision
                | ActiveView::Trace
                | ActiveView::Repair
                | ActiveView::Release
        )
}

impl TracewerkWindow {
    fn work_mode_rail(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let active = self.model.active_work_mode();
        let mut rail = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(size("rail-width"))
            .gap(size("space-1"))
            .p(size("space-1"))
            .bg(color("bg-1", theme))
            .border_r_1()
            .border_color(color("line", theme));
        for mode in WorkMode::ALL {
            let is_active = active == Some(mode);
            rail = rail.child(
                div()
                    .id(gpui::SharedString::from(format!("rail-{}", mode.key())))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .py(size("space-2"))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(if is_active {
                        color("accent", theme)
                    } else {
                        color("line", theme)
                    })
                    .bg(if is_active {
                        color("accent-soft", theme)
                    } else {
                        color("bg-0", theme)
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_work_mode(mode);
                        cx.notify();
                    }))
                    .child(Self::text(TextRole::Ui, mode.short_label()).text_size(size("caption"))),
            );
        }
        rail
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use tracewerk_gui::layout::compute_layout;

    #[test]
    fn compact_layout_keeps_tree_reachable_when_requirement_selected() {
        let compact = compute_layout(1079.0, 800.0);
        assert!(!compact.panes.explorer);
        assert_eq!(
            center_content(ActiveView::Tree, compact.panes.explorer, true),
            CenterContent::ExplorerAboveGraph
        );
        assert_eq!(
            center_content(ActiveView::Tree, compact.panes.explorer, false),
            CenterContent::ExplorerOnly
        );

        let two_pane = compute_layout(1080.0, 800.0);
        assert!(two_pane.panes.explorer);
        assert_eq!(
            center_content(ActiveView::Tree, two_pane.panes.explorer, true),
            CenterContent::GraphOnly
        );
    }

    #[test]
    fn explorer_not_rendered_on_dashboard() {
        for view in [
            ActiveView::NoWorkspace,
            ActiveView::Dashboard,
            ActiveView::FailedList,
        ] {
            assert!(!should_render_explorer(view, true));
            assert!(!should_render_explorer(view, false));
        }
        for view in [ActiveView::Tree, ActiveView::NewId, ActiveView::Revision] {
            assert!(should_render_explorer(view, true));
            assert!(!should_render_explorer(view, false));
        }
    }

    #[test]
    fn first_visible_tree_row_reads_uniform_list_offset_without_child_bounds() {
        let handle = UniformListScrollHandle::new();
        assert_eq!(first_visible_tree_row(&handle, 50), None);

        let width = 300.0;
        let viewport_h = 200.0;
        let content_h = 1000.0;
        let scroll_y = -240.0;
        let zero = 0.0;
        {
            let mut state = handle.0.borrow_mut();
            state.last_item_size = Some(gpui::ItemSize {
                item: gpui::size(px(width), px(viewport_h)),
                contents: gpui::size(px(width), px(content_h)),
            });
            state
                .base_handle
                .set_offset(gpui::point(px(zero), px(scroll_y)));
            // GPUI's uniform_list leaves base_handle child_bounds empty, so logical_scroll_top().0 stays 0.
            assert_eq!(state.base_handle.logical_scroll_top().0, 0);
        }

        assert_eq!(first_visible_tree_row(&handle, 50), Some(12));
    }
}
