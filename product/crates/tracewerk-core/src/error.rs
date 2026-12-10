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

/// Field order is the canonical sort key: level, code, file, line, message.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagnostic {
    pub level: Level,
    pub code: &'static str,
    pub file: Option<String>,
    pub line: Option<u32>,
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
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    /// Renders `<LEVEL>: <CODE>: <FILE>:<LINE>: <MESSAGE>`, omitting absent parts.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: ", self.level.label(), self.code)?;
        if let Some(file) = &self.file {
            write!(f, "{file}")?;
            if let Some(line) = self.line {
                write!(f, ":{line}")?;
            }
            write!(f, ": ")?;
        }
        write!(f, "{}", self.message)
    }
}
