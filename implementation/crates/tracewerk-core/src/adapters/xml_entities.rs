//! Internal general entities of a JUnit report.
//!
//! A well-formed report may declare entities in the internal subset of its `<!DOCTYPE>`.
//! This module reads those declarations and replaces each reference with its text. Nothing is
//! read from outside the document, and the total size of all replacements is limited, so a
//! report cannot make the adapter use much time or memory.

use std::cell::Cell;
use std::collections::HashMap;

use quick_xml::escape::unescape;

use super::xml_rules::{is_name, is_space};

/// Largest number of bytes that entity replacements may add to the output of one document.
const MAX_EXPANSION: usize = 1 << 20;
/// Deepest nesting of entity references. A reference loop reaches this depth.
const MAX_DEPTH: usize = 16;

enum Declared {
    Internal(String),
    /// Declared with `SYSTEM` or `PUBLIC`. The adapter never reads it.
    External,
}

/// The general entities that a document declares, plus the expansion budget that is left.
pub struct Entities {
    declared: HashMap<String, Declared>,
    budget: Cell<usize>,
}

impl Default for Entities {
    fn default() -> Self {
        Entities {
            declared: HashMap::new(),
            budget: Cell::new(MAX_EXPANSION),
        }
    }
}

/// Text up to the end of a quoted literal that starts at the start of `text`, and the rest.
fn literal(text: &str) -> Result<(&str, &str), String> {
    let quote = text
        .chars()
        .next()
        .filter(|&c| c == '"' || c == '\'')
        .ok_or_else(|| "invalid XML: quoted text is expected in the document type".to_string())?;
    let inner = &text[1..];
    let end = inner
        .find(quote)
        .ok_or_else(|| "invalid XML: quoted text is not closed in the document type".to_string())?;
    Ok((&inner[..end], &inner[end + 1..]))
}

/// Skips to the `>` that ends a declaration. Quoted text can contain `>`.
fn skip_declaration(text: &str) -> Result<&str, String> {
    let mut rest = text;
    loop {
        let Some(at) = rest.find(['>', '"', '\'']) else {
            return Err("invalid XML: declaration in the document type is not closed".to_string());
        };
        if rest.as_bytes()[at] == b'>' {
            return Ok(&rest[at + 1..]);
        }
        rest = literal(&rest[at..])?.1;
    }
}

/// Checks that every `&` in an entity value starts a complete reference.
fn check_value_references(value: &str) -> Result<(), String> {
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        let after = &rest[at + 1..];
        let end = after
            .find(';')
            .ok_or_else(|| "invalid XML: reference in an entity value is not closed".to_string())?;
        let name = &after[..end];
        if !(is_name(name) || name.starts_with('#')) {
            return Err(format!("invalid XML: '&{name};' is not a reference"));
        }
        rest = &after[end + 1..];
    }
    Ok(())
}

impl Entities {
    /// Reads the declarations of the internal subset. `doctype` is the text after
    /// `<!DOCTYPE`, up to the closing `>`. A document type without a subset declares nothing.
    pub fn from_doctype(doctype: &str) -> Result<Self, String> {
        let mut entities = Entities::default();
        let Some(subset) = Self::subset(doctype)? else {
            return Ok(entities);
        };
        let mut rest = subset;
        loop {
            rest = rest.trim_start_matches(is_space);
            if let Some(after) = rest.strip_prefix(']') {
                if after.trim_matches(is_space).is_empty() {
                    return Ok(entities);
                }
                return Err("invalid XML: text after the document type subset".to_string());
            }
            rest = if let Some(after) = rest.strip_prefix("<!--") {
                after
                    .split_once("-->")
                    .ok_or("invalid XML: comment in the document type is not closed")?
                    .1
            } else if let Some(after) = rest.strip_prefix("<?") {
                after
                    .split_once("?>")
                    .ok_or("invalid XML: instruction in the document type is not closed")?
                    .1
            } else if let Some(after) = rest.strip_prefix("<!ENTITY") {
                entities.declare(after)?
            } else if rest.starts_with("<!ELEMENT")
                || rest.starts_with("<!ATTLIST")
                || rest.starts_with("<!NOTATION")
            {
                skip_declaration(rest)?
            } else if rest.starts_with('%') {
                rest.split_once(';')
                    .ok_or("invalid XML: parameter entity reference is not closed")?
                    .1
            } else {
                return Err("invalid XML: unexpected text in the document type".to_string());
            };
        }
    }

    /// The text from `[` of the internal subset, or `None` when there is no subset.
    fn subset(doctype: &str) -> Result<Option<&str>, String> {
        let rest = doctype.trim_start_matches(is_space);
        let name_end = rest.find(|c| is_space(c) || c == '[').unwrap_or(rest.len());
        if !is_name(&rest[..name_end]) {
            return Err("invalid XML: document type has no valid name".to_string());
        }
        let mut rest = &rest[name_end..];
        while let Some(at) = rest.find(['[', '"', '\'']) {
            if rest.as_bytes()[at] == b'[' {
                return Ok(Some(&rest[at + 1..]));
            }
            rest = literal(&rest[at..])?.1;
        }
        Ok(None)
    }

