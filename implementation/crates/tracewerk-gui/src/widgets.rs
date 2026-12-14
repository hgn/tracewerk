use gpui::{ElementId, FontWeight, SharedString, div, prelude::*};
use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::tokens::{ArtifactKind, Theme};

use super::{TracewerkWindow, color, kind_color, size};

impl TracewerkWindow {
    pub(super) fn text(role: TextRole, text: impl Into<SharedString>) -> gpui::Div {
        fonts::with_role(div(), role).child(text.into())
    }

    pub(super) fn caption(text: impl Into<SharedString>, theme: Theme) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .text_size(size("caption"))
            .text_color(color("ink-muted", theme))
    }

    pub(super) fn pill_button(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        theme: Theme,
    ) -> gpui::Stateful<gpui::Div> {
        let (bg, ink, hover_bg) = if active {
            (
                color("accent", theme),
                color("accent-ink", theme),
                color("accent-soft", theme),
            )
        } else {
            (
                color("bg-2", theme),
                color("ink", theme),
                color("bg-3", theme),
            )
        };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .px(size("space-2"))
            .py(size("space-1"))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(if active {
                color("accent", theme)
            } else {
                color("line", theme)
            })
            .bg(bg)
            .text_color(ink)
            .text_size(size("caption"))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg).border_color(color("accent", theme)))
            .child(label.into())
    }

    pub(super) fn badge(
        text: impl Into<SharedString>,
        fg: &str,
        bg: &str,
        theme: Theme,
    ) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .flex_none()
            .px(size("space-2"))
            .py(size("space-1"))
            .rounded(size("radius-sm"))
            .text_size(size("caption"))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color(fg, theme))
            .bg(color(bg, theme))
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

    pub(super) fn coverage_badge(covered: bool, theme: Theme) -> gpui::Div {
        if covered {
            Self::badge("\u{25CF} covered", "covered", "covered-soft", theme)
        } else {
            Self::badge("\u{25CB} uncovered", "uncovered", "uncovered-soft", theme)
        }
    }

    pub(super) fn state_badge(label: &str, theme: Theme) -> gpui::Div {
        let (fg, bg) = Self::tone(label);
        Self::badge(label.to_string(), fg, bg, theme)
    }

    pub(super) fn kind_chip(kind: ArtifactKind, bg: &str, theme: Theme) -> gpui::Div {
        let fg = kind_color(kind, theme);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size("space-1"))
            .px(size("space-2"))
            .py(size("space-1"))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(fg)
            .bg(color(bg, theme))
            .child(
                div()
                    .flex_none()
                    .w(size("space-2"))
                    .h(size("space-2"))
                    .rounded(size("radius-sm"))
                    .bg(fg),
            )
            .child(
                Self::text(TextRole::Ui, kind.label())
                    .text_size(size("caption"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg),
            )
    }

    pub(super) fn kind_legend(kinds: &[ArtifactKind], theme: Theme) -> gpui::Div {
        let mut row = div().flex().flex_wrap().items_center().gap(size("space-2"));
        for &kind in kinds {
            row = row.child(Self::kind_chip(kind, "bg-1", theme));
        }
        row
    }

    /// A panel heading: title on the left, optional note on the right.
    pub(super) fn panel_header(title: &str, note: Option<String>, theme: Theme) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(size("space-2"))
            .h(size("titlebar-height"))
            .px(size("space-3"))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .child(
                Self::text(TextRole::Ui, title.to_string())
                    .text_size(size("title"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(note.map(|n| Self::caption(n, theme)))
    }

    pub(super) fn section_title(text: &str, theme: Theme) -> gpui::Div {
        Self::text(TextRole::Ui, text.to_string())
            .text_size(size("label"))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color("ink-muted", theme))
            .pt(size("space-2"))
            .pb(size("space-1"))
            .border_b_1()
            .border_color(color("line", theme))
    }
}
