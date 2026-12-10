//! Built-in source adapters. Each adapter is a pure function from text to records.

pub mod markdown;
pub mod text;
pub mod yaml;

use std::collections::BTreeSet;

use crate::model::{Link, MalformedToken, Requirement};

/// A field a source sets itself, as opposed to the `Requirement::new` default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeclaredField {
    Status,
    Coverage,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extraction {
    pub requirements: Vec<Requirement>,
    pub links: Vec<Link>,
    pub malformed_tokens: Vec<MalformedToken>,
    /// `(file, line, field)` for each `status` or `coverage` the source wrote explicitly.
    /// The policy merge needs it: the default `active` or `all` must not count as a value.
    pub declared: BTreeSet<(String, u32, DeclaredField)>,
}
