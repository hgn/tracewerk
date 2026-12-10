//! YAML adapter: requirement lists with exact line numbers (`kind = "yaml"`).
//!
//! `saphyr-parser` reports a span for every node. A serde based loader would drop those spans,
//! and the intermediate file needs the exact 1-based line of each entry and token.

use std::collections::BTreeSet;

use saphyr_parser::{Event, Parser, ScanError, Span, SpannedEventReceiver};

use super::yaml_scalar::{Kind, classify, decoded_tokens, line_of};
use super::{DeclaredField, Extraction, normalize_lf};
use crate::error::{Diagnostic, E_LONE_CR, E_PARSE};
use crate::model::{Link, LinkRole, MalformedToken, Requirement};
use crate::tokens::{TokenMatch, is_tracewerk_id, scan_line};

enum Node {
    Scalar {
        text: String,
        kind: Kind,
        span: Span,
    },
    Seq {
        items: Vec<Node>,
        span: Span,
    },
    Map {
        pairs: Vec<(Node, Node)>,
        span: Span,
    },
}

impl Node {
    fn span(&self) -> Span {
        match self {
            Node::Scalar { span, .. } | Node::Seq { span, .. } | Node::Map { span, .. } => *span,
        }
    }

    fn line(&self) -> u32 {
        line_of(self.span())
    }

    fn is_null(&self) -> bool {
        matches!(
            self,
            Node::Scalar {
                kind: Kind::Null,
                ..
            }
        )
    }
}

enum Open {
    Seq(Vec<Node>, Span),
    Map(Vec<(Node, Node)>, Option<Node>, Span),
}

/// Builds a node tree from parser events. Every document adds one root.
#[derive(Default)]
struct Builder {
    stack: Vec<Open>,
    roots: Vec<Node>,
    alias: Option<Span>,
}

impl Builder {
    fn place(&mut self, node: Node) {
        match self.stack.last_mut() {
            Some(Open::Seq(items, _)) => items.push(node),
            Some(Open::Map(pairs, key, _)) => match key.take() {
                Some(k) => pairs.push((k, node)),
                None => *key = Some(node),
            },
            None => self.roots.push(node),
        }
    }
}

impl<'input> SpannedEventReceiver<'input> for Builder {
    fn on_event(&mut self, event: Event<'input>, span: Span) {
        match event {
            Event::Scalar(text, style, _, tag) => {
                let kind = classify(&text, style, tag.as_deref());
                self.place(Node::Scalar {
                    text: text.into_owned(),
                    kind,
                    span,
                });
            }
            Event::SequenceStart(..) => self.stack.push(Open::Seq(Vec::new(), span)),
            Event::MappingStart(..) => self.stack.push(Open::Map(Vec::new(), None, span)),
            Event::SequenceEnd => {
                if let Some(Open::Seq(items, start)) = self.stack.pop() {
                    self.place(Node::Seq { items, span: start });
                }
            }
            Event::MappingEnd => {
                if let Some(Open::Map(pairs, _, start)) = self.stack.pop() {
                    self.place(Node::Map { pairs, span: start });
                }
            }
            Event::Alias(_) => self.alias = self.alias.or(Some(span)),
            _ => {}
        }
    }
}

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

/// A string value that may be null. `None` for null.
fn optional<'n>(
    source: &Source,
    node: &'n Node,
    name: &str,
) -> Result<Option<&'n str>, Diagnostic> {
    if node.is_null() {
        return Ok(None);
    }
    string_value(source, node, name).map(Some)
}

