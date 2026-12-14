//! `tracewerk check`: input errors first, then graph integrity (`REQ-0014`, `REQ-0015`).
//!
//! An input error (exit 2) always outranks a graph violation (exit 1). When any input error
//! exists, no graph rule runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rayon::ThreadPool;

use crate::coverage::{Coverage, evaluate_coverage};
use crate::error::{
    Diagnostic, E_MISSING_RATIONALE, Level, W_COVERAGE_ADVISORY, W_EMPTY_REQUIREMENTS,
};
use crate::extract::{FileIdentity, extract_workspace_in_pool, scan_pool};
use crate::graph::{Violation, validate_graph};
use crate::intermediate::{IntermediateFile, load_intermediates, load_intermediates_in};
use crate::manifest::{GateConfig, GateMode, Manifest, SourceKind};
use crate::model::Requirement;
use crate::policy::PolicyOrigin;

/// The global gate settings of `tracewerk.toml`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateSettings {
    pub coverage_threshold: f64,
    pub gate_mode: GateMode,
}

impl Default for GateSettings {
    /// What applies when `check` reads intermediate files and no manifest.
    fn default() -> Self {
        GateSettings {
            coverage_threshold: 100.0,
            gate_mode: GateMode::Strict,
        }
    }
}

impl GateSettings {
    pub fn from_manifest(manifest: &Manifest) -> Self {
        GateSettings {
            coverage_threshold: manifest.coverage_threshold,
            gate_mode: manifest.gate_mode,
        }
    }
}

