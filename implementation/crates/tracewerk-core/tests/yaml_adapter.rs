//! Ticket tests for the YAML adapter (REQ-0002). Public API only.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::adapters::Extraction;
use tracewerk_core::adapters::yaml::extract_yaml;
use tracewerk_core::error::{Diagnostic, E_MALFORMED_TOKEN, E_PARSE};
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

fn yaml_requirement_items(content: &str) -> Vec<(String, u32)> {
    let found = extract_yaml("specs/r.yaml", content).expect("valid");
    found
        .requirements
        .iter()
        .map(|r| (r.id.clone(), r.line))
        .collect()
}

/// REQ-0002: every document is parsed, so a syntax error anywhere is `E_PARSE`.
#[test]
fn req_0002_yaml_every_document_is_parsed() {
    let bad = format!("- id: {PARENT}\n  title: Parent\n---\nrequirements: [\n");
    expect_parse(extract_yaml("specs/r.yaml", &bad), "specs/r.yaml");
    let dir = TempDir::new();
    dir.write("specs/r.yaml", &bad);
    let outcome = dir.run(&manifest(&[("yaml", "specs/*.yaml")]));
    assert_eq!(outcome.exit_code, 2);
    assert!(outcome.intermediate.is_none());
    let good = format!(
        "- id: {PARENT}\n  title: Parent\n---\nrequirements:\n- id: {CHILD}\n  title: Child\n"
    );
    assert_eq!(
        yaml_requirement_items(&good),
        [(PARENT.to_string(), 1), (CHILD.to_string(), 5)]
    );
    let late_error = format!("- id: {PARENT}\n  title: Parent\n---\n- id: X\n  title: Bad\n");
    expect_parse(extract_yaml("specs/r.yaml", &late_error), "specs/r.yaml");
}

/// REQ-0002: wrong scalar types and a non-list `requirements` value are `E_PARSE`.
#[test]
fn req_0002_yaml_wrong_scalar_types_are_e_parse() {
    let wrong = [
        "requirements: null\n".to_string(),
        "requirements:\n".to_string(),
        "requirements: ~\n".to_string(),
        "requirements: text\n".to_string(),
        format!("- id: {PARENT}\n  title: false\n"),
        format!("- id: {PARENT}\n  title: 2024\n"),
        format!("- id: {PARENT}\n  title: 1.5\n"),
        format!("- id: {PARENT}\n  title: T\n  description: true\n"),
        format!("- id: {PARENT}\n  title: T\n  note: 12\n"),
        format!("- id: {PARENT}\n  title: T\n  rationale: [a]\n"),
        format!("- id: {PARENT}\n  title: T\n  attributes:\n    owner: false\n"),
        format!("- id: {PARENT}\n  title: T\n  attributes:\n    7: x\n"),
        format!("- id: {PARENT}\n  title: !!int 5\n"),
        "- id: true\n  title: T\n".to_string(),
    ];
    for content in wrong {
        expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
    }
    for key in [
        "status",
        "coverage",
        "refines",
        "attributes",
        "description",
        "note",
        "rationale",
    ] {
        for value in ["", " null", " ~"] {
            let content = format!("- id: {PARENT}\n  title: T\n  {key}:{value}\n");
            expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
        }
    }
    let text = [
        format!("- id: {PARENT}\n  title: \"false\"\n"),
        format!("- id: {PARENT}\n  title: 'null'\n"),
        format!("- id: {PARENT}\n  title: !!str 2024\n"),
        format!("- id: {PARENT}\n  title: False friends\n"),
        "- id: 0000000000000001\n  title: Digits only ID\n".to_string(),
        "- id: 1E00000000000001\n  title: Exponent looking ID\n".to_string(),
    ];
    for content in text {
        extract_yaml("specs/r.yaml", &content).unwrap_or_else(|e| panic!("{content}: {e:?}"));
    }
}

