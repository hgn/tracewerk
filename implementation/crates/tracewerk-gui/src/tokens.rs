// Generated from specs/design/tokens.json. Do not edit by hand.
//! Design tokens: colors, spacing, radius, sizes and type sizes.

/// One color token with its dark and light value as 0xRRGGBB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorToken {
    pub name: &'static str,
    pub dark: u32,
    pub light: u32,
}

/// One length token in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LengthToken {
    pub name: &'static str,
    pub px: f32,
}

pub const COLORS: &[ColorToken] = &[
    ColorToken {
        name: "bg-0",
        dark: 0x06152a,
        light: 0xf4f6fa,
    },
    ColorToken {
        name: "bg-1",
        dark: 0x0b1d36,
        light: 0xffffff,
    },
    ColorToken {
        name: "bg-2",
        dark: 0x11284a,
        light: 0xeef2f7,
    },
    ColorToken {
        name: "bg-3",
        dark: 0x183459,
        light: 0xe2e9f2,
    },
    ColorToken {
        name: "line",
        dark: 0x1d3658,
        light: 0xdbe2eb,
    },
    ColorToken {
        name: "line-strong",
        dark: 0x4f709c,
        light: 0x7d8ea6,
    },
    ColorToken {
        name: "band-l0",
        dark: 0x0a1b33,
        light: 0xf6f9fc,
    },
    ColorToken {
        name: "band-l1",
        dark: 0x08182e,
        light: 0xeff4fa,
    },
    ColorToken {
        name: "band-l2",
        dark: 0x071529,
        light: 0xe8eff8,
    },
    ColorToken {
        name: "band-l3",
        dark: 0x061224,
        light: 0xe1eaf5,
    },
    ColorToken {
        name: "band-l4",
        dark: 0x050f1f,
        light: 0xdae5f2,
    },
    ColorToken {
        name: "band-evidence",
        dark: 0x221c0f,
        light: 0xfbf4e6,
    },
    ColorToken {
        name: "band-ver",
        dark: 0x082320,
        light: 0xe8f6ef,
    },
    ColorToken {
        name: "band-divider",
        dark: 0x3a5578,
        light: 0xa9b6c8,
    },
    ColorToken {
        name: "ink",
        dark: 0xe6edf7,
        light: 0x0e1a2b,
    },
    ColorToken {
        name: "ink-muted",
        dark: 0x9aabc3,
        light: 0x4b5c73,
    },
    ColorToken {
        name: "ink-faint",
        dark: 0x6f83a0,
        light: 0x6e7e93,
    },
    ColorToken {
        name: "accent",
        dark: 0x4cc2ff,
        light: 0x0067b5,
    },
    ColorToken {
        name: "accent-ink",
        dark: 0x04121f,
        light: 0xffffff,
    },
    ColorToken {
        name: "accent-soft",
        dark: 0x0f3b5e,
        light: 0xdbecfa,
    },
    ColorToken {
        name: "focus",
        dark: 0x7fd4ff,
        light: 0x0067b5,
    },
    ColorToken {
        name: "covered",
        dark: 0x3fd6a4,
        light: 0x0a7a55,
    },
    ColorToken {
        name: "covered-soft",
        dark: 0x0c3a37,
        light: 0xdcf3e9,
    },
    ColorToken {
        name: "partial",
        dark: 0xf2b84b,
        light: 0x8f5a00,
    },
    ColorToken {
        name: "partial-soft",
        dark: 0x3a2f14,
        light: 0xfbefd6,
    },
    ColorToken {
        name: "uncovered",
        dark: 0xff7d6e,
        light: 0xb8321f,
    },
    ColorToken {
        name: "uncovered-soft",
        dark: 0x3d1c22,
        light: 0xfbe3df,
    },
    ColorToken {
        name: "suspect",
        dark: 0xb9a2ff,
        light: 0x5e45c4,
    },
    ColorToken {
        name: "suspect-soft",
        dark: 0x2a2350,
        light: 0xece6fd,
    },
];

