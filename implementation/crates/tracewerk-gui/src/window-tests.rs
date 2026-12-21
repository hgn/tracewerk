//! Unit tests for `window.rs` layout and scroll helpers.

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

#[gpui::test]
fn req_0083_window_restores_exact_sub_row_tree_scroll_offset(cx: &mut gpui::TestAppContext) {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    cx.update(gpui_kit::init);
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let model = ViewModel::open(&manifest);
        let content = cx.new(|cx| TracewerkWindow::new(model, None, std::time::Instant::now(), cx));
        view = Some(content.clone());
        gpui_kit::base::Root::new(content, window, cx)
    });
    let view = view.expect("window content");
    cx.run_until_parked();

    let row_count = cx.update(|_, cx| {
        view.update(cx, |this, _| {
            assert_eq!(
                this.model
                    .start_task(tracewerk_gui::model::DashboardTask::ExploreRequirements),
                tracewerk_gui::model::TaskStartOutcome::Opened(ActiveView::Tree)
            );
            this.model.visible_row_count().max(1)
        })
    });
    let row_height = 20.0_f32;
    let target_row = 1_usize.min(row_count.saturating_sub(1));
    let sub_row_px = 12.0_f32;
    let saved_y = -(target_row as f32 * row_height + sub_row_px);

    cx.update(|_, cx| {
        view.update(cx, |this, _| {
            let content_h = row_count as f32 * row_height;
            {
                let mut state = this.tree_scroll.0.borrow_mut();
                state.last_item_size = Some(gpui::ItemSize {
                    item: gpui::size(px(300.0), px(200.0)),
                    contents: gpui::size(px(300.0), px(content_h)),
                });
                state
                    .base_handle
                    .set_offset(gpui::point(px(0.0), px(saved_y)));
                state.deferred_scroll_to_item = None;
            }
            this.sync_tree_scroll_from_handle();
            this.model.show_dashboard();
            {
                let mut state = this.tree_scroll.0.borrow_mut();
                state.base_handle.set_offset(gpui::point(px(0.0), px(0.0)));
                state.deferred_scroll_to_item = None;
            }
            assert_eq!(this.model.resume_task(), Some(ActiveView::Tree));
            this.restore_tree_scroll_to_handle();

            let state = this.tree_scroll.0.borrow();
            assert_eq!(
                state.deferred_scroll_to_item.as_ref().map(|d| d.item_index),
                None,
                "restoring a saved scroll position must not snap with scroll_to_item"
            );
            assert_eq!(f32::from(state.base_handle.offset().y), saved_y);
        });
    });

    // When the model changes the row index externally, fall back to scroll_to_item.
    cx.update(|_, cx| {
        view.update(cx, |this, _| {
            let other_row = target_row + 1;
            this.model.set_tree_scroll_offset(other_row);
            this.restore_tree_scroll_to_handle();
            let state = this.tree_scroll.0.borrow();
            assert_eq!(
                state.deferred_scroll_to_item.as_ref().map(|d| d.item_index),
                Some(other_row)
            );
        });
    });
}

#[test]
fn req_0155_rendered_menu_order_places_file_immediately_after_app_logo() {
    use tracewerk_gui::model::{MenuId, WorkMode};
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let sections = rendered_menu_sections(&model);
    let ids: Vec<_> = sections.iter().map(|section| section.id).collect();
    assert_eq!(
        ids,
        vec![MenuId::File, MenuId::Edit, MenuId::Help, MenuId::Tracewerk]
    );

    for theme in [
        tracewerk_gui::tokens::Theme::Light,
        tracewerk_gui::tokens::Theme::Dark,
    ] {
        model.set_theme(theme);
        assert!(model.open_work_mode(WorkMode::Trace));
        assert_eq!(model.workspace_view(), ActiveView::Trace);
        model.click_app_logo();
        assert_eq!(model.workspace_view(), ActiveView::Dashboard);
    }
}

