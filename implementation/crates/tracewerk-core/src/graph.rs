//! Traceability graph integrity rules (`REQ-0017`, `REQ-0018`, `REQ-0019`).
//!
//! Pure functions over an `IntermediateFile`. No I/O. Every rule collects all violations, and
//! the result is sorted by the canonical key (code, file, line, target ID, message).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::error::{
    Diagnostic, E_DEPRECATED_REF, E_DUPLICATE_DEF, E_MALFORMED_TOKEN, E_REFINEMENT_CYCLE,
    E_TEST_FAILED, E_UNRESOLVED_REF,
};
use crate::intermediate::IntermediateFile;
use crate::model::{Link, LinkRole, Requirement};
use crate::policy::PolicyOrigin;
use crate::tokens::is_tracewerk_id;
use crate::verdict::Outcome;

/// One graph rule violation. Field names match the `violations[]` report schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub code: &'static str,
    pub file: String,
    pub line: u32,
    pub target_id: Option<String>,
    pub target_title: Option<String>,
    pub message: String,
}

impl Violation {
    fn canonical_key(&self) -> (&str, &str, u32, &str, &str) {
        let target = self.target_id.as_deref().unwrap_or_default();
        (self.code, &self.file, self.line, target, &self.message)
    }

    pub fn to_diagnostic(&self) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            self.code,
            Some(&self.file),
            Some(self.line),
            self.message.clone(),
        );
        match &self.target_id {
            Some(id) => diagnostic.with_target(id),
            None => diagnostic,
        }
    }
}

impl Ord for Violation {
    fn cmp(&self, other: &Self) -> Ordering {
        self.canonical_key()
            .cmp(&other.canonical_key())
            .then_with(|| self.target_title.cmp(&other.target_title))
    }
}

impl PartialOrd for Violation {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `<ID>` or `<ID> ("<title>")` when the title is not empty.
fn describe(id: &str, title: &str) -> String {
    if title.is_empty() {
        id.to_string()
    } else {
        format!("{id} (\"{title}\")")
    }
}

/// The first definition of each ID, in (file, line) order, with the later ones listed apart.
struct Definitions<'a> {
    first: BTreeMap<&'a str, &'a Requirement>,
    later: Vec<(&'a Requirement, &'a Requirement)>,
}

impl<'a> Definitions<'a> {
    fn new(requirements: &'a [Requirement]) -> Self {
        let mut sorted: Vec<&Requirement> = requirements.iter().collect();
        sorted.sort_by(|a, b| (&a.id, &a.file, a.line).cmp(&(&b.id, &b.file, b.line)));
        let mut first: BTreeMap<&str, &Requirement> = BTreeMap::new();
        let mut later = Vec::new();
        for requirement in sorted {
            match first.get(requirement.id.as_str()) {
                Some(&original) => later.push((original, requirement)),
                None => {
                    first.insert(&requirement.id, requirement);
                }
            }
        }
        Definitions { first, later }
    }

    fn title(&self, id: &str) -> &str {
        self.first.get(id).map_or("", |r| r.title.as_str())
    }

    fn is_deprecated(&self, id: &str) -> bool {
        self.first.get(id).is_some_and(|r| r.status == "deprecated")
    }
}

fn violation(code: &'static str, file: &str, line: u32, message: String) -> Violation {
    Violation {
        code,
        file: file.to_string(),
        line,
        target_id: None,
        target_title: None,
        message,
    }
}

/// Like `violation`, with the target ID and its title (when the title is not empty).
fn about(
    code: &'static str,
    (file, line): (&str, u32),
    (id, title): (&str, &str),
    message: String,
) -> Violation {
    Violation {
        target_id: Some(id.to_string()),
        target_title: Some(title.to_string()).filter(|t| !t.is_empty()),
        ..violation(code, file, line, message)
    }
}

