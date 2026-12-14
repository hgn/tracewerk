//! Pure rendering and validation of requirement definitions and trace tokens (`REQ-0066`, `REQ-0067`, `REQ-0069`, `REQ-0096`).

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use crate::model::LinkRole;
use crate::revision::RevisionBase;
use crate::tokens::{TokenMatch, find_malformed_token, is_tracewerk_id, scan_line};

/// Output syntax for a rendered requirement definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DefinitionFormat {
    #[default]
    Markdown,
    Yaml,
}

/// Fields needed to render a requirement definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefinitionFields<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
}

/// Link roles offered by Copy link (`REQ-0096`). `DEF` is intentionally excluded.
pub const LINK_ROLES: [LinkRole; 4] =
    [LinkRole::Ref, LinkRole::Arch, LinkRole::Impl, LinkRole::Ver];

/// Validation or rendering failure with one user-facing reason (`REQ-0069`, `REQ-0096`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    EmptyTitle,
    TitleLineBreak,
    MalformedToken { raw: String },
    InvalidId(String),
    UnsupportedLinkRole(LinkRole),
    MarkdownMetadata,
}

fn role_name(role: LinkRole) -> &'static str {
    match role {
        LinkRole::Arch => "ARCH",
        LinkRole::Def => "DEF",
        LinkRole::Impl => "IMPL",
        LinkRole::Ref => "REF",
        LinkRole::Ver => "VER",
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => write!(f, "Title must not be empty"),
            Self::TitleLineBreak => write!(f, "Title must not contain a line break"),
            Self::MalformedToken { raw } => write!(f, "Malformed trace token: {raw}"),
            Self::InvalidId(id) => write!(f, "Invalid Tracewerk ID: {id}"),
            Self::UnsupportedLinkRole(role) => {
                write!(f, "Unsupported link role: {}", role_name(*role))
            }
            Self::MarkdownMetadata => write!(f, "Use YAML to preserve this metadata"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Validates that `fields` can be rendered as a requirement definition (`REQ-0069`).
pub fn validate_definition(fields: &DefinitionFields<'_>) -> Result<(), RenderError> {
    if !is_tracewerk_id(fields.id) {
        return Err(RenderError::InvalidId(fields.id.to_string()));
    }
    if fields.title.contains('\n') || fields.title.contains('\r') {
        return Err(RenderError::TitleLineBreak);
    }
    if fields.title.trim().is_empty() {
        return Err(RenderError::EmptyTitle);
    }
    if let Some(raw) = find_malformed_token(fields.title) {
        return Err(RenderError::MalformedToken { raw });
    }
    if let Some(raw) = find_malformed_token(fields.description) {
        return Err(RenderError::MalformedToken { raw });
    }
    Ok(())
}

fn yaml_double_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04X}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn render_yaml_description(out: &mut String, description: &str) {
    if description.is_empty() {
        out.push_str("    description: \"\"\n");
        return;
    }
    if description.chars().any(|c| c.is_control() && c != '\n') {
        out.push_str("    description: ");
        out.push_str(&yaml_double_quoted(description));
        out.push('\n');
        return;
    }
    let trailing_newlines = description
        .bytes()
        .rev()
        .take_while(|&b| b == b'\n')
        .count();
    let chomp = match trailing_newlines {
        0 => "-",
        1 => "",
        _ => "+",
    };
    out.push_str(&format!("    description: |2{chomp}\n"));
    let body = description.strip_suffix('\n').unwrap_or(description);
    for line in body.split('\n') {
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str("      ");
            out.push_str(line);
            out.push('\n');
        }
    }
}

/// Renders a requirement definition in Markdown or YAML (`REQ-0066`, `REQ-0067`).
pub fn render_definition(
    fields: &DefinitionFields<'_>,
    format: DefinitionFormat,
) -> Result<String, RenderError> {
    render_fields(fields, format, None)
}

