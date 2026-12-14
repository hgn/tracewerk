//! Focus handles and focus synchronization for analysis controls in `TracewerkWindow`.

use gpui::{Context, FocusHandle, Window};
use tracewerk_gui::model::FocusTarget;

use super::TracewerkWindow;

pub(super) struct AnalysisControlFocus {
    open: FocusHandle,
    dashboard: FocusHandle,
    reload: FocusHandle,
    retry: FocusHandle,
}

impl AnalysisControlFocus {
    pub(super) fn new(cx: &mut Context<TracewerkWindow>) -> Self {
        Self {
            open: cx.focus_handle(),
            dashboard: cx.focus_handle(),
            reload: cx.focus_handle(),
            retry: cx.focus_handle(),
        }
    }
}

impl TracewerkWindow {
    pub(super) fn focus_handle_for(&self, target: FocusTarget) -> &FocusHandle {
        match target {
            FocusTarget::Search => &self.search_focus,
            FocusTarget::DraftTitle => &self.draft_title_focus,
            FocusTarget::DraftDescription => &self.draft_description_focus,
            FocusTarget::Open => &self.analysis_focus.open,
            FocusTarget::Dashboard => &self.analysis_focus.dashboard,
            FocusTarget::Reload => &self.analysis_focus.reload,
            FocusTarget::Retry => &self.analysis_focus.retry,
            FocusTarget::Tree | FocusTarget::Graph | FocusTarget::Inspector => &self.root_focus,
        }
    }

    pub(super) fn sync_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle_for(self.model.focus()).focus(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{App, prelude::*};
    use tracewerk_gui::fonts;
    use tracewerk_gui::model::ViewModel;

    #[test]
    fn open_dashboard_reload_and_retry_have_distinct_focus_handles_on_tab() {
        let temp = tempfile::tempdir().expect("tempdir");
        let bad_manifest = temp.path().join("tracewerk.toml");
        std::fs::write(&bad_manifest, "not = [valid toml").expect("write bad manifest");

        let verified = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let verified_in_app = verified.clone();

        gpui_kit::platform::headless()
            .with_assets(tracewerk_gui::icons::TracewerkAssets)
            .run(move |cx: &mut App| {
                gpui_kit::init(cx);
                cx.text_system()
                    .add_fonts(
                        fonts::embedded_fonts()
                            .into_iter()
                            .map(std::borrow::Cow::Borrowed)
                            .collect(),
                    )
                    .expect("embedded fonts load");

                let opened = cx.open_window(gpui::WindowOptions::default(), move |window, cx| {
                    let model = ViewModel::open(&bad_manifest);
                    assert!(!model.diagnostics().is_empty());
                    let view = cx
                        .new(|cx| TracewerkWindow::new(model, None, std::time::Instant::now(), cx));
                    let root_focus = view.read(cx).root_focus.clone();
                    root_focus.focus(window, cx);
                    view
                });

                cx.spawn(async move |cx| {
                    let window_handle = opened.await.expect("open headless window");
                    cx.update(|cx| {
                        let view_entity = window_handle.entity(cx).expect("window root entity");
                        let any_window = gpui::AnyWindowHandle::from(window_handle);

                        let (open_h, dashboard_h, reload_h, retry_h, root_h) = {
                            let view = view_entity.read(cx);
                            (
                                view.focus_handle_for(FocusTarget::Open).clone(),
                                view.focus_handle_for(FocusTarget::Dashboard).clone(),
                                view.focus_handle_for(FocusTarget::Reload).clone(),
                                view.focus_handle_for(FocusTarget::Retry).clone(),
                                view.root_focus.clone(),
                            )
                        };
                        assert_ne!(open_h, root_h);
                        assert_ne!(dashboard_h, root_h);
                        assert_ne!(reload_h, root_h);
                        assert_ne!(retry_h, root_h);
                        assert_ne!(open_h, dashboard_h);
                        assert_ne!(dashboard_h, reload_h);
                        assert_ne!(reload_h, retry_h);

                        let tab = gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
                            keystroke: gpui::Keystroke::parse("tab").expect("tab keystroke"),
                            is_held: false,
                            prefer_character_input: false,
                        });
                        let shift_tab = gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
                            keystroke: gpui::Keystroke::parse("shift-tab")
                                .expect("shift-tab keystroke"),
                            is_held: false,
                            prefer_character_input: false,
                        });

                        let step = |event: gpui::PlatformInput,
                                    expected_target: FocusTarget,
                                    expected_handle: &FocusHandle,
                                    cx: &mut App| {
                            any_window
                                .update(cx, |_, window, cx| {
                                    let _ = window.draw(cx);
                                    window.dispatch_event(event, cx);
                                    assert!(expected_handle.is_focused(window));
                                    assert_eq!(window.focused(cx), Some(expected_handle.clone()));
                                })
                                .expect("update window");
                            assert_eq!(view_entity.read(cx).model.focus(), expected_target);
                        };

                        // Cycle forward through Open -> Dashboard -> Reload -> Retry.
                        step(tab.clone(), FocusTarget::Open, &open_h, cx);
                        step(tab.clone(), FocusTarget::Dashboard, &dashboard_h, cx);
                        step(tab.clone(), FocusTarget::Reload, &reload_h, cx);
                        step(tab, FocusTarget::Retry, &retry_h, cx);

                        // Cycle backward with Shift-Tab: Retry -> Reload -> Dashboard -> Open.
                        step(shift_tab.clone(), FocusTarget::Reload, &reload_h, cx);
                        step(shift_tab.clone(), FocusTarget::Dashboard, &dashboard_h, cx);
                        step(shift_tab, FocusTarget::Open, &open_h, cx);

                        verified_in_app.store(true, std::sync::atomic::Ordering::SeqCst);
                        cx.quit();
                    });
                })
                .detach();
            });

        assert!(verified.load(std::sync::atomic::Ordering::SeqCst));
    }
}
