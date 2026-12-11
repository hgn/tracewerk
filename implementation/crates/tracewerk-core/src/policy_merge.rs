//! Merge of policy files onto the requirements of the sources.

use std::collections::{BTreeMap, BTreeSet};

use crate::adapters::DeclaredField;
use crate::error::{Diagnostic, E_POLICY_CONFLICT};
use crate::model::Requirement;
use crate::policy::{LoadedPolicy, subject};

/// The title a message names: the source title, else the policy title. Empty is none.
fn shown_title(source: &str, policy: &Option<String>) -> String {
    match (source, policy.as_deref()) {
        ("", Some(policy)) => policy.to_string(),
        _ => source.to_string(),
    }
}

struct Merge<'a> {
    policy: &'a LoadedPolicy,
    source_file: &'a str,
    source_line: u32,
    /// The title for messages, empty for none. See `shown_title`.
    title: String,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Merge<'_> {
    fn conflict(&mut self, field: &str, source: &str, policy: &str) {
        let title = Some(self.title.as_str()).filter(|t| !t.is_empty());
        let message = format!(
            "{} has conflicting {field}: \"{source}\" in {}:{} and \"{policy}\" in the policy file",
            subject(&self.policy.id, title),
            self.source_file,
            self.source_line
        );
        self.diagnostics.push(Diagnostic::error(
            E_POLICY_CONFLICT,
            Some(&self.policy.file),
            None,
            message,
        ));
    }

    /// Fills `target` from `policy` when the source left it unset. `declared` is `Some` for the
    /// fields with a default, and says whether the source wrote the field itself.
    fn text(
        &mut self,
        field: &str,
        target: &mut String,
        declared: Option<bool>,
        policy: &Option<String>,
    ) {
        let Some(value) = policy.as_deref().filter(|v| !v.is_empty()) else {
            return;
        };
        if !declared.unwrap_or(!target.is_empty()) {
            *target = value.to_string();
        } else if target != value {
            self.conflict(field, target, value);
        }
    }
}

/// Merges each policy onto the requirement with the same ID, in place.
///
/// An empty policy value is unset. A source value that is unset (or empty) takes the policy value.
/// `declared` lists the `status` and `coverage` the source wrote itself, as `(index into
/// requirements, field)`, because their defaults are not values. Equal values pass. Different non-empty values are `E_POLICY_CONFLICT`.
/// Attributes merge key by key. Policies with no requirement are not touched here.
pub fn merge_policies(
    requirements: &mut [Requirement],
    policies: &[LoadedPolicy],
    declared: &BTreeSet<(usize, DeclaredField)>,
) -> Vec<Diagnostic> {
    let by_id: BTreeMap<&str, &LoadedPolicy> =
        policies.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut diagnostics = Vec::new();
    for (index, requirement) in requirements.iter_mut().enumerate() {
        let Some(&policy) = by_id.get(requirement.id.as_str()) else {
            continue;
        };
        let has = |field| declared.contains(&(index, field));
        let (status_set, coverage_set) = (has(DeclaredField::Status), has(DeclaredField::Coverage));
        let fields = &policy.fields;
        let mut merge = Merge {
            policy,
            source_file: &requirement.file,
            source_line: requirement.line,
            title: shown_title(&requirement.title, &fields.title),
            diagnostics: &mut diagnostics,
        };
        merge.text("title", &mut requirement.title, None, &fields.title);
        merge.text(
            "status",
            &mut requirement.status,
            Some(status_set),
            &fields.status,
        );
        merge.text(
            "rationale",
            &mut requirement.rationale,
            None,
            &fields.rationale,
        );
        let rule = &mut requirement.coverage_rule;
        merge.text("coverage", rule, Some(coverage_set), &fields.coverage);
        merge.text("note", &mut requirement.note, None, &fields.note);
        for (key, value) in fields.attributes.iter().filter(|(_, v)| !v.is_empty()) {
            match requirement.attributes.get_mut(key) {
                Some(current) if !current.is_empty() => {
                    if current != value {
                        merge.conflict(&format!("attributes.{key}"), current, value);
                    }
                }
                Some(current) => current.clone_from(value),
                None => {
                    requirement.attributes.insert(key.clone(), value.clone());
                }
            }
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyFields;

    const ID: &str = "A000000000000001";

    fn requirement(title: &str) -> Requirement {
        let mut requirement = Requirement::new(ID, "docs/r.md", 3);
        requirement.title = title.to_string();
        requirement
    }

    fn policy(fields: PolicyFields) -> LoadedPolicy {
        LoadedPolicy {
            id: ID.to_string(),
            file: format!(".tracewerk/policies/{ID}.toml"),
            fields,
        }
    }

    fn merge(requirement: Requirement, fields: PolicyFields) -> Vec<Diagnostic> {
        let declared = BTreeSet::from([(0, DeclaredField::Status)]);
        merge_policies(&mut [requirement], &[policy(fields)], &declared)
    }

    fn waived() -> PolicyFields {
        PolicyFields {
            status: Some("waived".to_string()),
            ..PolicyFields::default()
        }
    }

    /// REQ-0012: the conflict message names the source title.
    #[test]
    fn req_0012_conflict_message_names_the_source_title() {
        let found = merge(requirement("Parent"), waived());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, E_POLICY_CONFLICT);
        assert!(
            found[0].message.starts_with(&format!(
                "Tracewerk ID {ID} (\"Parent\") has conflicting status"
            )),
            "{}",
            found[0].message
        );
    }

    /// REQ-0012: with no source title, the conflict message names the policy title.
    #[test]
    fn req_0012_conflict_message_names_the_policy_title_when_only_it_is_set() {
        let fields = PolicyFields {
            title: Some("From policy".to_string()),
            ..waived()
        };
        let found = merge(requirement(""), fields);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .message
                .contains("(\"From policy\") has conflicting"),
            "{}",
            found[0].message
        );
    }

    /// REQ-0012: when the title itself conflicts, the message names the source title.
    #[test]
    fn req_0012_title_conflict_names_the_source_title() {
        let fields = PolicyFields {
            title: Some("Other".to_string()),
            ..waived()
        };
        let found = merge(requirement("Parent"), fields);
        assert_eq!(found.len(), 2, "{found:?}");
        for diagnostic in &found {
            assert!(
                diagnostic.message.contains("(\"Parent\") has conflicting"),
                "{}",
                diagnostic.message
            );
            assert!(!diagnostic.message.contains("(\"Other\")"));
        }
    }

    /// REQ-0012: with no title at all, the message has no title part.
    #[test]
    fn req_0012_conflict_message_has_no_title_part_without_a_title() {
        let found = merge(requirement(""), waived());
        assert!(
            found[0]
                .message
                .starts_with(&format!("Tracewerk ID {ID} has conflicting status")),
            "{}",
            found[0].message
        );
    }
}
