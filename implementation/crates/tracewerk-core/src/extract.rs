//! Runs the built-in adapters over the manifest sources of one workspace.

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;

use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuilder};

use crate::adapters::junit::extract_junit;
use crate::adapters::markdown::extract_markdown;
use crate::adapters::text::extract_text;
use crate::adapters::yaml::extract_yaml;
use crate::adapters::{DeclaredField, Extraction};
use crate::error::{Diagnostic, E_IO, E_LONE_CR, E_MALFORMED_TOKEN, E_UTF8, Level, W_JUNIT_EMPTY};
use crate::intermediate::IntermediateFile;
use crate::manifest::{Manifest, SourceKind};
use crate::model::{Requirement, Warning};
use crate::policy::{LoadedPolicy, PolicyOrigin, label, merge_policies, parse_policy};
use crate::policy_dir::resolve_policies_dir;
use crate::tokens::is_tracewerk_id;
use crate::walker::{SelectedFile, root_is_missing, select_files, validate_globs};

/// Stable OS identity of an opened file, so two names for one file compare equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    device: u64,
    inode: u64,
}

impl FileIdentity {
    /// Reads the identity from the open handle. `None` when the system cannot tell.
    pub fn of(file: &std::fs::File) -> Option<Self> {
        Self::from_metadata(&file.metadata().ok()?)
    }

    #[cfg(unix)]
    pub fn from_metadata(meta: &std::fs::Metadata) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        Some(FileIdentity {
            device: meta.dev(),
            inode: meta.ino(),
        })
    }

    #[cfg(not(unix))]
    pub fn from_metadata(_meta: &std::fs::Metadata) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractOutcome {
    /// `None` when any input error (exit 2) occurred.
    pub intermediate: Option<IntermediateFile>,
    /// Sorted canonically: input errors or one violation per malformed token, then warnings.
    pub diagnostics: Vec<Diagnostic>,
    pub exit_code: u8,
    /// Policy files whose ID has no requirement, sorted. Empty on exit 2.
    pub orphan_policies: Vec<PolicyOrigin>,
    /// On exit 2 only: the requirements that were read and merged before the errors, without
    /// those whose policy file failed to load (that file may hold the missing fields). Empty
    /// otherwise. `check` uses it to report `E_MISSING_RATIONALE` next to the input errors.
    pub readable_requirements: Vec<Requirement>,
    /// Identity of every matched source file, taken from the handle that was read.
    /// `None` marks a file whose identity is unknown.
    pub source_identities: Vec<Option<FileIdentity>>,
}

/// Reads one file and returns its text with the identity of the handle that was read.
fn read_text(file: &SelectedFile) -> Result<(String, Option<FileIdentity>), Diagnostic> {
    let mut bytes = Vec::new();
    let mut handle = file.open()?;
    let identity = FileIdentity::of(&handle);
    handle.read_to_end(&mut bytes).map_err(|e| {
        Diagnostic::error(
            E_IO,
            Some(&file.relative),
            None,
            format!("cannot read file: {e}"),
        )
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Diagnostic::error(
            E_UTF8,
            Some(&file.relative),
            None,
            "file is not valid UTF-8",
        )
    })?;
    match lone_cr_line(&text) {
        Some(line) => {
            let message = "lone CR line ending";
            Err(Diagnostic::error(
                E_LONE_CR,
                Some(&file.relative),
                Some(line),
                message,
            ))
        }
        None => Ok((text, identity)),
    }
}

/// 1-based line of the first `\r` that is not followed by `\n`, also at end of file.
pub(crate) fn lone_cr_line(text: &str) -> Option<u32> {
    let bytes = text.as_bytes();
    let lone = |(i, &b): (usize, &u8)| b == b'\r' && bytes.get(i + 1) != Some(&b'\n');
    let at = bytes.iter().enumerate().position(lone)?;
    let line = bytes[..at].iter().filter(|&&b| b == b'\n').count() + 1;
    Some(u32::try_from(line).unwrap_or(u32::MAX))
}

