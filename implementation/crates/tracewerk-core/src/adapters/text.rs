//! Plain-text adapter: scans each line for trace tokens (`kind = "text"`).

use super::Extraction;
use crate::model::{Link, LinkRole, MalformedToken, Requirement};
use crate::tokens::{TokenMatch, scan_line};

/// `relative` is the workspace-relative path with `/` separators. Line numbers are 1-based.
pub fn extract_text(relative: &str, content: &str) -> Extraction {
    let mut found = Extraction::default();
    let last = content.split('\n').count() - 1;
    for (index, raw_line) in content.split('\n').enumerate() {
        // Only a `\r` before a `\n` is a CRLF ending. A final `\r` has no `\n` and stays.
        let line = match raw_line.strip_suffix('\r') {
            Some(stripped) if index < last => stripped,
            _ => raw_line,
        };
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        for token in scan_line(line) {
            match token {
                TokenMatch::Valid { role, id } => {
                    if role == LinkRole::Def {
                        found
                            .requirements
                            .push(Requirement::new(&id, relative, number));
                    }
                    found.links.push(Link {
                        role,
                        target_id: id,
                        source_id: None,
                        file: relative.to_string(),
                        line: number,
                        origin: None,
                    });
                }
                TokenMatch::Malformed { raw } => found.malformed_tokens.push(MalformedToken {
                    raw,
                    file: relative.to_string(),
                    line: number,
                }),
            }
        }
    }
    found
}
