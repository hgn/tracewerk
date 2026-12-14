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
    NewId,
    ModeSpecify,
    ModeTrace,
    ModeRepair,
    ModeChange,
    ModeRelease,
    ModeSetup,
    Copy,
    OpenSource,
    Search,
    Clear,
    Expand,
    Collapse,
    Covered,
    Uncovered,
    Partial,
    Suspect,
    KindHlr,
    KindReq,
    KindArch,
    KindImpl,
    KindVer,
    KindAdr,
    KindSourceFile,
    KindManifest,
    KindPolicyFile,
    KindIntermediateFile,
    KindJunitReport,
    KindTestcase,
    KindDraft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconSpec {
    pub name: IconName,
    pub family: &'static str,
    pub lucide_id: &'static str,
    pub accessible_name: &'static str,
}

impl IconSpec {
    pub fn asset_path(&self) -> String {
        format!("icons/{}.svg", self.lucide_id)
    }
}

pub const APP_LOGO_PATH: &str = "brand/tracewerk-logo.svg";
pub const APP_LOGO_16_PATH: &str = "brand/tracewerk-logo-16.svg";
pub const APP_LOGO_SVG: &[u8] = include_bytes!("../assets/logo/tracewerk-logo.svg");
pub const APP_LOGO_16_SVG: &[u8] = include_bytes!("../assets/logo/tracewerk-logo-16.svg");

pub const fn app_logo_path_for_size(px_size: f32) -> &'static str {
    if px_size < 24.0 {
        APP_LOGO_16_PATH
    } else {
        APP_LOGO_PATH
    }
}

#[cfg(feature = "gui")]
#[derive(Clone, Copy, Debug, Default)]
pub struct TracewerkAssets;

#[cfg(feature = "gui")]
impl gpui::AssetSource for TracewerkAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match path {
            APP_LOGO_PATH => Ok(Some(std::borrow::Cow::Borrowed(APP_LOGO_SVG))),
            APP_LOGO_16_PATH => Ok(Some(std::borrow::Cow::Borrowed(APP_LOGO_16_SVG))),
            _ => gpui_kit::assets::AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        let mut items = gpui_kit::assets::AllAssets.list(path)?;
        for logo_path in [APP_LOGO_PATH, APP_LOGO_16_PATH] {
            if logo_path.starts_with(path) {
                items.push(logo_path.into());
            }
        }
        Ok(items)
    }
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
    lucide(IconName::NewId, "plus", "Create new requirement ID"),
    lucide(
        IconName::ModeSpecify,
        "folder-tree",
        "Find and Specify mode",
    ),
    lucide(IconName::ModeTrace, "git-branch", "Trace and Link mode"),
    lucide(IconName::ModeRepair, "wrench", "Verify and Repair mode"),
    lucide(IconName::ModeChange, "git-compare", "Review a Change mode"),
    lucide(
        IconName::ModeRelease,
        "square-check",
        "Review and Release mode",
    ),
    lucide(IconName::ModeSetup, "settings", "Set up and Recover mode"),
    lucide(IconName::Copy, "copy", "Copy to clipboard"),
    lucide(
        IconName::OpenSource,
        "external-link",
        "Open source location",
    ),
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
    lucide(IconName::Covered, "circle-check", "Covered requirement"),
    lucide(IconName::Uncovered, "circle-alert", "Uncovered requirement"),
    lucide(
        IconName::Partial,
        "circle-dot",
        "Partially covered requirement",
    ),
    lucide(IconName::Suspect, "triangle-alert", "Suspect link"),
    lucide(IconName::KindHlr, "layers", "High-level requirement"),
    lucide(IconName::KindReq, "file-text", "Requirement"),
    lucide(IconName::KindArch, "boxes", "Architecture specification"),
    lucide(IconName::KindImpl, "code", "Implementation artifact"),
    lucide(IconName::KindVer, "shield-check", "Verification artifact"),
    lucide(IconName::KindAdr, "scale", "Architecture decision record"),
    lucide(IconName::KindSourceFile, "file-code", "Source file"),
    lucide(IconName::KindManifest, "file-cog", "Workspace manifest"),
    lucide(IconName::KindPolicyFile, "file-lock", "Policy file"),
    lucide(
        IconName::KindIntermediateFile,
        "file-stack",
        "Intermediate file",
    ),
    lucide(
        IconName::KindJunitReport,
        "clipboard-check",
        "JUnit test report",
    ),
    lucide(IconName::KindTestcase, "flask-conical", "Test case"),
    lucide(IconName::KindDraft, "file-pen", "Draft requirement"),
];

pub fn icon_spec(name: IconName) -> &'static IconSpec {
    match ALL_ICONS.iter().find(|icon| icon.name == name) {
        Some(spec) => spec,
        None => &ALL_ICONS[0],
    }
}

pub fn artifact_kind_icon(kind: crate::tokens::ArtifactKind) -> &'static IconSpec {
    use crate::tokens::ArtifactKind;
    let name = match kind {
        ArtifactKind::Hlr => IconName::KindHlr,
        ArtifactKind::Req => IconName::KindReq,
        ArtifactKind::Arch => IconName::KindArch,
        ArtifactKind::Impl => IconName::KindImpl,
        ArtifactKind::Ver => IconName::KindVer,
        ArtifactKind::Adr => IconName::KindAdr,
        ArtifactKind::SourceFile => IconName::KindSourceFile,
        ArtifactKind::Manifest => IconName::KindManifest,
        ArtifactKind::PolicyFile => IconName::KindPolicyFile,
        ArtifactKind::IntermediateFile => IconName::KindIntermediateFile,
        ArtifactKind::JunitReport => IconName::KindJunitReport,
        ArtifactKind::Testcase => IconName::KindTestcase,
        ArtifactKind::Draft => IconName::KindDraft,
    };
    icon_spec(name)
}

#[cfg(test)]
#[path = "icons-tests.rs"]
mod icons_tests;
