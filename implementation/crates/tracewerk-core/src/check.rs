//! `tracewerk check`: input errors first, then graph integrity (`REQ-0014`, `REQ-0015`).
//!
//! An input error (exit 2) always outranks a graph violation (exit 1). When any input error
//! exists, no graph rule runs.

use std::path::{Path, PathBuf};

use crate::error::{Diagnostic, E_MISSING_RATIONALE, Level, W_JUNIT_EMPTY};
use crate::extract::extract_workspace;
use crate::graph::{Violation, validate_graph};
use crate::intermediate::{
    IntermediateFile, load_intermediate, load_intermediate_labeled, workspace_label,
};
use crate::manifest::Manifest;
use crate::model::Requirement;
use crate::policy::PolicyOrigin;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckOutcome {
    /// `None` when any input error (exit 2) occurred.
    pub intermediate: Option<IntermediateFile>,
    /// Graph violations, sorted. Empty on exit 2.
    pub violations: Vec<Violation>,
    pub warnings: Vec<Diagnostic>,
    /// Sorted errors followed by sorted warnings: the lines for stderr.
    pub diagnostics: Vec<Diagnostic>,
    /// 2 for any input error, 1 for a graph violation, else 0.
    pub exit_code: u8,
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

fn input_errors(mut errors: Vec<Diagnostic>, mut warnings: Vec<Diagnostic>) -> CheckOutcome {
    errors.sort();
    warnings.sort();
    CheckOutcome {
        intermediate: None,
        violations: Vec::new(),
        diagnostics: [errors, warnings.clone()].concat(),
        warnings,
        exit_code: 2,
    }
}

fn graph_outcome(
    intermediate: IntermediateFile,
    orphans: &[PolicyOrigin],
    mut warnings: Vec<Diagnostic>,
) -> CheckOutcome {
    let errors = missing_rationale(&intermediate.requirements);
    if !errors.is_empty() {
        return input_errors(errors, warnings);
    }
    let violations = validate_graph(&intermediate, orphans);
    warnings.sort();
    let mut diagnostics: Vec<Diagnostic> =
        violations.iter().map(Violation::to_diagnostic).collect();
    diagnostics.extend(warnings.iter().cloned());
    CheckOutcome {
        exit_code: u8::from(!violations.is_empty()),
        intermediate: Some(intermediate),
        violations,
        warnings,
        diagnostics,
    }
}

/// Extracts the workspace of `manifest` under `root`, then checks the graph.
pub fn check_workspace(root: &Path, manifest: &Manifest) -> CheckOutcome {
    let outcome = extract_workspace(root, manifest);
    let (mut errors, warnings): (Vec<_>, Vec<_>) = outcome
        .diagnostics
        .into_iter()
        .partition(|d| d.level == Level::Error);
    match outcome.intermediate {
        // Malformed tokens are reported once, as violations of the graph check.
        Some(intermediate) => graph_outcome(intermediate, &outcome.orphan_policies, warnings),
        None => {
            // Rationale errors join the other input errors, so one run shows them all.
            errors.extend(missing_rationale(&outcome.readable_requirements));
            input_errors(errors, warnings)
        }
    }
}

/// Checks one or more intermediate files, joined into one graph.
pub fn check_intermediates(paths: &[PathBuf]) -> CheckOutcome {
    check_loaded(paths.iter().map(|path| load_intermediate(path)))
}

/// Like [`check_intermediates`]. A file inside the workspace `root` shows its path relative
/// to `root` in diagnostics. Any other file shows the path as given.
pub fn check_intermediates_in(root: &Path, paths: &[PathBuf]) -> CheckOutcome {
    check_loaded(
        paths
            .iter()
            .map(|path| load_intermediate_labeled(path, &workspace_label(root, path))),
    )
}

fn check_loaded(
    loaded: impl Iterator<Item = Result<IntermediateFile, Diagnostic>>,
) -> CheckOutcome {
    let (mut files, mut errors) = (Vec::new(), Vec::new());
    for result in loaded {
        match result {
            Ok(file) => files.push(file),
            Err(error) => errors.push(error),
        }
    }
    let intermediate = IntermediateFile::concat(files);
    if !errors.is_empty() {
        // Rationale errors of the files that did load join the load errors.
        errors.extend(missing_rationale(&intermediate.requirements));
        return input_errors(errors, Vec::new());
    }
    let warnings = intermediate
        .warnings
        .iter()
        .filter(|w| w.code == W_JUNIT_EMPTY)
        .map(|w| Diagnostic::warning(W_JUNIT_EMPTY, Some(&w.file), None, w.message.clone()))
        .collect();
    graph_outcome(intermediate, &[], warnings)
}
