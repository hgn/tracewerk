//! `tracewerk.toml` loading with defaults and range checks.

use std::collections::BTreeMap;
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

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Yaml => "yaml",
            Self::Text => "text",
            Self::Junit => "junit",
        }
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct ArtifactMetadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub kind: Option<String>,
    pub review: Option<bool>,
    pub owner: Option<String>,
    pub last_change: Option<String>,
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
    #[serde(default)]
    pub groups: BTreeMap<String, String>,
    #[serde(default)]
    pub artifacts: BTreeMap<String, ArtifactMetadata>,
}

/// The global gate settings of a manifest. Other manifest keys, even unfinished ones, are
/// ignored. `check --intermediate` reads only these.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GateConfig {
    #[serde(default = "default_threshold")]
    pub coverage_threshold: f64,
    #[serde(default = "default_gate_mode")]
    pub gate_mode: GateMode,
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

fn check_threshold(threshold: f64, file: &str) -> Result<(), Diagnostic> {
    if (0.0..=100.0).contains(&threshold) {
        return Ok(());
    }
    Err(invalid(
        file,
        &format!("coverage_threshold {threshold} is outside 0.0..=100.0"),
    ))
}

/// `file` is only used to label diagnostics.
pub fn parse_manifest(text: &str, file: &str) -> Result<Manifest, Diagnostic> {
    let manifest: Manifest = toml::from_str(text).map_err(|e| invalid(file, &e.to_string()))?;
    check_threshold(manifest.coverage_threshold, file)?;
    Ok(manifest)
}

/// Parses and validates only `coverage_threshold` and `gate_mode`.
pub fn parse_gate_config(text: &str, file: &str) -> Result<GateConfig, Diagnostic> {
    let config: GateConfig = toml::from_str(text).map_err(|e| invalid(file, &e.to_string()))?;
    check_threshold(config.coverage_threshold, file)?;
    Ok(config)
}

fn read_manifest_text(path: &Path, file: &str) -> Result<String, Diagnostic> {
    let bytes = fs::read(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            invalid(
                file,
                &format!("cannot read file: {e} (create tracewerk.toml or pass --manifest PATH)"),
            )
        } else {
            invalid(file, &format!("cannot read file: {e}"))
        }
    })?;
    String::from_utf8(bytes).map_err(|_| invalid(file, "file is not valid UTF-8"))
}

pub fn load_manifest(path: &Path) -> Result<Manifest, Diagnostic> {
    let file = path.to_string_lossy().replace('\\', "/");
    let text = read_manifest_text(path, &file)?;
    parse_manifest(&text, &file)
}

/// Like [`load_manifest`], but reads only the global gate settings.
pub fn load_gate_config(path: &Path) -> Result<GateConfig, Diagnostic> {
    let file = path.to_string_lossy().replace('\\', "/");
    let text = read_manifest_text(path, &file)?;
    parse_gate_config(&text, &file)
}
