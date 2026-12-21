//! Tracewerk origin icon registry and resolution (`REQ-0160`, `REQ-0108`, `ADR-0016`).
//!
//! Maps an optional origin system id and evidence role to one neutral monochrome
//! SVG asset in the Lucide line style and its tooltip/accessible display name.

use tracewerk_core::report::ReportRequirement;

pub const ORIGIN_ICON_FAMILY: &str = "Tracewerk origin";
pub const ORIGIN_ICON_COLOR_TOKEN: &str = "ink-muted";

pub const ORIGIN_DOCUMENT_PATH: &str = "origin/origin-document.svg";
pub const ORIGIN_CODE_PATH: &str = "origin/origin-code.svg";
pub const ORIGIN_TEST_PATH: &str = "origin/origin-test.svg";
pub const ORIGIN_JAMA_PATH: &str = "origin/origin-jama.svg";
pub const ORIGIN_SHAREPOINT_PATH: &str = "origin/origin-sharepoint.svg";
pub const ORIGIN_GITHUB_PATH: &str = "origin/origin-github.svg";
pub const ORIGIN_DOORS_PATH: &str = "origin/origin-doors.svg";
pub const ORIGIN_DEFAULT_PATH: &str = "origin/origin-default.svg";

pub const ORIGIN_DOCUMENT_SVG: &[u8] = include_bytes!("../assets/origin/origin-document.svg");
pub const ORIGIN_CODE_SVG: &[u8] = include_bytes!("../assets/origin/origin-code.svg");
pub const ORIGIN_TEST_SVG: &[u8] = include_bytes!("../assets/origin/origin-test.svg");
pub const ORIGIN_JAMA_SVG: &[u8] = include_bytes!("../assets/origin/origin-jama.svg");
pub const ORIGIN_SHAREPOINT_SVG: &[u8] = include_bytes!("../assets/origin/origin-sharepoint.svg");
pub const ORIGIN_GITHUB_SVG: &[u8] = include_bytes!("../assets/origin/origin-github.svg");
pub const ORIGIN_DOORS_SVG: &[u8] = include_bytes!("../assets/origin/origin-doors.svg");
pub const ORIGIN_DEFAULT_SVG: &[u8] = include_bytes!("../assets/origin/origin-default.svg");

pub const ORIGIN_ICON_ASSETS: &[(&str, &[u8])] = &[
    (ORIGIN_DOCUMENT_PATH, ORIGIN_DOCUMENT_SVG),
    (ORIGIN_CODE_PATH, ORIGIN_CODE_SVG),
    (ORIGIN_TEST_PATH, ORIGIN_TEST_SVG),
    (ORIGIN_JAMA_PATH, ORIGIN_JAMA_SVG),
    (ORIGIN_SHAREPOINT_PATH, ORIGIN_SHAREPOINT_SVG),
    (ORIGIN_GITHUB_PATH, ORIGIN_GITHUB_SVG),
    (ORIGIN_DOORS_PATH, ORIGIN_DOORS_SVG),
    (ORIGIN_DEFAULT_PATH, ORIGIN_DEFAULT_SVG),
];

/// Fixed origin table from `specs/spec.md` (excluding `workspace` and default).
pub const ORIGIN_ICON_TABLE: &[(&str, &str, &str)] = &[
    ("jama", "Jama", ORIGIN_JAMA_PATH),
    ("sharepoint", "SharePoint", ORIGIN_SHAREPOINT_PATH),
    ("github", "GitHub", ORIGIN_GITHUB_PATH),
    ("doors", "DOORS", ORIGIN_DOORS_PATH),
];

/// Evidence role used to choose the `workspace` origin icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceRole {
    Def,
    Ref,
    Arch,
    Impl,
    Ver,
    Junit,
}

impl EvidenceRole {
    pub fn from_trace_kind(kind: &str) -> Self {
        match kind {
            "arch" => Self::Arch,
            "impl" => Self::Impl,
            "ver" => Self::Ver,
            "junit" => Self::Junit,
            _ => Self::Def,
        }
    }
}

/// Resolved origin icon metadata for rendering, tooltip and accessible name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginIcon {
    pub asset_path: &'static str,
    pub display_name: String,
}

impl OriginIcon {
    pub fn tooltip(&self) -> &str {
        &self.display_name
    }

    pub fn accessible_name(&self) -> &str {
        &self.display_name
    }
}

pub fn workspace_icon_asset(role: EvidenceRole) -> &'static str {
    match role {
        EvidenceRole::Def | EvidenceRole::Ref => ORIGIN_DOCUMENT_PATH,
        EvidenceRole::Arch | EvidenceRole::Impl => ORIGIN_CODE_PATH,
        EvidenceRole::Ver | EvidenceRole::Junit => ORIGIN_TEST_PATH,
    }
}

/// Maps an optional origin id and evidence role through the origin icon table.
pub fn origin_icon(origin_id: Option<&str>, role: EvidenceRole) -> OriginIcon {
    let raw = origin_id.map(str::trim).filter(|s| !s.is_empty());
    match raw {
        None | Some("workspace") => OriginIcon {
            asset_path: workspace_icon_asset(role),
            display_name: "Workspace".to_string(),
        },
        Some(id) => {
            if let Some(&(_, display_name, asset_path)) = ORIGIN_ICON_TABLE
                .iter()
                .find(|&&(row_id, _, _)| row_id == id)
            {
                OriginIcon {
                    asset_path,
                    display_name: display_name.to_string(),
                }
            } else {
                OriginIcon {
                    asset_path: ORIGIN_DEFAULT_PATH,
                    display_name: id.to_string(),
                }
            }
        }
    }
}

/// Resolves the origin icon for a Specify refinement card (DEF/REF role).
pub fn refine_card_origin(req: &ReportRequirement) -> OriginIcon {
    let role = if req.parent_ids.is_empty() {
        EvidenceRole::Def
    } else {
        EvidenceRole::Ref
    };
    origin_icon(Some(req.origin.as_str()), role)
}

/// Returns the deterministic element id for a card's origin icon.
pub fn origin_icon_element_id(card_id: &str) -> String {
    format!("origin-icon-{card_id}")
}

/// Loads embedded bytes for a `TracewerkAssets` origin SVG path.
pub fn load_origin_asset(path: &str) -> Option<&'static [u8]> {
    ORIGIN_ICON_ASSETS
        .iter()
        .find(|&&(asset_path, _)| asset_path == path)
        .map(|&(_, bytes)| bytes)
}

/// Lists embedded origin asset paths matching `prefix`.
pub fn list_origin_assets(prefix: &str) -> Vec<&'static str> {
    ORIGIN_ICON_ASSETS
        .iter()
        .map(|&(asset_path, _)| asset_path)
        .filter(|path| path.starts_with(prefix))
        .collect()
}

#[cfg(test)]
#[path = "origin-icons-tests.rs"]
mod origin_icons_tests;
