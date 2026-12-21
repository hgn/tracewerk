//! CLI acceptance tests for REQ-0006, REQ-0015, REQ-0027 and REQ-0031.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};
use tracewerk_core::model::Requirement;

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const LEAF: &str = "A000000000000003";
const MANIFEST: &str = r#"
[[sources]]
name = "requirements"
kind = "markdown"
root = "docs"
include = ["*.md"]

[[sources]]
name = "evidence"
kind = "text"
root = "src"
include = ["*.txt"]

[[sources]]
name = "testcases"
kind = "junit"
root = "reports"
include = ["*.xml"]
"#;

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "tracewerk-impact-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("workspace");
        Self(path)
    }

    fn reference() -> Self {
        let ws = Self::new();
        ws.write("tracewerk.toml", MANIFEST);
        ws.write(
            "docs/requirements.md",
            format!(
                "# TW:DEF:{LEAF} Leaf\nTW:REF:{CHILD}\n# TW:DEF:{CHILD} Child\nTW:REF:{PARENT}\n# TW:DEF:{PARENT} Parent\n"
            ),
        );
        ws.write(
            "src/evidence.txt",
            format!("TW:IMPL:{LEAF}\nTW:ARCH:{PARENT}\nTW:IMPL:{CHILD}\nTW:VER:{CHILD}\n"),
        );
        ws.write(
            "reports/run.xml",
            format!("<testsuite>\n<testcase classname=\"Suite\" name=\"TW_VER_{CHILD}\"/>\n</testsuite>\n"),
        );
        ws
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, content).expect("write fixture");
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.0.join(name)).expect("read fixture")
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .expect("run tracewerk");
        assert_eq!(
            output.status.code(),
            Some(code),
            "{args:?}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn req_0006_saved_intermediates_match_workspace_without_running_adapters() {
    let source = Workspace::reference();
    let saved = Workspace::new();
    let extracted = source.run(&["extract"], 0).stdout;
    saved.write("all.json", &extracted);
    let records: Value = serde_json::from_slice(&extracted).expect("extract JSON");
    let requirements = records["requirements"].as_array().expect("requirements");
    let parts = [
        json!({
            "schema_version": 1, "requirements": &requirements[1..],
            "links": [], "test_results": records["test_results"],
        }),
        json!({
            "schema_version": 1, "requirements": &requirements[..1],
            "links": records["links"], "test_results": [],
        }),
    ];
    saved.write("first.json", parts[0].to_string());
    saved.write("second.json", parts[1].to_string());

    for (command, code) in [(vec!["check"], 1), (vec!["impact", CHILD], 0)] {
        let mut args = command;
        args.extend(["--format", "json"]);
        let direct = source.run(&args, code);
        for paths in [
            vec!["--intermediate", "all.json"],
            vec![
                "--intermediate",
                "first.json",
                "--intermediate",
                "second.json",
            ],
            vec![
                "--intermediate",
                "second.json",
                "--intermediate",
                "first.json",
            ],
        ] {
            let from_file = saved.run(&[args.clone(), paths].concat(), code);
            assert_eq!(from_file.stdout, direct.stdout);
            assert_eq!(from_file.stderr, direct.stderr);
        }
    }

    saved.write(
        "gate.toml",
        "coverage_threshold = 1\ngate_mode = \"advisory\"\nsources = \"unused\"\n",
    );
    let options = ["--intermediate", "all.json", "--manifest", "gate.toml"];
    let check = saved.run(&[&["check"][..], &options].concat(), 0);
    assert!(String::from_utf8_lossy(&check.stderr).contains("W_COVERAGE_ADVISORY"));
    let impact = saved.run(&[&["impact", CHILD][..], &options].concat(), 0);
    assert!(impact.stderr.is_empty());
}

#[test]
fn req_0006_req_0031_duplicate_definitions_at_the_same_location_keep_reports_stable() {
    let saved = Workspace::new();
    let mut parent = Requirement::new(PARENT, "requirements.md", 1);
    parent.title = "First title".into();
    saved.write(
        "first.json",
        json!({
            "schema_version": 1,
            "requirements": [parent, Requirement::new(CHILD, "child.md", 1)],
            "links": [{
                "role": "REF", "target_id": PARENT, "source_id": CHILD,
                "file": "child.md", "line": 2,
            }],
            "test_results": [],
        })
        .to_string(),
    );
    parent.title = "Second title".into();
    saved.write(
        "second.json",
        json!({
            "schema_version": 1,
            "requirements": [parent],
            "links": [],
            "test_results": [],
        })
        .to_string(),
    );

    let orders = [["first.json", "second.json"], ["second.json", "first.json"]];
    for args in [
        &["check", "--format", "json"][..],
        &["impact", CHILD, "--format", "json"],
        &["impact", CHILD, "--format", "markdown"],
        &["impact", CHILD, "--format", "terminal"],
    ] {
        let [forward, reverse] = orders.map(|[first, second]| {
            let paths = ["--intermediate", first, "--intermediate", second];
            saved.run(&[args, &paths].concat(), 1)
        });
        assert!(String::from_utf8_lossy(&forward.stderr).contains("E_DUPLICATE_DEF"));
        assert_eq!(forward.stderr, reverse.stderr, "{args:?} stderr");
        assert_eq!(forward.stdout, reverse.stdout, "{args:?} stdout");
    }
}