pub const SPACING: &[LengthToken] = &[
    LengthToken {
        name: "space-1",
        px: 4.0,
    },
    LengthToken {
        name: "space-2",
        px: 8.0,
    },
    LengthToken {
        name: "space-3",
        px: 12.0,
    },
    LengthToken {
        name: "space-4",
        px: 16.0,
    },
    LengthToken {
        name: "space-6",
        px: 24.0,
    },
    LengthToken {
        name: "space-8",
        px: 32.0,
    },
];

pub const RADIUS: &[LengthToken] = &[
    LengthToken {
        name: "radius-sm",
        px: 4.0,
    },
    LengthToken {
        name: "radius-md",
        px: 6.0,
    },
    LengthToken {
        name: "radius-lg",
        px: 10.0,
    },
];

pub const SIZES: &[LengthToken] = &[
    LengthToken {
        name: "row-height",
        px: 28.0,
    },
    LengthToken {
        name: "titlebar-height",
        px: 40.0,
    },
    LengthToken {
        name: "statusbar-height",
        px: 24.0,
    },
    LengthToken {
        name: "rail-width",
        px: 48.0,
    },
    LengthToken {
        name: "explorer-width",
        px: 280.0,
    },
    LengthToken {
        name: "inspector-width",
        px: 360.0,
    },
    LengthToken {
        name: "icon-size",
        px: 16.0,
    },
];

pub const TYPE_SIZES: &[LengthToken] = &[
    LengthToken {
        name: "display",
        px: 22.0,
    },
    LengthToken {
        name: "title",
        px: 15.0,
    },
    LengthToken {
        name: "body",
        px: 13.0,
    },
    LengthToken {
        name: "body-strong",
        px: 13.0,
    },
    LengthToken {
        name: "caption",
        px: 12.0,
    },
    LengthToken {
        name: "label",
        px: 11.0,
    },
    LengthToken {
        name: "id",
        px: 12.0,
    },
    LengthToken {
        name: "id-sm",
        px: 11.0,
    },
];

/// Looks up a color token by name.
pub fn color(name: &str) -> Option<&'static ColorToken> {
    COLORS.iter().find(|t| t.name == name)
}

/// Looks up a length token (spacing, radius, size or type size) by name.
pub fn length(name: &str) -> Option<f32> {
    [SPACING, RADIUS, SIZES, TYPE_SIZES]
        .iter()
        .flat_map(|table| table.iter())
        .find(|t| t.name == name)
        .map(|t| t.px)
}

