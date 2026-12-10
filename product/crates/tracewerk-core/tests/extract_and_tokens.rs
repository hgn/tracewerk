//! Ticket tests for the workspace-tracer-text-extract slice. Public API only.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use tracewerk_core::adapters::text::extract_text;
use tracewerk_core::extract::{ExtractOutcome, extract_workspace};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::manifest::{GateMode, Manifest, SourceKind, load_manifest, parse_manifest};
use tracewerk_core::model::LinkRole;
use tracewerk_core::tokens::{TokenMatch, scan_line};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const ROLES: [(&str, LinkRole); 5] = [
    ("DEF", LinkRole::Def),
    ("REF", LinkRole::Ref),
    ("ARCH", LinkRole::Arch),
    ("IMPL", LinkRole::Impl),
    ("VER", LinkRole::Ver),
];

fn valid(role: LinkRole, id: &str) -> TokenMatch {
    TokenMatch::Valid { role, id: id.to_string() }
}

fn malformed(raw: &str) -> TokenMatch {
    TokenMatch::Malformed { raw: raw.to_string() }
}

struct TempDir {
    root: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-core-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("ws")).expect("create workspace");
        TempDir { root }
    }

    fn ws(&self) -> PathBuf {
        self.root.join("ws")
    }

    fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parents");
        fs::write(path, content).expect("write file");
    }

    fn symlink(&self, link: &str, target: &str) {
        let path = self.root.join(link);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parents");
        std::os::unix::fs::symlink(target, path).expect("create symlink");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn manifest(root: &str, include: &str, exclude: &[&str]) -> Manifest {
    let excludes: Vec<String> = exclude.iter().map(|item| format!("{item:?}")).collect();
    let text = format!(
        "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = {root:?}\ninclude = [{include:?}]\n\
         exclude = [{}]\n",
        excludes.join(", ")
    );
    parse_manifest(&text, "tracewerk.toml").expect("valid manifest")
}

fn codes(outcome: &ExtractOutcome) -> Vec<(&'static str, Option<String>)> {
    outcome.diagnostics.iter().map(|d| (d.code, d.file.clone())).collect()
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut found = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).expect("read dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let mtime = fs::metadata(&path).and_then(|m| m.modified()).expect("mtime");
                found.insert(path.clone(), (fs::read(&path).expect("read"), mtime));
            }
        }
    }
    found
}

/// `serde_json::Value` sorts keys, so key order is checked on the raw text.
fn assert_key_order(text: &str, keys: &[&str]) {
    let mut from = 0;
    for key in keys {
        let found = text[from..].find(&format!("\"{key}\":"));
        assert!(found.is_some(), "key {key} missing or out of order in {text}");
        from += found.unwrap_or(0) + key.len();
    }
}

fn section<'a>(json: &'a str, start: &str, end: &str) -> &'a str {
    let from = json.find(&format!("\"{start}\":")).expect("section start");
    let to = json.find(&format!("\"{end}\":")).expect("section end");
    &json[from..to]
}

/// REQ-0010
#[test]
fn req_0010_colon_tokens_accept_all_five_roles() {
    for (name, role) in ROLES {
        let token = format!("TW:{name}:{PARENT}");
        let expected = vec![valid(role, PARENT)];
        assert_eq!(scan_line(&token), expected, "bare {name}");
        assert_eq!(scan_line(&format!("see ({token}), ok")), expected, "wrapped {name}");
        assert_eq!(scan_line(&format!("x {token}")), expected, "end of line {name}");
    }
}

/// REQ-0010
#[test]
fn req_0010_underscore_tokens_accept_all_five_roles_and_leading_underscore() {
    for (name, role) in ROLES {
        let expected = vec![valid(role, PARENT)];
        assert_eq!(scan_line(&format!("TW_{name}_{PARENT}")), expected, "plain {name}");
        assert_eq!(scan_line(&format!("_TW_{name}_{PARENT}")), expected, "leading _ {name}");
        assert_eq!(
            scan_line(&format!("fn test_TW_{name}_{PARENT}_passes() {{}}")),
            expected,
            "embedded {name}"
        );
    }
}

/// REQ-0010
#[test]
fn req_0010_malformed_colon_tokens_are_flagged_with_exact_raw() {
    for raw in [
        format!("TW:BAD:{PARENT}"),
        "TW:VER:short".to_string(),
        format!("TW:def:{PARENT}"),
        format!("TW:DEF:{}", PARENT.to_lowercase()),
        format!("TW:DEF:{PARENT}0"),
    ] {
        assert_eq!(scan_line(&format!("a {raw} b")), vec![malformed(&raw)], "{raw}");
    }
}

