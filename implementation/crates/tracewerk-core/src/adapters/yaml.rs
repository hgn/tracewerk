//! YAML adapter: requirement lists with exact line numbers (`kind = "yaml"`).
//!
//! `saphyr-parser` reports a span for every node. A serde based loader would drop those spans,
//! and the intermediate file needs the exact 1-based line of each entry and token.

use saphyr_parser::{Parser, ScanError};

use super::yaml_scalar::{Kind, decoded_tokens, first_line, line_of};
use super::yaml_tree::{Builder, Node};
use super::{DeclaredField, Extraction, normalize_lf};
use crate::error::{Diagnostic, E_LONE_CR, E_PARSE};
use crate::model::{Link, LinkRole, MalformedToken, Requirement};
use crate::tokens::{TokenMatch, is_tracewerk_id};

fn parse_error(file: &str, line: u32, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(E_PARSE, Some(file), Some(line), message)
}

/// The source lines with CR removed, for scanning tokens inside scalars.
struct Source<'a> {
    file: &'a str,
    lines: Vec<&'a str>,
}

impl<'a> Source<'a> {
    fn new(file: &'a str, content: &'a str) -> Self {
        let lines = content
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .collect();
        Source { file, lines }
    }

    fn error(&self, node: &Node, message: impl Into<String>) -> Diagnostic {
        parse_error(self.file, node.line(), message)
    }
}

/// Text of any scalar, whatever its type. For keys and for values that check their own form.
fn raw_scalar<'n>(source: &Source, node: &'n Node, name: &str) -> Result<&'n str, Diagnostic> {
    match node {
        Node::Scalar { text, .. } => Ok(text),
        _ => Err(source.error(node, format!("\"{name}\" must be a single value"))),
    }
}

/// A string value. A boolean, number, null or other node is a wrong type: it needs quotes.
fn string_value<'n>(source: &Source, node: &'n Node, name: &str) -> Result<&'n str, Diagnostic> {
    match node {
        Node::Scalar {
            text,
            kind: Kind::Text,
            ..
        } => Ok(text),
        Node::Scalar { kind, .. } => Err(source.error(
            node,
            format!(
                "\"{name}\" must be text, not {} (use quotes for text)",
                kind.describe()
            ),
        )),
        _ => Err(source.error(node, format!("\"{name}\" must be a text value"))),
    }
}

/// A string value that may hold line breaks, with `\r\n` turned into `\n`. A lone `\r` is
/// `E_LONE_CR`.
fn multiline(source: &Source, node: &Node, name: &str) -> Result<String, Diagnostic> {
    let text = string_value(source, node, name)?;
    normalize_lf(text).map_err(|_| {
        Diagnostic::error(
            E_LONE_CR,
            Some(source.file),
            Some(node.line()),
            "lone CR line ending",
        )
    })
}

/// Text of an `id` or `refines` value. Digits are text here: an ID can be all digits. An
/// explicit tag other than `!!str` is a wrong type. The text is not trimmed: the final line
/// break of a block scalar (`|`, `>`) stays, so the value is not one token or bare ID.
fn id_text<'n>(source: &Source, node: &'n Node, name: &str) -> Result<&'n str, Diagnostic> {
    match node {
        Node::Scalar {
            text,
            kind: Kind::Text | Kind::Number,
            ..
        } => Ok(text),
        Node::Scalar { kind, .. } => Err(source.error(
            node,
            format!(
                "\"{name}\" must be text, not {} (use quotes for text)",
                kind.describe()
            ),
        )),
        _ => Err(source.error(node, format!("\"{name}\" must be a single value"))),
    }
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

/// What a whole `id` or `refines` value is. Each ID has the source line it is on.
enum Reference {
    /// The value is exactly one valid token.
    Valid(LinkRole, String, u32),
    /// The value is exactly a bare ID.
    Bare(String, u32),
    /// The value holds malformed tokens. Each is recorded and the value is not used.
    Malformed(Vec<(String, u32)>),
}

