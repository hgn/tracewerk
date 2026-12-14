//! The diagnostics view: every input error line and a Retry button.

use gpui::{Context, FontWeight, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::model::FocusTarget;

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    /// Lists the error lines in the order the command-line tool prints them.
    /// No requirement tree is shown in this state.
    pub(super) fn diagnostics_panel(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let mut body = div()
            .id("diagnostics")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(size("space-3"))
            .p(size("space-4"))
            .bg(color("bg-0", theme))
            .child(
                Self::text(TextRole::Ui, "The workspace could not be analyzed")
                    .text_size(size("title"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color("uncovered", theme)),
            )
            .child(
                Self::toolbar_button("retry", "Retry", true, true, theme)
                    .track_focus(self.focus_handle_for(FocusTarget::Retry))
                    .focus(move |s| s.border_color(color("focus", theme)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_retry(cx);
                    })),
            );
        for line in self.model.diagnostics() {
            body = body.child(Self::text(TextRole::Path, line.clone()).text_size(size("id")));
        }
        body
    }
}