pub const BASELINE4_RAIL_WIDTH: f32 = 84.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScale {
    Standard,
    Uhd4k,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeSpec {
    pub name: &'static str,
    pub font_size: f32,
    pub line_height: f32,
    pub font_weight: u16,
}

pub const UHD_TYPE_SPECS: &[TypeSpec] = &[
    TypeSpec {
        name: "display",
        font_size: 30.0,
        line_height: 38.0,
        font_weight: 600,
    },
    TypeSpec {
        name: "title",
        font_size: 22.0,
        line_height: 30.0,
        font_weight: 600,
    },
    TypeSpec {
        name: "body",
        font_size: 17.0,
        line_height: 24.0,
        font_weight: 400,
    },
    TypeSpec {
        name: "body-strong",
        font_size: 17.0,
        line_height: 24.0,
        font_weight: 600,
    },
    TypeSpec {
        name: "caption",
        font_size: 15.0,
        line_height: 22.0,
        font_weight: 400,
    },
    TypeSpec {
        name: "id",
        font_size: 15.0,
        line_height: 22.0,
        font_weight: 400,
    },
    TypeSpec {
        name: "label",
        font_size: 14.0,
        line_height: 20.0,
        font_weight: 600,
    },
    TypeSpec {
        name: "id-sm",
        font_size: 14.0,
        line_height: 20.0,
        font_weight: 400,
    },
];

pub const UHD_SPACING: &[LengthToken] = &[
    LengthToken {
        name: "space-1",
        px: 5.0,
    },
    LengthToken {
        name: "space-2",
        px: 10.0,
    },
    LengthToken {
        name: "space-3",
        px: 15.0,
    },
    LengthToken {
        name: "space-4",
        px: 20.0,
    },
    LengthToken {
        name: "space-6",
        px: 30.0,
    },
    LengthToken {
        name: "space-8",
        px: 40.0,
    },
];

pub const UHD_SIZES: &[LengthToken] = &[
    LengthToken {
        name: "row-height",
        px: 36.0,
    },
    LengthToken {
        name: "titlebar-height",
        px: 48.0,
    },
    LengthToken {
        name: "statusbar-height",
        px: 34.0,
    },
    LengthToken {
        name: "rail-width",
        px: BASELINE4_RAIL_WIDTH,
    },
    LengthToken {
        name: "explorer-width",
        px: 280.0,
    },
    LengthToken {
        name: "inspector-width",
        px: 360.0,
    },
    LengthToken {
        name: "icon-size",
        px: 18.0,
    },
];

pub const fn display_scale_for(logical_width: f32, logical_height: f32) -> DisplayScale {
    if logical_width >= 3200.0 && logical_height >= 1800.0 {
        DisplayScale::Uhd4k
    } else {
        DisplayScale::Standard
    }
}

pub fn type_spec_for(name: &str, scale: DisplayScale) -> Option<TypeSpec> {
    match scale {
        DisplayScale::Uhd4k => UHD_TYPE_SPECS.iter().find(|t| t.name == name).copied(),
        DisplayScale::Standard => {
            let size_tok = TYPE_SIZES.iter().find(|t| t.name == name)?;
            let font_size = size_tok.px;
            let font_weight = TYPE_STYLES
                .iter()
                .find(|t| t.name == name)
                .map_or(400, |t| t.font_weight);
            Some(TypeSpec {
                name: size_tok.name,
                font_size,
                line_height: (font_size * 1.4).round(),
                font_weight,
            })
        }
    }
}

pub fn line_height_for(name: &str, scale: DisplayScale) -> Option<f32> {
    type_spec_for(name, scale).map(|t| t.line_height)
}

pub fn length_for(name: &str, scale: DisplayScale) -> Option<f32> {
    if name == "rail-width" {
        return Some(BASELINE4_RAIL_WIDTH);
    }
    if scale == DisplayScale::Uhd4k {
        if let Some(spec) = UHD_TYPE_SPECS.iter().find(|t| t.name == name) {
            return Some(spec.font_size);
        }
        if let Some(tok) = [UHD_SPACING, UHD_SIZES]
            .iter()
            .flat_map(|table| table.iter())
            .find(|t| t.name == name)
        {
            return Some(tok.px);
        }
    }
    length(name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 2] = [Theme::Light, Theme::Dark];

    pub const fn from_system_dark(is_dark: bool) -> Self {
        if is_dark { Self::Dark } else { Self::Light }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

impl ColorToken {
    pub const fn value(self, theme: Theme) -> u32 {
        match theme {
            Theme::Light => self.light,
            Theme::Dark => self.dark,
        }
    }
}

pub fn color_value(name: &str, theme: Theme) -> Option<u32> {
    color(name).map(|t| t.value(theme))
}

fn srgb_channel_linear(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(rgb: u32) -> f64 {
    let r = ((rgb >> 16) & 0xff) as u8;
    let g = ((rgb >> 8) & 0xff) as u8;
    let b = (rgb & 0xff) as u8;
    0.2126 * srgb_channel_linear(r)
        + 0.7152 * srgb_channel_linear(g)
        + 0.0722 * srgb_channel_linear(b)
}

pub fn contrast_ratio(fg: u32, bg: u32) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (bright + 0.05) / (dark + 0.05)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContrastPair {
    pub role: &'static str,
    pub fg: &'static str,
    pub bg: &'static str,
}

pub const TEXT_PAIRS: &[ContrastPair] = &[
    ContrastPair {
        role: "body",
        fg: "ink",
        bg: "bg-1",
    },
    ContrastPair {
        role: "secondary",
        fg: "ink-muted",
        bg: "bg-1",
    },
    ContrastPair {
        role: "suggested",
        fg: "accent-ink",
        bg: "accent",
    },
    ContrastPair {
        role: "verified",
        fg: "covered",
        bg: "covered-soft",
    },
    ContrastPair {
        role: "attention",
        fg: "partial",
        bg: "partial-soft",
    },
    ContrastPair {
        role: "error",
        fg: "uncovered",
        bg: "uncovered-soft",
    },
    ContrastPair {
        role: "selection",
        fg: "ink",
        bg: "accent-soft",
    },
];

pub const SURFACES: &[&str] = &[
    "bg-0",
    "bg-1",
    "bg-2",
    "bg-3",
    "accent-soft",
    "band-l0",
    "band-l1",
    "band-l2",
    "band-l3",
    "band-l4",
    "band-evidence",
    "band-ver",
];
pub const TEXT_ON_SURFACES: &[&str] = &["ink", "ink-muted"];
pub const CONTROL_ON_SURFACES: &[&str] = &["ink-muted", "focus"];

pub const BAND_CONNECTOR_PAIRS_LIGHT: &[ContrastPair] = &[
    ContrastPair {
        role: "connector-band-l0",
        fg: "ink-faint",
        bg: "band-l0",
    },
    ContrastPair {
        role: "connector-band-l1",
        fg: "ink-faint",
        bg: "band-l1",
    },
    ContrastPair {
        role: "connector-band-l2",
        fg: "ink-faint",
        bg: "band-l2",
    },
    ContrastPair {
        role: "connector-band-l3",
        fg: "ink-faint",
        bg: "band-l3",
    },
    ContrastPair {
        role: "connector-band-l4",
        fg: "ink-faint",
        bg: "band-l4",
    },
    ContrastPair {
        role: "connector-band-evidence",
        fg: "ink-faint",
        bg: "band-evidence",
    },
    ContrastPair {
        role: "connector-band-ver",
        fg: "ink-faint",
        bg: "band-ver",
    },
];

pub const BAND_CONNECTOR_PAIRS_DARK: &[ContrastPair] = &[
    ContrastPair {
        role: "connector-band-l0",
        fg: "line-strong",
        bg: "band-l0",
    },
    ContrastPair {
        role: "connector-band-l1",
        fg: "line-strong",
        bg: "band-l1",
    },
    ContrastPair {
        role: "connector-band-l2",
        fg: "line-strong",
        bg: "band-l2",
    },
    ContrastPair {
        role: "connector-band-l3",
        fg: "line-strong",
        bg: "band-l3",
    },
    ContrastPair {
        role: "connector-band-l4",
        fg: "line-strong",
        bg: "band-l4",
    },
    ContrastPair {
        role: "connector-band-evidence",
        fg: "line-strong",
        bg: "band-evidence",
    },
    ContrastPair {
        role: "connector-band-ver",
        fg: "line-strong",
        bg: "band-ver",
    },
];

pub const UI_CONTRAST_PAIRS: &[ContrastPair] = &[
    ContrastPair {
        role: "focus-ring-bg-0",
        fg: "focus",
        bg: "bg-0",
    },
    ContrastPair {
        role: "focus-ring-bg-1",
        fg: "focus",
        bg: "bg-1",
    },
    ContrastPair {
        role: "focus-ring-bg-2",
        fg: "focus",
        bg: "bg-2",
    },
    ContrastPair {
        role: "focus-ring-bg-3",
        fg: "focus",
        bg: "bg-3",
    },
    ContrastPair {
        role: "focus-ring-accent-soft",
        fg: "focus",
        bg: "accent-soft",
    },
    ContrastPair {
        role: "control-border-bg-0",
        fg: "line-strong",
        bg: "bg-0",
    },
    ContrastPair {
        role: "control-border-bg-1",
        fg: "line-strong",
        bg: "bg-1",
    },
    ContrastPair {
        role: "draft-mark",
        fg: "ink-muted",
        bg: "bg-3",
    },
    ContrastPair {
        role: "suspect-mark",
        fg: "suspect",
        bg: "suspect-soft",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextStyleToken {
    pub name: &'static str,
    pub font_weight: u16,
}

pub const ALLOWED_FONT_WEIGHTS: [u16; 2] = [400, 600];

pub const TYPE_STYLES: &[TextStyleToken] = &[
    TextStyleToken {
        name: "display",
        font_weight: 600,
    },
    TextStyleToken {
        name: "title",
        font_weight: 600,
    },
    TextStyleToken {
        name: "body",
        font_weight: 400,
    },
    TextStyleToken {
        name: "body-strong",
        font_weight: 600,
    },
    TextStyleToken {
        name: "caption",
        font_weight: 400,
    },
    TextStyleToken {
        name: "label",
        font_weight: 600,
    },
    TextStyleToken {
        name: "id",
        font_weight: 400,
    },
    TextStyleToken {
        name: "id-sm",
        font_weight: 400,
    },
];

pub const TYPE_ROLES: &[(&str, &str)] = &[
    ("metric", "display"),
    ("heading", "title"),
    ("body", "body"),
    ("emphasis", "body-strong"),
    ("meta", "caption"),
    ("identifier", "id"),
];

pub const SPACING_KEYS: &[&str] = &[
    "space-1", "space-2", "space-3", "space-4", "space-6", "space-8",
];

pub const RADII_ROLES: &[(&str, &str)] = &[
    ("control", "radius-sm"),
    ("panel", "radius-md"),
    ("dialog", "radius-lg"),
];

pub const FOCUS_RING_PX: f32 = 2.0;
pub const FOCUS_OFFSET_PX: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionTokens {
    pub hover: u32,
    pub pane: u32,
    pub reduced: u32,
}

pub const MOTION_MS: MotionTokens = MotionTokens {
    hover: 80,
    pane: 160,
    reduced: 0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutTokens {
    pub two_pane_at: f32,
    pub three_pane_at: f32,
    pub wide_at: f32,
    pub dashboard_max: f32,
    pub form_max: f32,
    pub prose_max_ch: u32,
    pub explorer_min: f32,
    pub explorer_max: f32,
    pub inspector_min: f32,
    pub inspector_max: f32,
    pub group_gap_max: f32,
    pub graph_edge_gap_max: f32,
    pub primary_target: f32,
}

pub const LAYOUT: LayoutTokens = LayoutTokens {
    two_pane_at: 1080.0,
    three_pane_at: 1280.0,
    wide_at: 1920.0,
    dashboard_max: 1440.0,
    form_max: 720.0,
    prose_max_ch: 72,
    explorer_min: 280.0,
    explorer_max: 400.0,
    inspector_min: 360.0,
    inspector_max: 480.0,
    group_gap_max: 24.0,
    graph_edge_gap_max: 96.0,
    primary_target: 36.0,
};

#[path = "artifact-kind.rs"]
mod artifact_kind;
pub use artifact_kind::{
    ArtifactKind, SANKEY_CHART_INTERACTIVE, SANKEY_RIBBON_MIN_OPACITY, SANKEY_RIBBON_OPACITY,
    alpha_composite, artifact_kind_color, artifact_kind_color_value,
};

pub const ARTIFACT_KIND_COLORS: &[ColorToken] = &[
    ColorToken {
        name: "HLR",
        dark: 0xb99bf4,
        light: 0x54358a,
    },
    ColorToken {
        name: "REQ",
        dark: 0x85b8ff,
        light: 0x134f90,
    },
    ColorToken {
        name: "ARCH",
        dark: 0x72d3df,
        light: 0x00616e,
    },
    ColorToken {
        name: "IMPL",
        dark: 0xffb46e,
        light: 0x874300,
    },
    ColorToken {
        name: "VER",
        dark: 0x63d9af,
        light: 0x00644e,
    },
    ColorToken {
        name: "ADR",
        dark: 0xee9ace,
        light: 0x8a356d,
    },
    ColorToken {
        name: "source-file",
        dark: 0x92c9e0,
        light: 0x215c70,
    },
    ColorToken {
        name: "manifest",
        dark: 0xebc85c,
        light: 0x71560a,
    },
    ColorToken {
        name: "policy-file",
        dark: 0xff9ba7,
        light: 0x8a3543,
    },
    ColorToken {
        name: "intermediate-file",
        dark: 0xacb4f7,
        light: 0x434b89,
    },
    ColorToken {
        name: "junit-report",
        dark: 0xc5d989,
        light: 0x546321,
    },
    ColorToken {
        name: "testcase",
        dark: 0x94d397,
        light: 0x346238,
    },
    ColorToken {
        name: "draft",
        dark: 0xffa589,
        light: 0x914329,
    },
];

pub fn text_styles(_theme: Theme) -> &'static [TextStyleToken] {
    TYPE_STYLES
}

#[cfg(test)]
#[path = "tokens-tests.rs"]
mod tokens_tests;