/// Parses the content without using its path.
fn run_adapter(kind: SourceKind, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    match kind {
        SourceKind::Markdown => extract_markdown("", content),
        SourceKind::Yaml => extract_yaml("", content),
        SourceKind::Text => Ok(extract_text("", content)),
        SourceKind::Junit => extract_junit("", content),
    }
}

fn locate_extraction(extraction: &mut Extraction, relative: &str) {
    let paths = extraction
        .requirements
        .iter_mut()
        .map(|r| &mut r.file)
        .chain(extraction.links.iter_mut().map(|r| &mut r.file))
        .chain(extraction.malformed_tokens.iter_mut().map(|r| &mut r.file))
        .chain(extraction.test_results.iter_mut().map(|r| &mut r.file));
    for path in paths {
        path.push_str(relative);
    }
}

struct ScannedFile {
    identity: Option<FileIdentity>,
    extraction: Result<Extraction, Vec<Diagnostic>>,
}

fn scan_file(kind: SourceKind, file: &SelectedFile) -> Result<ScannedFile, Diagnostic> {
    let (content, identity) = read_text(file)?;
    let mut result = run_adapter(kind, &content);
    match &mut result {
        Ok(extraction) => locate_extraction(extraction, &file.relative),
        Err(errors) => {
            for error in errors {
                error.file = Some(file.relative.clone());
            }
        }
    }
    Ok(ScannedFile {
        identity,
        extraction: result,
    })
}

pub(crate) fn scan_pool(worker_count: Option<usize>) -> Result<ThreadPool, Diagnostic> {
    let workers = worker_count
        .filter(|&count| count != 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
    ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|error| {
            let message = format!("cannot start scan workers: {error}");
            Diagnostic::error(E_IO, None, None, message)
        })
}