/// Renders a new requirement definition with optional category and parent refinement (`REQ-0146`).
pub fn render_new_definition(
    fields: &DefinitionFields<'_>,
    format: DefinitionFormat,
    category: Option<&str>,
    parent_id: Option<&str>,
) -> Result<String, RenderError> {
    let mut base = RevisionBase {
        id: fields.id.to_string(),
        title: fields.title.to_string(),
        description: fields.description.to_string(),
        status: String::new(),
        rationale: String::new(),
        coverage_rule: String::new(),
        note: String::new(),
        attributes: BTreeMap::new(),
        refines: Vec::new(),
        evidence: Vec::new(),
        file: String::new(),
        format,
        sha256: String::new(),
    };
    if let Some(cat) = category.map(str::trim).filter(|s| !s.is_empty()) {
        base.attributes.insert("group".to_string(), cat.to_string());
    }
    if let Some(parent) = parent_id.map(str::trim).filter(|s| !s.is_empty()) {
        if !is_tracewerk_id(parent) {
            return Err(RenderError::InvalidId(parent.to_string()));
        }
        base.refines.push(parent.to_string());
    }
    let has_meta = !base.attributes.is_empty() || !base.refines.is_empty();
    render_fields(fields, format, has_meta.then_some(&base))
}

fn metadata(base: &RevisionBase) -> [(&str, &str); 4] {
    [
        ("status", &base.status),
        ("rationale", &base.rationale),
        ("coverage", &base.coverage_rule),
        ("note", &base.note),
    ]
}

fn render_markdown_metadata(out: &mut String, base: &RevisionBase) -> Result<(), RenderError> {
    let values = metadata(base);
    if values
        .iter()
        .map(|(_, value)| *value)
        .chain(base.attributes.values().map(String::as_str))
        .any(|value| value.contains(['\n', '\r']) || value.trim() != value)
        || base
            .attributes
            .keys()
            .any(|key| key.is_empty() || key.contains(':') || key.contains(char::is_whitespace))
    {
        return Err(RenderError::MarkdownMetadata);
    }
    for (key, value) in values {
        if !value.is_empty() {
            let _ = writeln!(out, "{key}: {value}");
        }
    }
    for (key, value) in &base.attributes {
        let _ = writeln!(out, "attr.{key}: {value}");
    }
    Ok(())
}

pub(crate) fn link_counts<'a>(
    fields: impl IntoIterator<Item = &'a str>,
) -> BTreeMap<(LinkRole, String), usize> {
    let mut present = BTreeMap::new();
    for token in fields.into_iter().flat_map(str::lines).flat_map(scan_line) {
        if let TokenMatch::Valid { role, id } = token {
            *present.entry((role, id)).or_default() += 1;
        }
    }
    present
}

fn missing_links(
    mut present: BTreeMap<(LinkRole, String), usize>,
    expected: impl IntoIterator<Item = (LinkRole, String)>,
) -> impl Iterator<Item = (LinkRole, String)> {
    expected.into_iter().filter(move |link| {
        let count = present.entry(link.clone()).or_default();
        let missing = *count == 0;
        *count = count.saturating_sub(1);
        missing
    })
}

fn preserve_markdown_links(out: &mut String, base: &RevisionBase) {
    let expected = base.refines.iter().map(|id| (LinkRole::Ref, id.clone()));
    let missing = missing_links(
        link_counts([out.as_str()]),
        expected.chain(base.evidence.iter().cloned()),
    );
    // Markdown scans comments for trace tokens and has no separate refines field.
    for (role, id) in missing {
        let _ = writeln!(out, "<!-- TW:{}:{id} -->", role_name(role));
    }
}

fn preserve_yaml_evidence(title: &str, description: &mut String, base: &RevisionBase) {
    let present = link_counts(
        [title, description.as_str(), &base.note, &base.rationale]
            .into_iter()
            .chain(base.attributes.values().map(String::as_str)),
    );
    for (role, id) in missing_links(present, base.evidence.iter().cloned()) {
        if !description.is_empty() && !description.ends_with('\n') {
            description.push('\n');
        }
        let _ = write!(description, "TW:{}:{id}", role_name(role));
    }
}

