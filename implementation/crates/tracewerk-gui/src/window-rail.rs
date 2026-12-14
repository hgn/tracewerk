//! Left work-mode navigation rail for `TracewerkWindow`.

use gpui::{Context, FontWeight, div, prelude::*};
use gpui_kit::component::badge::Badge;
use gpui_kit::component::kbd::Kbd;

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::icons::IconName;
use tracewerk_gui::model::{AppCommand, WorkMode};
use tracewerk_gui::tokens;

use super::{TracewerkWindow, color, line_height_for, mode_icon, size, size_for};

impl TracewerkWindow {
    pub(super) fn work_mode_rail(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let active = self.model.active_work_mode();
        let repair_count = self
            .model
            .repair_queue_view()
            .map_or(0, |view| view.total_items);
        let mut rail = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(size_for("rail-width", scale))
            .gap(size_for("space-1", scale))
            .p(size_for("space-1", scale))
            .bg(color("bg-1", theme))
            .border_r_1()
            .border_color(color("line", theme))
            .child(
                div()
                    .flex()
                    .justify_center()
                    .py(size_for("space-1", scale))
                    .child(
                        Self::text(TextRole::Ui, "MODES")
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color("ink-muted", theme)),
                    ),
            );
        for mode in WorkMode::ALL {
            let is_active = active == Some(mode);
            let fg_token = if is_active { "accent" } else { "ink-muted" };
            let icon_el = Self::lucide_icon(mode_icon(mode), fg_token, theme, scale);
            let icon_or_badge = if mode == WorkMode::Repair && repair_count > 0 {
                Badge::new()
                    .count(repair_count)
                    .color(color("uncovered", theme))
                    .child(icon_el)
                    .into_any_element()
            } else {
                icon_el.into_any_element()
            };
            rail = rail.child(
                div()
                    .id(gpui::SharedString::from(format!("rail-{}", mode.key())))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(size_for("space-1", scale))
                    .py(size_for("space-2", scale))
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
                    .focus(move |s| s.border_2().border_color(color("focus", theme)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.open_work_mode(mode);
                        cx.notify();
                    }))
                    .child(icon_or_badge)
                    .child(
                        Self::text(TextRole::Ui, mode.short_label())
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .font_weight(if is_active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(color(fg_token, theme)),
                    )
                    .child(Kbd::label(mode.shortcut_label())),
            );
        }

        let (theme_icon, theme_label, next_theme) = match theme {
            tokens::Theme::Light => (IconName::Moon, "Dark", tokens::Theme::Dark),
            tokens::Theme::Dark => (IconName::Sun, "Light", tokens::Theme::Light),
        };

        rail.child(div().flex_1())
            .child(
                div()
                    .id("rail-keys")
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(size_for("space-1", scale))
                    .py(size_for("space-2", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-0", theme))
                    .cursor_pointer()
                    .hover(move |s| s.border_color(color("accent", theme)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch_command(AppCommand::ShowKeyboardShortcuts, window, cx);
                    }))
                    .child(Self::lucide_icon(
                        IconName::Keyboard,
                        "ink-muted",
                        theme,
                        scale,
                    ))
                    .child(
                        Self::text(TextRole::Ui, "Keys")
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color("ink-muted", theme)),
                    ),
            )
            .child(
                div()
                    .id("rail-theme-toggle")
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(size_for("space-1", scale))
                    .py(size_for("space-2", scale))
                    .rounded(size("radius-sm"))
                    .border_1()
                    .border_color(color("line", theme))
                    .bg(color("bg-0", theme))
                    .cursor_pointer()
                    .hover(move |s| s.border_color(color("accent", theme)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.dispatch_command(AppCommand::SetTheme(next_theme), window, cx);
                    }))
                    .child(Self::lucide_icon(theme_icon, "ink-muted", theme, scale))
                    .child(
                        Self::text(TextRole::Ui, theme_label)
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color("ink-muted", theme)),
                    ),
            )
    }
}