/// REQ-0002: the whole `id` and `refines` value is checked.
#[test]
fn req_0002_yaml_id_and_refines_values_are_checked_whole() {
    for content in [
        format!("- id: TW:DEF:{PARENT} stray\n  title: T\n"),
        format!("- id: \"{PARENT} stray\"\n  title: T\n"),
        format!("- id: TW:REF:{PARENT}\n  title: T\n"),
        format!("- id: TW:x TW:DEF:{PARENT}\n  title: T\n"),
        format!("- id: {PARENT}\n  title: T\n  refines: [\"TW:REF:{CHILD} stray\"]\n"),
        format!("- id: {PARENT}\n  title: T\n  refines: [TW:DEF:{CHILD}]\n"),
    ] {
        expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
    }
    let content = "- id: \"TW:DEF:short TW:REF:short\"\n  title: T\n\
                   - id: A000000000000001\n  title: P\n  refines: [\"TW:REF:bad TW:REF:worse\"]\n";
    let found = extract_yaml("specs/r.yaml", content).expect("tokens are recorded, not errors");
    let raw: Vec<_> = found
        .malformed_tokens
        .iter()
        .map(|t| t.raw.as_str())
        .collect();
    assert_eq!(
        raw,
        ["TW:DEF:short", "TW:REF:short", "TW:REF:bad", "TW:REF:worse"]
    );
    assert_eq!(found.requirements.len(), 1);
    let dir = TempDir::new();
    dir.write("specs/r.yaml", content);
    let outcome = dir.run(&manifest(&[("yaml", "specs/*.yaml")]));
    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.diagnostics.len(), 4);
    let underscore = format!("- id: TW_DEF_{PARENT}\n  title: T\n");
    assert_eq!(
        yaml_requirement_items(&underscore),
        [(PARENT.to_string(), 1)]
    );
}

/// REQ-0002: tokens are read from the decoded string, with a source line.
#[test]
fn req_0002_yaml_tokens_in_escaped_strings() {
    let content = format!(
        "- id: {PARENT}\n  title: T\n  description: \"\\x54W:VER:{CHILD} \\x54W:VER:short\"\n  note: \"a\\n\\x54W:ARCH:{CHILD}\"\n"
    );
    let found = extract_yaml("specs/r.yaml", &content).expect("valid");
    assert_eq!(
        non_def(&found.links),
        [
            link(LinkRole::Arch, CHILD, None, 4),
            link(LinkRole::Ver, CHILD, None, 3)
        ]
    );
    assert_eq!(found.malformed_tokens.len(), 1);
    assert_eq!(found.malformed_tokens[0].raw, "TW:VER:short");
    assert_eq!(found.malformed_tokens[0].line, 3);
    let escaped = format!("- id: {PARENT}\n  title: T\n  description: \"TW:BAD:\\x41\"\n");
    let found = extract_yaml("specs/r.yaml", &escaped).expect("valid");
    assert_eq!(found.malformed_tokens[0].raw, "TW:BAD:A");
    // A raw token that decodes into something else is not a token.
    let broken = format!("- id: {PARENT}\n  title: T\n  description: \"TW:VER:{CHILD}\\x58\"\n");
    let found = extract_yaml("specs/r.yaml", &broken).expect("valid");
    assert!(non_def(&found.links).is_empty());
    assert_eq!(found.malformed_tokens.len(), 1);
}

/// REQ-0002 and the spec newline rule: decoded CRLF is LF, a decoded lone CR is `E_LONE_CR`.
#[test]
fn req_0002_yaml_decoded_newlines() {
    let content = format!("- id: {PARENT}\n  title: T\n  note: \"a\\r\\nb\"\n");
    let found = extract_yaml("specs/r.yaml", &content).expect("valid");
    assert_eq!(found.requirements[0].note, "a\nb");
    let lone = format!("- id: {PARENT}\n  title: T\n  description: \"a\\rb\"\n");
    let errors = extract_yaml("specs/r.yaml", &lone).expect_err("must fail");
    assert_eq!(errors[0].code, tracewerk_core::error::E_LONE_CR);
    assert_eq!(errors[0].line, Some(3));
}

