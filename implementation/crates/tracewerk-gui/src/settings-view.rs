//! Session-only Settings view built on `gpui_kit::component::setting::Settings` (`REQ-0114`, `REQ-0116`).

use gpui::{Context, FontWeight, SharedString, div, prelude::*};
use gpui_kit::component::setting::{
    SettingField, SettingGroup, SettingItem, SettingPage, Settings,
};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::{DashboardFocus, SettingsViewState};
use tracewerk_gui::tokens::Theme;

use super::{TracewerkWindow, color, size};

fn displayed_dashboard_focus(state: SettingsViewState) -> DashboardFocus {
    if state.open {
        state.focused_dashboard_focus
    } else {
        state.dashboard_focus
    }
}

impl TracewerkWindow {
    pub(super) fn settings_panel(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let state = self.model.settings();
        let view = cx.entity().downgrade();
        let view_dark = view.clone();
        let view_motion = view.clone();
        let view_focus = view.clone();

        let appearance_group = SettingGroup::new()
            .title("Appearance")
            .item(
                SettingItem::new(
                    "Theme",
                    SettingField::dropdown(
                        vec![
                            (SharedString::from("light"), SharedString::from("Light")),
                            (SharedString::from("dark"), SharedString::from("Dark")),
                        ],
                        move |_| {
                            if state.theme == Theme::Dark {
                                SharedString::from("dark")
                            } else {
                                SharedString::from("light")
                            }
                        },
                        move |val: SharedString, cx| {
                            let next = if val.as_ref() == "dark" {
                                Theme::Dark
                            } else {
                                Theme::Light
                            };
                            if let Some(entity) = view_dark.upgrade() {
                                entity.update(cx, |this, cx| {
                                    this.model.set_theme(next);
                                    this.theme = this.model.theme();
                                    cx.notify();
                                });
                            }
                        },
                    ),
                )
                .description("Session-only Light or Dark theme (writes 0 bytes to workspace)."),
            )
            .item(
                SettingItem::new(
                    "Reduced motion",
                    SettingField::switch(
                        move |_| state.effective_reduced_motion,
                        move |checked: bool, cx| {
                            if let Some(entity) = view_motion.upgrade() {
                                entity.update(cx, |this, cx| {
                                    this.model.set_session_reduced_motion(checked);
                                    cx.notify();
                                });
                            }
                        },
                    ),
                )
                .description(if state.os_reduced_motion {
                    "Locked on by OS reduced-motion preference."
                } else {
                    "Disable chart and transition animations for this session."
                }),
            )
            .item(
                SettingItem::new(
                    "Dashboard focus",
                    SettingField::dropdown(
                        DashboardFocus::ALL
                            .into_iter()
                            .map(|f| (SharedString::from(f.key()), SharedString::from(f.label())))
                            .collect(),
                        move |_| SharedString::from(displayed_dashboard_focus(state).key()),
                        move |val: SharedString, cx| {
                            if let Some(next) = DashboardFocus::from_key(val.as_ref())
                                && let Some(entity) = view_focus.upgrade()
                            {
                                entity.update(cx, |this, cx| {
                                    this.model.set_dashboard_focus(next);
                                    cx.notify();
                                });
                            }
                        },
                    ),
                )
                .description("Session-only focus putting its card and default drilldown first."),
            );

        let settings = Settings::new("tracewerk-settings")
            .page(SettingPage::new("Session").group(appearance_group));

        div()
            .id("settings-overlay")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(color("bg-0", theme))
            .p(size("space-4"))
            .gap(size("space-3"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        Self::text(TextRole::Ui, "Settings (Session Only)")
                            .text_size(size("title"))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        Self::toolbar_button("close-settings", "Close", true, true, theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.close_settings();
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(settings))
    }
}

#[cfg(test)]
mod tests {
    use super::displayed_dashboard_focus;
    use tracewerk_gui::model::{ArrowDirection, DashboardFocus, ViewModel};

    #[test]
    fn dropdown_displays_pending_dashboard_focus_before_enter() {
        let mut model = ViewModel::empty();
        model.open_settings();
        assert_eq!(
            displayed_dashboard_focus(model.settings()),
            DashboardFocus::RequirementsEngineer
        );

        assert!(model.handle_arrow(ArrowDirection::Down));
        assert_eq!(
            model.dashboard_focus(),
            DashboardFocus::RequirementsEngineer
        );
        assert_eq!(
            displayed_dashboard_focus(model.settings()),
            DashboardFocus::Architect
        );

        assert!(model.handle_enter());
        assert_eq!(model.dashboard_focus(), DashboardFocus::Architect);
        assert_eq!(
            displayed_dashboard_focus(model.settings()),
            DashboardFocus::Architect
        );
    }
}