/// Checks the whole value, as written: it is not trimmed. Anything beside one valid token or one
/// bare ID is an error, unless the value holds malformed tokens: those are recorded
/// (`E_MALFORMED_TOKEN`), not `E_PARSE`.
fn reference(
    source: &Source,
    node: &Node,
    name: &str,
    text: &str,
) -> Result<Reference, Diagnostic> {
    let Node::Scalar { span, style, .. } = node else {
        return Err(source.error(node, format!("\"{name}\" must be a single value")));
    };
    if is_tracewerk_id(text) {
        let line = first_line(&source.lines, *span, *style, text);
        return Ok(Reference::Bare(text.to_string(), line));
    }
    let tokens = decoded_tokens(&source.lines, *span, *style, text);
    if let [(line, TokenMatch::Valid { role, id })] = tokens.as_slice() {
        let name = role_name(*role);
        if text == format!("TW:{name}:{id}") || text == format!("TW_{name}_{id}") {
            return Ok(Reference::Valid(*role, id.clone(), *line));
        }
    }
    let malformed: Vec<(String, u32)> = tokens
        .into_iter()
        .filter_map(|(line, t)| match t {
            TokenMatch::Malformed { raw } => Some((raw, line)),
            TokenMatch::Valid { .. } => None,
        })
        .collect();
    if !malformed.is_empty() {
        return Ok(Reference::Malformed(malformed));
    }
    Err(source.error(
        node,
        format!("invalid \"{name}\" value \"{text}\" (expected one Tracewerk ID or trace token)"),
    ))
}

#[derive(Default)]
struct Entry {
    id: Option<String>,
    requirement: Option<Requirement>,
    declared: Vec<DeclaredField>,
    refines: Vec<(String, u32)>,
    links: Vec<Link>,
    malformed: Vec<MalformedToken>,
}

impl Entry {
    fn record_malformed(&mut self, source: &Source, raws: Vec<(String, u32)>) {
        for (raw, line) in raws {
            self.malformed.push(MalformedToken {
                raw,
                file: source.file.to_string(),
                line,
            });
        }
    }
}

fn require_enum(
    source: &Source,
    node: &Node,
    name: &str,
    allowed: &[&str],
) -> Result<String, Diagnostic> {
    let value = string_value(source, node, name)?;
    if allowed.contains(&value) {
        return Ok(value.to_string());
    }
    Err(source.error(
        node,
        format!(
            "invalid {name} \"{value}\" (expected {})",
            allowed.join(", ")
        ),
    ))
}

/// Pushes the error of `result` and returns `None`, or returns the value.
fn keep<T>(errors: &mut Vec<Diagnostic>, result: Result<T, Diagnostic>) -> Option<T> {
    result.map_err(|error| errors.push(error)).ok()
}

/// Every bad key and value is reported, not only the first.
fn attributes(
    source: &Source,
    node: &Node,
    entry: &mut Entry,
    errors: &mut Vec<Diagnostic>,
) -> Vec<(String, String)> {
    let Node::Map { pairs, .. } = node else {
        errors.push(source.error(node, "\"attributes\" must be a mapping"));
        return Vec::new();
    };
    let mut found = Vec::new();
    for (key, value) in pairs {
        let name = keep(errors, string_value(source, key, "attributes key"));
        let text = keep(errors, string_value(source, value, "attributes value"));
        if let (Some(name), Some(text)) = (name, text) {
            scan_text_field(source, value, text, entry, false);
            found.push((name.to_string(), text.to_string()));
        }
    }
    found
}

/// Valid `ARCH`, `IMPL` and `VER` tokens inside a decoded text field. Malformed tokens are
/// recorded only when `malformed` is set: the spec names the fields that report them.
fn scan_text_field(
    source: &Source,
    node: &Node,
    decoded: &str,
    entry: &mut Entry,
    malformed: bool,
) {
    let Node::Scalar { span, style, .. } = node else {
        return;
    };
    for (line, token) in decoded_tokens(&source.lines, *span, *style, decoded) {
        match token {
            TokenMatch::Valid { role, id } if !matches!(role, LinkRole::Def | LinkRole::Ref) => {
                entry.links.push(Link {
                    role,
                    target_id: id,
                    source_id: None,
                    file: source.file.to_string(),
                    line,
                    origin: None,
                });
            }
            TokenMatch::Malformed { raw } if malformed => entry.malformed.push(MalformedToken {
                raw,
                file: source.file.to_string(),
                line,
            }),
            _ => {}
        }
    }
}

/// The entry ID: `None` when the value holds malformed tokens, which are recorded.
fn entry_id(source: &Source, node: &Node, entry: &mut Entry) -> Result<Option<String>, Diagnostic> {
    let text = id_text(source, node, "id")?;
    match reference(source, node, "id", text)? {
        Reference::Valid(LinkRole::Def, id, _) | Reference::Bare(id, _) => Ok(Some(id)),
        Reference::Malformed(raws) => {
            entry.record_malformed(source, raws);
            Ok(None)
        }
        Reference::Valid(..) => Err(source.error(node, "\"id\" must be a DEF token or a bare ID")),
    }
}

