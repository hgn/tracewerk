//! Core acceptance tests for REQ-0130 and REQ-0131: category extraction,
//! manifest `[groups]` descriptions, Northline counts, REF/coverage invariance,
//! and ungrouped Market Bell fallback.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::check::check_workspace;
use tracewerk_core::extract::extract_workspace;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::{
    CategoryBranch, CategoryQuery, UNCATEGORIZED_PATH, query_categories_workspace,
};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct TempWorkspace(PathBuf);

impl TempWorkspace {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "tracewerk_cat_test_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.0.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn northline_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/northline/workspace/tracewerk.toml")
}

fn market_bell_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

fn find_branch<'a>(branches: &'a [CategoryBranch], path: &str) -> Option<&'a CategoryBranch> {
    for branch in branches {
        if branch.path == path {
            return Some(branch);
        }
        if let Some(found) = find_branch(&branch.children, path) {
            return Some(found);
        }
    }
    None
}

#[test]
fn req_0130_markdown_and_yaml_extract_preserve_exact_three_segment_group_and_manifest_description_only_on_match()
 {
    let ws = TempWorkspace::new("req0130");
    ws.write(
        "tracewerk.toml",
        r#"
gate_mode = "advisory"

[[sources]]
name = "md"
kind = "markdown"
root = "docs"
include = ["*.md"]

[[sources]]
name = "yml"
kind = "yaml"
root = "docs"
include = ["*.yaml"]

[groups]
"scheduling:dispatch:river-terminal" = "River terminal dispatch rules."
"#,
    );
    ws.write(
        "docs/reqs.md",
        r#"## TW:DEF:1111111111111111 Markdown grouped requirement
attr.group: scheduling:dispatch:river-terminal
"#,
    );
    ws.write(
        "docs/reqs.yaml",
        r#"requirements:
  - id: 2222222222222222
    title: YAML grouped requirement
    attributes:
      group: scheduling:dispatch:river-terminal
  - id: 3333333333333333
    title: YAML undeclared group requirement
    attributes:
      group: operations:pickup:north-depot
"#,
    );

    let manifest_path = ws.0.join("tracewerk.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let extracted = extract_workspace(&ws.0, &manifest);
    let reqs = &extracted.intermediate.unwrap().requirements;
    assert_eq!(reqs.len(), 3);
    assert_eq!(
        reqs.iter()
            .find(|r| r.id == "1111111111111111")
            .unwrap()
            .attributes
            .get("group")
            .map(String::as_str),
        Some("scheduling:dispatch:river-terminal")
    );
    assert_eq!(
        reqs.iter()
            .find(|r| r.id == "2222222222222222")
            .unwrap()
            .attributes
            .get("group")
            .map(String::as_str),
        Some("scheduling:dispatch:river-terminal")
    );

    let res = query_categories_workspace(&manifest_path, &CategoryQuery::default()).unwrap();
    assert!(res.grouped);

    let leaf = find_branch(&res.branches, "scheduling:dispatch:river-terminal").unwrap();
    assert_eq!(
        leaf.description.as_deref(),
        Some("River terminal dispatch rules.")
    );
    assert_eq!(leaf.member_count, 2);

    let parent = find_branch(&res.branches, "scheduling:dispatch").unwrap();
    assert_eq!(parent.description, None);

    let undeclared = find_branch(&res.branches, "operations:pickup:north-depot").unwrap();
    assert_eq!(undeclared.description, None);
    assert_eq!(undeclared.member_count, 1);
}

#[test]
fn req_0131_northline_category_counts_unassigned_health_sums_and_dedup() {
    let manifest = northline_manifest();
    let res = query_categories_workspace(&manifest, &CategoryQuery::default()).unwrap();
    assert!(res.grouped);
    assert_eq!(res.total_rows, 5000);

    let expected_top: BTreeMap<&str, usize> = BTreeMap::from([
        ("operations", 725),
        ("scheduling", 1000),
        ("tracking", 993),
        ("records", 737),
        ("inventory", 528),
        ("assurance", 492),
        (UNCATEGORIZED_PATH, 525),
    ]);

    for (path, expected_count) in expected_top {
        let branch = find_branch(&res.branches, path)
            .unwrap_or_else(|| panic!("missing top-level branch {path}"));
        assert_eq!(branch.member_count, expected_count, "branch {path}");
        assert_eq!(
            branch.member_ids.len(),
            expected_count,
            "branch {path} member_ids"
        );
        let unique: BTreeSet<&str> = branch.member_ids.iter().map(String::as_str).collect();
        assert_eq!(
            unique.len(),
            branch.member_count,
            "branch {path} deduplicated"
        );
        let health_sum: usize = branch.verification_states.values().sum();
        assert_eq!(health_sum, branch.member_count, "branch {path} health sum");
    }

    let river = find_branch(&res.branches, "scheduling:dispatch:river-terminal").unwrap();
    assert_eq!(river.member_count, 49);
    assert_eq!(
        river.verification_states.values().sum::<usize>(),
        river.member_count
    );

    let scoped_river = query_categories_workspace(
        &manifest,
        &CategoryQuery {
            group: Some("scheduling:dispatch:river-terminal".to_string()),
            descendants: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(scoped_river.total_rows, 49);
}

#[test]
fn req_0131_removing_groups_changes_zero_ref_edges_or_coverage() {
    let with_groups = TempWorkspace::new("ref_cov_with");
    let without_groups = TempWorkspace::new("ref_cov_without");
    let manifest_with = r#"
gate_mode = "advisory"
[[sources]]
name = "md"
kind = "markdown"
root = "docs"
include = ["*.md"]
[[sources]]
name = "txt"
kind = "text"
root = "src"
include = ["*.txt"]
[groups]
"scheduling:dispatch:river-terminal" = "Dispatch"
"#;
    let manifest_without = r#"
gate_mode = "advisory"
[[sources]]
name = "md"
kind = "markdown"
root = "docs"
include = ["*.md"]
[[sources]]
name = "txt"
kind = "text"
root = "src"
include = ["*.txt"]
"#;
    with_groups.write("tracewerk.toml", manifest_with);
    without_groups.write("tracewerk.toml", manifest_without);

    let md_with = r#"## TW:DEF:AAAAAAAAAAAAAAAA Parent requirement
attr.group: scheduling:dispatch:river-terminal

## TW:DEF:BBBBBBBBBBBBBBBB Child requirement
attr.group: operations:delivery:north-depot
TW:REF:AAAAAAAAAAAAAAAA
"#;
    let md_without = r#"## TW:DEF:AAAAAAAAAAAAAAAA Parent requirement

## TW:DEF:BBBBBBBBBBBBBBBB Child requirement
TW:REF:AAAAAAAAAAAAAAAA
"#;
    with_groups.write("docs/reqs.md", md_with);
    without_groups.write("docs/reqs.md", md_without);

    let links = "TW:IMPL:BBBBBBBBBBBBBBBB\nTW:VER:BBBBBBBBBBBBBBBB\n";
    with_groups.write("src/links.txt", links);
    without_groups.write("src/links.txt", links);

    let m1 = load_manifest(&with_groups.0.join("tracewerk.toml")).unwrap();
    let m2 = load_manifest(&without_groups.0.join("tracewerk.toml")).unwrap();
    let o1 = check_workspace(&with_groups.0, &m1);
    let o2 = check_workspace(&without_groups.0, &m2);

    let edges = |o: &tracewerk_core::check::CheckOutcome| {
        o.intermediate
            .as_ref()
            .unwrap()
            .links
            .iter()
            .map(|l| (l.role, l.target_id.clone(), l.source_id.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(edges(&o1), edges(&o2));
    assert_eq!(o1.coverage, o2.coverage);
}

#[test]
fn req_0131_ungrouped_market_bell_returns_empty_branches_and_scoped_rows() {
    let manifest = market_bell_manifest();
    let res = query_categories_workspace(
        &manifest,
        &CategoryQuery {
            page: Some(1),
            page_size: Some(10),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!res.grouped);
    assert!(res.branches.is_empty());
    assert_eq!(res.total_rows, 5);
    assert_eq!(res.rows.len(), 5);
}

#[test]
fn req_0131_scoped_query_computes_branch_rollups_over_matching_rows_before_paging() {
    let manifest = northline_manifest();
    let res = query_categories_workspace(
        &manifest,
        &CategoryQuery {
            group: Some("scheduling:dispatch:river-terminal".to_string()),
            search: Some("OPS-003013".to_string()),
            page: Some(1),
            page_size: Some(10),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(res.grouped);
    assert_eq!(res.total_rows, 1);
    assert_eq!(res.rows.len(), 1);
    assert_eq!(res.branches.len(), 1);

    let river = find_branch(&res.branches, "scheduling:dispatch:river-terminal").unwrap();
    assert_eq!(river.member_count, 1);
    assert_eq!(river.member_ids, vec![res.rows[0].id.clone()]);
    assert_eq!(river.verification_states.values().sum::<usize>(), 1);
}
