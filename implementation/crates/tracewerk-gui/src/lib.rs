//! Headless parts of tracewerk-gui: the view model, design tokens and fonts.
//!
//! No GUI types live here, so tests run without a screen.

pub mod fonts;
pub mod icons;
pub mod layout;
pub mod model;
#[path = "origin-icons.rs"]
pub mod origin_icons;
pub mod tokens;
