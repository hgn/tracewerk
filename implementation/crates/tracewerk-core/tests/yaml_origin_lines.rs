//! Source lines of tokens in double-quoted YAML scalars (REQ-0002).
//!
//! The decoded text of a double-quoted scalar differs from its source: escapes decode, a line
//! break folds to a space, blank lines become `\n`, and an escaped line break joins two lines.
//! Each token must still report the source line its first character is on. The `\x54` escape
//! writes the `T` of `TW:`, so the raw source never holds the token text.

use tracewerk_core::adapters::yaml::extract_yaml;
use tracewerk_core::model::LinkRole;

const ID: &str = "ABCDEF0123456789";
const OTHER: &str = "ABCDEF0123456780";

/// `(role, target, line)` of every link that is not a definition, sorted.
fn found(note: &str) -> Vec<(LinkRole, String, u32)> {
    let content = format!("- id: {ID}\n  title: T\n  note: {note}\n");
    let extraction = extract_yaml("specs/r.yaml", &content).expect("valid yaml");
    let mut links: Vec<_> = extraction
        .links
        .iter()
        .filter(|l| l.role != LinkRole::Def)
        .map(|l| (l.role, l.target_id.clone(), l.line))
        .collect();
    links.sort();
    links
}

fn ver(line: u32) -> Vec<(LinkRole, String, u32)> {
    vec![(LinkRole::Ver, ID.to_string(), line)]
}

