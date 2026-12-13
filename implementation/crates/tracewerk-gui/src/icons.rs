//! Single-family icon registry (Lucide) with accessible names (REQ-0101, REQ-0108).

pub const ICON_FAMILY: &str = "Lucide";
pub const ICON_STROKE_PX: f32 = 1.5;
pub const ICON_SIZE_TOKEN: &str = "icon-size";
pub const ICON_TARGET_TOKEN: &str = "row-height";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconName {
    Open,
    Back,
    Dashboard,
    Reload,
    Search,
    Clear,
    Expand,
    Collapse,
    Covered,
    Uncovered,
    Partial,
    Suspect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconSpec {
    pub name: IconName,
    pub family: &'static str,
    pub lucide_id: &'static str,
    pub accessible_name: &'static str,
}

const fn lucide(
    name: IconName,
    lucide_id: &'static str,
    accessible_name: &'static str,
) -> IconSpec {
    IconSpec {
        name,
        family: ICON_FAMILY,
        lucide_id,
        accessible_name,
    }
}

pub const ALL_ICONS: &[IconSpec] = &[
    lucide(IconName::Open, "folder-open", "Open workspace manifest"),
    lucide(IconName::Back, "arrow-left", "Back to previous selection"),
    lucide(IconName::Dashboard, "layout-dashboard", "Show dashboard"),
    lucide(IconName::Reload, "refresh-cw", "Reload workspace"),
    lucide(IconName::Search, "search", "Search requirements"),
    lucide(IconName::Clear, "x", "Clear search"),
    lucide(
        IconName::Expand,
        "chevron-right",
        "Expand requirement children",
    ),
    lucide(
        IconName::Collapse,
        "chevron-down",
        "Collapse requirement children",
    ),
    lucide(IconName::Covered, "check-circle", "Covered requirement"),
    lucide(IconName::Uncovered, "circle-alert", "Uncovered requirement"),
    lucide(
        IconName::Partial,
        "circle-dot",
        "Partially covered requirement",
    ),
    lucide(IconName::Suspect, "alert-triangle", "Suspect link"),
];

pub fn icon_spec(name: IconName) -> &'static IconSpec {
    match ALL_ICONS.iter().find(|icon| icon.name == name) {
        Some(spec) => spec,
        None => &ALL_ICONS[0],
    }
}

#[cfg(test)]
#[path = "icons-tests.rs"]
mod icons_tests;