fn duplicate_defs(defs: &Definitions) -> Vec<Violation> {
    defs.later
        .iter()
        .map(|(original, duplicate)| {
            let message = format!(
                "duplicate definition of {}, first defined at {}:{}",
                describe(&duplicate.id, &original.title),
                original.file,
                original.line
            );
            let target = (duplicate.id.as_str(), original.title.as_str());
            about(
                E_DUPLICATE_DEF,
                (&duplicate.file, duplicate.line),
                target,
                message,
            )
        })
        .collect()
}

fn unresolved_refs(
    graph: &IntermediateFile,
    defs: &Definitions,
    orphans: &[PolicyOrigin],
) -> Vec<Violation> {
    let defined = |id: &str| defs.first.contains_key(id);
    let unresolved = |file: &str, line: u32, id: &str, what: &str| {
        let message = format!("{what} refers to undefined requirement {id}");
        about(E_UNRESOLVED_REF, (file, line), (id, ""), message)
    };
    let mut found = Vec::new();
    for link in graph.links.iter().filter(|l| l.role != LinkRole::Def) {
        if !defined(&link.target_id) {
            let what = format!("{:?} link", link.role).to_uppercase();
            found.push(unresolved(&link.file, link.line, &link.target_id, &what));
        }
    }
    for result in &graph.test_results {
        for id in result.target_ids.iter().filter(|id| !defined(id)) {
            found.push(unresolved(&result.file, result.line, id, "testcase"));
        }
    }
    for orphan in orphans.iter().filter(|o| !defined(&o.id)) {
        found.push(unresolved(&orphan.file, 1, &orphan.id, "policy file"));
    }
    found
}

/// The first segment of a malformed token that is a valid Tracewerk ID, if any.
fn embedded_id(raw: &str) -> Option<&str> {
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|part| is_tracewerk_id(part))
}

fn malformed_tokens(graph: &IntermediateFile, defs: &Definitions) -> Vec<Violation> {
    graph
        .malformed_tokens
        .iter()
        .map(|token| {
            let place = (token.file.as_str(), token.line);
            match embedded_id(&token.raw) {
                Some(id) => {
                    let title = defs.title(id);
                    let message = format!(
                        "malformed trace token \"{}\" for {}",
                        token.raw,
                        describe(id, title)
                    );
                    about(E_MALFORMED_TOKEN, place, (id, title), message)
                }
                None => {
                    let message = format!("malformed trace token \"{}\"", token.raw);
                    violation(E_MALFORMED_TOKEN, place.0, place.1, message)
                }
            }
        })
        .collect()
}

/// Returns the indexes of the edges that lie on a cycle.
///
/// `edges` holds `(from, to)` node indexes below `nodes`. An edge is on a cycle when it is a
/// self-loop or both ends are in one strongly connected component of more than one node.
/// Tarjan's algorithm runs with an explicit stack, so a deep chain cannot overflow the call stack.
pub fn cycle_edges(edges: &[(usize, usize)], nodes: usize) -> BTreeSet<usize> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for &(from, to) in edges {
        out[from].push(to);
    }
    let component = strongly_connected(&out);
    let mut size = vec![0usize; nodes];
    for &c in &component {
        size[c] += 1;
    }
    (0..edges.len())
        .filter(|&i| {
            let (from, to) = edges[i];
            from == to || (component[from] == component[to] && size[component[from]] > 1)
        })
        .collect()
}

