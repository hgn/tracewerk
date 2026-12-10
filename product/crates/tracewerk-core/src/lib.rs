//! Headless Tracewerk engine. No terminal, subprocess, or network access lives here.
#![forbid(unsafe_code)]

pub mod adapters;
pub mod error;
pub mod extract;
pub mod intermediate;
pub mod manifest;
pub mod model;
pub mod tokens;
pub mod walker;