#[test]
fn req_0156_window_app_icon_renders_approved_light_svg_rgba_pixels() {
    let icon = window_app_icon().expect("window_app_icon should render");
    assert_eq!(icon.dimensions(), (512, 512));

    let bg = icon.get_pixel(256, 20).0;
    assert_eq!(bg, [0xf3, 0xf5, 0xfa, 0xff]);

    let pixels: Vec<[u8; 4]> = icon.pixels().map(|p| p.0).collect();
    for expected in [
        [0x5d, 0x6a, 0x8c, 0xff],
        [0x8b, 0x5c, 0xf6, 0xff],
        [0x2f, 0x80, 0xed, 0xff],
        [0x14, 0xa8, 0xb8, 0xff],
        [0xff, 0xff, 0xff, 0xff],
    ] {
        assert!(
            pixels.contains(&expected),
            "window icon missing expected RGBA color {expected:?}"
        );
    }
}

#[test]
fn req_0126_theme_font_size_matches_token_body_size_after_init() {
    let mut theme = gpui_kit::component::Theme::default();
    for scale in [tokens::DisplayScale::Standard, tokens::DisplayScale::Uhd4k] {
        apply_theme_font_size_to_theme(&mut theme, scale);
        assert_eq!(
            theme.font_size,
            px(tokens::length_for("body", scale).expect("body token exists"))
        );
    }
}

