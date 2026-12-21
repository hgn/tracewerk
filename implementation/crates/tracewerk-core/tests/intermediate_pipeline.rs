//! REQ-0006: merge saved intermediate files before validating the graph.

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use serde_json::json;
use tracewerk_core::check::check_intermediates;
use tracewerk_core::impact::{ImpactDirection, query_impact};
use tracewerk_core::intermediate::load_intermediates_in;
use tracewerk_core::model::Requirement;

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "tracewerk-intermediate-pipeline-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("workspace");
        Self(path)
    }

    fn write(&self, name: &str, data: serde_json::Value) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, data.to_string()).expect("write fixture");
        path
    }
}

#[test]
fn req_0006_req_0027_duplicate_definitions_at_the_same_location_merge_in_stable_order() {
    let ws = Workspace::new();
    let mut parent = Requirement::new(PARENT, "requirements.md", 1);
    parent.title = "First title".into();
    let first = ws.write(
        "first.json",
        json!({
            "schema_version": 1,
            "requirements": [parent, Requirement::new(CHILD, "child.md", 1)],
            "links": [{
                "role": "REF", "target_id": PARENT, "source_id": CHILD,
                "file": "child.md", "line": 2,
            }],
            "test_results": [],
        }),
    );
    parent.title = "Second title".into();
    let second = ws.write(
        "second.json",
        json!({
            "schema_version": 1,
            "requirements": [parent],
            "links": [],
            "test_results": [],
        }),
    );

    let ids = [CHILD.to_string()];
    let [(forward, upstream), (reverse, reversed_upstream)] =
        [[first.clone(), second.clone()], [second, first]].map(|paths| {
            let (graph, errors) = load_intermediates_in(&ws.0, &paths);
            assert!(errors.is_empty());
            assert_eq!(graph.requirements.len(), 3);
            let checked = check_intermediates(&paths);
            assert_eq!(checked.exit_code, 1);
            assert_eq!(checked.violations[0].code, "E_DUPLICATE_DEF");
            let impact =
                query_impact(&graph, &ids, ImpactDirection::Upstream).expect("upstream impact");
            assert_eq!(impact.upstream.len(), 1);
            assert_eq!(impact.upstream[0].id, PARENT);
            (graph, impact.upstream)
        });
    assert_eq!(forward, reverse);
    assert_eq!(upstream, reversed_upstream);
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn req_0006_merges_valid_files_and_reports_each_invalid_file() {
    let ws = Workspace::new();
    let first = ws.write("first.json", json!({
        "schema_version": 1,
        "requirements": [
            Requirement::new(CHILD, "child.md", 2),
            Requirement::new(PARENT, "z.md", 1),
        ],
        "links": [
            {"role": "IMPL", "target_id": CHILD, "source_id": null, "file": "src.txt", "line": 2},
            {"role": "ARCH", "target_id": PARENT, "source_id": null, "file": "arch.txt", "line": 1},
        ],
        "test_results": [],
    }));
    let second = ws.write(
        "second.json",
        json!({
            "schema_version": 1,
            "requirements": [Requirement::new(PARENT, "a.md", 1)],
            "links": [],
            "test_results": [
                {"classname":"Suite", "name":"beta", "outcome":"passed",
                 "target_ids":[CHILD, PARENT, CHILD], "file":"r.xml", "line":3},
                {"classname":"Suite", "name":"alpha", "outcome":"passed",
                 "target_ids":[CHILD], "file":"r.xml", "line":2},
            ],
        }),
    );

    let valid = [first, second];
    let (graph, errors) = load_intermediates_in(&ws.0, &valid);
    assert!(errors.is_empty());
    assert_eq!(
        load_intermediates_in(&ws.0, &[valid[1].clone(), valid[0].clone()]),
        (graph.clone(), Vec::new())
    );
    assert!(graph.malformed_tokens.is_empty());
    assert!(graph.warnings.is_empty());
    assert_eq!(
        graph
            .requirements
            .iter()
            .map(|r| (r.id.as_str(), r.file.as_str()))
            .collect::<Vec<_>>(),
        [(PARENT, "a.md"), (PARENT, "z.md"), (CHILD, "child.md")]
    );
    assert_eq!(graph.links[0].file, "arch.txt");
    assert_eq!(graph.test_results[0].name, "alpha");
    assert_eq!(graph.test_results[1].target_ids, [PARENT, CHILD]);
    let checked = check_intermediates(&valid);
    assert_eq!(checked.exit_code, 1);
    assert_eq!(checked.violations[0].code, "E_DUPLICATE_DEF");

    let empty = json!({"schema_version": 1, "requirements": [], "links": [], "test_results": []});
    let mut wrong_version = empty.clone();
    wrong_version["schema_version"] = json!(2);
    let mut bad = vec![ws.write("version.json", wrong_version)];
    for key in ["schema_version", "requirements", "links", "test_results"] {
        let mut missing = empty.clone();
        missing.as_object_mut().expect("input object").remove(key);
        bad.push(ws.write(&format!("{key}.json"), missing));
    }
    bad.extend(valid);
    let (partial, errors) = load_intermediates_in(&ws.0, &bad);
    assert_eq!(partial, graph);
    assert_eq!(
        errors
            .iter()
            .map(|d| (d.code, d.file.as_deref().expect("label")))
            .collect::<Vec<_>>(),
        [
            ("E_PARSE", "links.json"),
            ("E_PARSE", "requirements.json"),
            ("E_PARSE", "schema_version.json"),
            ("E_PARSE", "test_results.json"),
            ("E_PARSE", "version.json"),
        ]
    );
}

#[test]
fn req_0159_parse_origin_roundtrip_and_omit_when_absent() {
    use tracewerk_core::intermediate::parse_intermediate;

    let input = json!({
        "schema_version": 1,
        "requirements": [
            {
                "id": PARENT, "title": "P", "description": "", "status": "active",
                "rationale": "", "coverage_rule": "all", "note": "", "attributes": {},
                "file": "a.md", "line": 1, "origin": "doors"
            },
            {
                "id": CHILD, "title": "C", "description": "", "status": "active",
                "rationale": "", "coverage_rule": "all", "note": "", "attributes": {},
                "file": "b.md", "line": 1
            }
        ],
        "links": [
            {"role": "ARCH", "target_id": PARENT, "source_id": null, "file": "a.txt", "line": 1, "origin": "jama"},
            {"role": "IMPL", "target_id": CHILD, "source_id": null, "file": "b.txt", "line": 1}
        ],
        "test_results": [
            {"classname": "S", "name": "t1", "outcome": "passed", "target_ids": [PARENT], "file": "r.xml", "line": 1, "origin": "unknownx"},
            {"classname": "S", "name": "t2", "outcome": "passed", "target_ids": [CHILD], "file": "r.xml", "line": 2}
        ]
    });
    let parsed = parse_intermediate(&input.to_string(), "in.json").expect("valid origin");
    let canonical: serde_json::Value =
        serde_json::from_str(&parsed.to_canonical_json()).expect("json");
    assert_eq!(canonical["requirements"][0]["origin"], "doors");
    assert!(canonical["requirements"][1].get("origin").is_none());
    assert_eq!(canonical["links"][0]["origin"], "jama");
    assert!(canonical["links"][1].get("origin").is_none());
    assert_eq!(canonical["test_results"][0]["origin"], "unknownx");
    assert!(canonical["test_results"][1].get("origin").is_none());
}

#[test]
fn req_0159_invalid_origin_returns_e_parse() {
    use tracewerk_core::intermediate::parse_intermediate;

    let bad_values = [
        json!("DOORS"),
        json!("1abc"),
        json!("-x"),
        json!("a_b"),
        json!("a b"),
        json!(""),
        json!("a.b"),
        json!(5),
        json!(null),
        json!(true),
        json!(["doors"]),
    ];
    for kind in ["requirements", "links", "test_results"] {
        for value in &bad_values {
            let mut doc = json!({
                "schema_version": 1,
                "requirements": [Requirement::new(PARENT, "a.md", 1)],
                "links": [{"role": "IMPL", "target_id": PARENT, "source_id": null, "file": "a.txt", "line": 1}],
                "test_results": [{"classname": "S", "name": "t", "outcome": "passed", "target_ids": [PARENT], "file": "r.xml", "line": 1}],
            });
            doc[kind][0]["origin"] = value.clone();
            let err = parse_intermediate(&doc.to_string(), "bad.json")
                .expect_err(&format!("expected E_PARSE for {kind}.origin={value}"));
            assert_eq!(err.code, "E_PARSE", "{kind}.origin={value}");
        }
    }
}
