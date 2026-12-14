//! Left work-mode navigation rail for `TracewerkWindow`.

use gpui::{Context, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::WorkMode;

use super::{TracewerkWindow, color, line_height_for, mode_icon, size, size_for};

impl TracewerkWindow {
    pub(super) fn work_mode_rail(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let scale = self.display_scale;
        let active = self.model.active_work_mode();
        let mut rail = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(size_for("rail-width", scale))
            .gap(size_for("space-1", scale))
            .p(size_for("space-1", scale))
            .bg(color("bg-1", theme))
            .border_r_1()
            .border_color(color("line", theme));
        for mode in WorkMode::ALL {
            let is_active = active == Some(mode);
            let fg_token = if is_active { "accent" } else { "ink-muted" };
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
                    .child(Self::lucide_icon(mode_icon(mode), fg_token, theme, scale))
                    .child(
                        Self::text(TextRole::Ui, mode.short_label())
                            .text_size(size_for("caption", scale))
                            .line_height(line_height_for("caption", scale))
                            .text_color(color(fg_token, theme)),
                    ),
            );
        }
        rail
    }
}
