//! Window layout pieces that tests can inspect.

use gpui::{
    Div, ElementId, InteractiveElement, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::tokens;

fn size(name: &str) -> gpui::Pixels {
    px(tokens::length(name).expect("token exists"))
}

/// The requirement list. It sits below the fixed header and scrolls on its own,
/// so the last requirement can be reached.
pub fn requirement_list() -> Stateful<Div> {
    div()
        .id("requirement-list")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
}

/// One tree row. It is at least one row high and grows when the title wraps,
/// so no title is cut off.
pub fn tree_row(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(size("space-2"))
        .min_h(size("row-height"))
        .py(size("space-1"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_row_grows_for_wrapped_titles() {
        let mut row = tree_row("row-x");
        assert!(row.style().size.height.is_none(), "row height is not fixed");
        assert!(row.style().min_size.height.is_some(), "row keeps a minimum");
    }
}