/// Component number of every node (iterative Tarjan).
fn strongly_connected(out: &[Vec<usize>]) -> Vec<usize> {
    const UNSEEN: usize = usize::MAX;
    let n = out.len();
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut component = vec![UNSEEN; n];
    let (mut counter, mut components) = (0usize, 0usize);
    let mut stack: Vec<usize> = Vec::new();
    let mut calls = Vec::new();
    for root in 0..n {
        if index[root] != UNSEEN {
            continue;
        }
        // Each frame is a node and the position of its next outgoing edge.
        calls.push((root, 0usize));
        index[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&mut (node, ref mut next)) = calls.last_mut() {
            if let Some(&to) = out[node].get(*next) {
                *next += 1;
                if index[to] == UNSEEN {
                    index[to] = counter;
                    low[to] = counter;
                    counter += 1;
                    stack.push(to);
                    on_stack[to] = true;
                    calls.push((to, 0));
                } else if on_stack[to] {
                    low[node] = low[node].min(index[to]);
                }
                continue;
            }
            calls.pop();
            if let Some(&(parent, _)) = calls.last() {
                low[parent] = low[parent].min(low[node]);
            }
            if low[node] == index[node] {
                while let Some(member) = stack.pop() {
                    on_stack[member] = false;
                    component[member] = components;
                    if member == node {
                        break;
                    }
                }
                components += 1;
            }
        }
    }
    component
}

fn refinement_cycles(graph: &IntermediateFile, defs: &Definitions) -> Vec<Violation> {
    let ids: Vec<&str> = defs.first.keys().copied().collect();
    let node = |id: &str| ids.binary_search(&id).ok();
    let mut links: Vec<&Link> = Vec::new();
    let mut edges = Vec::new();
    for link in graph.links.iter().filter(|l| l.role == LinkRole::Ref) {
        let ends = link
            .source_id
            .as_deref()
            .and_then(node)
            .zip(node(&link.target_id));
        if let Some(edge) = ends {
            edges.push(edge);
            links.push(link);
        }
    }
    cycle_edges(&edges, ids.len())
        .into_iter()
        .map(|i| {
            let link = links[i];
            let source = link.source_id.as_deref().unwrap_or_default();
            let title = defs.title(source);
            let message = format!(
                "refinement cycle: {} refines {}",
                describe(source, title),
                describe(&link.target_id, defs.title(&link.target_id))
            );
            about(
                E_REFINEMENT_CYCLE,
                (&link.file, link.line),
                (source, title),
                message,
            )
        })
        .collect()
}

/// A link or testcase to a deprecated requirement is allowed only from a deprecated requirement.
fn deprecated_refs(graph: &IntermediateFile, defs: &Definitions) -> Vec<Violation> {
    let mut found = Vec::new();
    let mut report = |file: &str, line: u32, id: &str| {
        let title = defs.title(id);
        let message = format!(
            "reference to deprecated requirement {}",
            describe(id, title)
        );
        found.push(about(E_DEPRECATED_REF, (file, line), (id, title), message));
    };
    for link in graph.links.iter().filter(|l| l.role != LinkRole::Def) {
        let from_deprecated = link
            .source_id
            .as_deref()
            .is_some_and(|s| defs.is_deprecated(s));
        if defs.is_deprecated(&link.target_id) && !from_deprecated {
            report(&link.file, link.line, &link.target_id);
        }
    }
    for result in &graph.test_results {
        for id in result.target_ids.iter().filter(|id| defs.is_deprecated(id)) {
            report(&result.file, result.line, id);
        }
    }
    found
}

/// Failed, errored and unknown outcomes count as failed, as in `verdict::aggregate_testcases`.
fn failed_tests(graph: &IntermediateFile, defs: &Definitions) -> Vec<Violation> {
    let mut found = Vec::new();
    for result in &graph.test_results {
        match Outcome::from_name(&result.outcome) {
            Some(Outcome::Passed | Outcome::Skipped) => continue,
            Some(Outcome::Failed | Outcome::Errored) | None => {}
        }
        for id in result
            .target_ids
            .iter()
            .filter(|id| defs.first.contains_key(id.as_str()))
        {
            let title = defs.title(id);
            // The identity key is (classname, name), so both stay in the message.
            let name = if result.classname.is_empty() {
                result.name.clone()
            } else {
                format!("{}.{}", result.classname, result.name)
            };
            let message = format!(
                "testcase \"{name}\" {} for {}",
                result.outcome,
                describe(id, title)
            );
            found.push(about(
                E_TEST_FAILED,
                (&result.file, result.line),
                (id, title),
                message,
            ));
        }
    }
    found
}

