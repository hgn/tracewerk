//! Markdown adapter: `TW:DEF` heading blocks with metadata lines (`kind = "markdown"`).

use std::collections::BTreeSet;

use super::{DeclaredField, Extraction};
use crate::error::{Diagnostic, E_PARSE};
use crate::model::{Link, LinkRole, MalformedToken, Requirement};
use crate::tokens::{TokenMatch, scan_line};

const DEF_PREFIX: &str = "TW:DEF:";
const ID_LEN: usize = 16;

/// One open requirement block. The description is complete only when the block closes.
///
/// The requirement itself sits in `Extraction::requirements` from the start, at `index`, so a
/// nested block keeps source order and metadata of every open block lands on its own record.
struct Block {
    level: usize,
    index: usize,
    body: Vec<String>,
    keys: BTreeSet<String>,
}

impl Block {
    fn finish(mut self, found: &mut Extraction) {
        let blank = |line: &String| line.trim().is_empty();
        while self.body.last().is_some_and(blank) {
            self.body.pop();
        }
        let skip = self.body.iter().take_while(|l| blank(l)).count();
        if let Some(requirement) = found.requirements.get_mut(self.index) {
            requirement.description = self.body[skip..].join("\n");
        }
    }
}

/// `(level, text)` of an ATX heading line. The text has leading blanks removed.
///
/// CommonMark allows 0 to 3 leading spaces. Four or more make an indented code line.
fn heading(line: &str) -> Option<(usize, &str)> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    if indent > 3 {
        return None;
    }
    let line = &line[indent..];
    let level = line.bytes().take_while(|&b| b == b'#').count();
    let rest = &line[level..];
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None;
    }
    Some((level, rest.trim_start()))
}

/// An open fenced code block: the fence character and the length of the opening run.
#[derive(Clone, Copy)]
struct Fence {
    ch: u8,
    len: usize,
}

/// `line` without leading whitespace (any amount) and then, repeatedly, container markers with
/// their following whitespace: blockquote `>`, bullet markers `-`, `*`, `+` and ordered markers
/// of 1 to 9 digits with `.` or `)`. A list or bullet marker needs at least one space after it.
///
/// This is not a CommonMark container parser. It only lets fence detection see through a list
/// item or a blockquote.
fn strip_containers(line: &str) -> &str {
    let mut rest = line.trim_start();
    loop {
        let after = if let Some(tail) = rest.strip_prefix('>') {
            tail
        } else if let Some(tail) = rest.strip_prefix(['-', '*', '+']) {
            if !tail.starts_with([' ', '\t']) {
                return rest;
            }
            tail
        } else {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let tail = rest[digits..].strip_prefix(['.', ')']);
            match tail {
                Some(tail) if (1..=9).contains(&digits) && tail.starts_with([' ', '\t']) => tail,
                _ => return rest,
            }
        };
        rest = after.trim_start();
    }
}

impl Fence {
    /// The fence that `line` opens: 3 or more backticks or tildes, after any container markers.
    /// The info string of a backtick fence has no backtick.
    fn open(line: &str) -> Option<Fence> {
        let line = strip_containers(line);
        let ch = *line
            .as_bytes()
            .first()
            .filter(|&&b| b == b'`' || b == b'~')?;
        let len = line.bytes().take_while(|&b| b == ch).count();
        let info = &line[len..];
        (len >= 3 && !(ch == b'`' && info.contains('`'))).then_some(Fence { ch, len })
    }