/// REQ-0010
#[test]
fn req_0010_truncated_known_role_underscore_tokens_are_flagged() {
    assert_eq!(scan_line("TW_IMPL_short"), vec![malformed("TW_IMPL_short")]);
    assert_eq!(scan_line("call TW_VER_ now"), vec![malformed("TW_VER_")]);
    assert_eq!(
        scan_line("TW_DEF_A00000000000000"),
        vec![malformed("TW_DEF_A00000000000000")]
    );
}

/// REQ-0010
#[test]
fn req_0010_unrelated_macros_and_unbounded_text_are_ignored() {
    for text in [
        "TW_TIMEOUT".to_string(),
        "TW_STATUS".to_string(),
        "TW_DEFAULT".to_string(),
        format!("XTW:DEF:{PARENT}"),
        format!("ATW_VER_{PARENT}"),
        "TW:".to_string(),
        "plain prose with TW alone".to_string(),
        String::new(),
    ] {
        assert_eq!(scan_line(&text), Vec::<TokenMatch>::new(), "{text:?}");
    }
}

/// REQ-0010
#[test]
fn req_0010_multiple_tokens_on_one_line_keep_column_order() {
    let line = format!("TW_TIMEOUT TW:BAD:{PARENT} TW:IMPL:{CHILD}");
    assert_eq!(
        scan_line(&line),
        vec![malformed(&format!("TW:BAD:{PARENT}")), valid(LinkRole::Impl, CHILD)]
    );
}

/// REQ-0011
#[test]
fn req_0011_manifest_defaults() {
    let text = "[[sources]]\nname = \"a\"\nkind = \"text\"\nroot = \"src\"\ninclude = [\"**/*\"]\n";
    let manifest = parse_manifest(text, "tracewerk.toml").expect("valid");
    assert_eq!(manifest.coverage_threshold, 100.0);
    assert_eq!(manifest.gate_mode, GateMode::Strict);
    assert_eq!(manifest.policies_dir, ".tracewerk/policies");
    assert_eq!(manifest.sources.len(), 1);
    assert!(manifest.sources[0].exclude.is_empty());
}

/// REQ-0011
#[test]
fn req_0011_manifest_explicit_settings_and_all_source_kinds() {
    let mut text = String::from(
        "coverage_threshold = 25.5\ngate_mode = \"advisory\"\npolicies_dir = \"métadata\"\n",
    );
    for kind in ["markdown", "yaml", "text", "junit"] {
        text.push_str(&format!(
            "[[sources]]\nname = \"n-{kind}\"\nkind = \"{kind}\"\nroot = \"r\"\n\
             include = [\"*.x\"]\nexclude = [\"**/skip/**\"]\n"
        ));
    }
    let manifest = parse_manifest(&text, "tracewerk.toml").expect("valid");
    assert_eq!(manifest.coverage_threshold, 25.5);
    assert_eq!(manifest.gate_mode, GateMode::Advisory);
    assert_eq!(manifest.policies_dir, "métadata");
    let kinds: Vec<SourceKind> = manifest.sources.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [SourceKind::Markdown, SourceKind::Yaml, SourceKind::Text, SourceKind::Junit]
    );
    assert_eq!(manifest.sources[3].name, "n-junit");
    assert_eq!(manifest.sources[0].include, ["*.x"]);
    assert_eq!(manifest.sources[0].exclude, ["**/skip/**"]);
}

/// REQ-0011
#[test]
fn req_0011_invalid_or_missing_manifest_is_e_manifest() {
    let source = "[[sources]]\nname = \"a\"\nkind = \"text\"\nroot = \"s\"\ninclude = []\n";
    let bad = [
        "this is = not [ toml".to_string(),
        format!("coverage_threshold = -0.01\n{source}"),
        format!("coverage_threshold = 100.01\n{source}"),
        format!("gate_mode = \"optional\"\n{source}"),
        source.replace("text", "binary"),
    ];
    for text in bad {
        let error = parse_manifest(&text, "tracewerk.toml").expect_err(&text);
        assert_eq!(error.code, "E_MANIFEST", "{text}");
        assert_eq!(error.file.as_deref(), Some("tracewerk.toml"), "{text}");
    }
    let temp = TempDir::new();
    let missing = temp.ws().join("tracewerk.toml");
    let error = load_manifest(&missing).expect_err("missing manifest");
    assert_eq!(error.code, "E_MANIFEST");
    assert!(error.file.is_some());
}

