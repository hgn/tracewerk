//! REQ-0049 (ADR-0009): the renderer's own style carries the font stack.
//! The requirement list scrolls below the fixed header.
#![cfg(feature = "gui")]

use gpui::{Overflow, Styled, div};
use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::layout;

#[test]
fn ui_text_uses_inter_then_the_mono_family() {
    let mut el = fonts::with_role(div(), TextRole::Ui);
    let style = el.text_style();
    assert_eq!(style.font_family.as_ref().unwrap().as_ref(), "Inter");
    let fallbacks = style.font_fallbacks.as_ref().expect("fallbacks set");
    assert_eq!(fallbacks.fallback_list(), ["JetBrains Mono"]);
}

#[test]
fn id_path_hash_text_uses_mono_then_inter() {
    for role in [TextRole::Id, TextRole::Path, TextRole::Hash] {
        let mut el = fonts::with_role(div(), role);
        let style = el.text_style();
        assert_eq!(
            style.font_family.as_ref().unwrap().as_ref(),
            "JetBrains Mono"
        );
        let fallbacks = style.font_fallbacks.as_ref().expect("fallbacks set");
        assert_eq!(fallbacks.fallback_list(), ["Inter"]);
    }
}

#[test]
fn requirement_list_scrolls_vertically() {
    let mut list = layout::requirement_list();
    assert_eq!(list.style().overflow.y, Some(Overflow::Scroll));
}
