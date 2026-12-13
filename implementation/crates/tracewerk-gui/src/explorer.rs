use gpui::{Context, FontWeight, IntoElement, SharedString, div, prelude::*};

use tracewerk_gui::fonts::TextRole;
use tracewerk_gui::layout;

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = layout::requirement_list()
            .px(size("space-1"))
            .py(size("space-1"));
        let selected = self.model.selected_id().map(str::to_string);
        for row in self.model.visible_rows() {
            let row_id = row.id.clone();
            let is_selected = selected.as_deref() == Some(row.id.as_str());
            list = list.child(
                layout::tree_row(SharedString::from(format!("row-{}", row.id)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.select(&row_id);
                        cx.notify();
                    }))
                    .cursor_pointer()
                    .rounded(size("radius-sm"))
                    .bg(if is_selected {
                        color("accent-soft")
                    } else {
                        color("bg-1")
                    })
                    .hover(|s| s.bg(color("bg-2")))
                    .pl(size("space-2") + size("space-4") * row.depth as f32)
                    .pr(size("space-2"))
                    .text_size(size("body"))
                    .child(
                        Self::text(TextRole::Ui, row.title.clone())
                            .flex_1()
                            .min_w_0()
                            .font_weight(if is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            }),
                    )
                    .child(Self::coverage_badge(row.covered)),
            );
        }
        list
    }

    pub(super) fn explorer(&self, cx: &mut Context<Self>) -> gpui::Div {
        let note = (!self.model.needs_chooser() && self.model.error().is_none())
            .then(|| format!("{} shown", self.model.visible_rows().len()));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .w(size("inspector-width"))
            .border_r_1()
            .border_color(color("line"))
            .bg(color("bg-1"))
            .child(Self::panel_header("Requirements", note))
            .child(self.rows(cx))
    }
}