impl From<GateConfig> for GateSettings {
    fn from(config: GateConfig) -> Self {
        GateSettings {
            coverage_threshold: config.coverage_threshold,
            gate_mode: config.gate_mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportStatus {
    Pass,
    Fail,
}

impl ReportStatus {
    pub fn label(self) -> &'static str {
        match self {
            ReportStatus::Pass => "pass",
            ReportStatus::Fail => "fail",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckOutcome {
    /// `None` when any input error (exit 2) occurred.
    pub intermediate: Option<IntermediateFile>,
    /// Graph violations, sorted. Empty on exit 2.
    pub violations: Vec<Violation>,
    pub warnings: Vec<Diagnostic>,
    /// Sorted errors followed by sorted warnings: the lines for stderr.
    pub diagnostics: Vec<Diagnostic>,
    /// 2 for any input error, 1 for a graph violation or a strict coverage failure, else 0.
    pub exit_code: u8,
    /// `None` when any input error (exit 2) occurred.
    pub coverage: Option<Coverage>,
    pub status: ReportStatus,
    pub settings: GateSettings,
    /// Identity of every matched workspace source file. Empty for intermediate input.
    pub source_identities: Vec<Option<FileIdentity>>,
    /// Source kind for each matched workspace source file. Empty for intermediate input.
    pub source_kinds: BTreeMap<String, SourceKind>,
}

/// A waived or deprecated requirement needs a rationale that is not blank.
pub fn missing_rationale(requirements: &[Requirement]) -> Vec<Diagnostic> {
    requirements
        .iter()
        .filter(|r| matches!(r.status.as_str(), "waived" | "deprecated"))
        .filter(|r| r.rationale.trim().is_empty())
        .map(|r| {
            let message = format!(
                "{} requirement {}{} needs a non-empty rationale",
                r.status,
                r.id,
                if r.title.is_empty() {
                    String::new()
                } else {
                    format!(" (\"{}\")", r.title)
                }
            );
            Diagnostic::error(E_MISSING_RATIONALE, Some(&r.file), Some(r.line), message)
                .with_target(&r.id)
        })
        .collect()
}

fn input_errors(
    mut errors: Vec<Diagnostic>,
    mut warnings: Vec<Diagnostic>,
    settings: GateSettings,
) -> CheckOutcome {
    errors.sort();
    warnings.sort();
    CheckOutcome {
        intermediate: None,
        violations: Vec::new(),
        diagnostics: [errors, warnings.clone()].concat(),
        warnings,
        exit_code: 2,
        coverage: None,
        status: ReportStatus::Fail,
        settings,
        source_identities: Vec::new(),
        source_kinds: BTreeMap::new(),
    }
}

/// Adds the gate warnings and returns the status. Integrity violations always fail the run.
/// A coverage shortfall fails it in `strict` mode and only warns in `advisory` mode.
fn apply_gate(
    coverage: &Coverage,
    has_violations: bool,
    settings: &GateSettings,
    warnings: &mut Vec<Diagnostic>,
) -> ReportStatus {
    let summary = &coverage.summary;
    if summary.is_empty() {
        let message = "no requirement counts for coverage; coverage is reported as 100.00%";
        warnings.push(Diagnostic::warning(
            W_EMPTY_REQUIREMENTS,
            None,
            None,
            message,
        ));
    }
    if has_violations {
        return ReportStatus::Fail;
    }
    if summary.coverage_percent_exact >= settings.coverage_threshold {
        return ReportStatus::Pass;
    }
    match settings.gate_mode {
        GateMode::Strict => ReportStatus::Fail,
        GateMode::Advisory => {
            let message = format!(
                "coverage {:.2}% is below coverage_threshold {:.2}% (gate_mode advisory)",
                summary.coverage_percent(),
                settings.coverage_threshold
            );
            warnings.push(Diagnostic::warning(
                W_COVERAGE_ADVISORY,
                None,
                None,
                message,
            ));
            ReportStatus::Pass
        }
    }
}

fn graph_outcome(
    intermediate: IntermediateFile,
    orphans: &[PolicyOrigin],
    mut warnings: Vec<Diagnostic>,
    settings: GateSettings,
    source_identities: Vec<Option<FileIdentity>>,
    source_kinds: BTreeMap<String, SourceKind>,
    pool: Option<&ThreadPool>,
) -> CheckOutcome {
    let errors = missing_rationale(&intermediate.requirements);
    if !errors.is_empty() {
        return input_errors(errors, warnings, settings);
    }
    let validate = || validate_graph(&intermediate, orphans);
    let cover = || evaluate_coverage(&intermediate);
    let (violations, coverage) = match pool {
        Some(pool) => pool.install(|| rayon::join(validate, cover)),
        None => (validate(), cover()),
    };
    let status = apply_gate(&coverage, !violations.is_empty(), &settings, &mut warnings);
    warnings.sort();
    let mut diagnostics: Vec<Diagnostic> =
        violations.iter().map(Violation::to_diagnostic).collect();
    diagnostics.extend(warnings.iter().cloned());
    CheckOutcome {
        exit_code: u8::from(status == ReportStatus::Fail),
        intermediate: Some(intermediate),
        violations,
        warnings,
        diagnostics,
        coverage: Some(coverage),
        status,
        settings,
        source_identities,
        source_kinds,
    }
}

/// Extracts the workspace of `manifest` under `root`, then checks the graph.
pub fn check_workspace(root: &Path, manifest: &Manifest) -> CheckOutcome {
    check_workspace_with_workers(root, manifest, None)
}

/// Checks a workspace with the requested number of workers. Zero or absent uses all cores.
pub fn check_workspace_with_workers(
    root: &Path,
    manifest: &Manifest,
    workers: Option<usize>,
) -> CheckOutcome {
    let settings = GateSettings::from_manifest(manifest);
    let pool = match scan_pool(workers) {
        Ok(pool) => pool,
        Err(error) => return input_errors(vec![error], Vec::new(), settings),
    };
    let outcome = extract_workspace_in_pool(root, manifest, &pool);
    let (mut errors, warnings): (Vec<_>, Vec<_>) = outcome
        .diagnostics
        .into_iter()
        .partition(|d| d.level == Level::Error);
    match outcome.intermediate {
        // Malformed tokens are reported once, as violations of the graph check.
        Some(intermediate) => graph_outcome(
            intermediate,
            &outcome.orphan_policies,
            warnings,
            settings,
            outcome.source_identities,
            outcome.source_kinds,
            Some(&pool),
        ),
        None => {
            // Rationale errors join the other input errors, so one run shows them all.
            errors.extend(missing_rationale(&outcome.readable_requirements));
            input_errors(errors, warnings, settings)
        }
    }
}

/// Checks one or more intermediate files, joined into one graph, with the default gate.
pub fn check_intermediates(paths: &[PathBuf]) -> CheckOutcome {
    let (intermediate, errors) = load_intermediates(None, paths);
    check_loaded(intermediate, errors, GateSettings::default())
}

/// Like [`check_intermediates`]. A file inside the workspace `root` shows its path relative
/// to `root` in diagnostics. Any other file shows the path as given.
pub fn check_intermediates_in(
    root: &Path,
    paths: &[PathBuf],
    settings: &GateSettings,
) -> CheckOutcome {
    let (intermediate, errors) = load_intermediates_in(root, paths);
    check_loaded(intermediate, errors, *settings)
}

fn check_loaded(
    intermediate: IntermediateFile,
    mut errors: Vec<Diagnostic>,
    settings: GateSettings,
) -> CheckOutcome {
    if !errors.is_empty() {
        // Rationale errors of the files that did load join the load errors.
        errors.extend(missing_rationale(&intermediate.requirements));
        return input_errors(errors, Vec::new(), settings);
    }
    let warnings = intermediate.warning_diagnostics();
    graph_outcome(
        intermediate,
        &[],
        warnings,
        settings,
        Vec::new(),
        BTreeMap::new(),
        None,
    )
}
