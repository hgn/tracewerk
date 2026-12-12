//! Safe report output: stdout, or a file that is replaced
//! atomically and never one of the matched source files.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tracewerk_core::error::{Diagnostic, E_IO};
use tracewerk_core::extract::FileIdentity;
use tracewerk_core::intermediate::IntermediateFile;

use super::workspace_root;

pub(super) fn identity_of(path: &Path) -> Option<FileIdentity> {
    FileIdentity::from_metadata(&fs::metadata(path).ok()?)
}

fn intermediate_roots(paths: &[PathBuf], root: &Path) -> BTreeSet<PathBuf> {
    let mut roots: BTreeSet<_> = root.canonicalize().into_iter().collect();
    let invocation = Path::new(".").canonicalize().ok();
    for directory in paths
        .iter()
        .filter_map(|path| workspace_root(Some(path)).canonicalize().ok())
    {
        // The intermediate and invocation directories may both be below the workspace root.
        if let Some(workspace) = directory
            .ancestors()
            .find(|ancestor| ancestor.join("tracewerk.toml").is_file())
        {
            roots.insert(workspace.to_path_buf());
        } else {
            // A manifest-free intermediate file can still be below its source files.
            roots.extend(directory.ancestors().map(Path::to_path_buf));
            continue;
        }
        if let Some(invocation) = invocation
            .as_deref()
            .filter(|dir| directory.starts_with(dir))
        {
            roots.extend(
                directory
                    .ancestors()
                    .take_while(|ancestor| ancestor.starts_with(invocation))
                    .map(Path::to_path_buf),
            );
        } else {
            roots.insert(directory);
        }
    }
    roots
}

/// Protect intermediate files and any source files they describe that are present locally.
/// File paths in intermediate records are workspace-relative, but the workspace
/// root is not recorded. Look for described files in the candidate roots by metadata.
pub(super) fn intermediate_identities(
    graph: &IntermediateFile,
    paths: &[PathBuf],
    root: &Path,
) -> Vec<Option<FileIdentity>> {
    let mut identities: Vec<_> = paths.iter().map(|path| identity_of(path)).collect();
    let names: BTreeSet<_> = graph
        .requirements
        .iter()
        .map(|r| r.file.as_str())
        .chain(graph.links.iter().map(|l| l.file.as_str()))
        .chain(graph.test_results.iter().map(|t| t.file.as_str()))
        .chain(graph.malformed_tokens.iter().map(|t| t.file.as_str()))
        .chain(graph.warnings.iter().map(|w| w.file.as_str()))
        .map(Path::new)
        .filter(|name| {
            !name.as_os_str().is_empty()
                && name
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
        })
        .collect();
    for root in intermediate_roots(paths, root) {
        for name in &names {
            let Ok(path) = root.join(name).canonicalize() else {
                continue;
            };
            if !path.starts_with(&root) {
                continue;
            }
            if let Some(meta) = path.metadata().ok().filter(fs::Metadata::is_file) {
                identities.push(FileIdentity::from_metadata(&meta));
            }
        }
    }
    identities
}

pub(crate) fn output_error(out: Option<&Path>, message: String) -> Diagnostic {
    let target = out.map(|p| p.to_string_lossy().into_owned());
    Diagnostic::error(E_IO, target.as_deref(), None, message)
}

const REFUSED: &str = "refusing to overwrite a matched source file with the output";

fn refuse(path: &Path) -> Diagnostic {
    output_error(Some(path), REFUSED.to_string())
}

fn write_failed(path: &Path, error: &io::Error) -> Diagnostic {
    output_error(Some(path), format!("cannot write output: {error}"))
}

/// True when the handle is known and is none of the sources. Unknown identities fail closed.
fn is_safe_target(file: &fs::File, sources: &[Option<FileIdentity>]) -> bool {
    let target = FileIdentity::of(file);
    target.is_some()
        && sources
            .iter()
            .all(|source| source.is_some() && *source != target)
}

/// Checks the destination handle, not the name, against the identities read from the sources.
/// The destination is only opened for reading, so a refusal never changes it.
fn check_destination(path: &Path, sources: &[Option<FileIdentity>]) -> Result<(), Diagnostic> {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(write_failed(path, &e)),
    };
    // A destination that became a special file after the first check is never replaced.
    if !meta.is_file() {
        return Err(refuse(path));
    }
    let file = fs::File::open(path).map_err(|e| write_failed(path, &e))?;
    if is_safe_target(&file, sources) {
        Ok(())
    } else {
        Err(refuse(path))
    }
}