/// `true` only when the metadata lookup works and says directory. An entry whose lookup fails
/// (symlink loop, dangling link) or that is not a regular file (FIFO, socket) stays a candidate,
/// so `SelectedFile::open` can report it. A policy-named entry is never dropped silently.
fn is_directory(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// Reads and parses every `<HEX16>.toml` directly inside `policies_dir`, in name order.
///
/// A missing directory means no policies. Each file gets the checks of a source file, so a
/// symlink out of the workspace, bad UTF-8 or a lone CR is an error too.
fn load_policies(
    workspace: &Path,
    manifest: &Manifest,
    identities: &mut Vec<Option<FileIdentity>>,
) -> PolicyLoad {
    let mut load = PolicyLoad::default();
    let dir = match resolve_policies_dir(workspace, &manifest.policies_dir) {
        Ok(dir) => dir,
        Err(error) => {
            load.errors.push(error);
            return load;
        }
    };
    let entries = match fs::read_dir(&dir.path) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return load,
        Err(e) => {
            let message = format!("cannot read policies directory: {e}");
            load.errors
                .push(Diagnostic::error(E_IO, Some(&dir.relative), None, message));
            return load;
        }
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| !is_directory(&entry.path()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.strip_suffix(".toml").is_some_and(is_tracewerk_id))
        .collect();
    names.sort();
    for name in names {
        let file = SelectedFile {
            relative: label(&dir.relative, &name),
            absolute: dir.path.join(&name),
            workspace: dir.root.clone(),
        };
        let result = read_text(&file)
            .map_err(|error| vec![error])
            .and_then(|(text, identity)| {
                identities.push(identity);
                parse_policy(&text, &file.relative)
            });
        let id = name.trim_end_matches(".toml").to_string();
        match result {
            Ok(fields) => load.policies.push(LoadedPolicy {
                id,
                file: file.relative,
                fields,
            }),
            Err(found) => {
                load.failed_ids.insert(id);
                load.errors.extend(found);
            }
        }
    }
    load
}

/// Result of reading the policy files.
#[derive(Default)]
struct PolicyLoad {
    policies: Vec<LoadedPolicy>,
    errors: Vec<Diagnostic>,
    /// IDs of the policy files that could not be read or parsed.
    failed_ids: BTreeSet<String>,
}

fn junit_empty(file: &str, message: &str) -> Diagnostic {
    Diagnostic::warning(W_JUNIT_EMPTY, Some(file), None, message)
}

/// Runs the Markdown, YAML, text and JUnit adapters, then merges the policy files.
///
/// A `junit` source with a missing root, zero matched files or a report with zero testcases
/// gives a `W_JUNIT_EMPTY` warning. A warning never changes the exit code.
pub fn extract_workspace(workspace: &Path, manifest: &Manifest) -> ExtractOutcome {
    extract_workspace_with_workers(workspace, manifest, None)
}

/// Extracts with the requested number of workers. An absent count or zero uses all CPUs
/// available to the process.
pub fn extract_workspace_with_workers(
    workspace: &Path,
    manifest: &Manifest,
    worker_count: Option<usize>,
) -> ExtractOutcome {
    match scan_pool(worker_count) {
        Ok(pool) => extract_workspace_in_pool(workspace, manifest, &pool),
        Err(error) => ExtractOutcome {
            intermediate: None,
            diagnostics: vec![error],
            exit_code: 2,
            orphan_policies: Vec::new(),
            readable_requirements: Vec::new(),
            source_identities: Vec::new(),
        },
    }
}

pub(crate) fn extract_workspace_in_pool(
    workspace: &Path,
    manifest: &Manifest,
    pool: &ThreadPool,
) -> ExtractOutcome {
    let mut intermediate = IntermediateFile::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut source_identities = Vec::new();
    let mut declared: BTreeSet<(usize, DeclaredField)> = BTreeSet::new();
    let mut files = Vec::new();
    for source in &manifest.sources {
        let is_junit = source.kind == SourceKind::Junit;
        if is_junit && root_is_missing(workspace, source) {
            // A missing root skips the walk, so the globs are checked here.
            match validate_globs(source) {
                Ok(()) => warnings.push(junit_empty(
                    &source.root,
                    "junit source root does not exist",
                )),
                Err(error) => errors.push(error),
            }
            continue;
        }
        let selection = select_files(workspace, source);
        if is_junit && selection.files.is_empty() && selection.errors.is_empty() {
            let message = "junit include globs match zero files";
            warnings.push(junit_empty(&source.root, message));
        }
        errors.extend(selection.errors);
        files.extend(selection.files.into_iter().map(|file| (source.kind, file)));
    }
    let scanned = pool.install(|| {
        files
            .par_iter()
            .with_min_len(16)
            .map(|(kind, file)| scan_file(*kind, file))
            .collect::<Vec<_>>()
    });
    for ((kind, file), result) in files.into_iter().zip(scanned) {
        let ScannedFile {
            identity,
            extraction,
        } = match result {
            Ok(scanned) => scanned,
            Err(error) => {
                errors.push(error);
                continue;
            }
        };
        source_identities.push(identity);
        match extraction {
            Ok(extraction) => {
                if kind == SourceKind::Junit && extraction.test_results.is_empty() {
                    let message = "JUnit report contains zero testcases";
                    warnings.push(junit_empty(&file.relative, message));
                }
                // Re-index into the requirements of all sources together.
                let base = intermediate.requirements.len();
                declared.extend(
                    extraction
                        .declared
                        .iter()
                        .map(|&(i, field)| (base + i, field)),
                );
                intermediate.absorb(extraction);
            }
            Err(found) => errors.extend(found),
        }
    }
    warnings.sort();
    warnings.dedup();
    let PolicyLoad {
        policies,
        errors: policy_errors,
        failed_ids,
    } = load_policies(workspace, manifest, &mut source_identities);
    errors.extend(policy_errors);
    errors.extend(merge_policies(
        &mut intermediate.requirements,
        &policies,
        &declared,
    ));
    if !errors.is_empty() {
        errors.sort();
        let diagnostics = [errors, warnings].concat();
        let mut readable_requirements = intermediate.requirements;
        readable_requirements.retain(|r| !failed_ids.contains(&r.id));
        return ExtractOutcome {
            intermediate: None,
            diagnostics,
            exit_code: 2,
            orphan_policies: Vec::new(),
            readable_requirements,
            source_identities,
        };
    }
    let mut orphan_policies = Vec::new();
    if !policies.is_empty() {
        let defined: BTreeSet<&str> = intermediate
            .requirements
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        orphan_policies.extend(
            policies
                .into_iter()
                .filter(|p| !defined.contains(p.id.as_str()))
                .map(|p| PolicyOrigin {
                    id: p.id,
                    file: p.file,
                }),
        );
    }
    orphan_policies.sort();
    intermediate.warnings = warnings.iter().map(to_warning).collect();
    intermediate.canonicalize_in_pool(pool);
    let mut diagnostics: Vec<Diagnostic> = intermediate
        .malformed_tokens
        .iter()
        .map(|token| {
            let message = format!("malformed trace token \"{}\"", token.raw);
            Diagnostic::error(
                E_MALFORMED_TOKEN,
                Some(&token.file),
                Some(token.line),
                message,
            )
        })
        .collect();
    let exit_code = u8::from(!diagnostics.is_empty());
    diagnostics.extend(warnings);
    ExtractOutcome {
        intermediate: Some(intermediate),
        diagnostics,
        exit_code,
        orphan_policies,
        readable_requirements: Vec::new(),
        source_identities,
    }
}

fn to_warning(diagnostic: &Diagnostic) -> Warning {
    debug_assert_eq!(diagnostic.level, Level::Warning);
    Warning {
        code: diagnostic.code.to_string(),
        file: diagnostic.file.clone().unwrap_or_default(),
        message: diagnostic.message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{CheckOutcome, check_workspace_with_workers};
    use crate::error::E_UNRESOLVED_REF;
    use crate::impact::{ImpactDirection, ImpactOutcome, impact_workspace_with_workers};
    use crate::manifest::parse_manifest;
    use crate::policy::tests::temp_dir;
    use crate::report::{build_check_report, render_json};
    use crate::{impact_report, report_markdown};
    use std::error::Error;

    #[test]
    fn req_0037_worker_counts_and_outputs() -> Result<(), Box<dyn Error>> {
        let root = temp_dir("worker-counts");
        let manifest = parse_manifest(
            r#"
coverage_threshold = 0.0

[[sources]]
name = "requirements"
kind = "markdown"
root = "docs"
include = ["**/*.md"]

[[sources]]
name = "implementation"
kind = "text"
root = "src"
include = ["**/*.txt"]
"#,
            "tracewerk.toml",
        )
        .map_err(|error| error.to_string())?;
        let id = "0123456789ABCDEF";
        let other_id = "0123456789ABCDE0";
        let ids = [id.to_owned()];
        let write = |path: &str, content: &[u8]| -> Result<(), Box<dyn Error>> {
            let path = root.join(path);
            let parent = path
                .parent()
                .ok_or("fixture file has no parent directory")?;
            fs::create_dir_all(parent)?;
            fs::write(path, content)?;
            Ok(())
        };
        write(
            "docs/z.md",
            format!("# TW:DEF:{id} First\nstatus: active\n").as_bytes(),
        )?;
        write(
            "docs/a.md",
            format!("# TW:DEF:{other_id} Second\n").as_bytes(),
        )?;
        write("src/impl.txt", format!("TW:IMPL:{id}\n").as_bytes())?;
        write(
            &format!(".tracewerk/policies/{other_id}.toml"),
            b"status = \"waived\"\nrationale = \"Policy rationale\"\n",
        )?;
        write(
            &format!(".tracewerk/policies/{id}.toml"),
            b"status = \"active\"\nnote = \"Policy note\"\n",
        )?;

        let extract = |workers| extract_workspace_with_workers(&root, &manifest, workers);
        let check = |workers| check_workspace_with_workers(&root, &manifest, workers);
        let impact = |workers| {
            impact_workspace_with_workers(&root, &manifest, &ids, ImpactDirection::Both, workers)
        };
        let check_bytes = |outcome: CheckOutcome| -> Result<_, &'static str> {
            assert_eq!(outcome.exit_code, 0);
            let report = build_check_report(&outcome).ok_or("missing check report")?;
            Ok((
                render_json(&report),
                report_markdown::render_markdown(&report),
                outcome.diagnostics,
            ))
        };
        let impact_bytes = |outcome: ImpactOutcome| -> Result<_, &'static str> {
            assert_eq!(outcome.exit_code, 0);
            let report = outcome.report.ok_or("missing impact report")?;
            Ok((
                impact_report::render_json(&report),
                impact_report::render_markdown(&report),
                outcome.diagnostics,
            ))
        };
        let baseline = extract(Some(1));
        let baseline_bytes = baseline
            .intermediate
            .ok_or("missing one-worker intermediate file")?
            .to_canonical_json();
        assert!(baseline_bytes.contains("Policy rationale"));
        assert!(baseline_bytes.contains("Policy note"));
        let baseline_check = check_bytes(check(Some(1)))?;
        let baseline_impact = impact_bytes(impact(Some(1)))?;
        let available = std::thread::available_parallelism().map_or(1, usize::from);
        let settings = [
            (Some(1), 1),
            (Some(2), 2),
            (None, available),
            (Some(0), available),
        ];
        for (workers, size) in settings {
            let pool = scan_pool(workers).map_err(|error| error.to_string())?;
            assert_eq!(pool.install(rayon::current_num_threads), size);
            let outcome = extract(workers);
            assert_eq!(
                outcome
                    .intermediate
                    .ok_or("missing intermediate file")?
                    .to_canonical_json(),
                baseline_bytes
            );
            assert_eq!(outcome.diagnostics, baseline.diagnostics);
            assert_eq!(outcome.exit_code, baseline.exit_code);
            assert_eq!(check_bytes(check(workers))?, baseline_check);
            assert_eq!(impact_bytes(impact(workers))?, baseline_impact);
        }

        write("src/unresolved.txt", b"TW:REF:FFFFFFFFFFFFFFFF\n")?;
        let graph_error = check(Some(1));
        assert_eq!(graph_error.exit_code, 1);
        assert!(
            graph_error
                .diagnostics
                .iter()
                .any(|d| d.code == E_UNRESOLVED_REF)
        );
        write("src/utf8.txt", b"\xff")?;
        write("src/lone-cr.txt", b"line one\nline two\r")?;
        let errors = extract(Some(1)).diagnostics;
        assert_eq!(
            errors.iter().map(|d| d.code).collect::<Vec<_>>(),
            [E_LONE_CR, E_UTF8]
        );
        for (workers, _) in settings {
            let extraction = extract(workers);
            let checked = check(workers);
            let impacted = impact(workers);
            assert_eq!(extraction.exit_code, 2);
            assert_eq!(checked.exit_code, 2);
            assert_eq!(impacted.exit_code, 2);
            assert_eq!(extraction.diagnostics, errors);
            assert_eq!(checked.diagnostics, errors);
            assert_eq!(impacted.diagnostics, errors);
            assert!(extraction.intermediate.is_none());
            assert!(checked.violations.is_empty());
            assert!(impacted.report.is_none());
        }
        fs::remove_dir_all(&root)?;
        Ok(())
    }
}