/// Reads one optional field into `requirement` and `entry`. Every error goes to `errors`.
fn apply_field(
    source: &Source,
    (key, value): (&str, &Node),
    requirement: &mut Requirement,
    entry: &mut Entry,
    errors: &mut Vec<Diagnostic>,
) {
    match key {
        "description" => {
            if let Some(text) = keep(errors, multiline(source, value, key)) {
                requirement.description = text;
                scan_text_field(source, value, &requirement.description, entry, true);
            }
        }
        "note" => {
            if let Some(text) = keep(errors, multiline(source, value, key)) {
                requirement.note = text;
                scan_text_field(source, value, &requirement.note, entry, true);
            }
        }
        "rationale" => {
            if let Some(text) = keep(errors, string_value(source, value, key)) {
                requirement.rationale = text.to_string();
                scan_text_field(source, value, &requirement.rationale, entry, false);
            }
        }
        "status" => {
            let allowed = ["active", "deprecated", "waived"];
            if let Some(text) = keep(errors, require_enum(source, value, key, &allowed)) {
                requirement.status = text;
                entry.declared.push(DeclaredField::Status);
            }
        }
        "coverage" => {
            if let Some(text) = keep(errors, require_enum(source, value, key, &["all", "any"])) {
                requirement.coverage_rule = text;
                entry.declared.push(DeclaredField::Coverage);
            }
        }
        "attributes" => {
            let found = attributes(source, value, entry, errors);
            requirement.attributes.extend(found);
        }
        _ => parse_refines(source, value, entry, errors),
    }
}

/// Reads one entry. Every field error of the entry is returned, not only the first.
fn parse_entry(source: &Source, node: &Node) -> Result<Entry, Vec<Diagnostic>> {
    let Node::Map { pairs, span } = node else {
        return Err(vec![
            source.error(node, "each requirement must be a mapping"),
        ]);
    };
    let mut errors = Vec::new();
    let mut entry = Entry::default();
    let (mut id, mut title) = (None, None);
    let mut requirement_fields: Vec<(&str, &Node)> = Vec::new();
    // Duplicate keys are rejected while the tree is built.
    for (key_node, value) in pairs {
        match keep(&mut errors, raw_scalar(source, key_node, "key")) {
            Some("id") => id = Some(value),
            Some("title") => title = Some(value),
            Some(
                key @ ("description" | "note" | "refines" | "status" | "rationale" | "coverage"
                | "attributes"),
            ) => requirement_fields.push((key, value)),
            _ => {}
        }
    }
    let line = line_of(*span);
    let id_node = id.filter(|n| !n.is_null());
    let title_node = title.filter(|n| !n.is_null());
    if id_node.is_none() {
        errors.push(parse_error(source.file, line, "requirement has no \"id\""));
    }
    if title_node.is_none() {
        errors.push(parse_error(
            source.file,
            line,
            "requirement has no \"title\"",
        ));
    }
    if let Some(node) = id_node {
        entry.id = keep(&mut errors, entry_id(source, node, &mut entry)).flatten();
    }
    let mut requirement = Requirement::new(entry.id.as_deref().unwrap_or(""), source.file, line);
    if let Some(node) = title_node {
        if let Some(text) = keep(&mut errors, string_value(source, node, "title")) {
            requirement.title = text.to_string();
            scan_text_field(source, node, &requirement.title, &mut entry, false);
        }
    }
    for field in requirement_fields {
        apply_field(source, field, &mut requirement, &mut entry, &mut errors);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    entry.requirement = entry.id.is_some().then_some(requirement);
    Ok(entry)
}

fn parse_refines(source: &Source, node: &Node, entry: &mut Entry, errors: &mut Vec<Diagnostic>) {
    let Node::Seq { items, .. } = node else {
        errors.push(source.error(node, "\"refines\" must be a list"));
        return;
    };
    for item in items {
        let Some(text) = keep(errors, id_text(source, item, "refines")) else {
            continue;
        };
        match keep(errors, reference(source, item, "refines", text)) {
            Some(Reference::Valid(LinkRole::Ref, id, line) | Reference::Bare(id, line)) => {
                entry.refines.push((id, line));
            }
            Some(Reference::Malformed(raws)) => entry.record_malformed(source, raws),
            Some(Reference::Valid(..)) => errors
                .push(source.error(item, "\"refines\" entries must be REF tokens or bare IDs")),
            None => {}
        }
    }
}

fn scan_error(file: &str, error: &ScanError) -> Diagnostic {
    let line = u32::try_from(error.marker().line()).unwrap_or(u32::MAX);
    parse_error(file, line, format!("invalid YAML: {}", error.info()))
}

fn requirement_items<'n>(source: &Source, root: &'n Node) -> Result<&'n [Node], Diagnostic> {
    match root {
        Node::Seq { items, .. } => Ok(items),
        Node::Map { pairs, .. } => {
            for (key, value) in pairs {
                if matches!(key, Node::Scalar { text, .. } if text == "requirements") {
                    return match value {
                        Node::Seq { items, .. } => Ok(items),
                        other => Err(source.error(other, "\"requirements\" must be a list")),
                    };
                }
            }
            Err(source.error(root, "mapping has no \"requirements\" list"))
        }
        other => Err(source.error(
            other,
            "expected a \"requirements\" list or a list of requirements",
        )),
    }
}

