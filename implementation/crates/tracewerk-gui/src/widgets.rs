use gpui::{FontWeight, SharedString, div, prelude::*, px};
use tracewerk_gui::fonts::{self, TextRole};

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn text(role: TextRole, text: impl Into<SharedString>) -> gpui::Div {
        fonts::with_role(div(), role).child(text.into())
    }

    pub(super) fn caption(text: impl Into<SharedString>) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .text_size(size("caption"))
            .text_color(color("ink-muted"))
    }

    pub(super) fn badge(text: impl Into<SharedString>, fg: &str, bg: &str) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .flex_none()
            .px(size("space-2"))
            .py(px(1.0))
            .rounded(size("radius-sm"))
            .text_size(size("caption"))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color(fg))
            .bg(color(bg))
    }

    /// Foreground and background tokens of a verification state or test outcome.
    pub(super) fn tone(label: &str) -> (&'static str, &'static str) {
        match label {
            "verified" | "passed" => ("covered", "covered-soft"),
            "failed" | "error" => ("uncovered", "uncovered-soft"),
            "skipped" | "static_only" | "unverified" => ("partial", "partial-soft"),
            _ => ("ink-muted", "bg-3"),
        }
    }

    pub(super) fn coverage_badge(covered: bool) -> gpui::Div {
        if covered {
            Self::badge("\u{25CF} covered", "covered", "covered-soft")
        } else {
            Self::badge("\u{25CB} uncovered", "uncovered", "uncovered-soft")
        }
    }

    pub(super) fn state_badge(label: &str) -> gpui::Div {
        let (fg, bg) = Self::tone(label);
        Self::badge(label.to_string(), fg, bg)
    }

    /// A panel heading: title on the left, optional note on the right.
    pub(super) fn panel_header(title: &str, note: Option<String>) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(size("space-2"))
            .h(size("titlebar-height"))
            .px(size("space-3"))
            .border_b_1()
            .border_color(color("line"))
            .bg(color("bg-1"))
            .child(
                Self::text(TextRole::Ui, title.to_string())
                    .text_size(size("title"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(note.map(Self::caption))
    }

    pub(super) fn section_title(text: &str) -> gpui::Div {
        Self::text(TextRole::Ui, text.to_string())
            .text_size(size("label"))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color("ink-muted"))
            .pt(size("space-2"))
            .pb(size("space-1"))
            .border_b_1()
            .border_color(color("line"))
    }
}