#[test]
fn req_0006_intermediate_link_requires_source_id_even_when_null() {
    let saved = Workspace::new();
    let mut intermediate = json!({
        "schema_version": 1,
        "requirements": [
            Requirement::new(PARENT, "parent.md", 1),
            Requirement::new(CHILD, "child.md", 1),
        ],
        "links": [{
            "role": "REF", "target_id": PARENT, "source_id": null,
            "file": "child.md", "line": 2,
        }],
        "test_results": [],
    });
    saved.write("standalone.json", intermediate.to_string());

    intermediate["links"][0]
        .as_object_mut()
        .expect("link object")
        .remove("source_id");
    saved.write("missing.json", intermediate.to_string());

    for (command, valid_code) in [(&["check"][..], 1), (&["impact", CHILD][..], 0)] {
        let valid = saved.run(
            &[command, &["--intermediate", "standalone.json"]].concat(),
            valid_code,
        );
        assert!(!valid.stdout.is_empty());
        if valid_code == 1 {
            let stderr = String::from_utf8_lossy(&valid.stderr);
            assert!(
                stderr.contains("coverage 0.00% is below coverage_threshold 100.00%"),
                "{stderr}"
            );
        } else {
            assert!(valid.stderr.is_empty());
        }

        let invalid = saved.run(&[command, &["--intermediate", "missing.json"]].concat(), 2);
        let stderr = String::from_utf8_lossy(&invalid.stderr);
        assert!(invalid.stdout.is_empty());
        assert!(
            stderr.contains("E_PARSE: missing.json") && stderr.contains("source_id"),
            "{stderr}"
        );
    }
}

#[test]
fn req_0006_req_0015_input_errors_suppress_reports_and_outrank_violations() {
    let source = Workspace::reference();
    let saved = Workspace::new();
    let extracted = source.run(&["extract"], 0).stdout;
    saved.write("valid.json", &extracted);
    let mut invalid = json!({
        "schema_version": 2, "requirements": [], "links": [], "test_results": [],
    });
    let mut cases = vec![invalid.clone()];
    invalid["schema_version"] = json!(1);
    for key in ["schema_version", "requirements", "links", "test_results"] {
        let mut missing = invalid.clone();
        missing.as_object_mut().expect("input object").remove(key);
        cases.push(missing);
    }
    for case in cases {
        saved.write("bad.json", case.to_string());
        for command in [vec!["check"], vec!["impact", CHILD]] {
            let result = saved.run(
                &[
                    command.as_slice(),
                    &["--intermediate", "valid.json", "--intermediate", "bad.json"],
                ]
                .concat(),
                2,
            );
            assert!(result.stdout.is_empty());
            assert!(String::from_utf8_lossy(&result.stderr).contains("E_PARSE: bad.json"));
        }
    }

    for id in [
        "FFFFFFFFFFFFFFFF",
        "a000000000000002",
        "A00000000000000",
        "TW:DEF:A000000000000002",
        "-1",
    ] {
        let result = saved.run(&["impact", id, "--intermediate", "valid.json"], 2);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.stdout.is_empty());
        assert!(
            stderr.contains("E_UNKNOWN_ID") && stderr.contains(id),
            "{stderr}"
        );
    }

    let mut broken: Value = serde_json::from_slice(&extracted).expect("extract JSON");
    broken["links"].as_array_mut().expect("links").push(json!({
        "role": "IMPL", "target_id": "FFFFFFFFFFFFFFFF", "source_id": null,
        "file": "src/evidence.txt", "line": 5,
    }));
    saved.write("broken.json", broken.to_string());
    let violation = saved.run(&["impact", CHILD, "--intermediate", "broken.json"], 1);
    assert!(String::from_utf8_lossy(&violation.stderr).contains("E_UNRESOLVED_REF"));
    let input_error = saved.run(
        &[
            "impact",
            "FFFFFFFFFFFFFFFF",
            "--intermediate",
            "broken.json",
        ],
        2,
    );
    assert!(!String::from_utf8_lossy(&input_error.stderr).contains("E_UNRESOLVED_REF"));
}

