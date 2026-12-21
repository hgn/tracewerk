//! Testcase aggregation and `verification_state` precedence (`specs/spec.md`, REQ-0020).
//!
//! Pure functions over extracted JUnit results. No I/O.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::model::TestResult;

/// Outcome of one JUnit testcase element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    Errored,
    Skipped,
}

impl Outcome {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "passed" => Some(Outcome::Passed),
            "failed" => Some(Outcome::Failed),
            "errored" => Some(Outcome::Errored),
            "skipped" => Some(Outcome::Skipped),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Passed => "passed",
            Outcome::Failed => "failed",
            Outcome::Errored => "errored",
            Outcome::Skipped => "skipped",
        }
    }
}

/// Verdict of all testcase occurrences that share one identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    Failed,
    Skipped,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Passed => "passed",
            Verdict::Failed => "failed",
            Verdict::Skipped => "skipped",
        }
    }
}

/// One testcase after aggregation over all JUnit reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Testcase {
    pub classname: String,
    pub name: String,
    pub verdict: Verdict,
    /// Union of the `VER` target IDs of every occurrence.
    pub target_ids: BTreeSet<String>,
    /// Origin system id from the first record in `test_results[]` sort order (`REQ-0159`).
    pub origin: Option<String>,
}

/// Groups results by `(classname, name)`. The verdict is `Failed` when any occurrence failed or
/// errored, else `Skipped` when any occurrence was skipped, else `Passed`. Sorted by identity.
/// A result with an unknown outcome name counts as failed, so it can never pass a gate.
pub fn aggregate_testcases(results: &[TestResult]) -> Vec<Testcase> {
    let mut groups: BTreeMap<(&str, &str), Testcase> = BTreeMap::new();
    for result in results {
        let verdict = match Outcome::from_name(&result.outcome) {
            Some(Outcome::Passed) => Verdict::Passed,
            Some(Outcome::Skipped) => Verdict::Skipped,
            Some(Outcome::Failed | Outcome::Errored) | None => Verdict::Failed,
        };
        let entry = groups
            .entry((&result.classname, &result.name))
            .or_insert_with(|| Testcase {
                classname: result.classname.clone(),
                name: result.name.clone(),
                verdict,
                target_ids: BTreeSet::new(),
                origin: result.origin.clone(),
            });
        entry.verdict = merge(entry.verdict, verdict);
        entry.target_ids.extend(result.target_ids.iter().cloned());
    }
    groups.into_values().collect()
}

fn merge(a: Verdict, b: Verdict) -> Verdict {
    match (a, b) {
        (Verdict::Failed, _) | (_, Verdict::Failed) => Verdict::Failed,
        (Verdict::Skipped, _) | (_, Verdict::Skipped) => Verdict::Skipped,
        _ => Verdict::Passed,
    }
}

/// Counts of the verification links that target one requirement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkedVerdicts {
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    /// Static `VER` links from text, Markdown or YAML sources.
    pub static_links: usize,
}

impl LinkedVerdicts {
    pub(crate) fn record(&mut self, verdict: Verdict) {
        match verdict {
            Verdict::Passed => self.passed += 1,
            Verdict::Failed => self.failed += 1,
            Verdict::Skipped => self.skipped += 1,
        }
    }

    /// `true` when the JUnit evidence covers the requirement: at least one passing testcase and
    /// zero failed or errored ones. Skipped testcases and static links never cover. The
    /// implementation link check of `REQ-0021` is not part of this evidence.
    pub fn covers(&self) -> bool {
        self.passed > 0 && self.failed == 0
    }

    /// Number of `E_TEST_FAILED` violations: one per failed or errored aggregated testcase.
    /// A skipped testcase is not a violation.
    pub fn violations(&self) -> usize {
        self.failed
    }
}

/// Counts the aggregated testcases that name `target_id`.
pub fn linked_verdicts(
    target_id: &str,
    testcases: &[Testcase],
    static_links: usize,
) -> LinkedVerdicts {
    let mut linked = LinkedVerdicts {
        static_links,
        ..LinkedVerdicts::default()
    };
    for testcase in testcases
        .iter()
        .filter(|t| t.target_ids.contains(target_id))
    {
        linked.record(testcase.verdict);
    }
    linked
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationState {
    Deprecated,
    Failed,
    Waived,
    Transitive,
    Verified,
    Skipped,
    StaticOnly,
    Unverified,
}

impl VerificationState {
    /// The name that reports show. It equals the serialized name.
    pub fn label(self) -> &'static str {
        match self {
            VerificationState::Deprecated => "deprecated",
            VerificationState::Failed => "failed",
            VerificationState::Waived => "waived",
            VerificationState::Transitive => "transitive",
            VerificationState::Verified => "verified",
            VerificationState::Skipped => "skipped",
            VerificationState::StaticOnly => "static_only",
            VerificationState::Unverified => "unverified",
        }
    }
}