/// Runs every graph rule and returns the violations, sorted and without duplicates.
///
/// `orphan_policies` lists policy files; one whose ID has no requirement is an unresolved
/// reference at line 1 of that file.
pub fn validate_graph(
    graph: &IntermediateFile,
    orphan_policies: &[PolicyOrigin],
) -> Vec<Violation> {
    validate(graph, orphan_policies, None)
}

pub(crate) fn validate_graph_in_pool(
    graph: &IntermediateFile,
    orphan_policies: &[PolicyOrigin],
    pool: &rayon::ThreadPool,
) -> Vec<Violation> {
    validate(graph, orphan_policies, Some(pool))
}

fn validate(
    graph: &IntermediateFile,
    orphan_policies: &[PolicyOrigin],
    pool: Option<&rayon::ThreadPool>,
) -> Vec<Violation> {
    let defs = Definitions::new(&graph.requirements);
    let unresolved = || unresolved_refs(graph, &defs, orphan_policies);
    let cycles = || refinement_cycles(graph, &defs);
    let other_rules = || {
        let mut found = duplicate_defs(&defs);
        found.extend(malformed_tokens(graph, &defs));
        if defs.first.values().any(|r| r.status == "deprecated") {
            found.extend(deprecated_refs(graph, &defs));
        }
        found.extend(failed_tests(graph, &defs));
        found
    };
    let (mut all, (unresolved, cycles)) = match pool {
        Some(pool) => pool.install(|| rayon::join(other_rules, || rayon::join(unresolved, cycles))),
        None => (other_rules(), (unresolved(), cycles())),
    };
    all.extend(unresolved);
    all.extend(cycles);
    all.sort();
    all.dedup();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec: cycle detection finds a two-node cycle and ignores an acyclic chain.
    #[test]
    fn cycle_edges_marks_only_edges_inside_a_cycle() {
        // 0 -> 1 -> 2 -> 1, 2 -> 3, 3 -> 3, 0 -> 3
        let edges = [(0, 1), (1, 2), (2, 1), (2, 3), (3, 3), (0, 3)];
        let on_cycle = cycle_edges(&edges, 4);
        assert_eq!(on_cycle.into_iter().collect::<Vec<_>>(), vec![1, 2, 4]);
        assert!(cycle_edges(&[(0, 1), (1, 2)], 3).is_empty());
    }

    /// Spec: sort order is code, file, line, target ID, message.
    #[test]
    fn violations_sort_by_code_file_line_target_message() {
        let make = |code, file: &str, line, id: Option<&str>, message: &str| Violation {
            code,
            file: file.to_string(),
            line,
            target_id: id.map(str::to_string),
            target_title: None,
            message: message.to_string(),
        };
        let mut found = [
            make("E_B", "a", 1, Some("X"), "m"),
            make("E_A", "b", 1, None, "m"),
            make("E_A", "a", 2, None, "m"),
            make("E_A", "a", 1, Some("Y"), "m"),
            make("E_A", "a", 1, None, "z"),
            make("E_A", "a", 1, None, "a"),
        ];
        found.sort();
        let keys: Vec<_> = found
            .iter()
            .map(|v| {
                (
                    v.code,
                    v.file.as_str(),
                    v.line,
                    v.target_id.as_deref(),
                    v.message.as_str(),
                )
            })
            .collect();
        assert_eq!(
            keys,
            vec![
                ("E_A", "a", 1, None, "a"),
                ("E_A", "a", 1, None, "z"),
                ("E_A", "a", 1, Some("Y"), "m"),
                ("E_A", "a", 2, None, "m"),
                ("E_A", "b", 1, None, "m"),
                ("E_B", "a", 1, Some("X"), "m"),
            ]
        );
    }
}
