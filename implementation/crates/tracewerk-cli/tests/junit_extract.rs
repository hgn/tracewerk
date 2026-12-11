//! Ticket tests for `tracewerk extract` on JUnit reports. Runs the real binary.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const OTHER: &str = "A000000000000003";

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(include: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-cli-junit-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create workspace");
        let manifest = format!(
            "[[sources]]\nname = \"j\"\nkind = \"junit\"\nroot = \"reports\"\n\
             include = [\"{include}\"]\n"
        );
        fs::write(root.join("tracewerk.toml"), manifest).expect("write manifest");
        Workspace { root }
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(path, content).expect("write file");
    }

    fn extract(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tracewerk"))
            .current_dir(&self.root)
            .arg("extract")
            .output()
            .expect("run tracewerk")
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

fn case(
    classname: &str,
    name: &str,
    outcome: &str,
    ids: &[&str],
    file: &str,
    line: u32,
) -> serde_json::Value {
    serde_json::json!({
        "classname": classname, "name": name, "outcome": outcome,
        "target_ids": ids, "file": file, "line": line,
    })
}

/// REQ-0004
#[test]
fn req_0004_extract_nested_and_single_suites_matches_component_fixture() {
    let ws = Workspace::new("*.xml");
    let name = format!("pass_TW_VER_{CHILD}");
    ws.write(
        "reports/nested.xml",
        &format!(
            "<testsuites>\n<testsuites><testsuite>\n\
             <testcase classname=\"b\" name=\"{name}\"><properties>\
             <property name=\"TW:VER:{PARENT}\" value=\"TW:VER:{CHILD}\"/>\
             </properties></testcase>\n\
             <testcase classname=\"a\" name=\"skipped\"><skipped/><system-out>\
             TW:VER:{OTHER}</system-out></testcase>\n\
             <testcase classname=\"a\" name=\"failed\"><failure/><properties>\
             <property name=\"verification\" value=\"TW:VER:{PARENT}\"/>\
             </properties></testcase>\n\
             </testsuite></testsuites>\n</testsuites>\n"
        ),
    );
    ws.write(
        "reports/single.xml",
        &format!(
            "<testsuite>\n<testcase name=\"errored\"><error/><system-out>TW:VER:{CHILD}\
             </system-out></testcase>\n</testsuite>\n"
        ),
    );
    let output = ws.extract();
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let data = json(&output);
    assert_eq!(
        data["test_results"],
        serde_json::json!([
            case("", "errored", "errored", &[CHILD], "reports/single.xml", 2),
            case("a", "failed", "failed", &[PARENT], "reports/nested.xml", 5),
            case("a", "skipped", "skipped", &[OTHER], "reports/nested.xml", 4),
            case(
                "b",
                &name,
                "passed",
                &[PARENT, CHILD],
                "reports/nested.xml",
                3
            ),
        ])
    );
    assert_eq!(data["malformed_tokens"], serde_json::json!([]));
    assert_eq!(data["links"], serde_json::json!([]));
}

/// REQ-0016
#[test]
fn req_0016_extract_missing_root_zero_matches_empty_suite_print_warning_on_stderr_exit_0() {
    // Missing root.
    let ws = Workspace::new("*.xml");
    let output = ws.extract();
    assert_warned(&output, "reports");
    // Zero glob matches.
    ws.write("reports/ignored.txt", "x");
    assert_warned(&ws.extract(), "reports");
    // Well-formed report with zero testcases.
    ws.write("reports/empty.xml", "<testsuite/>");
    assert_warned(&ws.extract(), "reports/empty.xml");
}

fn assert_warned(output: &Output, file: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 1, "{stderr}");
    assert!(
        lines[0].starts_with(&format!("WARNING: W_JUNIT_EMPTY: {file}: ")),
        "{stderr}"
    );
    let data = json(output);
    assert_eq!(data["test_results"], serde_json::json!([]));
    assert_eq!(data["warnings"][0]["code"], "W_JUNIT_EMPTY");
    assert_eq!(data["warnings"][0]["file"], file);
}

/// REQ-0004
#[test]
fn req_0004_extract_zero_byte_xml_exits_2_with_e_parse() {
    let ws = Workspace::new("*.xml");
    ws.write("reports/zero.xml", "");
    let output = ws.extract();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("ERROR: E_PARSE: reports/zero.xml"),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
}
