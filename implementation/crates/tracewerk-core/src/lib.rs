//! Headless Tracewerk engine. No terminal, subprocess, or network access lives here.
#![forbid(unsafe_code)]

pub mod adapters;
pub mod error;
pub mod extract;
pub mod id;
pub mod intermediate;
pub mod manifest;
pub mod model;
pub mod policy;
pub mod policy_dir;
pub(crate) mod policy_merge;
pub(crate) mod policy_verify;
pub mod tokens;
pub mod verdict;
pub mod walker;
