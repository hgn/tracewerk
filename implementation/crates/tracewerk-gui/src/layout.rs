//! Window layout pieces and adaptive layout metrics.

#[cfg(feature = "gui")]
use gpui::{
    Div, ElementId, InteractiveElement, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::tokens;

/// Supported physical display configurations at 100% scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayConfig {
    pub physical_width: u32,
    pub physical_height: u32,
    pub scale_percent: u32,
}

impl DisplayConfig {
    pub const fn new(physical_width: u32, physical_height: u32, scale_percent: u32) -> Self {
        Self {
            physical_width,
            physical_height,
            scale_percent,
        }
    }

    pub fn logical_size(self) -> (f32, f32) {
        let scale = (self.scale_percent.max(1) as f32) / 100.0;
        (
            self.physical_width as f32 / scale,
            self.physical_height as f32 / scale,
        )
    }
}

pub const SUPPORTED_DISPLAYS: [DisplayConfig; 3] = [
    DisplayConfig::new(1920, 1080, 100),
    DisplayConfig::new(2560, 1600, 100),
    DisplayConfig::new(3840, 2160, 100),
];

const COMPACT_MAX_EXCLUSIVE: f32 = tokens::LAYOUT.two_pane_at;
const TWO_PANE_MAX_EXCLUSIVE: f32 = tokens::LAYOUT.three_pane_at;
const WIDE_MIN_INCLUSIVE: f32 = tokens::LAYOUT.wide_at;

const MAX_DASHBOARD_WIDTH: f32 = tokens::LAYOUT.dashboard_max;
const MAX_HEADER_CONTROL_WIDTH: f32 = tokens::LAYOUT.dashboard_max;
const MAX_FORM_WIDTH: f32 = tokens::LAYOUT.form_max;
const MAX_PROSE_CH: u32 = tokens::LAYOUT.prose_max_ch;
const DEFAULT_GROUP_GAP: f32 = 16.0;
const DEFAULT_GRAPH_NEIGHBOR_GAP: f32 = 64.0;

const EXPLORER_MIN_WIDTH: f32 = tokens::LAYOUT.explorer_min;
const EXPLORER_MAX_WIDTH: f32 = tokens::LAYOUT.explorer_max;
const INSPECTOR_MIN_WIDTH: f32 = tokens::LAYOUT.inspector_min;
const INSPECTOR_MAX_WIDTH: f32 = tokens::LAYOUT.inspector_max;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Compact,
    TwoPane,
    ThreePane,
    Wide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneVisibility {
    pub explorer: bool,
    pub work_surface: bool,
    pub inspector: bool,
}

