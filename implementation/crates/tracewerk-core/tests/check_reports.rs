//! Ticket tests for the pure report renderers: REQ-0030. The fixture mirrors the component
//! test workspace: Parent refined by Child, plus an uncovered Other, in advisory mode.

use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::check::{CheckOutcome, GateSettings, check_intermediates_in};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::manifest::GateMode;
use tracewerk_core::model::{Link, LinkRole, Requirement, TestResult};
use tracewerk_core::report::{build_check_report, render_json, render_terminal};
use tracewerk_core::report_markdown::render_markdown;

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tracewerk-{tag}-{}-{n}", std::process::id()));
    fs::create_dir_all(&dir).expect("dir");
    dir
}

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const OTHER: &str = "A000000000000003";

fn link(role: LinkRole, target: &str, source: Option<&str>, file: &str, line: u32) -> Link {
    Link {
        role,
        target_id: target.to_string(),
        source_id: source.map(str::to_string),
        file: file.to_string(),
        line,
        origin: None,
    }
}

fn fixture(extra_links: Vec<Link>) -> IntermediateFile {
    let req = |id: &str, title: &str, line: u32| Requirement {
        title: title.to_string(),
        ..Requirement::new(id, "docs/requirements.md", line)
    };
    let mut child = req(CHILD, "Child", 2);
    child.note = "See CI evidence".to_string();
    child
        .attributes
        .insert("owner".to_string(), "operations".to_string());
    let mut file = IntermediateFile {
        requirements: vec![req(OTHER, "Other", 1), child, req(PARENT, "Parent", 6)],
        links: vec![
            link(
                LinkRole::Ref,
                PARENT,
                Some(CHILD),
                "docs/requirements.md",
                4,
            ),
            link(LinkRole::Impl, CHILD, None, "src/evidence.txt", 1),
            link(LinkRole::Arch, CHILD, None, "src/evidence.txt", 2),
            link(LinkRole::Ver, CHILD, None, "src/evidence.txt", 3),
        ],
        test_results: vec![TestResult {
            classname: "Suite".to_string(),
            name: format!("TW_VER_{CHILD}"),
            outcome: "passed".to_string(),
            target_ids: vec![CHILD.to_string()],
            file: "reports/test.xml".to_string(),
            line: 2,
            origin: None,
        }],
        ..IntermediateFile::new()
    };
    file.links.extend(extra_links);
    file.canonicalize();
    file
}

fn outcome_of(file: &IntermediateFile) -> CheckOutcome {
    let dir = temp_dir("report");
    let path = dir.join("in.json");
    fs::write(&path, file.to_canonical_json()).expect("write");
    let settings = GateSettings {
        coverage_threshold: 100.0,
        gate_mode: GateMode::Advisory,
    };
    let outcome = check_intermediates_in(&dir, &[path], &settings);
    let _ = fs::remove_dir_all(&dir);
    outcome
}

const ADVISORY: &str = "coverage 66.67% is below coverage_threshold 100.00% (gate_mode advisory)";

#[test]
fn req_0030_json_key_order_and_sorting() {
    let report = build_check_report(&outcome_of(&fixture(vec![]))).expect("report");
    let json = render_json(&report);
    let expected = format!(
        r#"{{
  "schema_version": 1,
  "status": "pass",
  "gate_mode": "advisory",
  "coverage_threshold": 100.0,
  "summary": {{
    "total": 3,
    "active": 3,
    "waived": 0,
    "deprecated": 0,
    "covered": 2,
    "uncovered": 1,
    "coverage_percent": 66.67
  }},
  "requirements": [
    {{
      "id": "{PARENT}",
      "title": "Parent",
      "status": "active",
      "coverage_rule": "all",
      "covered": true,
      "verification_state": "transitive",
      "note": "",
      "attributes": {{}},
      "file": "docs/requirements.md",
      "line": 6,
      "origin": "workspace",
      "parent_ids": [],
      "child_ids": [
        "{CHILD}"
      ],
      "arch_links": [],
      "impl_links": [],
      "ver_static_links": [],
      "ver_tests": []
    }},
    {{
      "id": "{CHILD}",
      "title": "Child",
      "status": "active",
      "coverage_rule": "all",
      "covered": true,
      "verification_state": "verified",
      "note": "See CI evidence",
      "attributes": {{
        "owner": "operations"
      }},
      "file": "docs/requirements.md",
      "line": 2,
      "origin": "workspace",
      "parent_ids": [
        "{PARENT}"
      ],
      "child_ids": [],
      "arch_links": [
        {{
          "file": "src/evidence.txt",
          "line": 2,
          "origin": "workspace"
        }}
      ],
      "impl_links": [
        {{
          "file": "src/evidence.txt",
          "line": 1,
          "origin": "workspace"
        }}
      ],
      "ver_static_links": [
        {{
          "file": "src/evidence.txt",
          "line": 3,
          "origin": "workspace"
        }}
      ],
      "ver_tests": [
        {{
          "classname": "Suite",
          "name": "TW_VER_{CHILD}",
          "outcome": "passed",
          "origin": "workspace"
        }}
      ]
    }},
    {{
      "id": "{OTHER}",
      "title": "Other",
      "status": "active",
      "coverage_rule": "all",
      "covered": false,
      "verification_state": "unverified",
      "note": "",
      "attributes": {{}},
      "file": "docs/requirements.md",
      "line": 1,
      "origin": "workspace",
      "parent_ids": [],
      "child_ids": [],
      "arch_links": [],
      "impl_links": [],
      "ver_static_links": [],
      "ver_tests": []
    }}
  ],
  "violations": [],
  "warnings": [
    {{
      "code": "W_COVERAGE_ADVISORY",
      "file": "",
      "message": "{ADVISORY}"
    }}
  ]
}}
"#
    );
    assert_eq!(json, expected);
}