/// REQ-0002: anchors and aliases are valid YAML. An alias is the value of its anchor.
#[test]
fn req_0002_yaml_aliases_resolve() {
    let content = format!(
        "- id: {PARENT}\n  title: &name Shared\n  description: *name\n  note: *name\n\
         \x20 refines: &refs\n    - {CHILD}\n- id: {CHILD}\n  title: Second\n  refines: *refs\n"
    );
    let found = extract_yaml("specs/a.yaml", &content).expect("aliases are valid");
    let r = &found.requirements[0];
    assert_eq!(
        (r.title.as_str(), r.description.as_str()),
        ("Shared", "Shared")
    );
    assert_eq!(r.note, "Shared");
    assert_eq!(found.requirements.len(), 2);
    let refs: Vec<_> = found
        .links
        .iter()
        .filter(|l| l.role == LinkRole::Ref)
        .collect();
    assert_eq!(refs.len(), 2);
    let bomb = "a: &a [x, x]\nb: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a, *a]\n\
                c: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b, *b]\nd: &d [*c, *c, *c, *c, *c, *c, *c, *c, *c, *c]\n\
                e: &e [*d, *d, *d, *d, *d, *d, *d, *d, *d, *d]\nf: &f [*e, *e, *e, *e, *e, *e, *e, *e, *e, *e]\n\
                g: &g [*f, *f, *f, *f, *f, *f, *f, *f, *f, *f]\nh: &h [*g, *g, *g, *g, *g, *g, *g, *g, *g, *g]\n\
                i: &i [*h, *h, *h, *h, *h, *h, *h, *h, *h, *h]\nrequirements: []\n";
    expect_parse(extract_yaml("specs/a.yaml", bomb), "specs/a.yaml");
}

/// REQ-0002: a quoted ID is not trimmed, a non-string tag is a wrong type.
#[test]
fn req_0002_yaml_id_is_not_normalized() {
    for content in [
        "- id: \" 0000000000000001\"\n  title: T\n".to_string(),
        "- id: '0000000000000001 '\n  title: T\n".to_string(),
        "- id: !!int 0000000000000001\n  title: T\n".to_string(),
        format!("- id: {PARENT}\n  title: T\n  refines: [!!int 0000000000000002]\n"),
        format!("- id: {PARENT}\n  title: T\n  refines: [\" {CHILD}\"]\n"),
    ] {
        expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
    }
    let ok = format!("- id: !!str 0000000000000001\n  title: T\n  refines: [{CHILD}]\n");
    extract_yaml("specs/r.yaml", &ok).expect("tagged string is text");
}

/// REQ-0002: a duplicate mapping key is invalid YAML.
#[test]
fn req_0002_yaml_duplicate_keys_are_e_parse() {
    for content in [
        format!("requirements:\n  - id: {PARENT}\n    title: T\nrequirements: []\n"),
        format!("- id: {PARENT}\n  title: T\n  title: U\n"),
        format!("- id: {PARENT}\n  title: T\n  attributes:\n    a: x\n    a: y\n"),
        format!("- id: {PARENT}\n  title: T\n  extra: 1\n  extra: 2\n"),
    ] {
        let errors = expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
        assert!(errors[0].message.contains("duplicate"), "{}", errors[0]);
    }
}

/// REQ-0002: a token reports its own source line, not the first line of a multi-line scalar.
#[test]
fn req_0002_yaml_multiline_scalars_report_token_lines() {
    let content = format!(
        "- id: {PARENT}\n  title: T\n  refines:\n    - |-\n      TW:REF:{CHILD}\n    - \"TW:REF:bad\n      TW:REF:worse\"\n\
         \x20 description: \"first\n    \\x54W:VER:{CHILD}\n\n    x \\\n    \\x54W:ARCH:{CHILD}\"\n\
         \x20 note: |-\n    one\n    TW:IMPL:{CHILD}\n"
    );
    let found = extract_yaml("specs/r.yaml", &content).expect("valid");
    assert_eq!(
        non_def(&found.links),
        [
            link(LinkRole::Arch, CHILD, None, 12),
            link(LinkRole::Impl, CHILD, None, 15),
            link(LinkRole::Ref, CHILD, Some(PARENT), 5),
            link(LinkRole::Ver, CHILD, None, 9),
        ]
    );
    let lines: Vec<(&str, u32)> = found
        .malformed_tokens
        .iter()
        .map(|t| (t.raw.as_str(), t.line))
        .collect();
    assert_eq!(lines, [("TW:REF:bad", 6), ("TW:REF:worse", 7)]);
}

