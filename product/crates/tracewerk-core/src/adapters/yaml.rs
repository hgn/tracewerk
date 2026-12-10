//! YAML adapter: requirement lists with exact line numbers (`kind = "yaml"`).
//!
//! `saphyr-parser` reports a span for every node. A serde based loader would drop those spans,
//! and the intermediate file needs the exact 1-based line of each entry and token.

use std::collections::BTreeSet;

use saphyr_parser::{Event, Parser, ScalarStyle, ScanError, Span, SpannedEventReceiver};

use super::{DeclaredField, Extraction};
use crate::error::{Diagnostic, E_PARSE};
use crate::model::{Link, LinkRole, MalformedToken, Requirement};
use crate::tokens::{TokenMatch, is_tracewerk_id, scan_line};

enum Node {
    Scalar {
        text: String,
        plain: bool,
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
        matches!(self, Node::Scalar { text, plain: true, .. } if matches!(text.as_str(), "" | "~" | "null"))
    }
}

fn line_of(span: Span) -> u32 {
    u32::try_from(span.start.line()).unwrap_or(u32::MAX)
}

enum Open {
    Seq(Vec<Node>, Span),
    Map(Vec<(Node, Node)>, Option<Node>, Span),
}

/// Builds a node tree from parser events. Only the first document is kept.
#[derive(Default)]
struct Builder {
    stack: Vec<Open>,
    root: Option<Node>,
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
            None => self.root = Some(node),
        }
    }
}