    /// True when `line` closes this fence: after any container markers, the same character at
    /// least as often as the opening run, and only trailing whitespace.
    fn closed_by(self, line: &str) -> bool {
        let line = strip_containers(line);
        let run = line.bytes().take_while(|&b| b == self.ch).count();
        run >= self.len && line[run..].trim_end().is_empty()
    }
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
    let index = block.index;
    if !block.keys.insert(key.to_string()) {
        return Err(format!(
            "duplicate metadata key \"{key}\" in requirement block"
        ));
    }
    let Some(requirement) = found.requirements.get_mut(index) else {
        return Ok(());
    };
    let declared = match key {
        "status" => {
            if !matches!(value, "active" | "deprecated" | "waived") {
                return Err(format!(
                    "invalid status \"{value}\" (expected active, deprecated or waived)"
                ));
            }
            requirement.status = value.to_string();
            Some(DeclaredField::Status)
        }
        "coverage" => {
            if !matches!(value, "all" | "any") {
                return Err(format!(
                    "invalid coverage \"{value}\" (expected all or any)"
                ));
            }
            requirement.coverage_rule = value.to_string();
            Some(DeclaredField::Coverage)
        }
        "rationale" => {
            requirement.rationale = value.to_string();
            None
        }
        "note" => {
            requirement.note = value.to_string();
            None
        }
        _ => {
            let name = key.strip_prefix("attr.").unwrap_or(key);
            requirement
                .attributes
                .insert(name.to_string(), value.to_string());
            None
        }
    };
    if let Some(field) = declared {
        found.declared.insert((index, field));
    }
    Ok(())
}

/// `relative` is the workspace-relative path with `/` separators. Line numbers are 1-based.
///
/// Every metadata and enum error is collected, so one run reports them all.
pub fn extract_markdown(relative: &str, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    let (found, errors) = extract_markdown_with_diagnostics(relative, content);
    if errors.is_empty() {
        Ok(found)
    } else {
        Err(errors)
    }
}

pub(crate) fn extract_markdown_with_diagnostics(
    relative: &str,
    content: &str,
) -> (Extraction, Vec<Diagnostic>) {
    let mut found = Extraction::default();
    let mut errors = Vec::new();
    let mut invalid = BTreeSet::new();
    // Open blocks, outermost first. Levels rise from bottom to top.
    let mut open: Vec<Block> = Vec::new();
    // The fence that is open at the start of the current line. An unclosed fence runs to EOF.
    let mut fence: Option<Fence> = None;
    let last = content.split('\n').count() - 1;
    for (index, raw_line) in content.split('\n').enumerate() {
        // Only a `\r` before a `\n` is a CRLF ending, as in the text adapter.
        let line = match raw_line.strip_suffix('\r') {
            Some(stripped) if index < last => stripped,
            _ => raw_line,
        };
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        // Fence lines and the lines inside a fence are never headings or metadata. They stay in
        // the description unchanged. Tokens on them are still scanned below.
        let in_fence = match fence {
            Some(open_fence) => {
                if open_fence.closed_by(line) {
                    fence = None;
                }
                true
            }
            None => {
                fence = Fence::open(line);
                fence.is_some()
            }
        };
        if in_fence {
            if let Some(block) = open.last_mut() {
                block.body.push(line.to_string());
            }
        } else if let Some((level, text)) = heading(line) {
            // A heading of equal or higher level closes every block at that level or lower.
            while open.last().is_some_and(|b| level <= b.level) {
                open.pop().into_iter().for_each(|b| b.finish(&mut found));
            }
            if let Some((id, title)) = definition(text) {
                let mut requirement = Requirement::new(&id, relative, number);
                requirement.title = title.to_string();
                found.links.push(Link {
                    role: LinkRole::Def,
                    target_id: id,
                    source_id: None,
                    file: relative.to_string(),
                    line: number,
                    origin: None,
                });
                open.push(Block {
                    level,
                    index: found.requirements.len(),
                    body: Vec::new(),
                    keys: BTreeSet::new(),
                });
                found.requirements.push(requirement);
            } else if let Some(block) = open.last_mut() {
                // A lower heading inside the open block is part of its body.
                block.body.push(line.to_string());
            }
        } else if let Some(block) = open.last_mut() {
            match metadata(line) {
                Some((key, value)) => {
                    if let Err(message) = apply(block, &mut found, key, value) {
                        invalid.insert(block.index);
                        errors.push(parse_error(relative, number, message));
                    }
                }
                None => block.body.push(line.to_string()),
            }
        }
        let current = open
            .last()
            .and_then(|b| found.requirements.get(b.index))
            .map(|r| r.id.clone());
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
                    source_id: if role == LinkRole::Ref {
                        current.clone()
                    } else {
                        None
                    },
                    file: relative.to_string(),
                    line: number,
                    origin: None,
                }),
                TokenMatch::Malformed { raw } => found.malformed_tokens.push(MalformedToken {
                    raw,
                    file: relative.to_string(),
                    line: number,
                }),
            }
        }
    }
    while let Some(block) = open.pop() {
        block.finish(&mut found);
    }
    if !invalid.is_empty() {
        found = requirements_for_policy_merge(found, &invalid);
    }
    (found, errors)
}