/// Creates a new sibling file, so the final rename stays on one file system.
fn create_temp(destination: &Path) -> io::Result<(PathBuf, fs::File)> {
    let dir = match destination.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    for attempt in 0..100 {
        let candidate = dir.join(format!(
            ".tracewerk-out-{}-{attempt}.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free temporary file name",
    ))
}

/// Writes all output to a temporary sibling, then renames it over `destination`.
/// A failure removes the temporary file and leaves the previous destination as it was.
fn replace_atomically<F>(
    destination: &Path,
    permissions: Option<fs::Permissions>,
    sources: &[Option<FileIdentity>],
    fill: F,
) -> Result<(), Diagnostic>
where
    F: FnOnce(&mut fs::File) -> io::Result<()>,
{
    replace_atomically_with(destination, permissions, sources, fill, || {})
}

/// Same as `replace_atomically`. `before_check` runs after the write and before the last
/// identity check, so a test can change the destination at that moment.
fn replace_atomically_with<F, H>(
    destination: &Path,
    permissions: Option<fs::Permissions>,
    sources: &[Option<FileIdentity>],
    fill: F,
    before_check: H,
) -> Result<(), Diagnostic>
where
    F: FnOnce(&mut fs::File) -> io::Result<()>,
    H: FnOnce(),
{
    check_destination(destination, sources)?;
    let (temp_path, mut temp) =
        create_temp(destination).map_err(|e| write_failed(destination, &e))?;
    let written = (|| {
        if let Some(permissions) = permissions {
            // Best effort: keep the mode of the file that is replaced.
            let _ = temp.set_permissions(permissions);
        }
        fill(&mut temp)?;
        temp.sync_all()
    })();
    drop(temp);
    before_check();
    let outcome = written
        .map_err(|e| write_failed(destination, &e))
        // The name may have been swapped while writing, so check again just before the rename.
        .and_then(|()| check_destination(destination, sources))
        .and_then(|()| {
            fs::rename(&temp_path, destination).map_err(|e| write_failed(destination, &e))
        });
    if outcome.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    outcome
}

/// Special files, such as `/dev/null`, cannot be replaced. They are written in place.
fn write_special<F>(
    path: &Path,
    sources: &[Option<FileIdentity>],
    fill: F,
) -> Result<(), Diagnostic>
where
    F: FnOnce(&mut fs::File) -> io::Result<()>,
{
    let mut file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| write_failed(path, &e))?;
    if !is_safe_target(&file, sources) {
        return Err(refuse(path));
    }
    fill(&mut file).map_err(|e| write_failed(path, &e))
}

/// Publishes `--out`. A matched or unknown source identity refuses before any change.
/// Regular files and new files are replaced atomically, so a failed write keeps the old file.
pub(crate) fn publish<F>(
    path: &Path,
    sources: &[Option<FileIdentity>],
    fill: F,
) -> Result<(), Diagnostic>
where
    F: FnOnce(&mut fs::File) -> io::Result<()>,
{
    if sources.iter().any(Option::is_none) {
        return Err(refuse(path));
    }
    match fs::metadata(path) {
        Ok(meta) if !meta.is_file() => write_special(path, sources, fill),
        Ok(meta) => {
            // Replace the file a link points to, not the link.
            let target = fs::canonicalize(path).map_err(|e| write_failed(path, &e))?;
            replace_atomically(&target, Some(meta.permissions()), sources, fill)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // A dangling link stays a link. The new file is created at its target.
            let target = resolve_dangling(path).map_err(|e| write_failed(path, &e))?;
            replace_atomically(&target, None, sources, fill)
        }
        Err(e) => Err(write_failed(path, &e)),
    }
}

/// Follows links that point to nothing and returns the path where the chain ends.
/// A plain missing name returns itself. A link loop or a long chain is an error.
fn resolve_dangling(path: &Path) -> io::Result<PathBuf> {
    const MAX_LINKS: usize = 40;
    let mut current = path.to_path_buf();
    for _ in 0..MAX_LINKS {
        if !fs::symlink_metadata(&current).is_ok_and(|meta| meta.is_symlink()) {
            return Ok(current);
        }
        let link = fs::read_link(&current)?;
        // A relative link target starts at the directory that holds the link.
        current = match current.parent() {
            Some(parent) => parent.join(link),
            None => link,
        };
    }
    Err(io::Error::other("too many levels of symbolic links"))
}

