//! Source lines of decoded text in double-quoted YAML scalars.
//!
//! A double-quoted scalar folds line breaks and decodes escapes, so a token made by an escape is
//! not in the source text. This module decodes the raw source again, escape by escape, and records
//! the source line that each part of the decoded text comes from.

/// `(offset in the decoded text, source line)` for each source line that adds text.
pub(super) type Origins = Vec<(usize, u32)>;

fn is_blank_char(c: char) -> bool {
    c == ' ' || c == '\t'
}

type Chars<'a> = std::str::Chars<'a>;

/// `count` hex digits as one char. `None` for a bad digit or a value that is not a char.
fn hex_char(chars: &mut Chars, count: usize) -> Option<char> {
    let hex: String = chars.by_ref().take(count).collect();
    let valid = hex.len() == count && hex.bytes().all(|b| b.is_ascii_hexdigit());
    u32::from_str_radix(&hex, 16)
        .ok()
        .filter(|_| valid)
        .and_then(char::from_u32)
}

/// The char of the escape that follows a `\`. `None` for an escape this decoder does not know.
fn escape_char(chars: &mut Chars) -> Option<char> {
    Some(match chars.next()? {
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
        'x' => hex_char(chars, 2)?,
        'u' => hex_char(chars, 4)?,
        'U' => hex_char(chars, 8)?,
        _ => return None,
    })
}

/// The decoded text so far, and the source line of each part of it.
#[derive(Default)]
struct Decoder {
    out: String,
    origins: Origins,
    /// Blanks of the current line that are not yet content: they are dropped before a line break.
    blanks: String,
}

impl Decoder {
    /// Makes the pending blanks content. They are on source line `line`.
    fn flush(&mut self, line: u32) {
        for blank in std::mem::take(&mut self.blanks).chars() {
            self.push(line, blank);
        }
    }

    /// Adds a char that is written on source line `line`.
    fn push(&mut self, line: u32, c: char) {
        if self.origins.last().is_none_or(|&(_, last)| last != line) {
            self.origins.push((self.out.len(), line));
        }
        self.out.push(c);
    }

    /// Adds the text a line break folds to. It has no source line of its own.
    fn fold(&mut self, text: &str) {
        self.blanks.clear();
        self.out.push_str(text);
    }
}

/// Walks the raw source of a double-quoted scalar and decodes it escape by escape, so that each
/// decoded char has its source line. `None` for an escape this decoder does not know.
fn walk(lines: &[(u32, &str)]) -> Option<Decoder> {
    let mut decoder = Decoder::default();
    let mut index = 0;
    // The line starts after a line break: its leading blanks are not content.
    let mut after_break = false;
    while let Some(&(line, raw)) = lines.get(index) {
        let mut chars = raw.chars();
        if index == 0 {
            chars.next();
        }
        let mut joined = false;
        while let Some(c) = chars.next() {
            match c {
                _ if after_break && is_blank_char(c) => {}
                '"' => {
                    decoder.flush(line);
                    return Some(decoder);
                }
                '\\' => {
                    after_break = false;
                    decoder.flush(line);
                    if chars.as_str().is_empty() {
                        joined = true;
                    } else {
                        let decoded = escape_char(&mut chars)?;
                        decoder.push(line, decoded);
                    }
                }
                _ if is_blank_char(c) => decoder.blanks.push(c),
                _ => {
                    after_break = false;
                    decoder.flush(line);
                    decoder.push(line, c);
                }
            }
        }
        index += 1;
        after_break = true;
        let mut blank_lines = 0;
        while lines
            .get(index)
            .is_some_and(|(_, text)| text.chars().all(is_blank_char))
        {
            blank_lines += 1;
            index += 1;
        }
        // An unescaped break folds to one space, or to one `\n` for each blank line after it. An
        // escaped break adds nothing itself.
        match (joined, blank_lines) {
            (false, 0) => decoder.fold(" "),
            (_, count) => decoder.fold(&"\n".repeat(count)),
        }
    }
    Some(decoder)
}

/// Byte length of the blanks, tags and anchors that start `text`, up to the scalar indicator.
/// A tag is `!` and an anchor is `&`, each followed by chars up to the next blank. A comment
/// ends the properties of a line, and then the whole rest of it is skipped. The parser span of a
/// scalar starts at its first property, not at its quote, `|`, `>` or first plain char.
pub(super) fn properties_len(text: &str) -> usize {
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(is_blank_char);
        if rest.starts_with('#') {
            return text.len();
        }
        if !rest.starts_with(['!', '&']) {
            return text.len() - rest.len();
        }
        rest = rest.trim_start_matches(|c| !is_blank_char(c));
    }
}

/// The origins of `decoded`, or `None` when this decoder does not reproduce `decoded` exactly.
/// `lines` are the source lines the scalar covers, from its opening quote to its closing quote.
/// The properties of the scalar are not part of them: see `properties_len`.
pub(super) fn double_quoted_origins(lines: &[(u32, &str)], decoded: &str) -> Option<Origins> {
    let Decoder { out, origins, .. } = walk(lines)?;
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

#[cfg(test)]
mod tests {
    use super::properties_len;

    #[test]
    fn skips_tags_anchors_and_the_blanks_after_them() {
        for (text, rest) in [
            ("\"x\"", "\"x\""),
            ("!!str \"x\"", "\"x\""),
            ("&a  \t'x'", "'x'"),
            ("&a !!str | ", "| "),
            ("!local &a >-", ">-"),
            ("!<tag:yaml.org,2002:str> plain text", "plain text"),
            ("! \"x\"", "\"x\""),
            ("    &a \"x\"", "\"x\""),
        ] {
            assert_eq!(&text[properties_len(text)..], rest, "text: {text:?}");
        }
    }

    #[test]
    fn properties_only_or_comment_skips_the_whole_text() {
        for text in ["!!str", "&a ", "!!str &a # why", "  # comment", ""] {
            assert_eq!(properties_len(text), text.len(), "text: {text:?}");
        }
    }

    #[test]
    fn does_not_skip_marks_inside_the_scalar() {
        for text in ["a !b", "\"&a\"", "x # y"] {
            assert_eq!(properties_len(text), 0, "text: {text:?}");
        }
    }
}
