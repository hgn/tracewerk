//! Ticket tests for the markdown-yaml-and-policy-merge slice. Public API only.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::adapters::Extraction;
use tracewerk_core::adapters::markdown::extract_markdown;
use tracewerk_core::adapters::yaml::extract_yaml;
use tracewerk_core::error::{Diagnostic, E_MALFORMED_TOKEN, E_PARSE, E_POLICY_CONFLICT};
use tracewerk_core::extract::{ExtractOutcome, extract_workspace};
use tracewerk_core::manifest::{Manifest, parse_manifest};
use tracewerk_core::model::{Link, LinkRole};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const OTHER: &str = "A000000000000003";

struct TempDir {
    root: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-core-adapters-{}-{}",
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

    fn write(&self, relative: &str, content: &str) {
        let path = self.ws().join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parents");
        fs::write(path, content).expect("write file");
    }

    fn run(&self, manifest: &Manifest) -> ExtractOutcome {
        extract_workspace(&self.ws(), manifest)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn manifest(kinds: &[(&str, &str)]) -> Manifest {
    let mut text = String::new();
    for (kind, include) in kinds {
        text.push_str(&format!(
            "[[sources]]\nname = \"{kind}\"\nkind = \"{kind}\"\nroot = \".\"\ninclude = [\"{include}\"]\n"
        ));
    }
    parse_manifest(&text, "tracewerk.toml").expect("valid manifest")
}

fn link(
    role: LinkRole,
    target: &str,
    source: Option<&str>,
    line: u32,
) -> (LinkRole, String, Option<String>, u32) {
    (role, target.to_string(), source.map(str::to_string), line)
}

fn non_def(links: &[Link]) -> Vec<(LinkRole, String, Option<String>, u32)> {
    let mut found: Vec<_> = links
        .iter()
        .filter(|l| l.role != LinkRole::Def)
        .map(|l| (l.role, l.target_id.clone(), l.source_id.clone(), l.line))
        .collect();
    found.sort();
    found
}

fn expect_parse(result: Result<Extraction, Vec<Diagnostic>>, file: &str) -> Vec<Diagnostic> {
    let errors = result.expect_err("must fail");
    assert!(!errors.is_empty());
    for error in &errors {
        assert_eq!(error.code, E_PARSE, "{error}");
        assert_eq!(error.file.as_deref(), Some(file));
    }
    errors
}

const MARKDOWN_LINKS: &str = "# TW:DEF:A000000000000001 Parent\n\
# TW:DEF:A000000000000002 Child\n\
## Lower heading\n\
TW:REF:A000000000000001\n\
TW:ARCH:A000000000000002\n\
TW:IMPL:A000000000000002\n\
TW:VER:A000000000000002\n\
# Same-level heading\n\
TW:REF:A000000000000002\n\
TW:BAD:A000000000000001\n";

/// REQ-0001
#[test]
fn req_0001_markdown_metadata_and_crlf_description() {
    let content = format!(
        "# TW:DEF:{PARENT} Entr\u{e9}e\r\nstatus: waived\r\nrationale: R\r\ncoverage: any\r\n\
         note: N\r\nattr.zone: edge\r\nattr.owner: ops\r\nFirst paragraph.\r\nSecond line."
    );
    let found = extract_markdown("docs/r.md", &content).expect("valid");
    assert_eq!(found.requirements.len(), 1);
    let r = &found.requirements[0];
    assert_eq!((r.id.as_str(), r.title.as_str()), (PARENT, "Entr\u{e9}e"));
    assert_eq!(r.description, "First paragraph.\nSecond line.");
    assert_eq!(
        (r.status.as_str(), r.coverage_rule.as_str()),
        ("waived", "any")
    );
    assert_eq!((r.rationale.as_str(), r.note.as_str()), ("R", "N"));
    let attributes: BTreeMap<String, String> = [("owner", "ops"), ("zone", "edge")]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(r.attributes, attributes);
    assert_eq!((r.file.as_str(), r.line), ("docs/r.md", 1));
    assert_eq!(found.declared.len(), 2);
}

/// REQ-0001
#[test]
fn req_0001_markdown_block_boundary_and_link_roles() {
    let found = extract_markdown("docs/links.md", MARKDOWN_LINKS).expect("valid");
    let ids: Vec<_> = found
        .requirements
        .iter()
        .map(|r| (r.id.as_str(), r.line))
        .collect();
    assert_eq!(ids, [(PARENT, 1), (CHILD, 2)]);
    assert_eq!(
        non_def(&found.links),
        [
            link(LinkRole::Arch, CHILD, None, 5),
            link(LinkRole::Impl, CHILD, None, 6),
            link(LinkRole::Ref, PARENT, Some(CHILD), 4),
            link(LinkRole::Ref, CHILD, None, 9),
            link(LinkRole::Ver, CHILD, None, 7),
        ]
    );
    let defs: Vec<_> = found
        .links
        .iter()
        .filter(|l| l.role == LinkRole::Def)
        .collect();
    assert_eq!(defs.len(), 2);
    assert!(defs.iter().all(|l| l.source_id.is_none()));
    assert_eq!(found.malformed_tokens.len(), 1);
    assert_eq!(found.malformed_tokens[0].raw, format!("TW:BAD:{PARENT}"));
    assert_eq!(found.malformed_tokens[0].line, 10);
}

/// REQ-0001
#[test]
fn req_0001_markdown_titleless_heading_and_empty_file() {
    let found = extract_markdown("a.md", &format!("###### TW:DEF:{PARENT}")).expect("valid");
    assert_eq!(found.requirements.len(), 1);
    assert_eq!(found.requirements[0].title, "");
    assert_eq!(found.requirements[0].description, "");
    assert_eq!(found.requirements[0].line, 1);
    assert_eq!(
        extract_markdown("a.md", "").expect("valid"),
        Extraction::default()
    );
}

/// REQ-0001
#[test]
fn req_0001_markdown_invalid_enum_and_duplicate_key_are_e_parse() {
    for (body, line) in [
        ("status: pending", 2),
        ("coverage: some", 2),
        ("note: a\nnote: b", 3),
        ("attr.owner: a\nattr.owner: b", 3),
    ] {
        let content = format!("# TW:DEF:{PARENT} T\n{body}\n");
        let errors = expect_parse(extract_markdown("docs/bad.md", &content), "docs/bad.md");
        assert_eq!(errors[0].line, Some(line), "{body}");

        let dir = TempDir::new();
        dir.write("docs/bad.md", &content);
        let outcome = dir.run(&manifest(&[("markdown", "docs/*.md")]));
        assert_eq!(outcome.exit_code, 2, "{body}");
        assert!(outcome.intermediate.is_none());
        assert_eq!(outcome.diagnostics[0].code, E_PARSE);
    }
}

const YAML_MAPPING: &str = "requirements:\n\
\x20 - id: TW:DEF:A000000000000002\n\
\x20   title: Child\n\
\x20   description: |-\n\
\x20     First line.\n\
\x20     Second line.\n\
\x20   refines:\n\
\x20     - TW:REF:A000000000000001\n\
\x20     - A000000000000003\n\
\x20   status: waived\n\
\x20   rationale: Manual evidence\n\
\x20   coverage: any\n\
\x20   note: |-\n\
\x20     TW:ARCH:A000000000000002\n\
\x20     TW:IMPL:A000000000000002\n\
\x20     TW:VER:A000000000000002\n\
\x20   attributes:\n\
\x20     z: \"last\"\n\
\x20     a: \"first\"\n";

/// REQ-0002
#[test]
fn req_0002_yaml_mapping_and_root_sequence() {
    let found = extract_yaml("specs/m.yaml", YAML_MAPPING).expect("valid");
    assert_eq!(found.requirements.len(), 1);
    let r = &found.requirements[0];
    assert_eq!(
        (r.id.as_str(), r.title.as_str(), r.line),
        (CHILD, "Child", 2)
    );
    assert_eq!(r.description, "First line.\nSecond line.");
    assert_eq!(
        r.note,
        format!("TW:ARCH:{CHILD}\nTW:IMPL:{CHILD}\nTW:VER:{CHILD}")
    );
    assert_eq!(
        (r.status.as_str(), r.coverage_rule.as_str()),
        ("waived", "any")
    );
    assert_eq!(r.rationale, "Manual evidence");
    let keys: Vec<_> = r
        .attributes
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(keys, [("a", "first"), ("z", "last")]);
    assert_eq!(
        non_def(&found.links),
        [
            link(LinkRole::Arch, CHILD, None, 14),
            link(LinkRole::Impl, CHILD, None, 15),
            link(LinkRole::Ref, PARENT, Some(CHILD), 8),
            link(LinkRole::Ref, OTHER, Some(CHILD), 9),
            link(LinkRole::Ver, CHILD, None, 16),
        ]
    );
    let sequence = format!("- id: {PARENT}\n  title: Parent\n- id: {OTHER}\n  title: Other\n");
    let found = extract_yaml("specs/s.yaml", &sequence).expect("valid");
    let ids: Vec<_> = found
        .requirements
        .iter()
        .map(|r| (r.id.as_str(), r.line))
        .collect();
    assert_eq!(ids, [(PARENT, 1), (OTHER, 3)]);
}

/// REQ-0002
#[test]
fn req_0002_yaml_empty_list() {
    let found = extract_yaml("e.yaml", "requirements: []\n").expect("valid");
    assert_eq!(found, Extraction::default());
}

/// REQ-0002
#[test]
fn req_0002_yaml_invalid_inputs_are_e_parse() {
    let contents = [
        "requirements: [\n".to_string(),
        "- title: No identifier\n".to_string(),
        format!("- id: {PARENT}\n"),
        format!("- id: {PARENT}\n  title: []\n"),
        "- id: X\n  title: Bad bare ID\n".to_string(),
        format!("- id: {PARENT}\n  title: Bad status\n  status: pending\n"),
        format!("- id: {PARENT}\n  title: Bad rule\n  coverage: some\n"),
    ];
    for content in contents {
        expect_parse(extract_yaml("specs/i.yaml", &content), "specs/i.yaml");
        let dir = TempDir::new();
        dir.write("specs/i.yaml", &content);
        let outcome = dir.run(&manifest(&[("yaml", "specs/*.yaml")]));
        assert_eq!(outcome.exit_code, 2, "{content}");
        assert!(outcome.intermediate.is_none());
        assert_eq!(outcome.diagnostics[0].code, E_PARSE);
        assert_eq!(outcome.diagnostics[0].file.as_deref(), Some("specs/i.yaml"));
    }
}

/// REQ-0002
#[test]
fn req_0002_yaml_malformed_tokens_record_e_malformed_token() {
    let content = format!(
        "- id: {PARENT}\n  title: Parent\n  refines: [TW:WRONG:{CHILD}]\n  description: TW:WRONG:{PARENT}\n  \
         note: TW:VER:short\n- id: TW:WRONG:{OTHER}\n  title: Malformed definition\n"
    );
    let found = extract_yaml("specs/t.yaml", &content).expect("valid");
    let lines: Vec<u32> = found.malformed_tokens.iter().map(|t| t.line).collect();
    assert_eq!(lines, [3, 4, 5, 6]);
    assert_eq!(found.requirements.len(), 1);
    assert_eq!(found.requirements[0].id, PARENT);

    let dir = TempDir::new();
    dir.write("specs/t.yaml", &content);
    let outcome = dir.run(&manifest(&[("yaml", "specs/*.yaml")]));
    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.diagnostics.len(), 4);
    assert!(
        outcome
            .diagnostics
            .iter()
            .all(|d| d.code == E_MALFORMED_TOKEN)
    );
}

fn merge_workspace() -> TempDir {
    let dir = TempDir::new();
    dir.write(
        "specs/p.yaml",
        &format!(
            "- id: {PARENT}\n  title: Parent\n  attributes:\n    owner: operations\n- id: {CHILD}\n  title: Child\n"
        ),
    );
    dir.write(
        "docs/m.md",
        &format!("# TW:DEF:{OTHER} Other\nstatus: active\n"),
    );
    dir.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "title = \"Parent\"\nstatus = \"waived\"\nrationale = \"Manual\"\ncoverage = \"any\"\n\
         note = \"See evidence\"\n[attributes]\nzone = \"edge\"\nowner = \"operations\"\n",
    );
    dir.write(&format!(".tracewerk/policies/{CHILD}.toml"), "");
    dir
}

