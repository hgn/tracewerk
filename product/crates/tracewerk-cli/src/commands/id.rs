//! `tracewerk id [--count N] [--role ROLE] [--title TEXT] [--note TEXT] [--init-policy]`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use clap::{Args, ValueEnum};
use tracewerk_core::error::{Diagnostic, E_CLI, E_CLOCK};
use tracewerk_core::id::{EXIT_CODE_CLOCK, generate_ids, os_entropy};
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::policy::init_policies;
use tracewerk_core::policy_dir::{ResolvedDir, resolve_policies_dir};

const DEFAULT_POLICIES_DIR: &str = ".tracewerk/policies";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Role {
    #[value(name = "DEF")]
    Def,
    #[value(name = "REF")]
    Ref,
    #[value(name = "ARCH")]
    Arch,
    #[value(name = "IMPL")]
    Impl,
    #[value(name = "VER")]
    Ver,
}

impl Role {
    fn label(self) -> &'static str {
        match self {
            Role::Def => "DEF",
            Role::Ref => "REF",
            Role::Arch => "ARCH",
            Role::Impl => "IMPL",
            Role::Ver => "VER",
        }
    }
}

#[derive(Debug, Args)]
pub struct IdArgs {
    /// Number of IDs to generate. Must be at least 1.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    count: u32,
    /// Print each ID as a trace token `TW:<ROLE>:<ID>`.
    #[arg(long, value_enum)]
    role: Option<Role>,
    /// Text for the comment and the policy file. Must not contain a line break.
    #[arg(long)]
    title: Option<String>,
    /// Text for the policy file. The comment shows only the first line of the note.
    #[arg(long)]
    note: Option<String>,
    /// Create one policy file for each generated ID.
    #[arg(long)]
    init_policy: bool,
    /// Path to the manifest. Its `policies_dir` sets the policy directory.
    #[arg(long)]
    manifest: Option<PathBuf>,
}

fn format_line(id: &str, role: Option<Role>, title: Option<&str>, note: Option<&str>) -> String {
    let token = match role {
        Some(role) => format!("TW:{}:{id}", role.label()),
        None => id.to_string(),
    };
    match (title, note) {
        (Some(title), Some(note)) => format!("{token} # {title} | {note}"),
        (Some(text), None) | (None, Some(text)) => format!("{token} # {text}"),
        (None, None) => token,
    }
}

/// The directory for policy files, checked to stay inside the workspace.
///
/// Without `--manifest`, no manifest is read. The workspace is the cwd and the default
/// directory applies. With it, the workspace is the manifest directory.
fn policies_dir(manifest: Option<&Path>) -> Result<ResolvedDir, Diagnostic> {
    let Some(path) = manifest else {
        return resolve_policies_dir(Path::new("."), DEFAULT_POLICIES_DIR);
    };
    // The manifest sits in the workspace root, so its file name is its workspace-relative path.
    let manifest = load_manifest(path).map_err(|mut diagnostic| {
        diagnostic.file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        diagnostic
    })?;
    let root = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    resolve_policies_dir(root, &manifest.policies_dir)
}

/// Characters that end a line for common readers, such as `str::lines` and Python `splitlines`.
fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\x0B' | '\x0C' | '\x1C'..='\x1E' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// One ID makes exactly one stdout line, so a title with a line break is an invalid flag value.
fn check_title(title: Option<&str>) -> Result<(), Diagnostic> {
    if title.is_some_and(|t| t.chars().any(is_line_break)) {
        let message = "--title must not contain a line break";
        return Err(Diagnostic::error(E_CLI, None, None, message));
    }
    Ok(())
}

/// The text before the first line break. A note may have more lines, but stdout shows one.
fn first_line(text: &str) -> &str {
    text.find(is_line_break).map_or(text, |end| &text[..end])
}

/// The process exit code for a failed run. `E_CLOCK` has its own constant, other errors use 2.
pub fn exit_code(diagnostic: &Diagnostic) -> u8 {
    if diagnostic.code == E_CLOCK {
        EXIT_CODE_CLOCK
    } else {
        2
    }
}

fn execute(
    args: &IdArgs,
    now: SystemTime,
    entropy: impl FnMut() -> Result<u64, Diagnostic>,
) -> Result<String, Diagnostic> {
    let (title, note) = (args.title.as_deref(), args.note.as_deref());
    check_title(title)?;
    let ids = generate_ids(args.count, now, entropy)?;
    if args.init_policy {
        let dir = policies_dir(args.manifest.as_deref())?;
        init_policies(&dir, &ids, title, note)?;
    }
    let mut text = String::new();
    for id in &ids {
        let shown = note.map(first_line);
        text.push_str(&format_line(id, args.role, title, shown));
        text.push('\n');
    }
    Ok(text)
}

/// Runs the command with the real clock and OS entropy.
pub fn run(args: &IdArgs) -> u8 {
    run_with(
        args,
        SystemTime::now(),
        os_entropy,
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    )
}

/// Runs the command with an injected clock, entropy source, and output streams.
///
/// `run` and the test seam share this path, so the exit code is the one the process returns.
pub fn run_with(
    args: &IdArgs,
    now: SystemTime,
    entropy: impl FnMut() -> Result<u64, Diagnostic>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    match execute(args, now, entropy) {
        Ok(text) => match stdout.write_all(text.as_bytes()) {
            Ok(()) => 0,
            Err(e) => {
                let _ = writeln!(stderr, "ERROR: E_IO: cannot write output: {e}");
                2
            }
        },
        Err(diagnostic) => {
            let _ = writeln!(stderr, "{diagnostic}");
            exit_code(&diagnostic)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "00001ABCDEF01234";

    /// REQ-0008
    #[test]
    fn req_0008_bare_and_role_forms() {
        assert_eq!(format_line(ID, None, None, None), ID);
        assert_eq!(
            format_line(ID, Some(Role::Def), None, None),
            format!("TW:DEF:{ID}")
        );
        for (role, label) in [
            (Role::Ref, "REF"),
            (Role::Arch, "ARCH"),
            (Role::Impl, "IMPL"),
            (Role::Ver, "VER"),
        ] {
            assert_eq!(
                format_line(ID, Some(role), None, None),
                format!("TW:{label}:{ID}")
            );
        }
    }

    /// REQ-0008
    #[test]
    fn req_0008_first_line_stops_at_every_line_break() {
        assert_eq!(first_line("one"), "one");
        assert_eq!(first_line(""), "");
        for text in [
            "one\ntwo",
            "one\r\ntwo",
            "one\rtwo",
            "one\u{85}two",
            "one\u{2028}two",
            "one\u{2029}two",
            "one\x0Btwo",
            "one\x0Ctwo",
            "one\n",
        ] {
            assert_eq!(first_line(text), "one", "{text:?}");
        }
        assert_eq!(first_line("\nrest"), "");
    }

    /// REQ-0008
    #[test]
    fn req_0008_title_and_note_suffixes() {
        assert_eq!(format_line(ID, None, Some("T"), None), format!("{ID} # T"));
        assert_eq!(format_line(ID, None, None, Some("N")), format!("{ID} # N"));
        assert_eq!(
            format_line(ID, None, Some("T"), Some("N")),
            format!("{ID} # T | N")
        );
        assert_eq!(format_line(ID, None, Some(""), None), format!("{ID} # "));
        assert_eq!(
            format_line(ID, Some(Role::Ver), Some("T"), Some("N")),
            format!("TW:VER:{ID} # T | N")
        );
    }
}
