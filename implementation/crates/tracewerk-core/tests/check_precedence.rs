//! Ticket tests for `check::check_workspace` and `check::check_intermediates`: exit-2
//! precedence (REQ-0014), rationale rule (REQ-0015) and orphan policies (REQ-0017).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::check::{
    CheckOutcome, GateSettings, check_intermediates, check_intermediates_in, check_workspace,
};
use tracewerk_core::error::{
    E_DUPLICATE_DEF, E_LONE_CR, E_MALFORMED_TOKEN, E_MISSING_RATIONALE, E_PARSE, E_UNRESOLVED_REF,
    E_UTF8, Level,
};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::manifest::parse_manifest;
use tracewerk_core::model::{Link, LinkRole, Requirement};

const PARENT: &str = "A000000000000001";
const UNKNOWN: &str = "FFFFFFFFFFFFFFFF";

struct Temp {
    root: PathBuf,
}

impl Temp {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-check-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create workspace");
        Temp { root }
    }

    fn write(&self, relative: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(&path, content).expect("write file");
        path
    }

    fn check_text_sources(&self) -> CheckOutcome {
        let text = "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = \"src\"\n\
                    include = [\"*.txt\"]\n";
        let manifest = parse_manifest(text, "tracewerk.toml").expect("manifest");
        check_workspace(&self.root, &manifest)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn codes(outcome: &CheckOutcome) -> Vec<&'static str> {
    outcome.diagnostics.iter().map(|d| d.code).collect()
}

fn def_graph(id: &str) -> IntermediateFile {
    IntermediateFile {
        requirements: vec![Requirement::new(id, "docs/r.md", 1)],
        ..IntermediateFile::new()
    }
}

fn json(file: &IntermediateFile) -> String {
    file.to_canonical_json()
}

#[test]
fn req_0014_input_errors_outrank_graph_violations() {
    let t = Temp::new();
    t.write("src/utf8.txt", b"\xff");
    t.write("src/cr.txt", b"line 1\rline 2\n");
    t.write(
        "src/violation.txt",
        format!("TW:BAD:{PARENT}\nTW:REF:{UNKNOWN}\n"),
    );
    let outcome = t.check_text_sources();
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), vec![E_LONE_CR, E_UTF8]);
    assert!(outcome.violations.is_empty() && outcome.intermediate.is_none());
}

#[test]
fn req_0014_malformed_intermediate_outranks_graph_violation() {
    let t = Temp::new();
    let mut graph = IntermediateFile::new();
    graph.links.push(Link {
        role: LinkRole::Ver,
        target_id: UNKNOWN.to_string(),
        source_id: None,
        file: "src/code.txt".to_string(),
        line: 2,
        origin: None,
    });
    let good = t.write("graph.json", json(&graph));
    let bad = t.write("bad.json", "{\"schema_version\": 1,\n");
    let outcome = check_intermediates(&[good, bad]);
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), vec![E_PARSE]);
    assert_eq!(
        outcome.diagnostics[0]
            .file
            .as_deref()
            .map(|f| f.ends_with("bad.json")),
        Some(true)
    );
}

#[test]
fn req_0014_intermediate_schema_version_and_missing_keys_are_parse_errors() {
    let t = Temp::new();
    let mut wrong = def_graph(PARENT);
    wrong.schema_version = 2;
    let paths = [
        t.write("v2.json", json(&wrong)),
        t.write(
            "nolinks.json",
            "{\"schema_version\": 1, \"requirements\": [], \"test_results\": []}",
        ),
        t.write("utf8.json", b"\xff"),
    ];
    for path in paths {
        let outcome = check_intermediates(std::slice::from_ref(&path));
        assert_eq!(outcome.exit_code, 2, "{path:?}");
        assert!(
            matches!(codes(&outcome)[..], [E_PARSE] | [E_UTF8]),
            "{path:?}"
        );
    }
}

/// REQ-0006, REQ-0014
#[test]
fn issue29_rejects_duplicate_intermediate_keys() {
    let t = Temp::new();
    let mut graph = IntermediateFile::new();
    graph.links.push(Link {
        role: LinkRole::Ver,
        target_id: UNKNOWN.to_string(),
        source_id: None,
        file: "src/code.txt".to_string(),
        line: 2,
        origin: None,
    });
    let good = t.write("graph.json", json(&graph));
    let nested = json(&def_graph(PARENT)).replace(
        r#""attributes": {}"#,
        r#""attributes": {"first": "value"}, "\u0061ttributes": {}"#,
    );
    for (name, text) in [
        (
            "version.json",
            r#"{"schema_version": 2, "schema_version": 1, "requirements": [], "links": [], "test_results": []}"#,
        ),
        ("attributes.json", nested.as_str()),
    ] {
        let bad = t.write(name, text);
        let outcome =
            check_intermediates_in(&t.root, &[good.clone(), bad], &GateSettings::default());
        assert_eq!(
            (outcome.exit_code, codes(&outcome)),
            (2, vec![E_PARSE]),
            "{name}"
        );
        assert_eq!(outcome.diagnostics[0].file.as_deref(), Some(name));
        assert!(outcome.violations.is_empty());
    }
}

