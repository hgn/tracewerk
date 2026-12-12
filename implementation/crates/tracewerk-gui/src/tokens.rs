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
