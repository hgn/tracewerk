//! Left work-mode navigation rail for `TracewerkWindow`.

use gpui::{Context, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::WorkMode;

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn work_mode_rail(&self, cx: &mut Context<Self>) -> gpui::Div {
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
