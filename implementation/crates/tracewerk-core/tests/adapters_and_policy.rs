//! Ticket tests for the markdown-yaml-and-policy-merge slice. Public API only.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::adapters::Extraction;
use tracewerk_core::adapters::markdown::extract_markdown;
use tracewerk_core::error::{Diagnostic, E_PARSE, E_POLICY_CONFLICT};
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

/// REQ-0001, REQ-0012, REQ-0014
#[test]
fn req_0012_reports_policy_conflict_with_markdown_parse_error() {
    let valid = format!("# TW:DEF:{PARENT} Parent\nstatus: active\n");
    let invalid = format!("# TW:DEF:{CHILD} Child\ncoverage: sometimes\n");
    let source = "docs/r.md";
    let policy = format!(".tracewerk/policies/{PARENT}.toml");
    let workspace_manifest = manifest(&[("markdown", "docs/*.md")]);

    for (content, invalid_line) in [
        (format!("{valid}{invalid}"), 4),
        (format!("{invalid}{valid}"), 2),
    ] {
        let dir = TempDir::new();
        dir.write(source, &content);
        dir.write(&policy, "status = \"waived\"\nrationale = \"Manual\"\n");

        let outcome = dir.run(&workspace_manifest);
        assert_eq!(outcome.exit_code, 2);
        assert!(outcome.intermediate.is_none());
        let [parse, conflict] = outcome.diagnostics.as_slice() else {
            panic!(
                "expected a parse error and a conflict: {:?}",
                outcome.diagnostics
            );
        };
        assert_eq!(parse.code, E_PARSE);
        assert_eq!(parse.file.as_deref(), Some(source));
        assert_eq!(parse.line, Some(invalid_line));
        assert_eq!(conflict.code, E_POLICY_CONFLICT);
        assert_eq!(conflict.file.as_deref(), Some(policy.as_str()));
        assert!(conflict.message.contains(PARENT), "{conflict}");
        assert!(
            conflict.message.contains("conflicting status"),
            "{conflict}"
        );

        let [requirement] = outcome.readable_requirements.as_slice() else {
            panic!(
                "expected one readable requirement: {:?}",
                outcome.readable_requirements
            );
        };
        assert_eq!(requirement.id, PARENT);
        assert_eq!(requirement.file, source);
        assert_eq!(requirement.status, "active");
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

/// REQ-0001: lower-level headings inside a block stay in the description.
#[test]
fn req_0001_markdown_lower_headings_stay_in_description() {
    let content = format!("# TW:DEF:{PARENT} T\r\nIntro\r\n## Section\r\nText\r\n### Deeper\r\n");
    let found = extract_markdown("docs/r.md", &content).expect("valid");
    assert_eq!(
        found.requirements[0].description,
        "Intro\n## Section\nText\n### Deeper"
    );
}

/// REQ-0001: a block lasts until a heading of equal or higher level. A nested definition
/// does not end the enclosing block, and the block resumes when the nested one closes.
#[test]
fn req_0001_markdown_nested_definition_blocks() {
    let content = format!(
        "# TW:DEF:{PARENT} A\nstatus: waived\nrationale: R\nIntro\n## TW:DEF:{CHILD} B\n\
         note: inner\nTW:REF:{OTHER}\n### Deep\nTW:REF:{PARENT}\n## Other\nTW:REF:{CHILD}\n\
         attr.owner: outer\nTail\n# Next\nTW:REF:{OTHER}\n"
    );
    let found = extract_markdown("docs/n.md", &content).expect("valid");
    let ids: Vec<_> = found
        .requirements
        .iter()
        .map(|r| (r.id.as_str(), r.line))
        .collect();
    assert_eq!(ids, [(PARENT, 1), (CHILD, 5)]);
    let (a, b) = (&found.requirements[0], &found.requirements[1]);
    assert_eq!((a.status.as_str(), a.rationale.as_str()), ("waived", "R"));
    assert_eq!((b.note.as_str(), a.note.as_str()), ("inner", ""));
    assert_eq!(a.attributes["owner"], "outer");
    assert!(b.attributes.is_empty());
    assert_eq!(
        a.description,
        format!("Intro\n## Other\nTW:REF:{CHILD}\nTail")
    );
    assert_eq!(
        b.description,
        "TW:REF:A000000000000003\n### Deep\nTW:REF:A000000000000001"
    );
    assert_eq!(
        non_def(&found.links),
        [
            link(LinkRole::Ref, PARENT, Some(CHILD), 9),
            link(LinkRole::Ref, CHILD, Some(PARENT), 11),
            link(LinkRole::Ref, OTHER, None, 15),
            link(LinkRole::Ref, OTHER, Some(CHILD), 7),
        ]
    );
    assert_eq!(found.declared.len(), 1);
}

/// REQ-0001: the key after `attr.` is kept as written and repeats are `E_PARSE`.
#[test]
fn req_0001_markdown_attribute_keys_are_kept_and_repeats_fail() {
    let content = format!(
        "# TW:DEF:{PARENT} T\nattr.caf\u{e9}: a\nattr.attr.owner: b\nattr.Zone.1-x: c\nplain text\n"
    );
    let found = extract_markdown("docs/r.md", &content).expect("valid");
    let r = &found.requirements[0];
    let keys: Vec<_> = r.attributes.keys().map(String::as_str).collect();
    assert_eq!(keys, ["Zone.1-x", "attr.owner", "caf\u{e9}"]);
    assert_eq!(r.attributes["attr.owner"], "b");
    assert_eq!(r.description, "plain text");
    let repeat = format!("# TW:DEF:{PARENT} T\nattr.caf\u{e9}: a\nattr.caf\u{e9}: b\n");
    let errors = expect_parse(extract_markdown("docs/r.md", &repeat), "docs/r.md");
    assert_eq!(errors[0].line, Some(3));
    let nested = format!("# TW:DEF:{PARENT} T\nattr.attr.a: a\nattr.attr.a: b\n");
    expect_parse(extract_markdown("docs/r.md", &nested), "docs/r.md");
}

/// REQ-0012: status and coverage are tracked per requirement, not per line.
#[test]
fn req_0012_declared_status_is_per_requirement_not_per_line() {
    let dir = TempDir::new();
    dir.write(
        "specs/r.yaml",
        &format!(
            "[{{id: {PARENT}, title: A, status: active, coverage: all}}, {{id: {CHILD}, title: B}}]\n"
        ),
    );
    dir.write(
        &format!(".tracewerk/policies/{CHILD}.toml"),
        "status = \"waived\"\ncoverage = \"any\"\nrationale = \"R\"\n",
    );
    let outcome = dir.run(&manifest(&[("yaml", "specs/*.yaml")]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    let file = outcome.intermediate.expect("intermediate");
    let child = file
        .requirements
        .iter()
        .find(|r| r.id == CHILD)
        .expect("child");
    assert_eq!(
        (child.status.as_str(), child.coverage_rule.as_str()),
        ("waived", "any")
    );
    let parent = file
        .requirements
        .iter()
        .find(|r| r.id == PARENT)
        .expect("parent");
    assert_eq!(
        (parent.status.as_str(), parent.coverage_rule.as_str()),
        ("active", "all")
    );
    // The entry that wrote `status` itself still conflicts with a different policy value.
    dir.write(
        &format!(".tracewerk/policies/{PARENT}.toml"),
        "status = \"waived\"\n",
    );
    let outcome = dir.run(&manifest(&[("yaml", "specs/*.yaml")]));
    assert_eq!(outcome.exit_code, 2);
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.code == E_POLICY_CONFLICT)
    );
}

/// REQ-0012: a policy note follows the newline rule of source notes.
#[test]
fn req_0012_policy_note_newlines() {
    let policy = format!(".tracewerk/policies/{PARENT}.toml");
    let dir = TempDir::new();
    dir.write("src/a.txt", &format!("TW:DEF:{PARENT}\n"));
    dir.write(&policy, "note = \"a\\r\\nb\"\n");
    let outcome = dir.run(&manifest(&[("text", "src/*.txt")]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    let file = outcome.intermediate.expect("intermediate");
    assert_eq!(file.requirements[0].note, "a\nb");
    dir.write(&policy, "note = \"\"\"\r\na\r\nb\"\"\"\r\n");
    let outcome = dir.run(&manifest(&[("text", "src/*.txt")]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
    assert_eq!(
        outcome.intermediate.expect("file").requirements[0].note,
        "a\nb"
    );
    dir.write(&policy, "note = \"a\\rb\"\n");
    let outcome = dir.run(&manifest(&[("text", "src/*.txt")]));
    assert_eq!(outcome.exit_code, 2);
    assert!(outcome.intermediate.is_none());
    assert_eq!(
        outcome.diagnostics[0].code,
        tracewerk_core::error::E_LONE_CR
    );
    assert_eq!(
        outcome.diagnostics[0].file.as_deref(),
        Some(policy.as_str())
    );
    // A CRLF note equals the same note with LF, so it does not conflict with the source.
    dir.write("docs/r.md", &format!("# TW:DEF:{CHILD} T\nnote: a\n"));
    dir.write(
        &format!(".tracewerk/policies/{CHILD}.toml"),
        "note = \"a\"\n",
    );
    dir.write(&policy, "note = \"x\\r\\ny\"\n");
    let outcome = dir.run(&manifest(&[
        ("markdown", "docs/*.md"),
        ("text", "src/*.txt"),
    ]));
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
}
