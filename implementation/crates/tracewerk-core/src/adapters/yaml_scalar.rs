//! Scalar helpers of the YAML adapter: typing by the core schema and token scanning in scalars.

use saphyr_parser::{ScalarStyle, Span, Tag};

use super::yaml_chars::{char_lines, line_in};
use super::yaml_origin::{Origins, double_quoted_origins, line_at, properties_len};
use crate::tokens::{TokenMatch, scan_line_at};

/// What a scalar is by the YAML core schema. Only `Text` is a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Text,
    Null,
    Bool,
    Number,
    /// An explicit tag other than `!!str`.
    Tagged,
}

impl Kind {
    pub(super) fn describe(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Null => "a null value",
            Kind::Bool => "a boolean",
            Kind::Number => "a number",
            Kind::Tagged => "a tagged value",
        }
    }
}

/// Digits and signs as in the core schema: integers (decimal, `0o`, `0x`) and floats.
fn is_number(text: &str) -> bool {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if matches!(unsigned, ".inf" | ".Inf" | ".INF") || matches!(text, ".nan" | ".NaN" | ".NAN") {
        return true;
    }
    if let Some(hex) = text.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if let Some(octal) = text.strip_prefix("0o") {
        return !octal.is_empty() && octal.bytes().all(|b| (b'0'..=b'7').contains(&b));
    }
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], Some(&unsigned[at + 1..])),
        None => (unsigned, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    if !digits(whole) || fraction.is_some_and(|f| !digits(f)) {
        return false;
    }
    if whole.is_empty() && fraction.is_none_or(str::is_empty) {
        return false;
    }
    exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    })
}

pub(super) fn classify(text: &str, style: ScalarStyle, tag: Option<&Tag>) -> Kind {
    if let Some(tag) = tag {
        let string = tag.is_yaml_core_schema() && tag.suffix == "str";
        return if string { Kind::Text } else { Kind::Tagged };
    }
    if style != ScalarStyle::Plain {
        return Kind::Text;
    }
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Kind::Null,
        "true" | "True" | "TRUE" | "false" | "False" | "FALSE" => Kind::Bool,
        _ if is_number(text) => Kind::Number,
        _ => Kind::Text,
    }
}

/// 1-based source line a span starts on.
pub(super) fn line_of(span: Span) -> u32 {
    u32::try_from(span.start.line()).unwrap_or(u32::MAX)
}

/// Source text of every line a scalar covers, cut to the scalar on its first and last line.
/// The tag and the anchor of the scalar are cut off too, also when they are on lines before it:
/// the first line starts at the quote, the `|` or `>`, or the first char of a plain scalar.
/// `Marker` columns count chars, so they are converted to byte offsets.
fn scalar_lines<'a>(lines: &[&'a str], span: Span) -> Vec<(u32, &'a str)> {
    let (start, end) = (span.start, span.end);
    let mut found = Vec::new();
    for number in start.line()..=end.line() {
        let Some(&text) = lines.get(number - 1) else {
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
        let mut begin = cut(from);
        let stop = to.map_or(text.len(), cut).max(begin);
        if found.is_empty() {
            // Only properties so far: skip them and the blanks and comments around them.
            begin += properties_len(&text[begin..stop]);
            if begin == stop {
                continue;
            }
        }
        found.push((
            u32::try_from(number).unwrap_or(u32::MAX),
            &text[begin..stop],
        ));
    }
    found
}

/// The lines that hold the content of a scalar. For a block scalar they are the lines after its
/// header: the header, with its indicators and its comment, is not content. For a flow scalar
/// they end at its last char, so a comment after it is not in them.
fn content_lines<'a>(lines: &[&'a str], span: Span, style: ScalarStyle) -> Vec<(u32, &'a str)> {
    let mut found = scalar_lines(lines, span);
    if matches!(style, ScalarStyle::Literal | ScalarStyle::Folded) && !found.is_empty() {
        found.remove(0);
    }
    found
}

/// How the chars of a decoded scalar map to source lines.
enum Map {
    /// Double-quoted: escape by escape.
    Escapes(Origins),
    /// Other styles: char by char, one line for each non-blank char.
    Chars(Vec<u32>),
    /// The source does not reproduce the decoded text: everything is on the first content line.
    First,
}

/// Maps decoded text to the source lines of a scalar. Only the content lines are used, never a
/// tag, an anchor, a block header or a comment.
struct LineMap<'a> {
    decoded: &'a str,
    map: Map,
    first: u32,
}

impl<'a> LineMap<'a> {
    fn new(lines: &[&str], span: Span, style: ScalarStyle, decoded: &'a str) -> Self {
        let content = content_lines(lines, span, style);
        let first = content.first().map_or_else(|| line_of(span), |&(n, _)| n);
        let map = match style {
            ScalarStyle::DoubleQuoted => double_quoted_origins(&content, decoded).map(Map::Escapes),
            _ => char_lines(&content, style, decoded).map(Map::Chars),
        };
        let map = map.unwrap_or(Map::First);
        LineMap {
            decoded,
            map,
            first,
        }
    }

    /// Source line of the decoded byte at `offset`.
    fn line(&self, offset: usize) -> u32 {
        match &self.map {
            Map::Escapes(origins) => line_at(origins, offset),
            Map::Chars(chars) => line_in(chars, self.decoded, offset),
            Map::First => None,
        }
        .unwrap_or(self.first)
    }
}

/// Every token of the decoded text of a scalar, with the source line of its first char.
///
/// Each decoded char is mapped back to a line of the scalar content: exactly for a double-quoted
/// scalar, and char by char for the other styles. A token is never searched in raw source text,
/// so a tag, an anchor, a block header or a comment can not give a token. When the source does
/// not reproduce the decoded text, a token takes the first content line of the scalar.
pub(super) fn decoded_tokens(
    lines: &[&str],
    span: Span,
    style: ScalarStyle,
    decoded: &str,
) -> Vec<(u32, TokenMatch)> {
    let map = LineMap::new(lines, span, style, decoded);
    let mut found = Vec::new();
    let mut base = 0;
    for line in decoded.split('\n') {
        for (at, token) in scan_line_at(line) {
            found.push((map.line(base + at), token));
        }
        base += line.len() + 1;
    }
    found
}

/// Source line of the first char of the decoded text of a scalar.
pub(super) fn first_line(lines: &[&str], span: Span, style: ScalarStyle, decoded: &str) -> u32 {
    LineMap::new(lines, span, style, decoded).line(0)
}