fn render_yaml_metadata(out: &mut String, base: &RevisionBase) {
    for (key, value) in metadata(base) {
        if !value.is_empty() {
            let _ = writeln!(out, "    {key}: {}", yaml_double_quoted(value));
        }
    }
    if !base.attributes.is_empty() {
        out.push_str("    attributes:\n");
        for (key, value) in &base.attributes {
            let _ = writeln!(
                out,
                "      {}: {}",
                yaml_double_quoted(key),
                yaml_double_quoted(value)
            );
        }
    }
    if !base.refines.is_empty() {
        out.push_str("    refines:\n");
        for id in &base.refines {
            let _ = writeln!(out, "      - \"{id}\"");
        }
    }
}

pub(crate) fn render_fields(
    fields: &DefinitionFields<'_>,
    format: DefinitionFormat,
    base: Option<&RevisionBase>,
) -> Result<String, RenderError> {
    validate_definition(fields)?;
    let title = fields.title.trim();
    let mut description = fields.description.replace("\r\n", "\n");
    match format {
        DefinitionFormat::Markdown => {
            let mut out = format!("# TW:DEF:{} {title}\n", fields.id);
            if let Some(base) = base {
                render_markdown_metadata(&mut out, base)?;
            }
            if !description.is_empty() {
                let _ = write!(out, "\n{description}\n");
            }
            if let Some(base) = base {
                preserve_markdown_links(&mut out, base);
            }
            Ok(out)
        }
        DefinitionFormat::Yaml => {
            let mut out = format!(
                "requirements:\n  - id: \"{}\"\n    title: {}\n",
                fields.id,
                yaml_double_quoted(title)
            );
            if let Some(base) = base {
                preserve_yaml_evidence(title, &mut description, base);
                render_yaml_metadata(&mut out, base);
            }
            render_yaml_description(&mut out, &description);
            Ok(out)
        }
    }
}