#[test]
fn req_0017_duplicate_def_across_intermediate_files() {
    let t = Temp::new();
    let one = t.write("one.json", json(&def_graph(PARENT)));
    let mut second = def_graph(PARENT);
    second.requirements[0].file = "docs/other.md".to_string();
    let two = t.write("two.json", json(&second));
    let outcome = check_intermediates(&[one, two]);
    assert_eq!(outcome.exit_code, 1);
    assert_eq!(codes(&outcome), vec![E_DUPLICATE_DEF]);
}

#[test]
fn req_0015_waived_or_deprecated_blank_rationale_is_exit_2() {
    for status in ["waived", "deprecated"] {
        for rationale in ["", "rationale = \"\"\n", "rationale = \"  \"\n"] {
            let t = Temp::new();
            t.write("src/defs.txt", format!("TW:DEF:{PARENT}\n"));
            t.write(
                &format!(".tracewerk/policies/{PARENT}.toml"),
                format!("status = \"{status}\"\n{rationale}"),
            );
            let outcome = t.check_text_sources();
            assert_eq!(outcome.exit_code, 2, "{status} {rationale:?}");
            assert_eq!(codes(&outcome), vec![E_MISSING_RATIONALE]);
            assert!(outcome.diagnostics[0].message.contains(PARENT));
        }
    }
    let mut graph = def_graph(PARENT);
    graph.requirements[0].status = "waived".to_string();
    graph.requirements[0].rationale = " ".to_string();
    let t = Temp::new();
    let outcome = check_intermediates(&[t.write("g.json", json(&graph))]);
    assert_eq!(
        (outcome.exit_code, codes(&outcome)),
        (2, vec![E_MISSING_RATIONALE])
    );
}

#[test]
fn req_0017_orphan_policy_in_workspace_is_exit_1() {
    let t = Temp::new();
    t.write("src/defs.txt", format!("TW:DEF:{PARENT}\n"));
    let policy = format!(".tracewerk/policies/{UNKNOWN}.toml");
    t.write(&policy, "title = \"Orphan\"\n");
    let outcome = t.check_text_sources();
    assert_eq!(outcome.exit_code, 1);
    assert_eq!(codes(&outcome), vec![E_UNRESOLVED_REF]);
    assert_eq!(
        outcome.diagnostics[0].file.as_deref(),
        Some(policy.as_str())
    );
}

#[test]
fn req_0017_workspace_malformed_token_is_reported_once() {
    let t = Temp::new();
    t.write("src/code.txt", format!("TW:BAD:{PARENT}\n"));
    let outcome = t.check_text_sources();
    let errors: Vec<_> = outcome
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .map(|d| d.code)
        .collect();
    assert_eq!((outcome.exit_code, errors), (1, vec![E_MALFORMED_TOKEN]));
}

#[test]
fn issue5_rationale_error_is_collected_with_other_workspace_input_errors() {
    let t = Temp::new();
    t.write("src/defs.txt", format!("TW:DEF:{PARENT}\n"));
    t.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "status = \"waived\"\n",
    );
    t.write("src/utf8.txt", b"\xff");
    let outcome = t.check_text_sources();
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), vec![E_MISSING_RATIONALE, E_UTF8]);
}

#[test]
fn issue5_failed_policy_file_does_not_cause_false_rationale_error() {
    let t = Temp::new();
    t.write("src/defs.txt", format!("TW:DEF:{PARENT}\n"));
    t.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "status = \"waived\"\nrationale = [\n",
    );
    let outcome = t.check_text_sources();
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), vec![E_PARSE]);
}

#[test]
fn issue5_rationale_error_is_collected_with_intermediate_load_errors() {
    let t = Temp::new();
    let mut graph = def_graph(PARENT);
    graph.requirements[0].status = "deprecated".to_string();
    let good = t.write("g.json", json(&graph));
    let bad = t.write("bad.json", "{");
    let outcome = check_intermediates(&[good, bad]);
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), vec![E_MISSING_RATIONALE, E_PARSE]);
}

#[test]
fn issue5_intermediate_lone_cr_is_e_lone_cr_exit_2() {
    let t = Temp::new();
    let text = json(&def_graph(PARENT)).replace('\n', "\r");
    let outcome = check_intermediates(&[t.write("cr.json", text)]);
    assert_eq!((outcome.exit_code, codes(&outcome)), (2, vec![E_LONE_CR]));
    assert_eq!(outcome.diagnostics[0].line, Some(1));
    // CRLF stays valid.
    let ok = json(&def_graph(PARENT)).replace('\n', "\r\n");
    // The default strict gate fails this uncovered graph, but never as an input error.
    let crlf = check_intermediates(&[t.write("crlf.json", ok)]);
    assert_ne!(crlf.exit_code, 2);
    assert!(!codes(&crlf).contains(&E_LONE_CR));
}

#[test]
fn issue5_intermediate_requires_named_keys_and_object_records() {
    let t = Temp::new();
    let bad = [
        "[1, [], [], []]",
        "{\"schema_version\": 1, \"requirements\": [], \"links\": [], \"test_results\": 3}",
        "{\"schema_version\": 1, \"requirements\": [[\"A\"]], \"links\": [], \"test_results\": []}",
        "{\"requirements\": [], \"links\": [], \"test_results\": []}",
        "\"text\"",
    ];
    for (n, text) in bad.into_iter().enumerate() {
        let path = t.write(&format!("bad{n}.json"), text);
        let outcome = check_intermediates(&[path]);
        assert_eq!(
            (outcome.exit_code, codes(&outcome)),
            (2, vec![E_PARSE]),
            "{text}"
        );
    }
}
