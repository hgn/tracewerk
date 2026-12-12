//! Window layout pieces that tests can inspect.

use gpui::{Div, InteractiveElement, Stateful, StatefulInteractiveElement, Styled, div};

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
