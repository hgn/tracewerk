//! Markdown adapter: `TW:DEF` heading blocks with metadata lines (`kind = "markdown"`).

use std::collections::BTreeSet;

use super::{DeclaredField, Extraction};
use crate::error::{Diagnostic, E_PARSE};
use crate::model::{Link, LinkRole, MalformedToken, Requirement};
use crate::tokens::{TokenMatch, scan_line};

const DEF_PREFIX: &str = "TW:DEF:";
const ID_LEN: usize = 16;

/// One open requirement block. The description is complete only when the block closes.
struct Block {
    level: usize,
    requirement: Requirement,
    body: Vec<String>,
    keys: BTreeSet<String>,
}

impl Block {
    fn finish(mut self) -> Requirement {
        let blank = |line: &String| line.trim().is_empty();
        while self.body.last().is_some_and(blank) {
            self.body.pop();
        }
        let skip = self.body.iter().take_while(|l| blank(l)).count();
        self.requirement.description = self.body[skip..].join("\n");
        self.requirement
    }
}

/// `(level, text)` of an ATX heading line. The text has leading blanks removed.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|&b| b == b'#').count();
    let rest = &line[level..];
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None;
    }
    Some((level, rest.trim_start()))
}

/// The ID and title when heading text opens with a `TW:DEF` token.
fn definition(text: &str) -> Option<(String, &str)> {
    if !text.starts_with(DEF_PREFIX) {
        return None;
    }
    match scan_line(text).into_iter().next()? {
        TokenMatch::Valid {
            role: LinkRole::Def,
            id,
        } if text[DEF_PREFIX.len()..].starts_with(id.as_str()) => {
            let title = text[DEF_PREFIX.len() + ID_LEN..].trim();
            Some((id, title))
        }
        _ => None,
    }
}

/// Splits `key: value` for the metadata keys. `None` when the line is not metadata.
///
/// An attribute key is the text after `attr.`, kept as written. It has no whitespace.
fn metadata(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    let plain = matches!(key, "status" | "rationale" | "coverage" | "note");
    let attribute = key
        .strip_prefix("attr.")
        .is_some_and(|name| !name.is_empty() && !name.contains(char::is_whitespace));
    (plain || attribute).then(|| (key, value.trim()))
}

fn parse_error(file: &str, line: u32, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(E_PARSE, Some(file), Some(line), message)
}

/// Applies one metadata line to the block. Returns the error text when it is invalid.
fn apply(block: &mut Block, found: &mut Extraction, key: &str, value: &str) -> Result<(), String> {
    // The block closes into `requirements` later, and it is the only open one.
    let index = found.requirements.len();
    if !block.keys.insert(key.to_string()) {
        return Err(format!(
            "duplicate metadata key \"{key}\" in requirement block"
        ));
    }
    let requirement = &mut block.requirement;
    let mut declare = |field| {
        found.declared.insert((index, field));
    };
    match key {
        "status" => {
            if !matches!(value, "active" | "deprecated" | "waived") {
                return Err(format!(
                    "invalid status \"{value}\" (expected active, deprecated or waived)"
                ));
            }
            requirement.status = value.to_string();
            declare(DeclaredField::Status);
        }
        "coverage" => {
            if !matches!(value, "all" | "any") {
                return Err(format!(
                    "invalid coverage \"{value}\" (expected all or any)"
                ));
            }
            requirement.coverage_rule = value.to_string();
            declare(DeclaredField::Coverage);
        }
        "rationale" => requirement.rationale = value.to_string(),
        "note" => requirement.note = value.to_string(),
        _ => {
            let name = key.strip_prefix("attr.").unwrap_or(key);
            requirement
                .attributes
                .insert(name.to_string(), value.to_string());
        }
    }
    Ok(())
}

/// `relative` is the workspace-relative path with `/` separators. Line numbers are 1-based.
///
/// Every metadata and enum error is collected, so one run reports them all.
pub fn extract_markdown(relative: &str, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    let mut found = Extraction::default();
    let mut errors = Vec::new();
    let mut block: Option<Block> = None;
    let last = content.split('\n').count() - 1;
    for (index, raw_line) in content.split('\n').enumerate() {
        // Only a `\r` before a `\n` is a CRLF ending, as in the text adapter.
        let line = match raw_line.strip_suffix('\r') {
            Some(stripped) if index < last => stripped,
            _ => raw_line,
        };
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let head = heading(line);
        if let Some((level, text)) = head {
            let defined = definition(text);
            let closes = defined.is_some() || block.as_ref().is_some_and(|b| level <= b.level);
            if closes {
                found.requirements.extend(block.take().map(Block::finish));
            }
            if defined.is_none() {
                // A lower heading inside the open block is part of its body.
                if let Some(open) = block.as_mut() {
                    open.body.push(line.to_string());
                }
            }
            if let Some((id, title)) = defined {
                let mut requirement = Requirement::new(&id, relative, number);
                requirement.title = title.to_string();
                found.links.push(Link {
                    role: LinkRole::Def,
                    target_id: id,
                    source_id: None,
                    file: relative.to_string(),
                    line: number,
                });
                block = Some(Block {
                    level,
                    requirement,
                    body: Vec::new(),
                    keys: BTreeSet::new(),
                });
            }
        } else if let Some(open) = block.as_mut() {
            match metadata(line) {
                Some((key, value)) => {
                    if let Err(message) = apply(open, &mut found, key, value) {
                        errors.push(parse_error(relative, number, message));
                    }
                }
                None => open.body.push(line.to_string()),
            }
        }
        let current = block.as_ref().map(|b| b.requirement.id.as_str());
        for token in scan_line(line) {
            match token {
                // The definition heading adds its own link above.
                TokenMatch::Valid {
                    role: LinkRole::Def,
                    ..
                } => {}
                TokenMatch::Valid { role, id } => found.links.push(Link {
                    role,
                    target_id: id,
                    source_id: (role == LinkRole::Ref)
                        .then(|| current.map(str::to_string))
                        .flatten(),
                    file: relative.to_string(),
                    line: number,
                }),
                TokenMatch::Malformed { raw } => found.malformed_tokens.push(MalformedToken {
                    raw,
                    file: relative.to_string(),
                    line: number,
                }),
            }
        }
    }
    found.requirements.extend(block.take().map(Block::finish));
    if errors.is_empty() {
        Ok(found)
    } else {
        Err(errors)
    }
}
