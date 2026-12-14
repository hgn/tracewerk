//! Artifact kind visual identity enum and metadata (`REQ-0123`).

use crate::tokens::{ARTIFACT_KIND_COLORS, ColorToken, Theme};

pub const SANKEY_RIBBON_OPACITY: f32 = 0.75;
pub const SANKEY_CHART_INTERACTIVE: bool = false;
pub const SANKEY_RIBBON_MIN_OPACITY: f32 = if SANKEY_CHART_INTERACTIVE {
    SANKEY_RIBBON_OPACITY * 0.3
} else {
    SANKEY_RIBBON_OPACITY
};

pub fn artifact_kind_color(kind: ArtifactKind) -> &'static ColorToken {
    let key = kind.key();
    ARTIFACT_KIND_COLORS
        .iter()
        .find(|t| t.name == key)
        .unwrap_or(&ARTIFACT_KIND_COLORS[1])
}

pub fn artifact_kind_color_value(kind: ArtifactKind, theme: Theme) -> u32 {
    artifact_kind_color(kind).value(theme)
}

/// Alpha-composites `fg` over opaque `bg` using `alpha` in `[0.0, 1.0]`.
pub fn alpha_composite(fg: u32, bg: u32, alpha: f32) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    let blend = |shift: u32| -> u32 {
        let f = ((fg >> shift) & 0xff) as f32;
        let b = ((bg >> shift) & 0xff) as f32;
        ((f * a + b * (1.0 - a)).round() as u32).min(255)
    };
    (blend(16) << 16) | (blend(8) << 8) | blend(0)
}

/// All 13 artifact kinds defined in `specs/design/baseline-3/tokens.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArtifactKind {
    Hlr,
    Req,
    Arch,
    Impl,
    Ver,
    Adr,
    SourceFile,
    Manifest,
    PolicyFile,
    IntermediateFile,
    JunitReport,
    Testcase,
    Draft,
}

impl ArtifactKind {
    pub const ALL: &'static [ArtifactKind] = &[
        ArtifactKind::Hlr,
        ArtifactKind::Req,
        ArtifactKind::Arch,
        ArtifactKind::Impl,
        ArtifactKind::Ver,
        ArtifactKind::Adr,
        ArtifactKind::SourceFile,
        ArtifactKind::Manifest,
        ArtifactKind::PolicyFile,
        ArtifactKind::IntermediateFile,
        ArtifactKind::JunitReport,
        ArtifactKind::Testcase,
        ArtifactKind::Draft,
    ];

    /// Key matching `artifactKinds` in `specs/design/baseline-3/tokens.json`.
    pub const fn key(self) -> &'static str {
        match self {
            ArtifactKind::Hlr => "HLR",
            ArtifactKind::Req => "REQ",
            ArtifactKind::Arch => "ARCH",
            ArtifactKind::Impl => "IMPL",
            ArtifactKind::Ver => "VER",
            ArtifactKind::Adr => "ADR",
            ArtifactKind::SourceFile => "source-file",
            ArtifactKind::Manifest => "manifest",
            ArtifactKind::PolicyFile => "policy-file",
            ArtifactKind::IntermediateFile => "intermediate-file",
            ArtifactKind::JunitReport => "junit-report",
            ArtifactKind::Testcase => "testcase",
            ArtifactKind::Draft => "draft",
        }
    }

    /// Short non-color badge label shown on chips, cards, and legends.
    pub const fn label(self) -> &'static str {
        match self {
            ArtifactKind::Hlr => "HLR",
            ArtifactKind::Req => "REQ",
            ArtifactKind::Arch => "ARCH",
            ArtifactKind::Impl => "IMPL",
            ArtifactKind::Ver => "VER",
            ArtifactKind::Adr => "ADR",
            ArtifactKind::SourceFile => "Source",
            ArtifactKind::Manifest => "Manifest",
            ArtifactKind::PolicyFile => "Policy",
            ArtifactKind::IntermediateFile => "Intermediate",
            ArtifactKind::JunitReport => "JUnit",
            ArtifactKind::Testcase => "Testcase",
            ArtifactKind::Draft => "Draft",
        }
    }

    /// Human-readable description for tooltips and accessible labels.
    pub const fn description(self) -> &'static str {
        match self {
            ArtifactKind::Hlr => "High-level requirement",
            ArtifactKind::Req => "Requirement",
            ArtifactKind::Arch => "Architecture",
            ArtifactKind::Impl => "Implementation",
            ArtifactKind::Ver => "Verification",
            ArtifactKind::Adr => "Architecture decision",
            ArtifactKind::SourceFile => "Source file",
            ArtifactKind::Manifest => "Workspace manifest",
            ArtifactKind::PolicyFile => "Policy file",
            ArtifactKind::IntermediateFile => "Intermediate file",
            ArtifactKind::JunitReport => "JUnit report",
            ArtifactKind::Testcase => "Test case",
            ArtifactKind::Draft => "Draft requirement",
        }
    }

    /// Resolves a requirement's `attributes.kind` string into an `ArtifactKind`.
    pub fn from_requirement_kind_attr(kind: Option<&str>) -> Self {
        let Some(raw) = kind.map(str::trim) else {
            return ArtifactKind::Req;
        };
        if raw.eq_ignore_ascii_case("hlr") {
            ArtifactKind::Hlr
        } else if raw.eq_ignore_ascii_case("adr") {
            ArtifactKind::Adr
        } else if raw.eq_ignore_ascii_case("arch") {
            ArtifactKind::Arch
        } else if raw.eq_ignore_ascii_case("impl") {
            ArtifactKind::Impl
        } else if raw.eq_ignore_ascii_case("ver") {
            ArtifactKind::Ver
        } else if raw.eq_ignore_ascii_case("draft") {
            ArtifactKind::Draft
        } else {
            ArtifactKind::Req
        }
    }
}
