//! XML 1.0 well-formedness rules that the `quick-xml` event reader does not enforce.
//!
//! The JUnit adapter calls these on every event, so a report that is not well-formed XML is
//! always an error and never gives testcase results. Each check returns a short message.

/// `Char` production: the characters that XML 1.0 allows in a document.
pub fn is_xml_char(c: char) -> bool {
    matches!(c,
        '\t' | '\n' | '\r'
        | '\u{20}'..='\u{D7FF}'
        | '\u{E000}'..='\u{FFFD}'
        | '\u{10000}'..='\u{10FFFF}')
}

/// Byte offset and message of the first character that XML 1.0 does not allow.
pub fn first_illegal_char(text: &str) -> Option<(usize, String)> {
    text.char_indices()
        .find(|&(_, c)| !is_xml_char(c))
        .map(|(at, c)| {
            (
                at,
                format!("invalid XML: character U+{:04X} is not allowed", c as u32),
            )
        })
}

fn is_name_start(c: char) -> bool {
    matches!(c,
        ':' | 'A'..='Z' | '_' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

fn is_name_char(c: char) -> bool {
    is_name_start(c)
        || matches!(c,
            '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

/// `Name` production.
pub fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(is_name_start) && chars.all(is_name_char)
}

pub fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Checks the content of a start tag or empty-element tag (the text between `<` and `>`,
/// without the closing `/`): `Name (S Name Eq AttValue)* S?`. Attribute names must be unique.
pub fn check_tag(body: &str) -> Result<(), String> {
    let name_end = body.find(is_space).unwrap_or(body.len());
    if !is_name(&body[..name_end]) {
        return Err(format!(
            "invalid XML: '{}' is not an element name",
            &body[..name_end]
        ));
    }
    let mut rest = &body[name_end..];
    let mut seen: Vec<&str> = Vec::new();
    loop {
        let trimmed = rest.trim_start_matches(is_space);
        if trimmed.is_empty() {
            return Ok(());
        }
        if trimmed.len() == rest.len() {
            return Err("invalid XML: white space is missing between attributes".to_string());
        }
        let key_end = trimmed
            .find(|c| is_space(c) || c == '=')
            .unwrap_or(trimmed.len());
        let key = &trimmed[..key_end];
        if !is_name(key) {
            return Err(format!("invalid XML: '{key}' is not an attribute name"));
        }
        if seen.contains(&key) {
            return Err(format!("invalid XML: duplicate attribute '{key}'"));
        }
        seen.push(key);
        let after_key = trimmed[key_end..].trim_start_matches(is_space);
        let Some(after_eq) = after_key.strip_prefix('=') else {
            return Err(format!("invalid XML: attribute '{key}' has no value"));
        };
        let value = after_eq.trim_start_matches(is_space);
        let Some(quote) = value.chars().next().filter(|&c| c == '"' || c == '\'') else {
            return Err(format!(
                "invalid XML: value of attribute '{key}' is not quoted"
            ));
        };
        let inner = &value[1..];
        let Some(end) = inner.find(quote) else {
            return Err(format!(
                "invalid XML: value of attribute '{key}' is not closed"
            ));
        };
        if inner[..end].contains('<') {
            return Err("invalid XML: '<' in an attribute value".to_string());
        }
        rest = &inner[end + 1..];
    }
}

/// Checks the content of a processing instruction: a valid target that is not `xml`.
pub fn check_processing_instruction(content: &str) -> Result<(), String> {
    let target = &content[..content.find(is_space).unwrap_or(content.len())];
    if !is_name(target) {
        return Err("invalid XML: processing instruction has no valid target".to_string());
    }
    if target.eq_ignore_ascii_case("xml") {
        return Err("invalid XML: reserved processing instruction target 'xml'".to_string());
    }
    Ok(())
}

/// Checks the content of a comment: no `--` and no trailing `-`.
pub fn check_comment(content: &str) -> Result<(), String> {
    if content.contains("--") || content.ends_with('-') {
        return Err("invalid XML: '--' inside a comment".to_string());
    }
    Ok(())
}

/// Checks character data: `]]>` is not allowed in it.
pub fn check_char_data(text: &str) -> Result<(), String> {
    if text.contains("]]>") {
        return Err("invalid XML: ']]>' in character data".to_string());
    }
    Ok(())
}

fn is_enc_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn is_version_num(text: &str) -> bool {
    text.strip_prefix("1.")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Reads `name Eq quoted-value` from the start of `rest`. Returns the value and the text after it.
fn pseudo_attribute<'a>(rest: &'a str, name: &str) -> Result<(&'a str, &'a str), String> {
    let bad = |what: &str| format!("invalid XML: XML declaration {what} '{name}'");
    let after = rest
        .strip_prefix(name)
        .ok_or_else(|| bad("does not have"))?
        .trim_start_matches(is_space);
    let after = after
        .strip_prefix('=')
        .ok_or_else(|| bad("has no '=' after"))?
        .trim_start_matches(is_space);
    let quote = after
        .chars()
        .next()
        .filter(|&c| c == '"' || c == '\'')
        .ok_or_else(|| bad("has an unquoted value for"))?;
    let inner = &after[1..];
    let end = inner
        .find(quote)
        .ok_or_else(|| bad("has an unterminated value for"))?;
    Ok((&inner[..end], &inner[end + 1..]))
}

/// Checks the content of an XML declaration (the text between `<?` and `?>`):
/// `xml S version Eq VersionNum (S encoding Eq EncName)? (S standalone Eq ('yes'|'no'))? S?`.
pub fn check_declaration(content: &str) -> Result<(), String> {
    let rest = content
        .strip_prefix("xml")
        .ok_or_else(|| "invalid XML: XML declaration does not start with 'xml'".to_string())?;
    let spaced = |text: &'_ str| -> Result<(), String> {
        if text.starts_with(is_space) {
            Ok(())
        } else {
            Err("invalid XML: white space is missing in the XML declaration".to_string())
        }
    };
    spaced(rest)?;
    let (version, rest) = pseudo_attribute(rest.trim_start_matches(is_space), "version")?;
    if !is_version_num(version) {
        return Err(format!("invalid XML: '{version}' is not a version number"));
    }
    let mut rest = rest;
    if rest.trim_start_matches(is_space).starts_with("encoding") {
        spaced(rest)?;
        let (encoding, after) = pseudo_attribute(rest.trim_start_matches(is_space), "encoding")?;
        if !is_enc_name(encoding) {
            return Err(format!("invalid XML: '{encoding}' is not an encoding name"));
        }
        rest = after;
    }
    if rest.trim_start_matches(is_space).starts_with("standalone") {
        spaced(rest)?;
        let (value, after) = pseudo_attribute(rest.trim_start_matches(is_space), "standalone")?;
        if value != "yes" && value != "no" {
            return Err(format!(
                "invalid XML: standalone value '{value}' is not yes or no"
            ));
        }
        rest = after;
    }
    if rest.trim_start_matches(is_space).is_empty() {
        Ok(())
    } else {
        Err("invalid XML: unexpected text in the XML declaration".to_string())
    }
}