/// REQ-0005
#[test]
fn req_0005_glob_selection_skips_excluded_and_unmatched_files() {
    let temp = TempDir::new();
    temp.write("ws/src/nested/matched.txt", format!("TW:DEF:{PARENT}\n"));
    temp.write("ws/src/skip/excluded.txt", [0xffu8]);
    temp.write("ws/src/nested/not-included.bin", [0xffu8]);
    temp.write("ws/src/skip/would-match.txt", format!("TW:DEF:{CHILD}\n"));
    temp.write("ws/outside.txt", [0xffu8]);
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &["**/skip/**"]));
    assert_eq!(outcome.exit_code, 0);
    assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
    let file = outcome.intermediate.expect("intermediate");
    let found: Vec<_> =
        file.requirements.iter().map(|r| (r.id.as_str(), r.file.as_str())).collect();
    assert_eq!(found, [(PARENT, "src/nested/matched.txt")]);
}

/// REQ-0005
#[test]
fn req_0005_included_invalid_utf8_file_is_e_utf8() {
    let temp = TempDir::new();
    temp.write("ws/src/bad.txt", [0xffu8]);
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), [("E_UTF8", Some("src/bad.txt".to_string()))]);
    assert!(outcome.intermediate.is_none());
}

/// REQ-0005
#[test]
fn req_0005_root_outside_workspace_is_e_workspace_escape() {
    let temp = TempDir::new();
    temp.write("external/outside.txt", format!("TW:DEF:{PARENT}\n"));
    let outcome = extract_workspace(&temp.ws(), &manifest("../external", "*.txt", &[]));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), [("E_WORKSPACE_ESCAPE", Some("../external".to_string()))]);
    assert!(outcome.intermediate.is_none());
}

/// REQ-0005
#[test]
fn req_0005_escaping_file_symlink_is_e_workspace_escape() {
    let temp = TempDir::new();
    temp.write("ws/src/violation.txt", format!("TW:BAD:{PARENT}\n"));
    temp.write("external.txt", "");
    temp.symlink("ws/src/alias.txt", "../../external.txt");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), [("E_WORKSPACE_ESCAPE", Some("src/alias.txt".to_string()))]);
    assert!(outcome.intermediate.is_none());
}

/// REQ-0005
#[test]
fn req_0005_symlink_loops_are_e_symlink_loop() {
    let temp = TempDir::new();
    temp.write("ws/src/violation.txt", format!("TW:BAD:{PARENT}\n"));
    temp.symlink("ws/src/alias.txt", "alias.txt");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), [("E_SYMLINK_LOOP", Some("src/alias.txt".to_string()))]);

    let temp = TempDir::new();
    temp.write("ws/src/violation.txt", format!("TW:BAD:{PARENT}\n"));
    temp.symlink("ws/src/loop", "..");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), [("E_SYMLINK_LOOP", Some("src/loop".to_string()))]);
    assert!(outcome.intermediate.is_none());
}

/// REQ-0005
#[test]
fn req_0005_in_workspace_symlink_is_followed() {
    let temp = TempDir::new();
    temp.write("ws/docs/real.txt", format!("TW:DEF:{PARENT}\n"));
    temp.symlink("ws/src/alias.txt", "../docs/real.txt");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    assert!(outcome.diagnostics.is_empty());
    let file = outcome.intermediate.expect("intermediate");
    let found: Vec<_> = file.requirements.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(found, ["src/alias.txt"]);
}

/// REQ-0003
#[test]
fn req_0003_text_adapter_extracts_all_roles_with_lines() {
    let content = format!(
        "TW:DEF:{PARENT}\n\nTW:REF:{PARENT}\nTW_ARCH_{PARENT}\nTW:IMPL:{PARENT}\n\
         _TW_VER_{PARENT}\nTW_TIMEOUT TW:BAD:{PARENT}\nTW_IMPL_short\n"
    );
    let found = extract_text("src/deep/source.txt", &content);
    assert_eq!(found.requirements.len(), 1);
    let req = &found.requirements[0];
    assert_eq!((req.id.as_str(), req.title.as_str(), req.description.as_str()), (PARENT, "", ""));
    assert_eq!((req.status.as_str(), req.coverage_rule.as_str()), ("active", "all"));
    assert_eq!((req.file.as_str(), req.line), ("src/deep/source.txt", 1));
    assert!(req.rationale.is_empty() && req.note.is_empty() && req.attributes.is_empty());

    let links: Vec<_> = found
        .links
        .iter()
        .filter(|l| l.role != LinkRole::Def)
        .map(|l| (l.role, l.target_id.as_str(), l.line, l.source_id.clone(), l.file.as_str()))
        .collect();
    let file = "src/deep/source.txt";
    assert_eq!(
        links,
        [
            (LinkRole::Ref, PARENT, 3, None, file),
            (LinkRole::Arch, PARENT, 4, None, file),
            (LinkRole::Impl, PARENT, 5, None, file),
            (LinkRole::Ver, PARENT, 6, None, file),
        ]
    );
    let bad: Vec<_> = found.malformed_tokens.iter().map(|m| (m.raw.clone(), m.line)).collect();
    assert_eq!(
        bad,
        [(format!("TW:BAD:{PARENT}"), 7), ("TW_IMPL_short".to_string(), 8)]
    );
}

