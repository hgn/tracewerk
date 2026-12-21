use gpui::{Context, ElementId, FontWeight, SharedString, div, prelude::*, px};
use gpui_kit::component::Icon;
use gpui_kit::component::tooltip::Tooltip;
use tracewerk_gui::fonts::{self, TextRole};
use tracewerk_gui::icons::{self, IconName, icon_spec};
use tracewerk_gui::origin_icons::{self, ORIGIN_ICON_COLOR_TOKEN, OriginIcon};
use tracewerk_gui::tokens::{ArtifactKind, DisplayScale, Theme};

use super::{TracewerkWindow, color, kind_color, line_height_for, size, size_for};

impl TracewerkWindow {
    pub(super) fn lucide_icon(
        name: IconName,
        fg_token: &str,
        theme: Theme,
        scale: DisplayScale,
    ) -> Icon {
        let icon_px = size_for("icon-size", scale);
        Icon::empty()
            .path(icon_spec(name).asset_path())
            .text_color(color(fg_token, theme))
            .w(icon_px)
            .h(icon_px)
    }

    pub(super) fn app_logo(px_size: f32) -> gpui::Img {
        gpui::img(icons::app_logo_path_for_size(px_size))
            .w(px(px_size))
            .h(px(px_size))
    }

    pub(super) fn origin_icon_element(
        card_id: &str,
        icon: &OriginIcon,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Stateful<gpui::Div> {
        let icon_px = size_for("icon-size", scale);
        let tip = SharedString::from(icon.tooltip().to_string());
        let label = SharedString::from(icon.accessible_name().to_string());
        let elem_id = SharedString::from(origin_icons::origin_icon_element_id(card_id));
        #[cfg(all(test, target_os = "linux"))]
        let obs_id = elem_id.to_string();
        #[cfg(all(test, target_os = "linux"))]
        let obs_asset = icon.asset_path;
        #[cfg(all(test, target_os = "linux"))]
        let obs_name = icon.display_name.clone();
        let icon_child = Icon::empty()
            .path(icon.asset_path)
            .text_color(color(ORIGIN_ICON_COLOR_TOKEN, theme))
            .w(icon_px)
            .h(icon_px);
        div()
            .id(elem_id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .role(gpui::Role::Image)
            .aria_label(label)
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .child({
                #[cfg(all(test, target_os = "linux"))]
                {
                    div()
                        .flex()
                        .child(icon_child)
                        .on_children_prepainted(move |_, _, cx| {
                            super::refine_graph::tests::record_origin_icon(
                                &obs_id, obs_asset, &obs_name, cx,
                            );
                        })
                }
                #[cfg(not(all(test, target_os = "linux")))]
                {
                    icon_child
                }
            })
    }

    pub(super) fn text(role: TextRole, text: impl Into<SharedString>) -> gpui::Div {
        fonts::with_role(div(), role).child(text.into())
    }

    pub(super) fn caption(text: impl Into<SharedString>, theme: Theme) -> gpui::Div {
        Self::caption_at(text, theme, DisplayScale::Standard)
    }

    pub(super) fn caption_at(
        text: impl Into<SharedString>,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .text_size(size_for("caption", scale))
            .line_height(line_height_for("caption", scale))
            .text_color(color("ink-muted", theme))
    }

    pub(super) fn copy_error_banner(
        &self,
        retry_button_id: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let err = self.model.copy_error()?;
        let theme = self.theme;
        let scale = self.display_scale;
        let mut banner = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(size_for("space-2", scale))
            .px(size_for("space-2", scale))
            .py(size_for("space-1", scale))
            .bg(color("bg-2", theme))
            .border_1()
            .border_color(color("line-strong", theme))
            .rounded(size("radius-sm"))
            .child(Self::caption_at(err.to_string(), theme, scale));
        if self.model.can_retry_copy() {
            banner = banner.child(
                Self::toolbar_button_at(retry_button_id, None, "Retry", false, true, theme, scale)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.retry_copy(cx);
                    })),
            );
        }
        Some(banner)
    }

    pub(super) fn pill_button_at(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        theme: Theme,
        scale: DisplayScale,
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
            .gap(size_for("space-1", scale))
            .px(size_for("space-2", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(if active {
                color("accent", theme)
            } else {
                color("line", theme)
            })
            .bg(bg)
            .text_color(ink)
            .text_size(size_for("caption", scale))
            .line_height(line_height_for("caption", scale))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .focus(move |s| s.border_2().border_color(color("focus", theme)))
            .hover(move |s| s.bg(hover_bg).border_color(color("accent", theme)))
            .child(label.into())
    }

    pub(super) fn badge(
        text: impl Into<SharedString>,
        fg: &str,
        bg: &str,
        theme: Theme,
    ) -> gpui::Div {
        Self::badge_at(text, fg, bg, theme, DisplayScale::Standard)
    }

    pub(super) fn badge_at(
        text: impl Into<SharedString>,
        fg: &str,
        bg: &str,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        Self::text(TextRole::Ui, text)
            .flex_none()
            .px(size_for("space-2", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .text_size(size_for("caption", scale))
            .line_height(line_height_for("caption", scale))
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
        Self::coverage_badge_at(covered, theme, DisplayScale::Standard)
    }

    pub(super) fn coverage_badge_at(covered: bool, theme: Theme, scale: DisplayScale) -> gpui::Div {
        let (icon, label, fg, bg) = if covered {
            (IconName::Covered, "covered", "covered", "covered-soft")
        } else {
            (
                IconName::Uncovered,
                "uncovered",
                "uncovered",
                "uncovered-soft",
            )
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-1", scale))
            .px(size_for("space-2", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .bg(color(bg, theme))
            .child(Self::lucide_icon(icon, fg, theme, scale))
            .child(
                Self::text(TextRole::Ui, label)
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(fg, theme)),
            )
    }

    pub(super) fn state_badge(label: &str, theme: Theme) -> gpui::Div {
        let (fg, bg) = Self::tone(label);
        Self::badge(label.to_string(), fg, bg, theme)
    }

    pub(super) fn kind_chip(kind: ArtifactKind, bg: &str, theme: Theme) -> gpui::Div {
        Self::kind_chip_at(kind, bg, theme, DisplayScale::Standard)
    }

    pub(super) fn kind_chip_at(
        kind: ArtifactKind,
        bg: &str,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        let fg = kind_color(kind, theme);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size_for("space-1", scale))
            .px(size_for("space-2", scale))
            .py(size_for("space-1", scale))
            .rounded(size("radius-sm"))
            .border_1()
            .border_color(fg)
            .bg(color(bg, theme))
            .child(
                div()
                    .flex_none()
                    .w(size_for("space-2", scale))
                    .h(size_for("space-2", scale))
                    .rounded(size("radius-sm"))
                    .bg(fg),
            )
            .child(
                Self::text(TextRole::Ui, kind.label())
                    .text_size(size_for("caption", scale))
                    .line_height(line_height_for("caption", scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg),
            )
    }

    pub(super) fn kind_legend_at(
        kinds: &[ArtifactKind],
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(size_for("space-2", scale));
        for &kind in kinds {
            row = row.child(Self::kind_chip_at(kind, "bg-1", theme, scale));
        }
        row
    }

    /// A panel heading: title on the left, optional note on the right.
    pub(super) fn panel_header(title: &str, note: Option<String>, theme: Theme) -> gpui::Div {
        Self::panel_header_at(title, note, theme, DisplayScale::Standard)
    }

    pub(super) fn panel_header_at(
        title: &str,
        note: Option<String>,
        theme: Theme,
        scale: DisplayScale,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(size_for("space-2", scale))
            .h(size_for("titlebar-height", scale))
            .px(size_for("space-3", scale))
            .border_b_1()
            .border_color(color("line", theme))
            .bg(color("bg-1", theme))
            .child(
                Self::text(TextRole::Ui, title.to_string())
                    .text_size(size_for("title", scale))
                    .line_height(line_height_for("title", scale))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(note.map(|n| Self::caption_at(n, theme, scale)))
    }

    pub(super) fn section_title(text: &str, theme: Theme) -> gpui::Div {
        Self::section_title_at(text, theme, DisplayScale::Standard)
    }

    pub(super) fn section_title_at(text: &str, theme: Theme, scale: DisplayScale) -> gpui::Div {
        Self::text(TextRole::Ui, text.to_string())
            .text_size(size_for("label", scale))
            .line_height(line_height_for("label", scale))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color("ink-muted", theme))
            .pt(size_for("space-2", scale))
            .pb(size_for("space-1", scale))
            .border_b_1()
            .border_color(color("line", theme))
    }
}
