//! Source lines of decoded text in plain, single-quoted and block YAML scalars.
//!
//! In these styles the decoded text holds the same chars as the source, except for blanks and
//! line breaks (they fold or are indentation) and the `''` escape of a single-quoted scalar. So
//! the n-th non-blank char of the decoded text is the n-th non-blank content char of the source.
//! Only content lines are given to this module: for a block scalar the lines after its header, so
//! the header and its comment never map to decoded text.

use saphyr_parser::ScalarStyle;

/// Each non-blank content char of a scalar with the source line it is on. The delimiters are not
/// content: the quotes of a single-quoted scalar, and `''` is one char. The content ends at the
/// closing quote of a single-quoted scalar and at the comment of a plain scalar, because the
/// span of the parser can go on into a comment after them.
pub(super) fn content_chars(lines: &[(u32, &str)], style: ScalarStyle) -> Vec<(char, u32)> {
    let single = style == ScalarStyle::SingleQuoted;
    let plain = style == ScalarStyle::Plain;
    let mut found = Vec::new();
    for (index, &(number, text)) in lines.iter().enumerate() {
        let mut chars = text.chars().peekable();
        if single && index == 0 {
            // The opening quote.
            chars.next();
        }
        // A `#` after a space or tab, or at the start of a line, starts a comment.
        let mut can_start_comment = true;
        while let Some(c) = chars.next() {
            if single && c == '\'' && chars.next_if_eq(&'\'').is_none() {
                // The closing quote.
                return found;
            }
            if plain && c == '#' && can_start_comment {
                return found;
            }
            can_start_comment = matches!(c, ' ' | '\t');
            if !c.is_whitespace() {
                found.push((c, number));
            }
        }
    }
    found
}

/// The source line of each non-blank char of `decoded`, or `None` when the content of the source
/// does not match `decoded` char by char.
pub(super) fn char_lines(
    lines: &[(u32, &str)],
    style: ScalarStyle,
    decoded: &str,
) -> Option<Vec<u32>> {
    let content = content_chars(lines, style);
    let same = content
        .iter()
        .map(|&(c, _)| c)
        .eq(decoded.chars().filter(|c| !c.is_whitespace()));
    same.then(|| content.into_iter().map(|(_, line)| line).collect())
}

/// Source line of the decoded byte at `offset`. `None` when `offset` is not on a non-blank char.
pub(super) fn line_in(lines_of_chars: &[u32], decoded: &str, offset: usize) -> Option<u32> {
    let before = decoded.get(..offset)?;
    let blank = decoded[offset..]
        .chars()
        .next()
        .is_none_or(char::is_whitespace);
    if blank {
        return None;
    }
    let count = before.chars().filter(|c| !c.is_whitespace()).count();
    lines_of_chars.get(count).copied()
}

#[cfg(test)]
mod tests {
    use super::{ScalarStyle, char_lines, line_in};

    #[test]
    fn maps_chars_to_lines_and_drops_blanks() {
        let lines = [(3, "ab  c"), (4, "  d")];
        let map = char_lines(&lines, ScalarStyle::Plain, "ab c d").expect("same chars");
        assert_eq!(map, [3, 3, 3, 4]);
        assert_eq!(line_in(&map, "ab c d", 5), Some(4));
        assert_eq!(line_in(&map, "ab c d", 2), None);
    }

    #[test]
    fn single_quoted_drops_quotes_and_pairs_escapes() {
        let lines = [(1, "'it''s"), (2, "  x'")];
        let map = char_lines(&lines, ScalarStyle::SingleQuoted, "it's x").expect("same chars");
        assert_eq!(map, [1, 1, 1, 1, 2]);
        assert_eq!(
            char_lines(&[(1, "'''")], ScalarStyle::SingleQuoted, "'"),
            Some(vec![1])
        );
    }

    #[test]
    fn content_ends_at_the_closing_quote_and_at_a_comment() {
        let single = [(1, "'a' # b")];
        assert_eq!(
            char_lines(&single, ScalarStyle::SingleQuoted, "a"),
            Some(vec![1])
        );
        let plain = [(1, "a b # c"), (2, "# d")];
        assert_eq!(
            char_lines(&plain, ScalarStyle::Plain, "a b"),
            Some(vec![1, 1])
        );
        let block = [(1, "a # b")];
        assert_eq!(
            char_lines(&block, ScalarStyle::Literal, "a # b"),
            Some(vec![1, 1, 1])
        );
    }

    #[test]
    fn a_mismatch_gives_none() {
        assert_eq!(char_lines(&[(1, "abc")], ScalarStyle::Plain, "abd"), None);
        assert_eq!(char_lines(&[(1, "abc")], ScalarStyle::Plain, "ab"), None);
    }
}