/// True when both paths name one destination: the same file (also through links or hard
/// links), or the same new file name in the same directory.
pub(crate) fn same_destination(a: &Path, b: &Path) -> bool {
    let identity = |path: &Path| fs::File::open(path).ok().and_then(|f| FileIdentity::of(&f));
    if let (Some(left), Some(right)) = (identity(a), identity(b)) {
        return left == right;
    }
    normalized(a) == normalized(b)
}

/// An absolute path without links, also for a file that does not exist yet.
fn normalized(path: &Path) -> PathBuf {
    let target = resolve_dangling(path).unwrap_or_else(|_| path.to_path_buf());
    if let Ok(full) = fs::canonicalize(&target) {
        return full;
    }
    let parent = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    match (fs::canonicalize(parent), target.file_name()) {
        (Ok(dir), Some(name)) => dir.join(name),
        _ => lexical(&target),
    }
}

/// Absolute form that only folds `.` and `..` in the name. Used when no parent exists.
fn lexical(path: &Path) -> PathBuf {
    let base = if path.is_absolute() {
        PathBuf::new()
    } else {
        std::env::current_dir().unwrap_or_default()
    };
    path.components().fold(base, |mut acc, part| {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                acc.pop();
            }
            other => acc.push(other.as_os_str()),
        }
        acc
    })
}

