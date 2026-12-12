//! Headless parts of tracewerk-gui: the view model, design tokens and fonts.
//!
//! No GUI types live here, so tests run without a screen.

pub mod fonts;
#[cfg(feature = "gui")]
pub mod layout;
pub mod model;
pub mod tokens;