/// Applies the eight-step precedence of `specs/spec.md`, highest first.
///
/// `has_non_deprecated_child` is true when an active parent has at least one non-deprecated
/// refining child. A status other than `deprecated` or `waived` is treated as `active`.
pub fn verification_state(
    status: &str,
    has_non_deprecated_child: bool,
    linked: &LinkedVerdicts,
) -> VerificationState {
    if status == "deprecated" {
        VerificationState::Deprecated
    } else if linked.failed > 0 {
        VerificationState::Failed
    } else if status == "waived" {
        VerificationState::Waived
    } else if has_non_deprecated_child {
        VerificationState::Transitive
    } else if linked.passed > 0 {
        VerificationState::Verified
    } else if linked.skipped > 0 {
        VerificationState::Skipped
    } else if linked.static_links > 0 {
        VerificationState::StaticOnly
    } else {
        VerificationState::Unverified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "A000000000000001";

    fn run(classname: &str, name: &str, outcome: &str, ids: &[&str]) -> TestResult {
        TestResult {
            classname: classname.to_string(),
            name: name.to_string(),
            outcome: outcome.to_string(),
            target_ids: ids.iter().map(|id| id.to_string()).collect(),
            file: "r.xml".to_string(),
            line: 1,
            origin: None,
        }
    }

    fn one(outcomes: &[&str]) -> Testcase {
        let results: Vec<TestResult> = outcomes.iter().map(|o| run("c", "t", o, &[ID])).collect();
        let mut found = aggregate_testcases(&results);
        assert_eq!(found.len(), 1);
        found.remove(0)
    }

    fn linked(outcomes: &[&str], static_links: usize) -> LinkedVerdicts {
        linked_verdicts(ID, &aggregate_testcases(&collect(outcomes)), static_links)
    }

    /// One testcase per outcome, each with its own name, all linked to `ID`.
    fn collect(outcomes: &[&str]) -> Vec<TestResult> {
        outcomes
            .iter()
            .enumerate()
            .map(|(i, o)| run("c", &format!("t{i}"), o, &[ID]))
            .collect()
    }

    /// REQ-0020
    #[test]
    fn req_0020_pass_and_fail_same_identity_aggregates_failed() {
        assert_eq!(one(&["passed", "failed"]).verdict, Verdict::Failed);
    }

    /// REQ-0020
    #[test]
    fn req_0020_pass_and_error_aggregates_failed() {
        assert_eq!(one(&["errored", "passed"]).verdict, Verdict::Failed);
    }

    /// REQ-0020
    #[test]
    fn req_0020_pass_and_skip_aggregates_skipped_with_zero_passed() {
        let results = [
            run("c", "t", "passed", &[ID]),
            run("c", "t", "skipped", &[ID]),
        ];
        let testcases = aggregate_testcases(&results);
        assert_eq!(testcases[0].verdict, Verdict::Skipped);
        let counts = linked_verdicts(ID, &testcases, 0);
        assert_eq!((counts.passed, counts.skipped, counts.failed), (0, 1, 0));
        assert!(!counts.covers());
        assert_eq!(counts.violations(), 0);
        assert_eq!(
            verification_state("active", false, &counts),
            VerificationState::Skipped
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_skip_only_aggregates_skipped_with_zero_failed() {
        assert_eq!(one(&["skipped", "skipped"]).verdict, Verdict::Skipped);
        let counts = linked(&["skipped"], 0);
        assert_eq!(counts.skipped, 1);
        assert!(!counts.covers());
        assert_eq!(counts.violations(), 0);
        assert_eq!(
            verification_state("active", false, &counts),
            VerificationState::Skipped
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_failed_testcase_is_a_violation_and_never_covers() {
        let both = linked(&["passed", "failed"], 0);
        assert!(!both.covers());
        assert_eq!(both.violations(), 1);
        let mixed = collect(&["passed", "passed"]);
        let identical = [mixed[0].clone(), run("c", "t0", "errored", &[ID])];
        let counts = linked_verdicts(ID, &aggregate_testcases(&identical), 0);
        assert_eq!((counts.passed, counts.failed), (0, 1));
        assert!(!counts.covers());
        assert_eq!(counts.violations(), 1);
    }

    /// REQ-0020
    #[test]
    fn req_0020_passing_testcase_covers_also_next_to_a_skipped_one() {
        assert!(linked(&["passed"], 0).covers());
        assert!(linked(&["passed", "skipped"], 0).covers());
        assert_eq!(linked(&["passed", "skipped"], 0).violations(), 0);
    }

    /// REQ-0020
    #[test]
    fn req_0020_all_occurrences_pass_aggregates_passed() {
        assert_eq!(one(&["passed", "passed"]).verdict, Verdict::Passed);
    }

    /// REQ-0020
    #[test]
    fn req_0020_same_name_different_classname_stay_separate() {
        let results = [
            run("a", "t", "passed", &[ID]),
            run("b", "t", "failed", &[ID]),
        ];
        let found = aggregate_testcases(&results);
        let seen: Vec<(&str, Verdict)> = found
            .iter()
            .map(|t| (t.classname.as_str(), t.verdict))
            .collect();
        assert_eq!(seen, vec![("a", Verdict::Passed), ("b", Verdict::Failed)]);
    }

    /// REQ-0020
    #[test]
    fn req_0020_target_ids_union_across_occurrences() {
        let results = [
            run("c", "t", "passed", &["B"]),
            run("c", "t", "skipped", &["A", "B"]),
        ];
        let found = aggregate_testcases(&results);
        let ids: Vec<&str> = found[0].target_ids.iter().map(String::as_str).collect();
        assert_eq!(ids, vec!["A", "B"]);
    }

    fn state(status: &str, child: bool, counts: LinkedVerdicts) -> VerificationState {
        verification_state(status, child, &counts)
    }

    fn counts(passed: usize, failed: usize, skipped: usize, static_links: usize) -> LinkedVerdicts {
        LinkedVerdicts {
            passed,
            failed,
            skipped,
            static_links,
        }
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_deprecated_beats_failed() {
        assert_eq!(
            state("deprecated", true, counts(1, 1, 0, 1)),
            VerificationState::Deprecated
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_failed_beats_waived() {
        assert_eq!(
            state("waived", false, counts(1, 1, 0, 0)),
            VerificationState::Failed
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_waived_without_failures() {
        assert_eq!(
            state("waived", true, counts(1, 0, 1, 1)),
            VerificationState::Waived
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_failed_beats_transitive() {
        assert_eq!(
            state("active", true, counts(0, 1, 0, 0)),
            VerificationState::Failed
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_transitive_for_active_parent_with_non_deprecated_child() {
        assert_eq!(
            state("active", true, counts(1, 0, 0, 0)),
            VerificationState::Transitive
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_verified_needs_one_pass_and_zero_failed() {
        let both = linked(&["passed", "skipped"], 0);
        assert_eq!(state("active", false, both), VerificationState::Verified);
        assert_eq!(
            state("active", false, linked(&["passed"], 0)),
            VerificationState::Verified
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_skipped_when_zero_pass_and_skipped_junit() {
        assert_eq!(
            state("active", false, counts(0, 0, 1, 0)),
            VerificationState::Skipped
        );
        assert_eq!(
            state("active", false, counts(0, 0, 1, 2)),
            VerificationState::Skipped
        );
        // Static links next to a skipped testcase do not cover either.
        assert!(!counts(0, 0, 1, 2).covers());
        assert_eq!(counts(0, 0, 1, 2).violations(), 0);
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_static_only_when_zero_junit_and_static_ver() {
        assert_eq!(
            state("active", false, counts(0, 0, 0, 1)),
            VerificationState::StaticOnly
        );
        let static_only = linked(&[], 1);
        assert_eq!(
            state("active", false, static_only),
            VerificationState::StaticOnly
        );
        assert!(!static_only.covers());
        assert_eq!(static_only.violations(), 0);
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_unverified_when_no_verification_links() {
        assert_eq!(
            state("active", false, LinkedVerdicts::default()),
            VerificationState::Unverified
        );
    }

    /// REQ-0020
    #[test]
    fn req_0020_state_serializes_snake_case() {
        let json = serde_json::to_string(&VerificationState::StaticOnly).expect("serialize");
        assert_eq!(json, "\"static_only\"");
    }
}