#[test]
fn req_0030_markdown_layout_exact_string() {
    let report = build_check_report(&outcome_of(&fixture(vec![]))).expect("report");
    let expected = format!(
        "# Tracewerk Traceability Report\n\
         \n\
         ## Summary\n\
         \n\
         | Total | Active | Waived | Deprecated | Covered | Uncovered | Coverage | Threshold \
         | Gate Mode | Status |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n\
         | 3 | 3 | 0 | 0 | 2 | 1 | 66.67% | 100.00% | advisory | pass |\n\
         \n\
         ## Requirements\n\
         \n\
         | ID | Title | Status | Coverage | ARCH | IMPL | VER (Pass/Fail/Skip/Static) | Note \
         | Attributes |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n\
         | `{PARENT}` | Parent | active | yes (transitive) | 0 | 0 | 0/0/0/0 |  |  |\n\
         | `{CHILD}` | Child | active | yes (verified) | 1 | 1 | 1/0/0/1 | See CI evidence \
         | owner=operations |\n\
         | `{OTHER}` | Other | active | no (unverified) | 0 | 0 | 0/0/0/0 |  |  |\n\
         \n\
         ## Warnings\n\
         \n\
         | Code | File | Message |\n\
         | --- | --- | --- |\n\
         | W_COVERAGE_ADVISORY |  | {ADVISORY} |\n"
    );
    assert_eq!(render_markdown(&report), expected);
}

#[test]
fn req_0030_markdown_violations_section_and_cell_escaping() {
    let mut file = fixture(vec![link(
        LinkRole::Impl,
        "FFFFFFFFFFFFFFFF",
        None,
        "src/a|b.txt",
        7,
    )]);
    file.requirements[1].title = "Pipe | and\nnewline".to_string();
    file.canonicalize();
    let report = build_check_report(&outcome_of(&file)).expect("report");
    let markdown = render_markdown(&report);
    assert!(markdown.contains("\n## Violations\n\n| Code | File | Line | Target | Message |\n"));
    assert!(markdown.contains("| E_UNRESOLVED_REF | src/a\\|b.txt | 7 | `FFFFFFFFFFFFFFFF` |"));
    assert!(markdown.contains("Pipe \\| and<br>newline"), "{markdown}");
    assert!(markdown.contains("| fail |"));
    assert!(!markdown.contains("\n\n\n"));
}

#[test]
fn req_0030_terminal_five_lines_exact() {
    let report = build_check_report(&outcome_of(&fixture(vec![]))).expect("report");
    assert_eq!(
        render_terminal(&report),
        "status: pass\n\
         requirements: 3 (active=3, waived=0, deprecated=0)\n\
         coverage: 2/3 (66.67%, threshold=100.00%, mode=advisory)\n\
         violations: 0\n\
         warnings: 1\n"
    );
}

#[test]
fn req_0030_no_report_on_input_error() {
    let dir = temp_dir("report-err");
    let path = dir.join("bad.json");
    fs::write(&path, "{").expect("write");
    let outcome = check_intermediates_in(&dir, &[path], &GateSettings::default());
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(outcome.exit_code, 2);
    assert!(build_check_report(&outcome).is_none());
}

#[test]
fn req_0159_check_report_origin_and_first_aggregated_testcase() {
    let dir = temp_dir("report-origin");
    let path = dir.join("in.json");
    let doc = serde_json::json!({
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
            {"classname": "S", "name": "t1", "outcome": "passed", "target_ids": [PARENT], "file": "z.xml", "line": 1, "origin": "unknownx"},
            {"classname": "S", "name": "t1", "outcome": "passed", "target_ids": [PARENT], "file": "a.xml", "line": 1, "origin": "jama"},
            {"classname": "S", "name": "t2", "outcome": "passed", "target_ids": [CHILD], "file": "b.xml", "line": 1}
        ]
    });
    fs::write(&path, doc.to_string()).expect("write");
    let settings = GateSettings {
        coverage_threshold: 0.0,
        gate_mode: GateMode::Advisory,
    };
    let outcome = check_intermediates_in(&dir, &[path], &settings);
    let _ = fs::remove_dir_all(&dir);
    let report = build_check_report(&outcome).expect("report");
    let json: serde_json::Value = serde_json::from_str(&render_json(&report)).expect("json");
    let reqs = json["requirements"].as_array().expect("reqs");
    let parent = reqs.iter().find(|r| r["id"] == PARENT).expect("parent");
    let child = reqs.iter().find(|r| r["id"] == CHILD).expect("child");
    assert_eq!(parent["origin"], "doors");
    assert_eq!(parent["arch_links"][0]["origin"], "jama");
    // a.xml sorts before z.xml, so aggregated testcase t1 takes origin "jama".
    assert_eq!(parent["ver_tests"][0]["origin"], "jama");
    assert_eq!(child["origin"], "workspace");
    assert_eq!(child["impl_links"][0]["origin"], "workspace");
    assert_eq!(child["ver_tests"][0]["origin"], "workspace");
}