/// An escaped CRLF folds into a space with the continuation line that follows, and the next
/// line is an escaped line break.
#[test]
fn req_0002_escaped_crlf_then_continuation_line() {
    let note = format!("\"\\r\\n\n    \\\n    \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(5));
}

/// The same with an indented, more deeply nested layout and trailing blanks before `\`.
#[test]
fn req_0002_escaped_crlf_then_blanks_then_continuation_line() {
    let note = format!("\"\\r\\n  \n    \\  \n\n    \\\n    \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(7));
}

/// A backslash at the end of a line joins it with the next line. Blanks that lead the next line
/// are not content.
#[test]
fn req_0002_continuation_backslash_joins_lines() {
    let note = format!("\"one \\\n      two \\\n      \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(5));
}

/// A token that starts on one line and goes on after a continuation reports its first line.
#[test]
fn req_0002_token_split_by_continuation_reports_first_line() {
    let note = "\"\\x54W:VER:ABCDEF01\\\n      23456789\"";
    assert_eq!(found(note), ver(3));
}

/// A line break folds into one space, and each blank line adds one `\n`.
#[test]
fn req_0002_folded_line_break() {
    let note = format!("\"a\n    b\n\n    \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(6));
}

/// A folded break and a blank line before the token, and a token on each side of the fold.
#[test]
fn req_0002_folded_breaks_keep_each_token_line() {
    let note = format!(
        "\"\\x54W:VER:{ID}\n    middle\n\n\n    \\x54W:ARCH:{OTHER}\n    \\x54W:IMPL:{ID}\""
    );
    assert_eq!(
        found(&note),
        [
            (LinkRole::Arch, OTHER.to_string(), 7),
            (LinkRole::Impl, ID.to_string(), 8),
            (LinkRole::Ver, ID.to_string(), 3),
        ]
    );
}

/// An escaped blank before a line break is content and is not trimmed with the blanks around it.
#[test]
fn req_0002_escaped_blank_before_break_is_content() {
    let note = format!("\"a\\ \n    \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(4));
}

/// No escape and no fold: each token is on its own source line.
#[test]
fn req_0002_plain_multiline_double_quoted() {
    let note = format!("\"first TW:VER:{ID}\n    second\n    TW:ARCH:{OTHER} end\"");
    assert_eq!(
        found(&note),
        [
            (LinkRole::Arch, OTHER.to_string(), 5),
            (LinkRole::Ver, ID.to_string(), 3)
        ]
    );
}

/// An escaped break followed by a blank line decodes to one `\n`, and the token keeps its line.
#[test]
fn req_0002_continuation_then_blank_line() {
    let note = format!("\"a\\\n\n    \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(5));
}

/// A tag or an anchor before a double-quoted scalar moves the parser span to the property. The
/// escape-made token still reports its own source line.
#[test]
fn req_0002_double_quoted_after_tag_or_anchor() {
    for props in ["!!str", "&a", "!!str &a", "&a !!str"] {
        let note = format!("{props} \"\\r\\n\n    \\x54W:VER:{ID}\"");
        assert_eq!(found(&note), ver(4), "properties: {props}");
    }
}

/// Properties on a line of their own, with a comment, before the quoted scalar.
#[test]
fn req_0002_double_quoted_after_properties_on_own_lines() {
    let note = format!("!!str &a # why\n    # more\n    \"\\r\\n\n    \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(6));
}

/// A tag and a continuation backslash: the properties do not change the fold.
#[test]
fn req_0002_double_quoted_tag_with_continuation() {
    let note = format!("&a \"one \\\n      \\x54W:VER:{ID}\"");
    assert_eq!(found(&note), ver(4));
}

/// A single-quoted scalar after a tag or an anchor. An anchor name is not scalar text, so a
/// token in it is not a token of the scalar.
#[test]
fn req_0002_single_quoted_after_tag_or_anchor() {
    for props in ["!!str", "&a", &format!("&TW:VER:{ID}")] {
        let note = format!("{props} 'it''s\n    TW:VER:{ID}'");
        assert_eq!(found(&note), ver(4), "properties: {props}");
    }
}

/// A plain scalar after a tag or an anchor.
#[test]
fn req_0002_plain_after_tag_or_anchor() {
    for props in ["!!str", "&a", &format!("&TW:VER:{ID}")] {
        let note = format!("{props} first\n    TW:VER:{ID}");
        assert_eq!(found(&note), ver(4), "properties: {props}");
    }
}

/// A block scalar after a tag or an anchor: the header and the properties are not content.
#[test]
fn req_0002_block_after_tag_or_anchor() {
    for props in ["!!str", "&a", &format!("&TW:VER:{ID}")] {
        for header in ["|", ">", "|-", ">+"] {
            let note = format!("{props} {header}\n    TW:VER:{ID}\n");
            assert_eq!(found(&note), ver(4), "properties: {props} {header}");
        }
    }
}

/// The header of a block scalar can hold a tag, an anchor and a comment. The comment is not part
/// of the value, so a token in it is not extracted. The token in the body keeps its own line.
#[test]
fn req_0002_block_header_comment_is_not_content() {
    for props in ["", "!!str ", "&a ", "!!str &a ", "&a !!str "] {
        for header in ["|", "|-", "|+", ">", ">-", ">+"] {
            let note = format!("{props}{header} # TW:VER:{ID}\n    TW:VER:{ID}\n");
            assert_eq!(found(&note), ver(4), "note: {note:?}");
        }
    }
}

/// A token in a header comment alone gives no link, and no malformed token either.
#[test]
fn req_0002_block_header_comment_alone_gives_no_token() {
    for header in ["|-", ">-"] {
        let note = format!("!!str &a {header} # TW:VER:{ID}\n    plain text\n");
        assert_eq!(found(&note), []);
    }
}

/// The reproducer: tag, anchor, `|-` header with a comment, token on the first body line.
#[test]
fn req_0002_literal_tag_anchor_comment_reproducer() {
    let note = format!("!!str &a |- # TW:VER:{ID}\n    TW:VER:{ID}");
    assert_eq!(found(&note), ver(4));
}

/// The same for a folded scalar, where the body lines fold into one line of text.
#[test]
fn req_0002_folded_tag_anchor_comment_reproducer() {
    let note = format!("!!str &a >- # TW:VER:{ID}\n    TW:VER:{ID}");
    assert_eq!(found(&note), ver(4));
}

/// Tokens on several body lines of a folded and a literal scalar keep their own lines.
#[test]
fn req_0002_block_body_tokens_keep_their_lines() {
    for header in ["|", ">"] {
        let note = format!(
            "&a {header} # TW:IMPL:{ID}\n    one\n\n    TW:VER:{ID}\n      more TW:ARCH:{OTHER}\n"
        );
        assert_eq!(
            found(&note),
            [
                (LinkRole::Arch, OTHER.to_string(), 7),
                (LinkRole::Ver, ID.to_string(), 6)
            ],
            "header: {header}"
        );
    }
}

/// A comment after a flow scalar is not part of it, so a token in it is not extracted.
#[test]
fn req_0002_flow_scalar_comment_is_not_content() {
    for scalar in ["'x'", "\"x\"", "x", "'it''s'", "!!str &a 'x'", "&a \"x\""] {
        let note = format!("{scalar} # TW:VER:{ID}");
        assert_eq!(found(&note), [], "scalar: {scalar}");
    }
}

/// A multi-line flow scalar followed by a comment with the same token on its last line.
#[test]
fn req_0002_multiline_flow_scalar_then_comment_with_token() {
    for (open, close) in [("'", "'"), ("\"", "\""), ("", "")] {
        let note = format!("{open}first\n    TW:VER:{ID}{close} # TW:VER:{ID}");
        assert_eq!(found(&note), ver(4), "quote: {open}");
    }
}

/// REQ-0002
#[test]
fn req_0002_plain_nbsp_before_hash_keeps_token_line() {
    for separator in [' ', '\t'] {
        let note = format!("first\u{00a0}#literal\n    TW:VER:{ID}{separator}# TW:ARCH:{OTHER}");
        assert_eq!(found(&note), ver(4), "comment separator: {separator:?}");
    }
}

/// A single-quoted scalar with `''` escapes and a token after them.
#[test]
fn req_0002_single_quoted_escape_before_token() {
    let note = format!("'it''s\n    ''x'' TW:VER:{ID}'");
    assert_eq!(found(&note), ver(4));
}

/// A token that the source text does not hold (an escape made it) keeps its line even when a
/// comment holds the same token text.
#[test]
fn req_0002_escape_token_is_not_taken_from_a_comment() {
    let note = format!("\"\\r\\n\n    \\x54W:VER:{ID}\" # TW:VER:{ID}");
    assert_eq!(found(&note), ver(4));
}

/// A bare ID in `refines` as a block scalar: the REF link is on the body line, not on the header
/// line with its comment, which holds the same ID. A REF token in the comment is no token.
#[test]
fn req_0002_bare_refines_in_block_scalar_uses_body_line() {
    for header in ["|-", ">-"] {
        let content = format!(
            "- id: {ID}\n  title: T\n  refines:\n    - !!str &a {header} # {OTHER} TW:REF:{OTHER}\n      {OTHER}\n"
        );
        let extraction = extract_yaml("specs/r.yaml", &content).expect("valid yaml");
        let refs: Vec<_> = extraction
            .links
            .iter()
            .filter(|l| l.role == LinkRole::Ref)
            .map(|l| (l.target_id.clone(), l.line))
            .collect();
        assert_eq!(refs, [(OTHER.to_string(), 5)], "header: {header}");
    }
}