impl<'input> SpannedEventReceiver<'input> for Builder {
    fn on_event(&mut self, event: Event<'input>, span: Span) {
        match event {
            Event::Scalar(text, style, ..) => {
                let plain = style == ScalarStyle::Plain;
                self.place(Node::Scalar {
                    text: text.into_owned(),
                    plain,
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

    /// Source text of every line a scalar covers, cut to the scalar on its first and last line.
    /// `Marker` columns count chars, so they are converted to byte offsets.
    fn scalar_lines(&self, span: Span) -> Vec<(u32, &'a str)> {
        let (start, end) = (span.start, span.end);
        let mut found = Vec::new();
        for number in start.line()..=end.line() {
            let Some(&text) = self.lines.get(number - 1) else {
                break;
            };
            let first = number == start.line();
            let last = number == end.line();
            if last && !first && end.col() == 0 {
                break;
            }
            let from = if first { start.col() } else { 0 };
            let to = if last { Some(end.col()) } else { None };
            let cut = |chars: usize| {
                text.char_indices()
                    .nth(chars)
                    .map_or(text.len(), |(i, _)| i)
            };
            let begin = cut(from);
            let stop = to.map_or(text.len(), cut).max(begin);
            found.push((
                u32::try_from(number).unwrap_or(u32::MAX),
                &text[begin..stop],
            ));
        }
        found
    }
}

/// Reads a scalar value. Wrong node types are `E_PARSE`.
fn scalar<'n>(source: &Source, node: &'n Node, name: &str) -> Result<&'n str, Diagnostic> {
    match node {
        Node::Scalar { text, .. } => Ok(text),
        _ => Err(source.error(node, format!("\"{name}\" must be a text value"))),
    }
}

/// A scalar that may be null. `None` for null.
fn optional<'n>(
    source: &Source,
    node: &'n Node,
    name: &str,
) -> Result<Option<&'n str>, Diagnostic> {
    if node.is_null() {
        return Ok(None);
    }
    scalar(source, node, name).map(Some)
}

fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Role of the single token that makes up the whole value, or the malformed token.
enum Reference {
    Valid(LinkRole, String),
    Malformed(String),
    Bare(String),
}

fn reference(
    source: &Source,
    node: &Node,
    name: &str,
    text: &str,
) -> Result<Reference, Diagnostic> {
    let text = text.trim();
    if text.starts_with("TW:") || text.starts_with("TW_") {
        return match scan_line(text).as_slice() {
            [TokenMatch::Valid { role, id }] => Ok(Reference::Valid(*role, id.clone())),
            [TokenMatch::Malformed { raw }] => Ok(Reference::Malformed(raw.clone())),
            _ => Err(source.error(node, format!("invalid \"{name}\" value \"{text}\""))),
        };
    }
    if is_tracewerk_id(text) {
        return Ok(Reference::Bare(text.to_string()));
    }
    Err(source.error(
        node,
        format!("invalid \"{name}\" value \"{text}\" (expected a Tracewerk ID)"),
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
            let name = scalar(source, key, "attributes key")?.to_string();
            let text = optional(source, value, "attributes value")?.unwrap_or("");
            Ok((name, text.to_string()))
        })
        .collect()
}

/// Valid `ARCH`, `IMPL` and `VER` tokens and malformed tokens inside a text field.
fn scan_text_field(source: &Source, node: &Node, entry: &mut Entry) {
    let Node::Scalar { span, .. } = node else {
        return;
    };
    for (line, text) in source.scalar_lines(*span) {
        for token in scan_line(text) {
            match token {
                TokenMatch::Valid { role, id }
                    if !matches!(role, LinkRole::Def | LinkRole::Ref) =>
                {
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
}

fn parse_entry(source: &Source, node: &Node) -> Result<Entry, Diagnostic> {
    let Node::Map { pairs, span } = node else {
        return Err(source.error(node, "each requirement must be a mapping"));
    };
    let mut entry = Entry::default();
    let mut seen = BTreeSet::new();
    let (mut id, mut title) = (None, None);
    let mut text_fields = Vec::new();
    let mut requirement_fields: Vec<(&str, &Node)> = Vec::new();
    for (key_node, value) in pairs {
        let key = scalar(source, key_node, "key")?;
        if !seen.insert(key) {
            return Err(source.error(key_node, format!("duplicate key \"{key}\"")));
        }
        match key {
            "id" => id = Some(value),
            "title" => title = Some(value),
            "description" | "note" => {
                text_fields.push(value);
                requirement_fields.push((key, value));
            }
            "refines" | "status" | "rationale" | "coverage" | "attributes" => {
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
    let id_text = scalar(source, id_node, "id")?;
    entry.id = match reference(source, id_node, "id", id_text)? {
        Reference::Valid(LinkRole::Def, id) => Some(id),
        Reference::Bare(id) => Some(id),
        Reference::Malformed(raw) => {
            entry.malformed.push(MalformedToken {
                raw,
                file: source.file.to_string(),
                line: id_node.line(),
            });
            None
        }
        Reference::Valid(..) => {
            return Err(source.error(id_node, "\"id\" must be a DEF token or a bare ID"));
        }
    };
    let mut requirement = Requirement::new(entry.id.as_deref().unwrap_or(""), source.file, line);
    requirement.title = scalar(source, title_node, "title")?.to_string();
    for (key, value) in requirement_fields {
        match key {
            "description" => {
                requirement.description = optional(source, value, key)?.map(lf).unwrap_or_default();
            }
            "note" => requirement.note = optional(source, value, key)?.map(lf).unwrap_or_default(),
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
    for node in text_fields {
        scan_text_field(source, node, &mut entry);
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
        let text = scalar(source, item, "refines")?;
        match reference(source, item, "refines", text)? {
            Reference::Valid(LinkRole::Ref, id) | Reference::Bare(id) => {
                entry.refines.push((id, item.line()));
            }
            Reference::Malformed(raw) => entry.malformed.push(MalformedToken {
                raw,
                file: source.file.to_string(),
                line: item.line(),
            }),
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
                        other if other.is_null() => Ok(&[]),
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
/// Syntax and structure errors are `E_PARSE`. Malformed trace tokens are recorded, not errors.
pub fn extract_yaml(relative: &str, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    let mut builder = Builder::default();
    let mut parser = Parser::new_from_str(content);
    parser
        .load(&mut builder, false)
        .map_err(|e| vec![scan_error(relative, &e)])?;
    if let Some(span) = builder.alias {
        let message = "YAML aliases are not supported";
        return Err(vec![parse_error(relative, line_of(span), message)]);
    }
    let Some(root) = builder.root else {
        return Ok(Extraction::default());
    };
    let source = Source::new(relative, content);
    let items = requirement_items(&source, &root).map_err(|e| vec![e])?;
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
        for field in entry.declared {
            found
                .declared
                .insert((relative.to_string(), requirement.line, field));
        }
        found.requirements.push(requirement);
    }
    if errors.is_empty() {
        Ok(found)
    } else {
        Err(errors)
    }
}
