//! The two UI font families bundled into the executable.

pub const INTER: &str = "Inter";
pub const JETBRAINS_MONO: &str = "JetBrains Mono";

/// Exactly two families are bundled. Nothing else is a primary family.
pub const FONT_FAMILIES: [&str; 2] = [INTER, JETBRAINS_MONO];

pub static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.otf");
pub static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.otf");
pub static JETBRAINS_MONO_REGULAR: &[u8] =
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.otf");

/// All embedded font files, for registration with the text system.
pub fn embedded_fonts() -> [&'static [u8]; 3] {
    [INTER_REGULAR, INTER_SEMIBOLD, JETBRAINS_MONO_REGULAR]
}

/// What a piece of text shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRole {
    Ui,
    Id,
    Path,
    Hash,
}

/// Inter for general UI text. JetBrains Mono for IDs, paths and hashes.
pub fn family_for(role: TextRole) -> &'static str {
    match role {
        TextRole::Ui => INTER,
        TextRole::Id | TextRole::Path | TextRole::Hash => JETBRAINS_MONO,
    }
}

/// An OS font is allowed only for a glyph that both bundled families lack.
pub fn fallback_allowed(in_inter: bool, in_mono: bool) -> bool {
    !in_inter && !in_mono
}