#[test]
fn req_0126_theme_global_font_size_matches_token_body_after_gpui_kit_init() {
    let checked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let checked_in_app = checked.clone();

    gpui_kit::platform::headless().run(move |cx: &mut App| {
        gpui_kit::init(cx);
        cx.spawn(async move |cx| {
            cx.update(|cx| {
                for scale in [tokens::DisplayScale::Standard, tokens::DisplayScale::Uhd4k] {
                    apply_theme_font_size(cx, scale);
                    assert_eq!(
                        gpui_kit::component::Theme::global(cx).font_size,
                        px(tokens::length_for("body", scale).expect("body token exists"))
                    );
                }
                checked_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
                cx.quit();
            });
        })
        .detach();
    });

    assert!(checked.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn req_0125_req_0128_shell_views_build_and_render_smoke() {
    use gpui::prelude::*;
    use tracewerk_gui::model::WorkMode;

    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let rendered = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let rendered_in_app = rendered.clone();

    gpui_kit::platform::headless()
        .with_assets(tracewerk_gui::icons::TracewerkAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            apply_theme_font_size(cx, tokens::DisplayScale::Standard);
            cx.text_system()
                .add_fonts(
                    fonts::embedded_fonts()
                        .into_iter()
                        .map(std::borrow::Cow::Borrowed)
                        .collect(),
                )
                .expect("embedded fonts load");

            let options = gpui::WindowOptions {
                ..TitleBar::window_options()
            };
            let opened = gpui_kit::open_window(options, cx, move |_, cx| {
                let model = ViewModel::open(&manifest);
                cx.new(|cx| TracewerkWindow::new(model, None, std::time::Instant::now(), cx))
            });

            cx.spawn(async move |cx| {
                let (any_window, view) = opened.await.expect("open headless window");
                cx.update(|cx| {
                    assert_eq!(view.read(cx).model.workspace_view(), ActiveView::Dashboard);
                    any_window
                        .update(cx, |_, window, cx| {
                            let _ = window.draw(cx);
                        })
                        .expect("draw dashboard");

                    for mode in WorkMode::ALL {
                        view.update(cx, |this, cx| {
                            assert!(this.model.open_work_mode(mode));
                            assert_eq!(this.model.active_work_mode(), Some(mode));
                            cx.notify();
                        });
                        any_window
                            .update(cx, |_, window, cx| {
                                let _ = window.draw(cx);
                            })
                            .expect("draw work mode");
                    }

                    view.update(cx, |this, cx| {
                        this.model.click_app_logo();
                        assert_eq!(this.model.workspace_view(), ActiveView::Dashboard);
                        cx.notify();
                    });
                    any_window
                        .update(cx, |_, window, cx| {
                            let _ = window.draw(cx);
                        })
                        .expect("draw dashboard after logo click");

                    rendered_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
                    cx.quit();
                });
            })
            .detach();
        });

    assert!(rendered.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn req_0125_status_bar_summary_formats_metrics_and_repair_position() {
    use tracewerk_gui::model::WorkMode;
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let metrics = toolbar::status_bar_metrics_text(&model);
    assert!(metrics.contains("reqs"), "expected reqs in {metrics}");
    assert!(
        metrics.contains("verified"),
        "expected verified in {metrics}"
    );
    let coverage = model
        .workspace_overview()
        .unwrap()
        .coverage
        .coverage_percent;
    assert!(
        metrics.contains(&format!("{coverage:.1}% verified")),
        "status bar must use requirement coverage: {metrics}"
    );
    assert!(metrics.contains("failed"), "expected failed in {metrics}");
    assert!(metrics.contains("skipped"), "expected skipped in {metrics}");
    assert!(
        metrics.contains("violations"),
        "expected violations in {metrics}"
    );
    assert!(metrics.contains("Synced "), "expected Synced in {metrics}");

    assert!(model.open_work_mode(WorkMode::Repair));
    let center = toolbar::status_bar_center_text(&model);
    assert!(
        center
            .as_deref()
            .is_some_and(|s| s.starts_with("Repair queue: item ") && s.contains(" of ")),
        "expected repair queue position, got {center:?}"
    );
}

#[test]
fn req_0155_command_bar_menus_order_file_edit_help_and_keep_settings_reachable() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let model = ViewModel::open(&manifest);
    let sections = toolbar::command_bar_menu_sections(&model);
    let labels: Vec<_> = sections.iter().map(|s| s.label).collect();
    assert_eq!(labels, vec!["File", "Edit", "Help"]);

    let file_items: Vec<_> = sections[0].items.iter().map(|item| item.id).collect();
    for expected in [
        MenuItemId::OpenWorkspace,
        MenuItemId::Reload,
        MenuItemId::CloseWorkspace,
        MenuItemId::Settings,
        MenuItemId::Quit,
    ] {
        assert!(
            file_items.contains(&expected),
            "File command-bar menu missing {expected:?}: {file_items:?}"
        );
    }
}

#[test]
fn req_0155_req_0127_brand_logo_uses_16_and_24_px_without_brand_text() {
    let std_px = toolbar::brand_logo_px(tokens::DisplayScale::Standard);
    let uhd_px = toolbar::brand_logo_px(tokens::DisplayScale::Uhd4k);
    assert_eq!(std_px, 16.0);
    assert_eq!(uhd_px, 24.0);
    assert_eq!(
        icons::app_logo_path_for_size(std_px),
        icons::APP_LOGO_16_PATH
    );
    assert_eq!(icons::app_logo_path_for_size(uhd_px), icons::APP_LOGO_PATH);
}

#[test]
fn req_0053_req_0054_specify_find_focuses_tree_filter_and_filters_rows() {
    use gpui::prelude::*;
    use tracewerk_gui::model::WorkMode;

    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let verified = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let verified_in_app = verified.clone();

    gpui_kit::platform::headless()
        .with_assets(tracewerk_gui::icons::TracewerkAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            apply_theme_font_size(cx, tokens::DisplayScale::Standard);
            cx.text_system()
                .add_fonts(
                    fonts::embedded_fonts()
                        .into_iter()
                        .map(std::borrow::Cow::Borrowed)
                        .collect(),
                )
                .expect("embedded fonts load");

            let options = gpui::WindowOptions {
                ..TitleBar::window_options()
            };
            let opened = gpui_kit::open_window(options, cx, move |_, cx| {
                let model = ViewModel::open(&manifest);
                cx.new(|cx| TracewerkWindow::new(model, None, std::time::Instant::now(), cx))
            });

            cx.spawn(async move |cx| {
                let (any_window, view) = opened.await.expect("open headless window");
                cx.update(|cx| {
                    let total_rows = view.read(cx).model.visible_row_count();
                    assert!(total_rows > 1, "expected multiple rows in fixture");

                    view.update(cx, |this, cx| {
                        assert!(this.model.open_work_mode(WorkMode::Specify));
                        cx.notify();
                    });

                    any_window
                        .update(cx, |_, window, cx| {
                            let _ = window.draw(cx);
                            view.update(cx, |this, cx| {
                                this.dispatch_command(AppCommand::Find, window, cx);
                            });
                            let _ = window.draw(cx);
                            let search_focused = view.read(cx).search_focus.is_focused(window);
                            assert!(
                                search_focused,
                                "AppCommand::Find should focus a rendered tree-filter input"
                            );

                            for ch in "pickup".chars() {
                                let s = ch.to_string();
                                window.dispatch_event(
                                    gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
                                        keystroke: gpui::Keystroke {
                                            modifiers: gpui::Modifiers::default(),
                                            key: s.clone(),
                                            key_char: Some(s),
                                        },
                                        is_held: false,
                                        prefer_character_input: true,
                                    }),
                                    cx,
                                );
                            }
                            let _ = window.draw(cx);
                        })
                        .expect("update window for Find");

                    let model = &view.read(cx).model;
                    assert_eq!(model.search(), "pickup");
                    assert!(
                        model.visible_row_count() < total_rows && model.visible_row_count() > 0,
                        "expected filtered rows for 'pickup', got {} of {}",
                        model.visible_row_count(),
                        total_rows
                    );

                    verified_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
                    cx.quit();
                });
            })
            .detach();
        });

    assert!(verified.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn dark_theme_switches_gpui_kit_components_to_dark() {
    let checked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let checked_in_app = checked.clone();

    gpui_kit::platform::headless().run(move |cx: &mut App| {
        gpui_kit::init(cx);
        cx.spawn(async move |cx| {
            cx.update(|cx| {
                TracewerkWindow::sync_kit_theme(tokens::Theme::Dark, cx);
                assert!(gpui_kit::component::Theme::global(cx).mode.is_dark());
                TracewerkWindow::sync_kit_theme(tokens::Theme::Light, cx);
                assert!(!gpui_kit::component::Theme::global(cx).mode.is_dark());
                checked_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
                cx.quit();
            });
        })
        .detach();
    });
    assert!(checked.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn req_0164_active_theme_uses_only_embedded_font_families() {
    use gpui_kit::component::{Theme as KitTheme, ThemeRegistry};

    let checked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let checked_in_app = checked.clone();
    let kit_init_saw_embedded = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let kit_init_saw_embedded_in_app = kit_init_saw_embedded.clone();

    gpui_kit::platform::headless().run(move |cx: &mut App| {
        init_kit_with_embedded_fonts_using(cx, |cx| {
            assert!(
                cx.has_global::<KitTheme>(),
                "Theme global must be set before gpui_kit::init so it never probes host fonts"
            );
            let kit_theme = KitTheme::global(cx);
            assert_eq!(kit_theme.font_family.as_ref(), fonts::INTER);
            assert_eq!(kit_theme.mono_font_family.as_ref(), fonts::JETBRAINS_MONO);
            let installed = cx.text_system().all_font_names();
            assert!(installed.iter().any(|name| name == fonts::INTER));
            assert!(installed.iter().any(|name| name == fonts::JETBRAINS_MONO));
            kit_init_saw_embedded_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
            gpui_kit::init(cx);
        });
        cx.spawn(async move |cx| {
            cx.update(|cx| {
                let registry = ThemeRegistry::global(cx);
                let expected_light = registry.default_light_theme().name.clone();
                let expected_dark = registry.default_dark_theme().name.clone();
                let kit_theme = KitTheme::global(cx);
                assert_eq!(kit_theme.light_theme.name, expected_light);
                assert_eq!(kit_theme.dark_theme.name, expected_dark);

                for theme in tokens::Theme::ALL {
                    TracewerkWindow::sync_kit_theme(theme, cx);
                    let kit_theme = KitTheme::global(cx);
                    assert!(
                        fonts::FONT_FAMILIES.contains(&kit_theme.font_family.as_ref()),
                        "{theme:?} theme ui font {:?} is not an embedded family",
                        kit_theme.font_family
                    );
                    assert!(
                        fonts::FONT_FAMILIES.contains(&kit_theme.mono_font_family.as_ref()),
                        "{theme:?} theme mono font {:?} is not an embedded family",
                        kit_theme.mono_font_family
                    );
                    assert_eq!(kit_theme.font_family.as_ref(), fonts::INTER);
                    assert_eq!(kit_theme.mono_font_family.as_ref(), fonts::JETBRAINS_MONO);
                }
                checked_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
                cx.quit();
            });
        })
        .detach();
    });
    assert!(kit_init_saw_embedded.load(std::sync::atomic::Ordering::SeqCst));
    assert!(checked.load(std::sync::atomic::Ordering::SeqCst));
}

#[gpui::test]
fn req_0129_req_0101_global_jump_focus_editing_and_clipboard(cx: &mut gpui::TestAppContext) {
    use gpui_kit::component::{Theme, WindowExt as _};
    use gpui_kit::test::TestWindowExt as _;

    const FIRST: &str = "0EDC04B9D2F718AC";
    const SECOND: &str = "0EDC07A3F0C516DE";
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    cx.update(gpui_kit::init);
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let model = ViewModel::open(&manifest);
        let content = cx.new(|cx| TracewerkWindow::new(model, None, std::time::Instant::now(), cx));
        content.read(cx).root_focus.clone().focus(window, cx);
        view = Some(content.clone());
        gpui_kit::base::Root::new(content, window, cx)
    });
    let view = view.expect("window content");
    cx.simulate_accessibility_activation();
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    let assert_focused_input = |window: &mut Window, cx: &mut App| {
        assert!(view.read(cx).model.global_jump_open());
        let tree: serde_json::Value =
            serde_json::from_str(&window.debug_a11y_tree_json().expect("accessibility tree"))
                .expect("valid accessibility tree");
        let focused = tree["gpui_focus"].as_str().expect("accessibility focus");
        let input = &tree["nodes"][focused]["aria"];
        assert_eq!(input["label"], "Global Jump search");
        assert_eq!(input["role"], "SearchInput");
        assert!(
            input["on_action"]
                .as_array()
                .is_some_and(|actions| actions.iter().any(|action| action == "SetValue"))
        );
        let state = window.focused_input(cx).expect("focused native input");
        let state = state.as_input().expect("single-line input").read(cx);
        let (caret, _) = state.cursor_layout().expect("laid-out insertion caret");
        assert!(state.input_bounds().contains(&caret.center()));
        let caret_color = Theme::global(cx).caret.into();
        assert!(
            window.painted_quads().iter().any(|quad| {
                quad.background == caret_color
                    && quad.bounds.intersects(&caret.scale(window.scale_factor()))
                    && quad.bounds.size.width <= px(2.).scale(window.scale_factor())
            }),
            "the insertion caret should be painted"
        );
    };

    cx.update(|window, cx| window.render_frame(cx));
    cx.simulate_keystrokes("ctrl-k");
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert_focused_input(window, cx);
        assert!(view.read(cx).model.global_jump_results().len() > 1);
    });

    cx.write_to_clipboard(gpui::ClipboardItem::new_string(FIRST.into()));
    cx.simulate_keystrokes("ctrl-v");
    cx.update(|window, cx| {
        assert_eq!(view.read(cx).model.global_jump_query(), FIRST);
        window.render_frame(cx);
        assert!(window.try_find(format!("jump-match-{FIRST}")).is_some());
        assert!(window.try_find(format!("jump-match-{SECOND}")).is_none());
    });
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        assert!(!view.read(cx).model.global_jump_open());
        assert_eq!(
            view.read(cx).model.inspector().expect("Inspector").id,
            FIRST
        );
        window.render_frame(cx);
        window.click("global-jump", cx);
    });

    cx.update(|window, cx| {
        window.render_frame(cx);
        assert_focused_input(window, cx);
    });
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("pickup deadlinex");
    cx.simulate_keystrokes("backspace");
    cx.update(|window, cx| {
        assert_eq!(view.read(cx).model.global_jump_query(), "pickup deadline");
        window.render_frame(cx);
        assert!(window.try_find(format!("jump-match-{SECOND}")).is_some());
    });
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |view, _| view.model.global_jump_open()));

    cx.simulate_keystrokes("ctrl-k");
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert_focused_input(window, cx);
    });
    cx.simulate_keystrokes("ctrl-a");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(SECOND.into()));
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.update(|window, cx| {
        assert_eq!(view.read(cx).model.global_jump_query(), SECOND);
        window.render_frame(cx);
        assert!(window.try_find(format!("jump-match-{FIRST}")).is_none());
        window.click(format!("jump-match-{SECOND}"), cx);
    });
    view.read_with(cx, |view, _| {
        assert!(!view.model.global_jump_open());
        assert_eq!(view.model.inspector().expect("Inspector").id, SECOND);
    });
}

