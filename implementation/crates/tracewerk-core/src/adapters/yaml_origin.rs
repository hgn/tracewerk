//! Source lines of decoded text in double-quoted YAML scalars.
//!
//! A double-quoted scalar folds line breaks and decodes escapes, so a token made by an escape is
//! not in the source text. This module decodes the source again, line by line, and records the
//! source line that each part of the decoded text comes from.

/// `(offset in the decoded text, source line)` for each source line that adds text.
pub(super) type Origins = Vec<(usize, u32)>;

/// One source line of the scalar, cut to its content.
struct Part {
    line: u32,
    text: String,
    /// The line ends with an escaped line break (`\` before the break).
    joined: bool,
}

/// Number of `\` right before the end of `text`.
fn trailing_backslashes(text: &str) -> usize {
    text.bytes().rev().take_while(|&b| b == b'\\').count()
}

fn is_blank_char(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Applies the line rules: no leading blanks after the first line, no trailing blanks before a
/// break (unless an escape makes them content).
fn parts(lines: &[(u32, &str)]) -> Vec<Part> {
    let count = lines.len();
    let mut found = Vec::new();
    for (index, &(line, raw)) in lines.iter().enumerate() {
        let mut text = raw;
        if index == 0 {
            text = text.strip_prefix('"').unwrap_or(text);
        } else {
            text = text.trim_start_matches(is_blank_char);
        }
        let last = index + 1 == count;
        if last && text.ends_with('"') && trailing_backslashes(&text[..text.len() - 1]) % 2 == 0 {
            text = &text[..text.len() - 1];
        }
        let mut joined = false;
        if !last {
            if trailing_backslashes(text) % 2 == 1 {
                joined = true;
                text = &text[..text.len() - 1];
            } else {
                while text.ends_with(is_blank_char)
                    && trailing_backslashes(&text[..text.len() - 1]) % 2 == 0
                {
                    text = &text[..text.len() - 1];
                }
            }
        }
        found.push(Part {
            line,
            text: text.to_string(),
            joined,
        });
    }
    found
}

/// Decodes the escapes of one line. `None` for an escape this decoder does not know.
fn unescape(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let digits = |chars: &mut std::str::Chars, count: usize| {
            let hex: String = chars.by_ref().take(count).collect();
            let valid = hex.len() == count && hex.bytes().all(|b| b.is_ascii_hexdigit());
            u32::from_str_radix(&hex, 16)
                .ok()
                .filter(|_| valid)
                .and_then(char::from_u32)
        };
        out.push(match chars.next()? {
            '0' => '\0',
            'a' => '\u{7}',
            'b' => '\u{8}',
            't' | '\t' => '\t',
            'n' => '\n',
            'v' => '\u{b}',
            'f' => '\u{c}',
            'r' => '\r',
            'e' => '\u{1b}',
            ' ' => ' ',
            '"' => '"',
            '/' => '/',
            '\\' => '\\',
            'N' => '\u{85}',
            '_' => '\u{a0}',
            'L' => '\u{2028}',
            'P' => '\u{2029}',
            'x' => digits(&mut chars, 2)?,
            'u' => digits(&mut chars, 4)?,
            'U' => digits(&mut chars, 8)?,
            _ => return None,
        });
    }
    Some(out)
}

/// The origins of `decoded`, or `None` when this decoder does not reproduce `decoded` exactly.
/// `lines` are the source lines the scalar covers, from its opening quote to its closing quote.
pub(super) fn double_quoted_origins(lines: &[(u32, &str)], decoded: &str) -> Option<Origins> {
    let parts = parts(lines);
    let mut out = String::new();
    let mut origins = Vec::new();
    let mut index = 0;
    while index < parts.len() {
        let part = parts.get(index)?;
        if !part.text.is_empty() {
            origins.push((out.len(), part.line));
            out.push_str(&unescape(&part.text)?);
        }
        if index + 1 == parts.len() {
            break;
        }
        // Blank lines up to the next line with text, or the closing line.
        let mut next = index + 1;
        while next + 1 < parts.len() && parts.get(next)?.text.is_empty() {
            next += 1;
        }
        let blanks = next - index - 1;
        match (part.joined, blanks) {
            (false, 0) => out.push(' '),
            (_, count) => out.push_str(&"\n".repeat(count)),
        }
        index = next;
    }
    if out == decoded {
        return Some(origins);
    }
    // The decoded text may have had `\r\n` turned into `\n`: map the offsets the same way.
    (out.replace("\r\n", "\n") == decoded).then(|| {
        origins
            .into_iter()
            .map(|(offset, line)| (normalized_offset(&out, offset), line))
            .collect()
    })
}

/// Offset in the text with `\r\n` turned into `\n` of the byte at `offset` in `text`.
fn normalized_offset(text: &str, offset: usize) -> usize {
    let (before, after) = text.split_at(offset);
    let mut before = before.replace("\r\n", "\n");
    // A `\r` that ends the prefix joins a `\n` that starts the rest: the pair is one `\n`.
    if before.ends_with('\r') && after.starts_with('\n') {
        before.pop();
    }
    before.len()
}

/// Source line of the decoded byte at `offset`.
pub(super) fn line_at(origins: &Origins, offset: usize) -> Option<u32> {
    origins
        .iter()
        .rev()
        .find(|(start, _)| *start <= offset)
        .map(|&(_, line)| line)
}