/// REQ-0012
#[test]
fn req_0012_policy_merge_fills_unset_fields() {
    let dir = merge_workspace();
    let outcome = dir.run(&manifest(&[
        ("yaml", "specs/*.yaml"),
        ("markdown", "docs/*.md"),
    ]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    let file = outcome.intermediate.expect("intermediate");
    let parent = &file.requirements[0];
    assert_eq!(parent.id, PARENT);
    assert_eq!(
        (parent.status.as_str(), parent.coverage_rule.as_str()),
        ("waived", "any")
    );
    assert_eq!(
        (parent.rationale.as_str(), parent.note.as_str()),
        ("Manual", "See evidence")
    );
    let keys: Vec<_> = parent.attributes.keys().map(String::as_str).collect();
    assert_eq!(keys, ["owner", "zone"]);
    assert_eq!((parent.file.as_str(), parent.line), ("specs/p.yaml", 1));
    let child = &file.requirements[1];
    assert_eq!(
        (child.status.as_str(), child.coverage_rule.as_str()),
        ("active", "all")
    );
}

/// REQ-0012
#[test]
fn req_0012_policy_enriches_text_defined_requirement() {
    let dir = TempDir::new();
    dir.write("src/a.txt", &format!("TW:DEF:{PARENT}\n"));
    dir.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "title = \"Default title\"\n",
    );
    let outcome = dir.run(&manifest(&[("text", "src/*.txt")]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    let file = outcome.intermediate.expect("intermediate");
    assert_eq!(file.requirements[0].title, "Default title");
}

/// REQ-0012
#[test]
fn req_0012_policy_conflict_per_field_is_e_policy_conflict() {
    let source = format!(
        "# TW:DEF:{PARENT} Parent\nstatus: active\nrationale: Retained\ncoverage: all\n\
         note: Source note\nattr.owner: operations\n"
    );
    let policy = format!(".tracewerk/policies/{PARENT}.toml");
    for content in [
        "title = \"Other title\"\n",
        "status = \"waived\"\n",
        "rationale = \"Policy rationale\"\n",
        "coverage = \"any\"\n",
        "note = \"Policy note\"\n",
        "[attributes]\nowner = \"testing\"\n",
    ] {
        let dir = TempDir::new();
        dir.write("docs/r.md", &source);
        dir.write(&policy, content);
        let outcome = dir.run(&manifest(&[("markdown", "docs/*.md")]));
        assert_eq!(outcome.exit_code, 2, "{content}");
        assert!(outcome.intermediate.is_none());
        let conflict = outcome
            .diagnostics
            .iter()
            .find(|d| d.code == E_POLICY_CONFLICT)
            .unwrap_or_else(|| panic!("no conflict for {content}"));
        assert!(conflict.message.contains(PARENT), "{}", conflict.message);
        assert_eq!(
            fs::read(dir.ws().join(&policy)).expect("read"),
            content.as_bytes()
        );
    }
}

/// REQ-0012
#[test]
fn req_0012_empty_policy_values_do_not_conflict() {
    let dir = TempDir::new();
    dir.write(
        "docs/r.md",
        &format!("# TW:DEF:{PARENT} Parent\nrationale: Kept\nnote: Kept note\n"),
    );
    dir.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "rationale = \"\"\nnote = \"\"\n",
    );
    let outcome = dir.run(&manifest(&[("markdown", "docs/*.md")]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    assert!(outcome.diagnostics.is_empty());
    let file = outcome.intermediate.expect("intermediate");
    assert_eq!(file.requirements[0].rationale, "Kept");
    assert_eq!(file.requirements[0].note, "Kept note");
}

/// REQ-0012
#[test]
fn req_0012_invalid_policy_toml_is_e_parse() {
    let name = ".tracewerk/policies/FFFFFFFFFFFFFFFF.toml";
    for content in ["note = [\n", "status = \"pending\"\n"] {
        let dir = TempDir::new();
        dir.write("src/a.txt", &format!("TW:DEF:{PARENT}\n"));
        dir.write(name, content);
        let outcome = dir.run(&manifest(&[("text", "src/*.txt")]));
        assert_eq!(outcome.exit_code, 2, "{content}");
        assert!(outcome.intermediate.is_none());
        assert_eq!(outcome.diagnostics[0].code, E_PARSE);
        assert_eq!(outcome.diagnostics[0].file.as_deref(), Some(name));
    }
}

/// REQ-0012
#[test]
fn req_0012_merge_is_deterministic() {
    let dir = merge_workspace();
    let manifest = manifest(&[("yaml", "specs/*.yaml"), ("markdown", "docs/*.md")]);
    let first = dir.run(&manifest);
    let second = dir.run(&manifest);
    assert_eq!(
        first.intermediate.as_ref().map(|f| f.to_canonical_json()),
        second.intermediate.as_ref().map(|f| f.to_canonical_json())
    );
    assert_eq!(first.diagnostics, second.diagnostics);
    let empty = TempDir::new();
    empty.write("docs/m.md", &format!("# TW:DEF:{OTHER} Other\n"));
    let outcome = empty.run(&manifest);
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
}
