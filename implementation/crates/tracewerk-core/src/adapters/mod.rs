//! Built-in source adapters. Each adapter is a pure function from text to records.

pub mod junit;
pub mod markdown;
pub mod text;
mod xml_entities;
mod xml_rules;
pub mod yaml;
mod yaml_chars;
mod yaml_origin;
mod yaml_scalar;
mod yaml_tree;

use std::collections::BTreeSet;

use crate::model::{Link, MalformedToken, Requirement, TestResult};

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
    pub test_results: Vec<TestResult>,
    /// `(index into requirements, field)` for each `status` or `coverage` the source wrote
    /// explicitly. The policy merge needs it: the default `active` or `all` must not count as a
    /// value. An index, not a file and line, because one line can hold several requirements.
    pub declared: BTreeSet<(usize, DeclaredField)>,
}

/// Normalizes `\r\n` to `\n`. `Err` holds the byte offset of the first lone `\r`.
pub(crate) fn normalize_lf(text: &str) -> Result<String, usize> {
    let bytes = text.as_bytes();
    let lone = bytes
        .iter()
        .enumerate()
        .position(|(i, &b)| b == b'\r' && bytes.get(i + 1) != Some(&b'\n'));
    match lone {
        Some(at) => Err(at),
        None => Ok(text.replace("\r\n", "\n")),
    }
}
