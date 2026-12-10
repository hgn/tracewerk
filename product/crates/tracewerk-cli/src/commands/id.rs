//! `tracewerk id [--count N] [--role ROLE] [--title TEXT] [--note TEXT] [--init-policy]`.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use tracewerk_core::id::generate_ids_now;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::policy::init_policies;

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
    /// Text for the comment and the policy file.
    #[arg(long)]
    title: Option<String>,
    /// Text for the comment and the policy file.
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

/// Without `--manifest`, no manifest is read and the default directory is relative to the cwd.
fn policies_dir(manifest: Option<&Path>) -> Result<PathBuf, tracewerk_core::error::Diagnostic> {
    let Some(path) = manifest else {
        return Ok(PathBuf::from(DEFAULT_POLICIES_DIR));
    };
    let manifest = load_manifest(path)?;
    let root = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    Ok(root.join(manifest.policies_dir))
}

fn execute(args: &IdArgs) -> Result<String, tracewerk_core::error::Diagnostic> {
    let ids = generate_ids_now(args.count)?;
    let (title, note) = (args.title.as_deref(), args.note.as_deref());
    if args.init_policy {
        let dir = policies_dir(args.manifest.as_deref())?;
        init_policies(&dir, &ids, title, note)?;
    }
    let mut text = String::new();
    for id in &ids {
        text.push_str(&format_line(id, args.role, title, note));
        text.push('\n');
    }
    Ok(text)
}

pub fn run(args: &IdArgs) -> u8 {
    match execute(args) {
        Ok(text) => match std::io::stdout().lock().write_all(text.as_bytes()) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("ERROR: E_IO: cannot write output: {e}");
                2
            }
        },
        Err(diagnostic) => {
            eprintln!("{diagnostic}");
            2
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