/// Like `optional`, with `\r\n` turned into `\n`. A lone `\r` is `E_LONE_CR`.
fn multiline(source: &Source, node: &Node, name: &str) -> Result<String, Diagnostic> {
    let Some(text) = optional(source, node, name)? else {
        return Ok(String::new());
    };
    normalize_lf(text).map_err(|_| {
        Diagnostic::error(
            E_LONE_CR,
            Some(source.file),
            Some(node.line()),
            "lone CR line ending",
        )
    })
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

/// What a whole `id` or `refines` value is.
enum Reference {
    /// The value is exactly one valid token.
    Valid(LinkRole, String),
    /// The value is exactly a bare ID.
    Bare(String),
    /// The value holds malformed tokens. Each is recorded and the value is not used.
    Malformed(Vec<String>),
}

/// Checks the whole value. Anything beside one valid token or one bare ID is an error, unless
/// the value holds malformed tokens: those are recorded (`E_MALFORMED_TOKEN`), not `E_PARSE`.
fn reference(
    source: &Source,
    node: &Node,
    name: &str,
    text: &str,
) -> Result<Reference, Diagnostic> {
    let text = text.trim();
    if is_tracewerk_id(text) {
        return Ok(Reference::Bare(text.to_string()));
    }
    let tokens: Vec<TokenMatch> = text.split('\n').flat_map(scan_line).collect();
    if let [TokenMatch::Valid { role, id }] = tokens.as_slice() {
        let name = role_name(*role);
        if text == format!("TW:{name}:{id}") || text == format!("TW_{name}_{id}") {
            return Ok(Reference::Valid(*role, id.clone()));
        }
    }
    let malformed: Vec<String> = tokens
        .into_iter()
        .filter_map(|t| match t {
            TokenMatch::Malformed { raw } => Some(raw),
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
    fn record_malformed(&mut self, source: &Source, node: &Node, raws: Vec<String>) {
        let line = node.line();
        for raw in raws {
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
) -> Result<Option<String>, Diagnostic> {
    let Some(value) = optional(source, node, name)? else {
        return Ok(None);
    };
    if allowed.contains(&value) {
        return Ok(Some(value.to_string()));
    }
    Err(source.error(
        node,
        format!(
            "invalid {name} \"{value}\" (expected {})",
            allowed.join(", ")
        ),
    ))
}

fn attributes(source: &Source, node: &Node) -> Result<Vec<(String, String)>, Diagnostic> {
    if node.is_null() {
        return Ok(Vec::new());
    }
    let Node::Map { pairs, .. } = node else {
        return Err(source.error(node, "\"attributes\" must be a mapping"));
    };
    pairs
        .iter()
        .map(|(key, value)| {
            let name = string_value(source, key, "attributes key")?.to_string();
            let text = optional(source, value, "attributes value")?.unwrap_or("");
            Ok((name, text.to_string()))
        })
        .collect()
}

/// Valid `ARCH`, `IMPL` and `VER` tokens and malformed tokens inside a decoded text field.
fn scan_text_field(source: &Source, node: &Node, decoded: &str, entry: &mut Entry) {
    let Node::Scalar { span, .. } = node else {
        return;
    };
    for (line, token) in decoded_tokens(&source.lines, *span, decoded) {
        match token {
            TokenMatch::Valid { role, id } if !matches!(role, LinkRole::Def | LinkRole::Ref) => {
                entry.links.push(Link {
                    role,
                    target_id: id,
                    source_id: None,
                    file: source.file.to_string(),
                    line,
                });
            }
            TokenMatch::Valid { .. } => {}
            TokenMatch::Malformed { raw } => entry.malformed.push(MalformedToken {
                raw,
                file: source.file.to_string(),
                line,
            }),
        }
    }
}

fn parse_entry(source: &Source, node: &Node) -> Result<Entry, Diagnostic> {
    let Node::Map { pairs, span } = node else {
        return Err(source.error(node, "each requirement must be a mapping"));
    };
    let mut entry = Entry::default();
    let mut seen = BTreeSet::new();
    let (mut id, mut title) = (None, None);
    let mut requirement_fields: Vec<(&str, &Node)> = Vec::new();
    for (key_node, value) in pairs {
        let key = raw_scalar(source, key_node, "key")?;
        if !seen.insert(key) {
            return Err(source.error(key_node, format!("duplicate key \"{key}\"")));
        }
        match key {
            "id" => id = Some(value),
            "title" => title = Some(value),
            "description" | "note" | "refines" | "status" | "rationale" | "coverage"
            | "attributes" => {
                requirement_fields.push((key, value));
            }
            _ => {}
        }
    }
    let line = line_of(*span);
    let id_node = id
        .filter(|n| !n.is_null())
        .ok_or_else(|| parse_error(source.file, line, "requirement has no \"id\""))?;
    let title_node = title
        .filter(|n| !n.is_null())
        .ok_or_else(|| parse_error(source.file, line, "requirement has no \"title\""))?;
    let id_text = raw_scalar(source, id_node, "id")?;
    entry.id = match reference(source, id_node, "id", id_text)? {
        Reference::Valid(LinkRole::Def, id) | Reference::Bare(id) => Some(id),
        Reference::Malformed(raws) => {
            entry.record_malformed(source, id_node, raws);
            None
        }
        Reference::Valid(..) => {
            return Err(source.error(id_node, "\"id\" must be a DEF token or a bare ID"));
        }
    };
    let mut requirement = Requirement::new(entry.id.as_deref().unwrap_or(""), source.file, line);
    requirement.title = string_value(source, title_node, "title")?.to_string();
    for (key, value) in requirement_fields {
        match key {
            "description" => {
                requirement.description = multiline(source, value, key)?;
                scan_text_field(source, value, &requirement.description, &mut entry);
            }
            "note" => {
                requirement.note = multiline(source, value, key)?;
                scan_text_field(source, value, &requirement.note, &mut entry);
            }
            "rationale" => {
                requirement.rationale = optional(source, value, key)?.unwrap_or("").to_string();
            }
            "status" => {
                let allowed = ["active", "deprecated", "waived"];
                if let Some(status) = require_enum(source, value, key, &allowed)? {
                    requirement.status = status;
                    entry.declared.push(DeclaredField::Status);
                }
            }
            "coverage" => {
                if let Some(rule) = require_enum(source, value, key, &["all", "any"])? {
                    requirement.coverage_rule = rule;
                    entry.declared.push(DeclaredField::Coverage);
                }
            }
            "attributes" => requirement.attributes.extend(attributes(source, value)?),
            _ => parse_refines(source, value, &mut entry)?,
        }
    }
    entry.requirement = entry.id.is_some().then_some(requirement);
    Ok(entry)
}

fn parse_refines(source: &Source, node: &Node, entry: &mut Entry) -> Result<(), Diagnostic> {
    if node.is_null() {
        return Ok(());
    }
    let Node::Seq { items, .. } = node else {
        return Err(source.error(node, "\"refines\" must be a list"));
    };
    for item in items {
        let text = raw_scalar(source, item, "refines")?;
        match reference(source, item, "refines", text)? {
            Reference::Valid(LinkRole::Ref, id) | Reference::Bare(id) => {
                entry.refines.push((id, item.line()));
            }
            Reference::Malformed(raws) => entry.record_malformed(source, item, raws),
            Reference::Valid(..) => {
                return Err(
                    source.error(item, "\"refines\" entries must be REF tokens or bare IDs")
                );
            }
        }
    }
    Ok(())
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
        other if other.is_null() => Ok(&[]),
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
    if let Some(span) = builder.alias {
        let message = "YAML aliases are not supported";
        return Err(vec![parse_error(relative, line_of(span), message)]);
    }
    let source = Source::new(relative, content);
    let mut items = Vec::new();
    for root in &builder.roots {
        items.extend(requirement_items(&source, root).map_err(|e| vec![e])?);
    }
    let mut found = Extraction::default();
    let mut errors = Vec::new();
    for item in items {
        let entry = match parse_entry(&source, item) {
            Ok(entry) => entry,
            Err(error) => {
                errors.push(error);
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
        });
        for (target, line) in entry.refines {
            found.links.push(Link {
                role: LinkRole::Ref,
                target_id: target,
                source_id: Some(requirement.id.clone()),
                file: relative.to_string(),
                line,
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
