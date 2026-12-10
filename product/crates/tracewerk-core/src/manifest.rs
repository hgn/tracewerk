//! `tracewerk.toml` loading with defaults and range checks.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Diagnostic, E_MANIFEST};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GateMode {
    Strict,
    Advisory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Markdown,
    Yaml,
    Text,
    Junit,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SourceRoot {
    pub name: String,
    pub kind: SourceKind,
    pub root: String,
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Manifest {
    #[serde(default = "default_threshold")]
    pub coverage_threshold: f64,
    #[serde(default = "default_gate_mode")]
    pub gate_mode: GateMode,
    #[serde(default = "default_policies_dir")]
    pub policies_dir: String,
    #[serde(default)]
    pub sources: Vec<SourceRoot>,
}

fn default_threshold() -> f64 {
    100.0
}

fn default_gate_mode() -> GateMode {
    GateMode::Strict
}

fn default_policies_dir() -> String {
    ".tracewerk/policies".to_string()
}

fn invalid(file: &str, detail: &str) -> Diagnostic {
    let flat = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    Diagnostic::error(
        E_MANIFEST,
        Some(file),
        None,
        format!("invalid manifest: {flat}"),
    )
}

/// `file` is only used to label diagnostics.
pub fn parse_manifest(text: &str, file: &str) -> Result<Manifest, Diagnostic> {
    let manifest: Manifest = toml::from_str(text).map_err(|e| invalid(file, &e.to_string()))?;
    if !(0.0..=100.0).contains(&manifest.coverage_threshold) {
        return Err(invalid(
            file,
            &format!(
                "coverage_threshold {} is outside 0.0..=100.0",
                manifest.coverage_threshold
            ),
        ));
    }
    Ok(manifest)
}

pub fn load_manifest(path: &Path) -> Result<Manifest, Diagnostic> {
    let file = path.to_string_lossy().replace('\\', "/");
    let bytes = fs::read(path).map_err(|e| invalid(&file, &format!("cannot read file: {e}")))?;
    let text = String::from_utf8(bytes).map_err(|_| invalid(&file, "file is not valid UTF-8"))?;
    parse_manifest(&text, &file)
}