#[test]
fn req_0031_reports_match_goldens_and_cannot_replace_inputs() {
    let ws = Workspace::reference();
    ws.write("graph.json", ws.run(&["extract"], 0).stdout);
    let names = [
        "docs/requirements.md",
        "src/evidence.txt",
        "reports/run.xml",
        "tracewerk.toml",
        "graph.json",
    ];
    let before = names.map(|name| ws.read(name));
    for (format, golden) in [
        (
            "json",
            include_bytes!("golden/impact_report.json").as_slice(),
        ),
        (
            "markdown",
            include_bytes!("golden/impact_report.md").as_slice(),
        ),
        (
            "terminal",
            include_bytes!("golden/impact_report.txt").as_slice(),
        ),
    ] {
        let args = ["impact", CHILD, CHILD, "--format", format];
        for _ in 0..2 {
            let result = ws.run(&args, 0);
            assert_eq!(
                result.stdout,
                golden,
                "{}",
                String::from_utf8_lossy(&result.stdout)
            );
            assert!(result.stderr.is_empty());
        }
        let result = ws.run(&[&args[..], &["--out", "report"]].concat(), 0);
        assert!(result.stdout.is_empty());
        assert_eq!(ws.read("report"), golden);
    }

    for args in [
        vec!["--out", "src/evidence.txt"],
        vec!["--out", "tracewerk.toml"],
        vec!["--intermediate", "graph.json", "--out", "graph.json"],
        vec!["--intermediate", "graph.json", "--out", "src/evidence.txt"],
    ] {
        let refused = ws.run(&[&["impact", CHILD][..], &args].concat(), 2);
        assert!(refused.stdout.is_empty());
        assert!(String::from_utf8_lossy(&refused.stderr).contains("E_IO"));
    }
    #[cfg(unix)]
    {
        fs::hard_link(ws.0.join("graph.json"), ws.0.join("alias")).expect("hard link");
        let refused = ws.run(
            &[
                "impact",
                CHILD,
                "--intermediate",
                "graph.json",
                "--out",
                "alias",
            ],
            2,
        );
        assert!(String::from_utf8_lossy(&refused.stderr).contains("E_IO"));
    }
    assert_eq!(names.map(|name| ws.read(name)), before);
}

// REQ-0006, REQ-0031
#[test]
fn req_0031_intermediate_from_parent_directory_refuses_output_over_a_described_source_file() {
    let ws = Workspace::reference();
    ws.write("build/in.json", ws.run(&["extract"], 0).stdout);
    let intermediate =
        ws.0.join("build/in.json")
            .canonicalize()
            .expect("absolute path");
    let source =
        ws.0.join("src/evidence.txt")
            .canonicalize()
            .expect("source");
    let before = ws.read("src/evidence.txt");
    let parent = ws.0.parent().expect("parent directory");
    let outside = Workspace::new();

    for directory in [parent, &outside.0] {
        let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(directory)
            .args(["impact", CHILD, "--intermediate"])
            .arg(&intermediate)
            .args(["--format", "json", "--out"])
            .arg(&source)
            .output()
            .expect("run tracewerk");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{}: {stderr}",
            directory.display()
        );
        assert!(output.stdout.is_empty());
        let diagnostic = format!("ERROR: E_IO: {}:", source.display());
        assert!(stderr.contains(&diagnostic), "{stderr}");
        assert_eq!(ws.read("src/evidence.txt"), before);
    }
}

// REQ-0006, REQ-0031
#[test]
fn req_0031_intermediate_from_build_directory_refuses_output_over_a_described_source_file() {
    let ws = Workspace::reference();
    ws.write("build/in.json", ws.run(&["extract"], 0).stdout);
    let source = ws.0.join("src/evidence.txt");
    let destination = source.canonicalize().expect("destination");
    let before = ws.read("src/evidence.txt");

    for remove_manifest in [false, true] {
        if remove_manifest {
            fs::remove_file(ws.0.join("tracewerk.toml")).expect("remove manifest");
        }
        let output = Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(ws.0.join("build"))
            .args([
                "impact",
                CHILD,
                "--intermediate",
                "in.json",
                "--format",
                "json",
                "--out",
                "../src/evidence.txt",
            ])
            .output()
            .expect("run tracewerk");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert!(output.stdout.is_empty());
        let diagnostic = format!("ERROR: E_IO: {}:", destination.display());
        assert!(stderr.contains(&diagnostic), "{stderr}");
        assert_eq!(ws.read("src/evidence.txt"), before);
    }
}