/// REQ-0003
#[test]
fn req_0003_crlf_lines_keep_one_based_numbers() {
    let found = extract_text("a.txt", &format!("x\r\nTW:DEF:{PARENT}\r\n"));
    assert_eq!(found.requirements.len(), 1);
    assert_eq!(found.requirements[0].line, 2);
    assert_eq!(found.requirements[0].id, PARENT);
}

/// REQ-0003
#[test]
fn req_0003_extract_workspace_is_non_intrusive_and_deterministic() {
    let temp = TempDir::new();
    temp.write("ws/src/deep/source.txt", format!("TW:DEF:{PARENT}\nTW:BAD:{PARENT}\n"));
    temp.write("ws/src/empty.txt", "");
    let before = snapshot(&temp.ws());
    let manifest = manifest("src", "**/*.txt", &[]);
    let first = extract_workspace(&temp.ws(), &manifest);
    let second = extract_workspace(&temp.ws(), &manifest);
    assert_eq!(first.exit_code, 1);
    assert_eq!(codes(&first), [("E_MALFORMED_TOKEN", Some("src/deep/source.txt".to_string()))]);
    assert_eq!(first.diagnostics[0].line, Some(2));
    let first_json = first.intermediate.expect("intermediate").to_canonical_json();
    let second_json = second.intermediate.expect("intermediate").to_canonical_json();
    assert_eq!(first_json, second_json);
    assert_eq!(snapshot(&temp.ws()), before);
}

/// REQ-0003 REQ-0028
#[test]
fn req_0003_canonical_schema_version_1_json() {
    let temp = TempDir::new();
    temp.write(
        "ws/src/defs.txt",
        format!("TW:DEF:{CHILD}\nTW:DEF:{PARENT}\nTW:REF:{PARENT}\nTW:BAD:{PARENT}\n"),
    );
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "*.txt", &[]));
    let json = outcome.intermediate.expect("intermediate").to_canonical_json();
    assert!(json.ends_with("}\n"));
    assert!(!json.contains(temp.root.to_str().expect("utf-8 path")));
    assert!(!json.contains('\\'));

    let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    let object = value.as_object().expect("object");
    assert_key_order(
        &json,
        &[
            "schema_version", "requirements", "links", "test_results", "malformed_tokens",
            "warnings",
        ],
    );
    assert_eq!(object["schema_version"], 1);
    assert_eq!(object["test_results"], serde_json::json!([]));
    assert_eq!(object["warnings"], serde_json::json!([]));

    let requirements = object["requirements"].as_array().expect("array");
    let ids: Vec<_> = requirements.iter().map(|r| r["id"].as_str().expect("id")).collect();
    assert_eq!(ids, [PARENT, CHILD]);
    assert_key_order(
        section(&json, "requirements", "links"),
        &[
            "id", "title", "description", "status", "rationale", "coverage_rule", "note",
            "attributes", "file", "line",
        ],
    );
    assert_eq!(requirements[0]["attributes"], serde_json::json!({}));
    assert_eq!(requirements[0]["file"], "src/defs.txt");
    assert_eq!(requirements[0]["line"], 2);

    let links = object["links"].as_array().expect("array");
    assert_key_order(
        section(&json, "links", "test_results"),
        &["role", "target_id", "source_id", "file", "line"],
    );
    let refs: Vec<_> = links.iter().filter(|l| l["role"] == "REF").collect();
    assert_eq!(refs.len(), 1);
    assert!(refs[0]["source_id"].is_null());
    assert_key_order(section(&json, "malformed_tokens", "warnings"), &["raw", "file", "line"]);
}

/// REQ-0028
#[test]
fn req_0028_core_operations_run_in_memory_through_public_api() {
    assert_eq!(scan_line(&format!("TW:DEF:{PARENT}")), [valid(LinkRole::Def, PARENT)]);
    let parsed = parse_manifest("", "tracewerk.toml").expect("empty manifest is valid");
    assert!(parsed.sources.is_empty());
    let found = extract_text("mem.txt", &format!("TW:DEF:{CHILD}\nTW:DEF:{PARENT}\n"));
    let mut file = IntermediateFile::new();
    file.requirements.extend(found.requirements);
    file.links.extend(found.links);
    file.canonicalize();
    let ids: Vec<_> = file.requirements.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, [PARENT, CHILD]);
    let json = file.to_canonical_json();
    assert!(json.starts_with("{\n  \"schema_version\": 1,"));
}