/// REQ-0002: valid `ARCH`, `IMPL` and `VER` tokens come from every text field. Only the fields
/// named by the spec record malformed tokens.
#[test]
fn req_0002_yaml_tokens_in_every_text_field() {
    let content = format!(
        "- id: {PARENT}\n  title: TW:ARCH:{CHILD} title TW:BAD:short\n  rationale: TW:IMPL:{CHILD}\n  attributes:\n\
         \x20   k: TW:VER:{CHILD} TW:BAD:short\n    j: TW:REF:{CHILD} TW:DEF:{CHILD}\n"
    );
    let found = extract_yaml("specs/r.yaml", &content).expect("valid");
    assert_eq!(
        non_def(&found.links),
        [
            link(LinkRole::Arch, CHILD, None, 2),
            link(LinkRole::Impl, CHILD, None, 3),
            link(LinkRole::Ver, CHILD, None, 5),
        ]
    );
    assert!(found.malformed_tokens.is_empty());
}

/// REQ-0002: a block scalar keeps its final line break, so it is not one valid token or bare ID.
#[test]
fn req_0002_yaml_block_scalar_id_and_refines_are_e_parse() {
    for content in [
        format!("- id: |\n    {PARENT}\n  title: T\n"),
        format!("- id: >\n    {PARENT}\n  title: T\n"),
        format!("- id: |\n    TW:DEF:{PARENT}\n  title: T\n"),
        format!("- id: {PARENT}\n  title: T\n  refines:\n    - |\n      {CHILD}\n"),
        format!("- id: {PARENT}\n  title: T\n  refines:\n    - |\n      TW:REF:{CHILD}\n"),
    ] {
        expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
    }
    let strip =
        format!("- id: |-\n    {PARENT}\n  title: T\n  refines:\n    - >-\n      {CHILD}\n");
    let found = extract_yaml("specs/r.yaml", &strip).expect("valid");
    assert_eq!(found.requirements[0].id, PARENT);
}

/// REQ-0002: an escaped CRLF before the token does not move the token to the first line.
#[test]
fn req_0002_yaml_escaped_crlf_keeps_token_lines() {
    for escape in ["\\r\\n", "\\n"] {
        let content =
            format!("- id: {PARENT}\n  title: T\n  note: \"{escape}\n    \\x54W:VER:{OTHER}\"\n");
        let found = extract_yaml("specs/r.yaml", &content).expect("valid");
        assert_eq!(
            non_def(&found.links),
            [link(LinkRole::Ver, OTHER, None, 4)],
            "{escape}"
        );
    }
}

/// REQ-0002: no document yields no requirements. An explicit null document is a wrong type.
#[test]
fn req_0002_yaml_no_document_vs_null_document() {
    for content in ["", "\n", "# only a comment\n", "# a\n\n# b\n"] {
        let found = extract_yaml("specs/r.yaml", content).expect("no document is valid");
        assert_eq!(found, Extraction::default(), "{content:?}");
    }
    let valid = format!("- id: {PARENT}\n  title: T\n");
    for content in [
        "null\n".to_string(),
        "~\n".to_string(),
        "---\n".to_string(),
        format!("null\n---\n{valid}"),
        format!("{valid}---\n~\n"),
    ] {
        expect_parse(extract_yaml("specs/r.yaml", &content), "specs/r.yaml");
    }
}