impl PaneVisibility {
    pub const fn count(self) -> usize {
        self.explorer as usize + self.work_surface as usize + self.inspector as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenteredMargins {
    pub left: f32,
    pub right: f32,
}

impl CenteredMargins {
    pub fn diff(self) -> f32 {
        (self.left - self.right).abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutMetrics {
    pub logical_width: f32,
    pub logical_height: f32,
    pub display_scale: tokens::DisplayScale,
    pub rail_width: f32,
    pub mode: LayoutMode,
    pub panes: PaneVisibility,
    pub explorer_width: f32,
    pub work_surface_width: f32,
    pub inspector_width: f32,
    pub dashboard_width: f32,
    pub dashboard_margins: CenteredMargins,
    pub header_control_width: f32,
    pub form_width: f32,
    pub form_margins: CenteredMargins,
    pub prose_max_ch: u32,
    pub group_gap: f32,
    pub graph_neighbor_gap: f32,
}

impl LayoutMetrics {
    /// Total horizontal content width rendered inside the app shell (`REQ-0091`).
    pub fn content_width(&self) -> f32 {
        (self.rail_width + self.explorer_width + self.work_surface_width + self.inspector_width)
            .max(self.dashboard_width)
            .max(self.header_control_width)
            .max(self.form_width)
    }

    /// True when shell content exceeds the client width and would require horizontal scrolling (`REQ-0091`).
    pub fn has_horizontal_shell_scroll(&self) -> bool {
        self.content_width() > self.logical_width
    }
}

fn centered_margins(container_width: f32, content_width: f32) -> CenteredMargins {
    let remaining = (container_width - content_width).max(0.0);
    let left = (remaining / 2.0).floor();
    let right = remaining - left;
    CenteredMargins { left, right }
}

pub fn compute_layout(logical_width: f32, logical_height: f32) -> LayoutMetrics {
    let width = logical_width.max(0.0);
    let height = logical_height.max(0.0);

    let (mode, panes) = if width < COMPACT_MAX_EXCLUSIVE {
        (
            LayoutMode::Compact,
            PaneVisibility {
                explorer: false,
                work_surface: true,
                inspector: false,
            },
        )
    } else if width < TWO_PANE_MAX_EXCLUSIVE {
        (
            LayoutMode::TwoPane,
            PaneVisibility {
                explorer: true,
                work_surface: true,
                inspector: false,
            },
        )
    } else if width < WIDE_MIN_INCLUSIVE {
        (
            LayoutMode::ThreePane,
            PaneVisibility {
                explorer: true,
                work_surface: true,
                inspector: true,
            },
        )
    } else {
        (
            LayoutMode::Wide,
            PaneVisibility {
                explorer: true,
                work_surface: true,
                inspector: true,
            },
        )
    };

    let rail_width = tokens::BASELINE4_RAIL_WIDTH;
    let display_scale = tokens::display_scale_for(width, height);
    let explorer_width = if panes.explorer {
        (width * 0.20).clamp(EXPLORER_MIN_WIDTH, EXPLORER_MAX_WIDTH)
    } else {
        0.0
    };
    let inspector_width = if panes.inspector {
        (width * 0.22).clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
    } else {
        0.0
    };
    let work_surface_width = (width - rail_width - explorer_width - inspector_width).max(0.0);

    let dashboard_width = work_surface_width.min(MAX_DASHBOARD_WIDTH);
    let dashboard_margins = centered_margins(width, dashboard_width);
    let header_control_width = width.min(MAX_HEADER_CONTROL_WIDTH);
    let form_width = work_surface_width.min(MAX_FORM_WIDTH);
    let form_margins = centered_margins(width, form_width);

    LayoutMetrics {
        logical_width: width,
        logical_height: height,
        display_scale,
        rail_width,
        mode,
        panes,
        explorer_width,
        work_surface_width,
        inspector_width,
        dashboard_width,
        dashboard_margins,
        header_control_width,
        form_width,
        form_margins,
        prose_max_ch: MAX_PROSE_CH,
        group_gap: DEFAULT_GROUP_GAP,
        graph_neighbor_gap: DEFAULT_GRAPH_NEIGHBOR_GAP,
    }
}

pub fn layout_for_display(display: DisplayConfig) -> LayoutMetrics {
    let (w, h) = display.logical_size();
    compute_layout(w, h)
}

#[cfg(feature = "gui")]
fn size_for(name: &str, scale: tokens::DisplayScale) -> gpui::Pixels {
    px(tokens::length_for(name, scale).expect("token exists"))
}

/// The requirement list. It sits below the fixed header and scrolls on its own,
/// so the last requirement can be reached.
#[cfg(feature = "gui")]
pub fn requirement_list() -> Stateful<Div> {
    div()
        .id("requirement-list")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
}

/// One fixed-height tree row for virtualized list rendering (`REQ-0118`).
#[cfg(feature = "gui")]
pub fn tree_row(id: impl Into<ElementId>) -> Stateful<Div> {
    tree_row_for(id, tokens::DisplayScale::Standard)
}

/// One fixed-height tree row scaled for the active display (`REQ-0126`).
#[cfg(feature = "gui")]
pub fn tree_row_for(id: impl Into<ElementId>, scale: tokens::DisplayScale) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        // Full pane width, so a long title shrinks and truncates instead of pushing the
        // badge out of view.
        .w_full()
        .items_center()
        .gap(size_for("space-2", scale))
        .h(size_for("row-height", scale))
        .overflow_hidden()
}

#[cfg(all(test, feature = "gui"))]
mod tests {
    use super::*;

    #[test]
    fn tree_row_has_fixed_height() {
        let mut row = tree_row("row-x");
        assert!(row.style().size.height.is_some(), "row height is fixed");
    }
}

#[cfg(test)]
#[path = "layout-tests.rs"]
mod layout_tests;

/// Largest share of the window one side pane may take when the user drags it.
pub const PANE_MAX_SHARE: f32 = 0.45;

/// Applies user-dragged side pane widths to computed metrics and re-derives the work surface.
pub fn with_pane_widths(
    mut m: LayoutMetrics,
    explorer: Option<f32>,
    inspector: Option<f32>,
) -> LayoutMetrics {
    let max = m.logical_width * PANE_MAX_SHARE;
    if m.panes.explorer
        && let Some(w) = explorer
    {
        m.explorer_width = w.clamp(EXPLORER_MIN_WIDTH, max.max(EXPLORER_MIN_WIDTH));
    }
    if m.panes.inspector
        && let Some(w) = inspector
    {
        m.inspector_width = w.clamp(INSPECTOR_MIN_WIDTH, max.max(INSPECTOR_MIN_WIDTH));
    }
    m.work_surface_width =
        (m.logical_width - m.rail_width - m.explorer_width - m.inspector_width).max(0.0);
    m.dashboard_width = m.work_surface_width.min(MAX_DASHBOARD_WIDTH);
    m.dashboard_margins = centered_margins(m.logical_width, m.dashboard_width);
    m.form_width = m.work_surface_width.min(MAX_FORM_WIDTH);
    m.form_margins = centered_margins(m.logical_width, m.form_width);
    m
}