fn requirements_for_policy_merge(found: Extraction, invalid: &BTreeSet<usize>) -> Extraction {
    let mut retained = Extraction::default();
    let mut indices = vec![None; found.requirements.len()];
    for (index, requirement) in found.requirements.into_iter().enumerate() {
        if invalid.contains(&index) {
            continue;
        }
        indices[index] = Some(retained.requirements.len());
        retained.requirements.push(requirement);
    }
    retained.declared.extend(
        found
            .declared
            .into_iter()
            .filter_map(|(index, field)| Some((indices[index]?, field))),
    );
    retained
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-0011: every invalid enum line of one block is reported, not only the first.
    #[test]
    fn req_0011_two_invalid_enum_fields_give_two_diagnostics() {
        let text = "# TW:DEF:A000000000000001 T\nstatus: bogus\ncoverage: some\n";
        let errors = extract_markdown("r.md", text).expect_err("must fail");
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors[0].message.contains("invalid status \"bogus\""));
        assert!(errors[1].message.contains("invalid coverage \"some\""));
    }

    fn refs_of(found: &Extraction) -> Vec<(Option<String>, String)> {
        let refs = found.links.iter().filter(|l| l.role == LinkRole::Ref);
        refs.map(|l| (l.source_id.clone(), l.target_id.clone()))
            .collect()
    }

    /// An indented heading of 0 to 3 spaces closes the block, so the later REF has no source.
    #[test]
    fn heading_indented_up_to_three_spaces_closes_block() {
        for indent in ["", " ", "  ", "   "] {
            let text = format!(
                "# TW:DEF:A000000000000001 T\n{indent}# Appendix\nTW:REF:A000000000000001\n"
            );
            let found = extract_markdown("r.md", &text).expect("parses");
            assert_eq!(
                refs_of(&found),
                vec![(None, "A000000000000001".to_string())],
                "indent {indent:?}"
            );
        }
    }

    /// An indented definition heading opens a block.
    #[test]
    fn indented_definition_heading_opens_block() {
        let text = "   # TW:DEF:A000000000000001 T\nbody\n";
        let found = extract_markdown("r.md", text).expect("parses");
        assert_eq!(found.requirements.len(), 1);
    }

    /// Four spaces make an indented code line: no heading, so the block stays open.
    #[test]
    fn heading_indented_four_spaces_is_body_text() {
        let text = "# TW:DEF:A000000000000001 T\n    # Appendix\nTW:REF:A000000000000001\n";
        let found = extract_markdown("r.md", text).expect("parses");
        let id = "A000000000000001".to_string();
        assert_eq!(refs_of(&found), vec![(Some(id.clone()), id)]);
        assert!(found.requirements[0].description.contains("    # Appendix"));
        assert_eq!(heading("    # x"), None);
    }

    const ID: &str = "A000000000000001";

    /// A shell comment in a backtick fence is not a heading: the block stays open and a later
    /// invalid status is reported.
    #[test]
    fn shell_comment_in_backtick_fence_keeps_block_open() {
        let text =
            format!("# TW:DEF:{ID} T\n```sh\n# Run the tool\ntw extract\n```\nstatus: retired\n");
        let errors = extract_markdown("r.md", &text).expect_err("must fail");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("invalid status \"retired\""));
        assert_eq!(errors[0].line, Some(6));
    }

    /// Metadata-looking lines in a tilde fence are body text, and the fence stays unchanged.
    #[test]
    fn metadata_line_in_tilde_fence_is_not_metadata() {
        let text = format!("# TW:DEF:{ID} T\n~~~\nstatus: x\n~~~\nstatus: waived\n");
        let found = extract_markdown("r.md", &text).expect("parses");
        let requirement = &found.requirements[0];
        assert_eq!(requirement.status, "waived");
        assert_eq!(requirement.description, "~~~\nstatus: x\n~~~");
    }

    /// A REF inside a fence still links with the ID of the open block.
    #[test]
    fn ref_in_fence_links_with_block_id() {
        let text = format!("# TW:DEF:{ID} T\n```\n# x\nTW:REF:{ID}\n```\n");
        let found = extract_markdown("r.md", &text).expect("parses");
        assert_eq!(
            refs_of(&found),
            vec![(Some(ID.to_string()), ID.to_string())]
        );
    }

    /// A malformed token inside a fence is still reported.
    #[test]
    fn malformed_token_in_fence_is_still_scanned() {
        let text = format!("# TW:DEF:{ID} T\n```\nTW:REF:short\n```\n");
        let found = extract_markdown("r.md", &text).expect("parses");
        assert_eq!(found.malformed_tokens.len(), 1);
    }

    /// An unclosed fence runs to EOF: later headings and metadata stay body text.
    #[test]
    fn unclosed_fence_runs_to_end_of_file() {
        let text =
            format!("# TW:DEF:{ID} T\n````\n# Appendix\nstatus: retired\n```\nTW:REF:{ID}\n");
        let found = extract_markdown("r.md", &text).expect("parses");
        assert_eq!(
            refs_of(&found),
            vec![(Some(ID.to_string()), ID.to_string())]
        );
        assert!(
            found.requirements[0]
                .description
                .contains("status: retired")
        );
    }

    /// A shorter or mixed closing run, or a closer with text, does not close the fence.
    #[test]
    fn fence_closing_rules() {
        let open = Fence::open("````").expect("opens");
        assert!(!open.closed_by("```"));
        assert!(!open.closed_by("~~~~"));
        assert!(!open.closed_by("```` x"));
        assert!(open.closed_by("    ````"));
        assert!(open.closed_by("   `````  \t"));
        assert!(Fence::open("``` a`b").is_none());
        assert!(Fence::open("~~~ a`b").is_some());
        assert!(Fence::open("    ```").is_some());
        assert!(Fence::open("``").is_none());
    }

    /// A fence in a bullet list item opens and closes. The later invalid status is reported.
    #[test]
    fn fence_in_list_item_keeps_block_open() {
        let text =
            format!("# TW:DEF:{ID} T\n- ```sh\n  # Run\n  tw extract\n  ```\nstatus: retired\n");
        let errors = extract_markdown("r.md", &text).expect_err("must fail");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("invalid status \"retired\""));
        assert_eq!(errors[0].line, Some(6));
    }

    /// An ordered list item, a blockquote and a nested list item (4 or more spaces) hold fences.
    #[test]
    fn fence_in_other_containers_keeps_block_open() {
        let cases = [
            "1. ```\n   # x\n   ```",
            "> ```\n> # x\n> ```",
            "- a\n    - ```\n      # x\n      ```",
            "        * ~~~\n          # x\n          ~~~",
            "- > 12) ```\n  > # x\n  > ```",
        ];
        for case in cases {
            let text = format!("# TW:DEF:{ID} T\n{case}\nstatus: retired\n");
            let errors = extract_markdown("r.md", &text).expect_err("must fail");
            assert_eq!(errors.len(), 1, "{case:?}: {errors:?}");
            assert!(errors[0].message.contains("invalid status"), "{case:?}");
        }
    }

    /// Only real container markers are stripped: a bare dash, a long number or no space is not.
    #[test]
    fn strip_containers_rules() {
        assert_eq!(strip_containers("  - 1) > ```"), "```");
        assert_eq!(strip_containers("-```"), "-```");
        assert_eq!(strip_containers("1234567890. x"), "1234567890. x");
        assert_eq!(strip_containers("1.x"), "1.x");
        assert_eq!(strip_containers("123456789. x"), "x");
        assert_eq!(strip_containers("---"), "---");
        assert!(Fence::open("-```").is_none());
    }
}
