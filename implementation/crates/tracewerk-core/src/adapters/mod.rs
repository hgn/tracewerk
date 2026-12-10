//! Built-in source adapters. Each adapter is a pure function from text to records.

pub mod text;

use crate::model::{Link, MalformedToken, Requirement};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extraction {
    pub requirements: Vec<Requirement>,
    pub links: Vec<Link>,
    pub malformed_tokens: Vec<MalformedToken>,
}
