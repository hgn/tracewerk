//! Diagnostics shared by all core operations.

use std::fmt;

pub const E_MANIFEST: &str = "E_MANIFEST";
pub const E_IO: &str = "E_IO";
pub const E_UTF8: &str = "E_UTF8";
pub const E_LONE_CR: &str = "E_LONE_CR";
pub const E_WORKSPACE_ESCAPE: &str = "E_WORKSPACE_ESCAPE";
pub const E_SYMLINK_LOOP: &str = "E_SYMLINK_LOOP";
pub const E_MALFORMED_TOKEN: &str = "E_MALFORMED_TOKEN";
pub const E_PARSE: &str = "E_PARSE";
pub const E_POLICY_CONFLICT: &str = "E_POLICY_CONFLICT";
pub const E_CLOCK: &str = "E_CLOCK";
pub const E_CLI: &str = "E_CLI";
pub const E_DUPLICATE_DEF: &str = "E_DUPLICATE_DEF";
pub const E_UNRESOLVED_REF: &str = "E_UNRESOLVED_REF";
pub const E_REFINEMENT_CYCLE: &str = "E_REFINEMENT_CYCLE";
pub const E_DEPRECATED_REF: &str = "E_DEPRECATED_REF";
pub const E_TEST_FAILED: &str = "E_TEST_FAILED";
pub const E_MISSING_RATIONALE: &str = "E_MISSING_RATIONALE";
pub const E_UNKNOWN_ID: &str = "E_UNKNOWN_ID";
pub const W_JUNIT_EMPTY: &str = "W_JUNIT_EMPTY";
pub const W_COVERAGE_ADVISORY: &str = "W_COVERAGE_ADVISORY";
pub const W_EMPTY_REQUIREMENTS: &str = "W_EMPTY_REQUIREMENTS";

/// `Error` sorts before `Warning`, as the canonical diagnostic order requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warning,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warning => "WARNING",
        }
    }
}

/// Field order is the canonical sort key: level, code, file, line, target ID, message.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagnostic {
    pub level: Level,
    pub code: &'static str,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub target_id: Option<String>,
    pub message: String,
}

impl Diagnostic {
    pub fn error(
        code: &'static str,
        file: Option<&str>,
        line: Option<u32>,
        message: impl Into<String>,
    ) -> Self {
        Diagnostic {
            level: Level::Error,
            code,
            file: file.map(str::to_string),
            line,
            target_id: None,
            message: message.into(),
        }
    }

    /// Names the requirement ID this diagnostic is about. It sorts before the message.
    pub fn with_target(mut self, id: &str) -> Self {
        self.target_id = Some(id.to_string());
        self
    }

    pub fn warning(
        code: &'static str,
        file: Option<&str>,
        line: Option<u32>,
        message: impl Into<String>,
    ) -> Self {
        Diagnostic {
            level: Level::Warning,
            ..Diagnostic::error(code, file, line, message)
        }
    }
}

impl fmt::Display for Diagnostic {
    /// Renders `<LEVEL>: <CODE>: <FILE>:<LINE>: <MESSAGE>`, omitting absent parts.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: ", self.level.label(), self.code)?;
        if let Some(file) = &self.file {
            write_escaped(f, file)?;
            if let Some(line) = self.line {
                write!(f, ":{line}")?;
            }
            write!(f, ": ")?;
        }
        write_escaped(f, &self.message)
    }
}

/// Writes `text` with control characters escaped, so a diagnostic always stays on one line.
fn write_escaped(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    for ch in text.chars() {
        match ch {
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            c if c.is_control() => write!(f, "\\u{{{:x}}}", u32::from(c))?,
            c => fmt::Write::write_char(f, c)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec diagnostic format: every diagnostic is exactly one line.
    #[test]
    fn display_escapes_control_characters_to_stay_one_line() {
        let d = Diagnostic::error(
            E_POLICY_CONFLICT,
            Some("p\n.yaml"),
            Some(3),
            "note \"a\nb\r\tc\u{1b}\" differs",
        );
        let text = d.to_string();
        assert!(!text.contains(['\n', '\r', '\t', '\u{1b}']), "{text:?}");
        assert_eq!(
            text,
            "ERROR: E_POLICY_CONFLICT: p\\n.yaml:3: note \"a\\nb\\r\\tc\\u{1b}\" differs"
        );
    }
}