/// Renders one `TW:<ROLE>:<HEX16>` trace token for `REF`, `ARCH`, `IMPL`, or `VER` (`REQ-0096`).
pub fn render_link(role: LinkRole, id: &str) -> Result<String, RenderError> {
    if role == LinkRole::Def {
        return Err(RenderError::UnsupportedLinkRole(role));
    }
    if !is_tracewerk_id(id) {
        return Err(RenderError::InvalidId(id.to_string()));
    }
    Ok(format!("TW:{}:{id}", role_name(role)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::extract::extract_workspace;
    use crate::manifest::parse_manifest;

    static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);
    const SAMPLE_ID: &str = "A000000000000001";

    struct TempSourceRoot(PathBuf);

    impl TempSourceRoot {
        fn new(prefix: &str) -> Self {
            let seq = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("tracewerk-{prefix}-{}-{seq}", std::process::id()));
            fs::create_dir_all(&path).expect("create temp source root");
            Self(path)
        }

        fn write(&self, rel: &str, content: &str) {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().expect("parent dir")).expect("create parent dir");
            fs::write(path, content).expect("write file");
        }
    }

    impl Drop for TempSourceRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn req_0066_render_markdown_round_trip_lf_and_crlf() {
        let title = "Print a pickup label";
        let desc_lf = "Line one\nLine two";
        let desc_crlf = "Line one\r\nLine two";

        let md_lf = render_definition(
            &DefinitionFields {
                id: SAMPLE_ID,
                title,
                description: desc_lf,
            },
            DefinitionFormat::Markdown,
        )
        .expect("render markdown LF");
        let md_crlf = render_definition(
            &DefinitionFields {
                id: SAMPLE_ID,
                title,
                description: desc_crlf,
            },
            DefinitionFormat::Markdown,
        )
        .expect("render markdown CRLF");
        assert_eq!(md_lf, md_crlf);

        let root = TempSourceRoot::new("req-0066");
        root.write("docs/req.md", &md_lf);
        let manifest = parse_manifest(
            "[[sources]]\nname = \"docs\"\nkind = \"markdown\"\nroot = \"docs\"\ninclude = [\"**/*.md\"]\n",
            "tracewerk.toml",
        )
        .expect("parse manifest");
        let outcome = extract_workspace(&root.0, &manifest);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        let intermediate = outcome.intermediate.expect("intermediate");
        assert_eq!(intermediate.malformed_tokens.len(), 0);
        assert_eq!(intermediate.requirements.len(), 1);
        let req = &intermediate.requirements[0];
        assert_eq!(req.id, SAMPLE_ID);
        assert_eq!(req.title, title);
        assert_eq!(req.description, desc_lf);
    }

    #[test]
    fn req_0067_render_yaml_round_trip_colon_quote_blank_line_and_crlf() {
        let title = "Label: print \"pickup\"";
        let desc_lf = "First \"quoted\" line\n\nSecond line";
        let desc_crlf = "First \"quoted\" line\r\n\r\nSecond line";

        let yaml_lf = render_definition(
            &DefinitionFields {
                id: SAMPLE_ID,
                title,
                description: desc_lf,
            },
            DefinitionFormat::Yaml,
        )
        .expect("render yaml LF");
        let yaml_crlf = render_definition(
            &DefinitionFields {
                id: SAMPLE_ID,
                title,
                description: desc_crlf,
            },
            DefinitionFormat::Yaml,
        )
        .expect("render yaml CRLF");
        assert_eq!(yaml_lf, yaml_crlf);

        let root = TempSourceRoot::new("req-0067");
        root.write("reqs/req.yaml", &yaml_lf);
        let manifest = parse_manifest(
            "[[sources]]\nname = \"reqs\"\nkind = \"yaml\"\nroot = \"reqs\"\ninclude = [\"**/*.yaml\"]\n",
            "tracewerk.toml",
        )
        .expect("parse manifest");
        let outcome = extract_workspace(&root.0, &manifest);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        let intermediate = outcome.intermediate.expect("intermediate");
        assert_eq!(intermediate.malformed_tokens.len(), 0);
        assert_eq!(intermediate.requirements.len(), 1);
        let req = &intermediate.requirements[0];
        assert_eq!(req.id, SAMPLE_ID);
        assert_eq!(req.title, title);
        assert_eq!(req.description, desc_lf);
    }

    #[test]
    fn req_0069_validate_blocks_empty_title_linebreak_and_malformed_token() {
        let valid = DefinitionFields {
            id: SAMPLE_ID,
            title: "Valid title",
            description: "Valid description",
        };
        assert!(validate_definition(&valid).is_ok());

        assert_eq!(
            validate_definition(&DefinitionFields {
                id: SAMPLE_ID,
                title: "   \t ",
                description: "Body",
            }),
            Err(RenderError::EmptyTitle)
        );
        assert_eq!(
            validate_definition(&DefinitionFields {
                id: SAMPLE_ID,
                title: "Line1\nLine2",
                description: "Body",
            }),
            Err(RenderError::TitleLineBreak)
        );
        assert_eq!(
            validate_definition(&DefinitionFields {
                id: SAMPLE_ID,
                title: "Valid",
                description: "Has TW:DEF:123 inside",
            }),
            Err(RenderError::MalformedToken {
                raw: "TW:DEF:123".to_string(),
            })
        );
    }

    #[test]
    fn req_0096_render_link_roles_and_reject_def() {
        assert_eq!(
            LINK_ROLES,
            [LinkRole::Ref, LinkRole::Arch, LinkRole::Impl, LinkRole::Ver]
        );
        assert!(!LINK_ROLES.contains(&LinkRole::Def));
        assert_eq!(
            render_link(LinkRole::Ref, SAMPLE_ID).as_deref(),
            Ok("TW:REF:A000000000000001")
        );
        assert_eq!(
            render_link(LinkRole::Arch, SAMPLE_ID).as_deref(),
            Ok("TW:ARCH:A000000000000001")
        );
        assert_eq!(
            render_link(LinkRole::Impl, SAMPLE_ID).as_deref(),
            Ok("TW:IMPL:A000000000000001")
        );
        assert_eq!(
            render_link(LinkRole::Ver, SAMPLE_ID).as_deref(),
            Ok("TW:VER:A000000000000001")
        );
        assert!(matches!(
            render_link(LinkRole::Def, SAMPLE_ID),
            Err(RenderError::UnsupportedLinkRole(LinkRole::Def))
        ));
    }
}