#[gpui::test]
fn req_0129_reopening_global_jump_clears_previous_query(cx: &mut gpui::TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;

    const FIRST: &str = "0EDC04B9D2F718AC";
    const SECOND: &str = "0EDC07A3F0C516DE";
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    cx.update(gpui_kit::init);
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let model = ViewModel::open(&manifest);
        let content = cx.new(|cx| TracewerkWindow::new(model, None, std::time::Instant::now(), cx));
        content.read(cx).root_focus.clone().focus(window, cx);
        view = Some(content.clone());
        gpui_kit::base::Root::new(content, window, cx)
    });
    let view = view.expect("window content");
    cx.run_until_parked();

    cx.update(|window, cx| window.render_frame(cx));
    cx.simulate_keystrokes("ctrl-k");
    cx.simulate_input(FIRST);
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        assert!(!view.read(cx).model.global_jump_open());
        assert_eq!(
            view.read(cx).model.inspector().expect("Inspector").id,
            FIRST
        );
        window.render_frame(cx);
    });

    cx.simulate_keystrokes("ctrl-k");
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).model.global_jump_open());
        assert_eq!(view.read(cx).model.global_jump_query(), "");
    });
    cx.simulate_input(SECOND);
    cx.update(|window, cx| {
        assert_eq!(view.read(cx).model.global_jump_query(), SECOND);
        assert_eq!(view.read(cx).model.global_jump_results()[0].id, SECOND);
        window.render_frame(cx);
        assert!(window.try_find(format!("jump-match-{SECOND}")).is_some());
    });
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("ctrl-k");
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).model.global_jump_query(), "");
    });
}

#[test]
fn revision_footer_hides_ctrl_enter_copy_and_close_hint() {
    let new_id_hints = draft_view::draft_footer_hints(false);
    assert!(new_id_hints.contains(&("Tab", "Next field")));
    assert!(new_id_hints.contains(&("Ctrl+Enter", "Copy & Close")));
    assert!(new_id_hints.contains(&("Esc", "Close")));

    let revision_hints = draft_view::draft_footer_hints(true);
    assert!(revision_hints.contains(&("Tab", "Next field")));
    assert!(!revision_hints.contains(&("Ctrl+Enter", "Copy & Close")));
    assert!(revision_hints.contains(&("Esc", "Close")));
}
