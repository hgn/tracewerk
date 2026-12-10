//! `tracewerk extract [--manifest PATH] [--out PATH]`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;
use tracewerk_core::error::{Diagnostic, E_IO};
use tracewerk_core::extract::{FileIdentity, extract_workspace};
use tracewerk_core::manifest::load_manifest;

#[derive(Debug, Args)]
pub struct ExtractArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    manifest: PathBuf,
    /// Write the intermediate file here instead of stdout.
    #[arg(long)]
    out: Option<PathBuf>,
}

fn report(diagnostic: &Diagnostic) {
    eprintln!("{diagnostic}");
}

fn output_error(out: Option<&Path>, message: String) -> Diagnostic {
    let target = out.map(|p| p.to_string_lossy().into_owned());
    Diagnostic::error(E_IO, target.as_deref(), None, message)
}

/// Opens `--out` without truncating, so a refused write leaves a matched source file intact.
///
/// The check compares the opened handle with the identities taken from the handles that were
/// read, so a path swapped after extraction cannot hide a source. An unknown identity refuses.
fn open_output(path: &Path, sources: &[Option<FileIdentity>]) -> Result<fs::File, Diagnostic> {
    let fail = |e: std::io::Error| output_error(Some(path), format!("cannot write output: {e}"));
    let mut options = fs::OpenOptions::new();
    let file = options.write(true).create(true).truncate(false).open(path).map_err(fail)?;
    let target = FileIdentity::of(&file);
    if target.is_none() || sources.iter().any(|source| source.is_none() || *source == target) {
        let message = "refusing to overwrite a matched source file with the output";
        return Err(output_error(Some(path), message.to_string()));
    }
    file.set_len(0).map_err(fail)?;
    Ok(file)
}

fn write_output(out: Option<&Path>, json: &str, sources: &[Option<FileIdentity>]) -> Result<(), Diagnostic> {
    match out {
        Some(path) => {
            let mut file = open_output(path, sources)?;
            file.write_all(json.as_bytes())
                .map_err(|e| output_error(out, format!("cannot write output: {e}")))
        }
        None => std::io::stdout()
            .lock()
            .write_all(json.as_bytes())
            .map_err(|e| output_error(None, format!("cannot write output: {e}"))),
    }
}

pub fn run(args: &ExtractArgs) -> u8 {
    let manifest = match load_manifest(&args.manifest) {
        Ok(manifest) => manifest,
        Err(diagnostic) => {
            report(&diagnostic);
            return 2;
        }
    };
    let workspace = match args.manifest.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let outcome = extract_workspace(workspace, &manifest);
    outcome.diagnostics.iter().for_each(report);
    if let Some(intermediate) = &outcome.intermediate {
        let json = intermediate.to_canonical_json();
        if let Err(diagnostic) = write_output(args.out.as_deref(), &json, &outcome.source_identities) {
            report(&diagnostic);
            return 2;
        }
    }
    outcome.exit_code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tracewerk-out-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        dir
    }

    fn identity(path: &Path) -> Option<FileIdentity> {
        FileIdentity::of(&fs::File::open(path).expect("open"))
    }

    /// REQ-0003 (F1): the output handle is compared with the identity captured at read time.
    #[test]
    fn req_0003_output_matching_read_identity_is_refused_untouched() {
        let dir = temp_dir("match");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        let read = identity(&source);
        // The source name is later replaced, and `--out` names the original through a link.
        fs::hard_link(&source, dir.join("out.json")).expect("link");
        fs::remove_file(&source).expect("remove");
        fs::write(&source, "other").expect("write");
        let error = open_output(&dir.join("out.json"), &[read]).expect_err("must refuse");
        assert_eq!(error.code, E_IO);
        assert_eq!(fs::read_to_string(dir.join("out.json")).expect("read"), "keep");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F1): an unknown identity fails closed.
    #[test]
    fn req_0003_unknown_source_identity_refuses_output() {
        let dir = temp_dir("unknown");
        let error = open_output(&dir.join("out.json"), &[None]).expect_err("must refuse");
        assert_eq!(error.code, E_IO);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F1): an unrelated output is truncated and usable.
    #[test]
    fn req_0003_unrelated_output_is_truncated_and_opened() {
        let dir = temp_dir("other");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        fs::write(dir.join("out.json"), "old old old").expect("write");
        let mut file = open_output(&dir.join("out.json"), &[identity(&source)]).expect("open");
        file.write_all(b"new").expect("write");
        assert_eq!(fs::read_to_string(dir.join("out.json")).expect("read"), "new");
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