pub(crate) fn write_output(
    out: Option<&Path>,
    json: &str,
    sources: &[Option<FileIdentity>],
) -> Result<(), Diagnostic> {
    match out {
        Some(path) => publish(path, sources, |file| file.write_all(json.as_bytes())),
        None => std::io::stdout()
            .lock()
            .write_all(json.as_bytes())
            .map_err(|e| output_error(None, format!("cannot write output: {e}"))),
    }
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

    fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<_> = fs::read_dir(dir)
            .expect("list")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    fn write_json(path: &Path, sources: &[Option<FileIdentity>]) -> Result<(), Diagnostic> {
        publish(path, sources, |file| file.write_all(b"new"))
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
        let error = write_json(&dir.join("out.json"), &[read]).expect_err("must refuse");
        assert_eq!(error.code, E_IO);
        assert_eq!(
            fs::read_to_string(dir.join("out.json")).expect("read"),
            "keep"
        );
        assert_eq!(names(&dir), ["a.txt", "out.json"]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F1): an unknown identity fails closed and changes nothing.
    #[test]
    fn req_0003_unknown_source_identity_refuses_output_untouched() {
        let dir = temp_dir("unknown");
        fs::write(dir.join("out.json"), "old").expect("write");
        let error = write_json(&dir.join("out.json"), &[None]).expect_err("must refuse");
        assert_eq!(error.code, E_IO);
        assert_eq!(
            fs::read_to_string(dir.join("out.json")).expect("read"),
            "old"
        );
        fs::remove_file(dir.join("out.json")).expect("remove");
        write_json(&dir.join("out.json"), &[None]).expect_err("must refuse");
        assert!(
            names(&dir).is_empty(),
            "a refusal must not create the output"
        );
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F13): a normal write replaces the destination and leaves no temporary file.
    #[test]
    fn req_0003_unrelated_output_is_replaced_without_leftovers() {
        let dir = temp_dir("other");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        fs::write(dir.join("out.json"), "old old old").expect("write");
        write_json(&dir.join("out.json"), &[identity(&source)]).expect("write");
        assert_eq!(
            fs::read_to_string(dir.join("out.json")).expect("read"),
            "new"
        );
        write_json(&dir.join("fresh.json"), &[identity(&source)]).expect("write new");
        assert_eq!(
            fs::read_to_string(dir.join("fresh.json")).expect("read"),
            "new"
        );
        assert_eq!(names(&dir), ["a.txt", "fresh.json", "out.json"]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F13): a write that fails half way keeps the previous output byte for byte.
    #[test]
    fn req_0003_failed_write_keeps_previous_output_and_leaves_no_temp_file() {
        let dir = temp_dir("fail");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        fs::write(dir.join("out.json"), "previous complete output").expect("write");
        let sources = [identity(&source)];
        let error = publish(&dir.join("out.json"), &sources, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("no space left on device"))
        })
        .expect_err("must fail");
        assert_eq!(error.code, E_IO);
        assert!(error.message.contains("no space left"), "{}", error.message);
        let kept = fs::read(dir.join("out.json")).expect("read");
        assert_eq!(kept, b"previous complete output");
        assert_eq!(names(&dir), ["a.txt", "out.json"]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F13): a special file is written in place after the identity check.
    #[test]
    #[cfg(unix)]
    fn req_0003_special_output_file_is_written_in_place() {
        use std::os::unix::fs::FileTypeExt;
        let dir = temp_dir("special");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        // A FIFO is a special file whose content can be read back. std has no mkfifo,
        // so the test calls the system tool. The reader thread opens the FIFO for reading
        // and sees end of file when the writer closes it. If `publish` never opens the
        // FIFO, the reader would block for ever. The main thread waits for the reader with
        // a timeout. On a timeout it opens and drops a writer to release the reader, then
        // the test fails.
        let fifo = dir.join("out.fifo");
        let status = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");
        let (sender, receiver) = std::sync::mpsc::channel();
        let reader = {
            let fifo = fifo.clone();
            std::thread::spawn(move || {
                let _ = sender.send(fs::read(fifo));
            })
        };
        let published = publish(&fifo, &[identity(&source)], |file| {
            file.write_all(b"special-bytes")
        });
        let received = receiver.recv_timeout(std::time::Duration::from_secs(10));
        if received.is_err() {
            // Release the blocked reader so the thread ends, then fail.
            drop(fs::OpenOptions::new().write(true).open(&fifo));
        }
        reader.join().expect("reader thread");
        published.expect("write");
        let received = received
            .expect("reader got no data: publish did not open the special file")
            .expect("read back");
        assert_eq!(received, b"special-bytes");
        assert!(
            fs::symlink_metadata(&fifo)
                .expect("meta")
                .file_type()
                .is_fifo(),
            "the special file must not be replaced"
        );
        assert_eq!(names(&dir), ["a.txt", "out.fifo"]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (F13): a special file that is a source is refused and nothing is written.
    #[test]
    #[cfg(unix)]
    fn req_0003_special_output_matching_a_source_is_refused_unwritten() {
        // `/dev/null` opens for writing without a peer, so the test cannot hang.
        let null = Path::new("/dev/null");
        let sources = [identity(null)];
        assert!(sources[0].is_some(), "identity of /dev/null");
        let mut filled = false;
        let error = publish(null, &sources, |file| {
            filled = true;
            file.write_all(b"must not be written")
        })
        .expect_err("must refuse");
        assert_eq!(error.code, E_IO);
        assert!(error.message.contains(REFUSED), "{}", error.message);
        assert!(!filled, "nothing may be written to a refused target");
    }

    /// REQ-0003 (R-01): a dangling link, also a chain of links, stays a link.
    #[cfg(unix)]
    #[test]
    fn req_0003_dangling_symlink_output_is_published_to_the_target() {
        use std::os::unix::fs::symlink;
        let dir = temp_dir("dangling");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        fs::create_dir(dir.join("sub")).expect("dir");
        symlink("sub/out.json", dir.join("link")).expect("link");
        symlink("link", dir.join("chain")).expect("chain");
        write_json(&dir.join("chain"), &[identity(&source)]).expect("write");
        for name in ["link", "chain"] {
            let meta = fs::symlink_metadata(dir.join(name)).expect("meta");
            assert!(meta.is_symlink(), "{name} must stay a link");
        }
        assert_eq!(
            fs::read_to_string(dir.join("sub/out.json")).expect("read"),
            "new"
        );
        assert_eq!(names(&dir.join("sub")), ["out.json"]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// REQ-0003 (R-05): a destination swapped before the rename is refused. The temporary
    /// file is removed and the swapped-in file keeps its content.
    #[cfg(unix)]
    #[test]
    fn req_0003_swap_before_rename_is_refused_and_removes_temp_file() {
        let dir = temp_dir("swap");
        let source = dir.join("a.txt");
        fs::write(&source, "keep").expect("write");
        let destination = dir.join("out.json");
        let sources = [identity(&source)];
        let error = replace_atomically_with(
            &destination,
            None,
            &sources,
            |file| file.write_all(b"new"),
            || fs::hard_link(&source, &destination).expect("swap in the source"),
        )
        .expect_err("must refuse");
        assert_eq!(error.code, E_IO);
        assert!(error.message.contains(REFUSED), "{}", error.message);
        assert_eq!(fs::read_to_string(&destination).expect("read"), "keep");
        assert_eq!(fs::read_to_string(&source).expect("read"), "keep");
        assert_eq!(
            names(&dir),
            ["a.txt", "out.json"],
            "no temporary file may remain"
        );
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
