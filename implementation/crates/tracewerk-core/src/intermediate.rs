//! Open intermediate file, `schema_version = 1`, with canonical ordering.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::adapters::Extraction;
use crate::error::{Diagnostic, E_IO, E_PARSE, E_UTF8};
use crate::model::{Link, MalformedToken, Requirement, TestResult, Warning};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntermediateFile {
    pub schema_version: u32,
    pub requirements: Vec<Requirement>,
    pub links: Vec<Link>,
    pub test_results: Vec<TestResult>,
    #[serde(default)]
    pub malformed_tokens: Vec<MalformedToken>,
    #[serde(default)]
    pub warnings: Vec<Warning>,
}

impl Default for IntermediateFile {
    fn default() -> Self {
        Self::new()
    }
}

impl IntermediateFile {
    pub fn new() -> Self {
        IntermediateFile {
            schema_version: SCHEMA_VERSION,
            requirements: Vec::new(),
            links: Vec::new(),
            test_results: Vec::new(),
            malformed_tokens: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn absorb(&mut self, extraction: Extraction) {
        self.requirements.extend(extraction.requirements);
        self.links.extend(extraction.links);
        self.malformed_tokens.extend(extraction.malformed_tokens);
        self.test_results.extend(extraction.test_results);
    }

    /// Merges several files into one and sorts every array canonically.
    pub fn concat(files: Vec<IntermediateFile>) -> IntermediateFile {
        let mut all = IntermediateFile::new();
        for file in files {
            all.requirements.extend(file.requirements);
            all.links.extend(file.links);
            all.test_results.extend(file.test_results);
            all.malformed_tokens.extend(file.malformed_tokens);
            all.warnings.extend(file.warnings);
        }
        all.canonicalize();
        all
    }

    /// Sorts every array by its canonical key from `specs/spec.md`.
    pub fn canonicalize(&mut self) {
        self.requirements
            .sort_by(|a, b| (&a.id, &a.file, a.line).cmp(&(&b.id, &b.file, b.line)));
        self.links.sort();
        self.test_results.sort_by(|a, b| {
            (&a.classname, &a.name, &a.file, a.line).cmp(&(&b.classname, &b.name, &b.file, b.line))
        });
        self.malformed_tokens
            .sort_by(|a, b| (&a.file, a.line, &a.raw).cmp(&(&b.file, b.line, &b.raw)));
        self.warnings
            .sort_by(|a, b| (&a.code, &a.file, &a.message).cmp(&(&b.code, &b.file, &b.message)));
    }

    /// Pretty JSON with a final newline. Call `canonicalize` first for stable order.
    pub fn to_canonical_json(&self) -> String {
        // Serialization cannot fail: every map key is a string and no value is a float.
        let mut json = serde_json::to_string_pretty(self).unwrap_or_default();
        json.push('\n');
        json
    }
}

/// Parses intermediate JSON. `file` only labels diagnostics.
///
/// A syntax or shape error and a `schema_version` other than 1 are `E_PARSE`.
pub fn parse_intermediate(text: &str, file: &str) -> Result<IntermediateFile, Diagnostic> {
    let parsed: IntermediateFile = serde_json::from_str(text).map_err(|e| {
        let line = u32::try_from(e.line()).ok().filter(|&l| l > 0);
        let message = format!("invalid intermediate file: {e}");
        Diagnostic::error(E_PARSE, Some(file), line, message)
    })?;
    if parsed.schema_version != SCHEMA_VERSION {
        let message = format!("unsupported schema_version {}", parsed.schema_version);
        return Err(Diagnostic::error(E_PARSE, Some(file), None, message));
    }
    Ok(parsed)
}

/// Reads and parses one intermediate file. The label is the path as given.
pub fn load_intermediate(path: &Path) -> Result<IntermediateFile, Diagnostic> {
    let file = path.to_string_lossy().replace('\\', "/");
    let bytes = fs::read(path).map_err(|e| {
        Diagnostic::error(E_IO, Some(&file), None, format!("cannot read file: {e}"))
    })?;
    let text = String::from_utf8(bytes)
        .map_err(|_| Diagnostic::error(E_UTF8, Some(&file), None, "file is not valid UTF-8"))?;
    parse_intermediate(&text, &file)
}