    /// Reads one `<!ENTITY` declaration, after the keyword. Returns the text after its `>`.
    fn declare<'a>(&mut self, after_keyword: &'a str) -> Result<&'a str, String> {
        let bad = || "invalid XML: entity declaration is not valid".to_string();
        if !after_keyword.starts_with(is_space) {
            return Err(bad());
        }
        let rest = after_keyword.trim_start_matches(is_space);
        if rest.starts_with('%') {
            return skip_declaration(rest);
        }
        let name_end = rest.find(is_space).ok_or_else(bad)?;
        let name = &rest[..name_end];
        if !is_name(name) {
            return Err(bad());
        }
        let rest = rest[name_end..].trim_start_matches(is_space);
        let (declared, rest) = if rest.starts_with(['"', '\'']) {
            let (value, rest) = literal(rest)?;
            check_value_references(value)?;
            (Declared::Internal(value.to_string()), rest)
        } else if rest.starts_with("SYSTEM") || rest.starts_with("PUBLIC") {
            let rest = skip_declaration(rest)?;
            self.declared
                .entry(name.to_string())
                .or_insert(Declared::External);
            return Ok(rest);
        } else {
            return Err(bad());
        };
        let rest = rest.trim_start_matches(is_space);
        let rest = rest.strip_prefix('>').ok_or_else(bad)?;
        self.declared.entry(name.to_string()).or_insert(declared);
        Ok(rest)
    }

    /// Decodes `raw`, which holds text and references. `attribute` is true for an attribute
    /// value, where an external entity and a `<` in a replacement text are not allowed.
    pub fn decode(&self, raw: &str, attribute: bool) -> Result<String, String> {
        let mut out = String::new();
        self.expand(raw, attribute, 0, &mut out)?;
        Ok(out)
    }

    /// Decodes the single reference `&name;`.
    pub fn reference(&self, name: &str, attribute: bool) -> Result<String, String> {
        self.decode(&format!("&{name};"), attribute)
    }

    fn charge(&self, bytes: usize) -> Result<(), String> {
        let left = self
            .budget
            .get()
            .checked_sub(bytes)
            .ok_or("invalid XML: entity replacements are too large")?;
        self.budget.set(left);
        Ok(())
    }

    fn expand(
        &self,
        raw: &str,
        attribute: bool,
        depth: usize,
        out: &mut String,
    ) -> Result<(), String> {
        let mut rest = raw;
        while !rest.is_empty() {
            let Some(at) = rest.find('&') else {
                self.push_literal(rest, attribute, depth, out)?;
                break;
            };
            self.push_literal(&rest[..at], attribute, depth, out)?;
            let end = rest[at..]
                .find(';')
                .ok_or("invalid XML: reference is not closed")?
                + at;
            let reference = &rest[at..=end];
            let name = &reference[1..reference.len() - 1];
            rest = &rest[end + 1..];
            if depth > 0 {
                // Count each reference, so that nesting without any text is limited too.
                self.charge(reference.len())?;
            }
            if name.starts_with('#') || matches!(name, "lt" | "gt" | "amp" | "apos" | "quot") {
                let text = unescape(reference).map_err(|e| format!("invalid XML: {e}"))?;
                self.push_decoded(&text, depth, out)?;
                continue;
            }
            match self.declared.get(name) {
                None => return Err(format!("invalid XML: entity '{name}' is not declared")),
                Some(Declared::External) if attribute => {
                    return Err(format!(
                        "invalid XML: external entity '{name}' in an attribute"
                    ));
                }
                Some(Declared::External) => {}
                Some(Declared::Internal(_)) if depth >= MAX_DEPTH => {
                    return Err(format!("invalid XML: entity '{name}' is nested too deeply"));
                }
                Some(Declared::Internal(value)) => {
                    if attribute && value.contains('<') {
                        return Err(format!(
                            "invalid XML: entity '{name}' holds '<' in an attribute"
                        ));
                    }
                    self.expand(value, attribute, depth + 1, out)?;
                }
            }
        }
        Ok(())
    }

    /// Adds text that stands as it is. Inside an entity of an attribute, each tab and line
    /// break becomes one space, like the literal text of the attribute itself.
    fn push_literal(
        &self,
        text: &str,
        attribute: bool,
        depth: usize,
        out: &mut String,
    ) -> Result<(), String> {
        if depth == 0 || !attribute {
            return self.push_decoded(text, depth, out);
        }
        let text = text.replace("\r\n", "\n").replace(['\t', '\n', '\r'], " ");
        self.push_decoded(&text, depth, out)
    }

    fn push_decoded(&self, text: &str, depth: usize, out: &mut String) -> Result<(), String> {
        if depth > 0 {
            self.charge(text.len())?;
        }
        out.push_str(text);
        Ok(())
    }
}