/// `relative` is the workspace-relative path with `/` separators. Line numbers are 1-based.
///
/// Every document of the stream is read, and a syntax error in any of them is `E_PARSE`. Syntax
/// and structure errors are `E_PARSE`. Malformed trace tokens are recorded, not errors.
pub fn extract_yaml(relative: &str, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    let mut builder = Builder::default();
    let mut parser = Parser::new_from_str(content);
    parser
        .load(&mut builder, true)
        .map_err(|e| vec![scan_error(relative, &e)])?;
    if !builder.errors.is_empty() {
        let errors = builder
            .errors
            .iter()
            .map(|(span, message)| parse_error(relative, line_of(*span), message.as_str()))
            .collect();
        return Err(errors);
    }
    let source = Source::new(relative, content);
    // No document at all (empty or comments only) holds no requirements. A null document is
    // a wrong type and goes through `requirement_items`.
    let mut items = Vec::new();
    let mut errors = Vec::new();
    for root in &builder.roots {
        match requirement_items(&source, root) {
            Ok(list) => items.extend(list),
            Err(error) => errors.push(error),
        }
    }
    let mut found = Extraction::default();
    for item in items {
        let entry = match parse_entry(&source, item) {
            Ok(entry) => entry,
            Err(found_errors) => {
                errors.extend(found_errors);
                continue;
            }
        };
        found.links.extend(entry.links);
        found.malformed_tokens.extend(entry.malformed);
        let Some(requirement) = entry.requirement else {
            continue;
        };
        found.links.push(Link {
            role: LinkRole::Def,
            target_id: requirement.id.clone(),
            source_id: None,
            file: relative.to_string(),
            line: requirement.line,
            origin: None,
        });
        for (target, line) in entry.refines {
            found.links.push(Link {
                role: LinkRole::Ref,
                target_id: target,
                source_id: Some(requirement.id.clone()),
                file: relative.to_string(),
                line,
                origin: None,
            });
        }
        let index = found.requirements.len();
        for field in entry.declared {
            found.declared.insert((index, field));
        }
        found.requirements.push(requirement);
    }
    if errors.is_empty() {
        Ok(found)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-0011: every invalid field of one entry is reported, not only the first.
    #[test]
    fn req_0011_two_invalid_enum_fields_give_two_diagnostics() {
        let text = "- id: A000000000000001\n  title: T\n  status: bogus\n  coverage: some\n";
        let errors = extract_yaml("r.yaml", text).expect_err("must fail");
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors[0].message.contains("invalid status \"bogus\""));
        assert!(errors[1].message.contains("invalid coverage \"some\""));
        assert_eq!((errors[0].line, errors[1].line), (Some(3), Some(4)));
    }

    /// REQ-0011: other per-field checks are collected too, across entries.
    #[test]
    fn req_0011_field_errors_of_all_entries_are_reported() {
        let text = "- id: A000000000000001\n  title: T\n  status: bogus\n  note: 5\n  \
                    attributes: x\n  refines: y\n\
                    - id: A000000000000002\n  coverage: some\n";
        let errors = extract_yaml("r.yaml", text).expect_err("must fail");
        let lines: Vec<_> = errors.iter().filter_map(|e| e.line).collect();
        assert_eq!(lines, [3, 4, 5, 6, 7, 8], "{errors:?}");
    }
}
