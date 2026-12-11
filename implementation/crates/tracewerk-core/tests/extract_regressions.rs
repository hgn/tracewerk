//! Regression tests for Stage-1 review findings F2..F5 on Slice #1.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tracewerk_core::extract::{ExtractOutcome, FileIdentity, extract_workspace};
use tracewerk_core::manifest::{Manifest, parse_manifest};
use tracewerk_core::model::{LinkRole, MalformedToken};
use tracewerk_core::tokens::{TokenMatch, scan_line};
use tracewerk_core::walker::{SelectedFile, select_files};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";

fn valid(role: LinkRole, id: &str) -> TokenMatch {
    TokenMatch::Valid {
        role,
        id: id.to_string(),
    }
}

fn malformed(raw: &str) -> TokenMatch {
    TokenMatch::Malformed {
        raw: raw.to_string(),
    }
}

struct TempDir {
    root: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tracewerk-core-reg-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("ws")).expect("create workspace");
        TempDir { root }
    }

    fn ws(&self) -> PathBuf {
        self.root.join("ws")
    }

    fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parents");
        fs::write(path, content).expect("write file");
    }

    fn symlink(&self, link: &str, target: &str) {
        let path = self.root.join(link);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parents");
        std::os::unix::fs::symlink(target, path).expect("create symlink");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn manifest(root: &str, include: &str, exclude: &[&str]) -> Manifest {
    let excludes: Vec<String> = exclude.iter().map(|item| format!("{item:?}")).collect();
    let text = format!(
        "[[sources]]\nname = \"s\"\nkind = \"text\"\nroot = {root:?}\ninclude = [{include:?}]\n\
         exclude = [{}]\n",
        excludes.join(", ")
    );
    parse_manifest(&text, "tracewerk.toml").expect("valid manifest")
}

fn codes(outcome: &ExtractOutcome) -> Vec<(&'static str, Option<String>)> {
    outcome
        .diagnostics
        .iter()
        .map(|d| (d.code, d.file.clone()))
        .collect()
}

/// REQ-0010 (F3): Unicode word boundaries, ASCII role and ID grammar.
#[test]
fn req_0010_non_breaking_space_separates_malformed_from_next_token() {
    let line = format!("TW:BAD:xx\u{a0}TW:IMPL:{CHILD}");
    assert_eq!(
        scan_line(&line),
        vec![malformed("TW:BAD:xx"), valid(LinkRole::Impl, CHILD)]
    );
    let line = format!("TW:DEF:short\u{2003}TW:REF:{PARENT}");
    assert_eq!(
        scan_line(&line),
        vec![malformed("TW:DEF:short"), valid(LinkRole::Ref, PARENT)]
    );
}

/// REQ-0010 (F3)
#[test]
fn req_0010_non_ascii_letter_before_token_is_not_a_word_boundary() {
    for text in [
        format!("\u{e9}TW:DEF:{PARENT}"),
        format!("caf\u{e9}TW_VER_{PARENT}"),
        format!("\u{4e2d}TW:BAD:{PARENT}"),
    ] {
        assert_eq!(scan_line(&text), Vec::<TokenMatch>::new(), "{text:?}");
    }
    assert_eq!(
        scan_line(&format!("\u{e9} TW:DEF:{PARENT}")),
        [valid(LinkRole::Def, PARENT)]
    );
    assert_eq!(
        scan_line(&format!("\u{ab}TW:DEF:{PARENT}\u{bb}")),
        [valid(LinkRole::Def, PARENT)]
    );
}

/// REQ-0010 (F3)
#[test]
fn req_0010_non_ascii_letter_after_id_makes_token_malformed_without_panic() {
    let raw = format!("TW:DEF:{PARENT}\u{e9}");
    assert_eq!(scan_line(&format!("a {raw} b")), vec![malformed(&raw)]);
    let raw = format!("TW_DEF_{PARENT}\u{e9}");
    assert_eq!(scan_line(&raw), vec![malformed(&raw)]);
    assert_eq!(scan_line("TW:D\u{e9}F:x"), Vec::<TokenMatch>::new());
    let accents = "TW:DEF:\u{e9}\u{e9}\u{e9}";
    assert_eq!(scan_line(accents), vec![malformed(accents)]);
}

/// REQ-0005 (F2)
#[test]
fn req_0005_unreadable_directory_is_e_io_even_when_glob_misses_directory() {
    let temp = TempDir::new();
    temp.write("ws/src/ok.txt", format!("TW:DEF:{PARENT}\n"));
    temp.write("ws/src/locked/hidden.txt", format!("TW:DEF:{CHILD}\n"));
    let locked = temp.ws().join("src/locked");
    if !lock_dir(&locked) {
        return;
    }
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    unlock_dir(&locked);
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(codes(&outcome), [("E_IO", Some("src/locked".to_string()))]);
    assert!(outcome.intermediate.is_none());
}

/// REQ-0005 (F2): an excluded unreadable directory is never needed.
#[test]
fn req_0005_unreadable_excluded_directory_is_ignored() {
    let temp = TempDir::new();
    temp.write("ws/src/ok.txt", format!("TW:DEF:{PARENT}\n"));
    temp.write("ws/src/skip/hidden.txt", "x");
    let locked = temp.ws().join("src/skip");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &["**/skip/**"]));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("restore");
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
}

/// REQ-0005 (F5)
#[test]
fn req_0005_selection_error_does_not_hide_other_input_errors() {
    let temp = TempDir::new();
    temp.write("ws/src/bad.txt", [0xffu8]);
    temp.write("external.txt", "");
    temp.symlink("ws/src/alias.txt", "../../external.txt");
    temp.symlink("ws/src/loop.txt", "loop.txt");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", &[]));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(
        codes(&outcome),
        [
            ("E_SYMLINK_LOOP", Some("src/loop.txt".to_string())),
            ("E_UTF8", Some("src/bad.txt".to_string())),
            ("E_WORKSPACE_ESCAPE", Some("src/alias.txt".to_string())),
        ]
    );
    assert!(outcome.intermediate.is_none());
}

/// REQ-0005 (F5): a failing source root does not stop the next root.
#[test]
fn req_0005_failing_source_root_does_not_hide_errors_in_next_root() {
    let temp = TempDir::new();
    temp.write("ws/a/bad.txt", [0xffu8]);
    temp.write("ws/b/bad.txt", [0xffu8]);
    temp.symlink("ws/a/alias.txt", "../../outside.txt");
    temp.write("outside.txt", "");
    let text = "[[sources]]\nname = \"a\"\nkind = \"text\"\nroot = \"a\"\ninclude = [\"*.txt\"]\n\
                [[sources]]\nname = \"b\"\nkind = \"text\"\nroot = \"b\"\ninclude = [\"*.txt\"]\n";
    let manifest = parse_manifest(text, "tracewerk.toml").expect("manifest");
    let outcome = extract_workspace(&temp.ws(), &manifest);
    assert_eq!(
        codes(&outcome),
        [
            ("E_UTF8", Some("a/bad.txt".to_string())),
            ("E_UTF8", Some("b/bad.txt".to_string())),
            ("E_WORKSPACE_ESCAPE", Some("a/alias.txt".to_string())),
        ]
    );
}

/// REQ-0005 (F4)
#[test]
fn req_0005_opening_selected_file_rechecks_workspace_containment() {
    let temp = TempDir::new();
    temp.write("ws/src/real.txt", "inside");
    temp.write("external.txt", "outside");
    let ws = fs::canonicalize(temp.ws()).expect("canonical workspace");
    let inside = SelectedFile {
        relative: "src/real.txt".to_string(),
        absolute: ws.join("src/real.txt"),
        workspace: ws.clone(),
    };
    assert!(inside.open().is_ok());
    // Simulates a path swapped to an outside target after selection.
    temp.symlink("ws/src/swapped.txt", "../../external.txt");
    let swapped = SelectedFile {
        relative: "src/swapped.txt".to_string(),
        absolute: ws.join("src/swapped.txt"),
        workspace: ws.clone(),
    };
    let error = swapped.open().expect_err("escape must be rejected");
    let found = (error.code, error.file.as_deref());
    assert_eq!(found, ("E_WORKSPACE_ESCAPE", Some("src/swapped.txt")));
    // Selection itself yields files that carry the canonical workspace.
    let selection = select_files(&temp.ws(), &manifest("src", "real.txt", &[]).sources[0]);
    assert_eq!(selection.files.len(), 1);
    assert_eq!(selection.files[0].workspace, ws);
}

/// Locks `dir` with mode 000. Returns false, with the mode restored, when the OS still lets
/// this process list it (root or `CAP_DAC_OVERRIDE`), because then the test cannot apply.
fn lock_dir(dir: &Path) -> bool {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).expect("chmod");
    if fs::read_dir(dir).is_ok() {
        unlock_dir(dir);
        return false;
    }
    true
}

fn unlock_dir(dir: &Path) {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).expect("restore");
}

/// Extracts `src` with `locked/test.txt` below it. `None` when the OS ignores mode 000.
fn locked_outcome(exclude: &[&str], locked: bool) -> Option<ExtractOutcome> {
    let temp = TempDir::new();
    temp.write("ws/src/ok.txt", format!("TW:DEF:{PARENT}\n"));
    temp.write("ws/src/locked/test.txt", format!("TW:DEF:{CHILD}\n"));
    let dir = temp.ws().join("src/locked");
    if locked && !lock_dir(&dir) {
        return None;
    }
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "**/*.txt", exclude));
    if locked {
        unlock_dir(&dir);
    }
    Some(outcome)
}

fn unreadable_dir_outcome(exclude: &[&str]) -> Option<ExtractOutcome> {
    locked_outcome(exclude, true)
}

/// REQ-0005 (F2): a partial exclude does not hide the rest of an unreadable directory.
#[test]
fn req_0005_partial_exclude_does_not_suppress_unreadable_directory() {
    let partial = [
        "locked/x",
        "locked/x.txt",
        "**/locked/x",
        "locked/*.log",
        "other/**",
        "locked",
        "**/locked",
        "locked/*",
        "*",
        "*.txt",
        "**/*.log",
    ];
    for exclude in partial {
        let Some(outcome) = unreadable_dir_outcome(&[exclude]) else {
            return;
        };
        assert_eq!(outcome.exit_code, 2, "{exclude}");
        assert_eq!(
            codes(&outcome),
            [("E_IO", Some("src/locked".to_string()))],
            "{exclude}"
        );
    }
}

/// REQ-0005 (F2): an exclude that covers the whole directory subtree suppresses the error.
#[test]
fn req_0005_whole_subtree_exclude_suppresses_unreadable_directory() {
    for exclude in ["locked/**", "**/locked/**", "**"] {
        let Some(outcome) = unreadable_dir_outcome(&[exclude]) else {
            return;
        };
        assert_eq!(outcome.exit_code, 0, "{exclude}: {:?}", outcome.diagnostics);
    }
}

/// REQ-0005, REQ-0003 (F2): `*` does not exclude `locked/test.txt`, so the readable file is
/// extracted and an unreadable directory must be E_IO, not a silent empty result.
#[test]
fn req_0005_star_exclude_matches_readable_and_unreadable_semantics() {
    let readable = locked_outcome(&["*"], false).expect("outcome");
    assert_eq!(readable.exit_code, 0, "{:?}", readable.diagnostics);
    // `*` excludes `ok.txt` but not `locked/test.txt`.
    let found = readable.intermediate.expect("intermediate").requirements;
    let files: Vec<_> = found.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(files, ["src/locked/test.txt"]);
    let Some(outcome) = locked_outcome(&["*"], true) else {
        return;
    };
    assert_eq!(outcome.exit_code, 2, "{:?}", outcome.diagnostics);
    assert_eq!(codes(&outcome), [("E_IO", Some("src/locked".to_string()))]);
    assert!(outcome.intermediate.is_none());
}

/// REQ-0010 (F3, ADR-0002): connector punctuation joins words, so it is no boundary.
#[test]
fn req_0010_connector_punctuation_is_a_word_character() {
    for connector in [
        '\u{203F}', '\u{2040}', '\u{2054}', '\u{FE33}', '\u{FE4D}', '\u{FF3F}',
    ] {
        let before = format!("x{connector}TW:DEF:{PARENT}");
        assert_eq!(scan_line(&before), Vec::<TokenMatch>::new(), "{before:?}");
        let after = format!("TW:DEF:{PARENT}{connector}y");
        assert_eq!(scan_line(&after), vec![malformed(&after)], "{after:?}");
    }
}

fn marked(base: &str, mark: char) -> String {
    format!("{base}{mark}")
}

/// REQ-0010 (F3, ADR-0002): a combining mark extends the word before it.
#[test]
fn req_0010_combining_mark_before_token_is_not_a_word_boundary() {
    for text in [
        format!("{}TW:DEF:{PARENT}", marked("e", '\u{301}')),
        format!("{}TW:BAD:{PARENT}", marked("a", '\u{20dd}')),
        format!("{}TW:DEF:{PARENT}", marked("\u{915}", '\u{93e}')),
    ] {
        assert_eq!(scan_line(&text), Vec::<TokenMatch>::new(), "{text:?}");
    }
    let spaced = format!("{} TW:DEF:{PARENT}", marked("e", '\u{301}'));
    assert_eq!(scan_line(&spaced), [valid(LinkRole::Def, PARENT)]);
}

/// REQ-0010 (F3, ADR-0002): a combining mark right after a token is not a separator.
#[test]
fn req_0010_combining_mark_after_token_makes_it_malformed() {
    let raw = format!("TW:DEF:{PARENT}\u{301}");
    assert_eq!(scan_line(&raw), vec![malformed(&raw)]);
}

/// REQ-0010 (F11, spec.md:67): underscore form is bounded by non-alphanumerics. A mark (Mn, Me)
/// is not alphanumeric, so it bounds the token. Colon form keeps the Unicode word boundary.
#[test]
fn req_0010_enclosing_mark_next_to_underscore_token_is_a_boundary() {
    let token = format!("TW_VER_{PARENT}");
    for mark in ['\u{20dd}', '\u{301}'] {
        assert_eq!(
            scan_line(&format!("{token}{mark}")),
            [valid(LinkRole::Ver, PARENT)]
        );
        assert_eq!(
            scan_line(&format!("{mark}{token}")),
            [valid(LinkRole::Ver, PARENT)]
        );
    }
    let colon = format!("TW:DEF:{PARENT}\u{20dd}");
    assert_eq!(scan_line(&colon), vec![malformed(&colon)]);
    assert_eq!(
        scan_line(&format!("\u{20dd}TW:DEF:{PARENT}")),
        Vec::<TokenMatch>::new()
    );
}

fn lone_cr_outcome(content: &[u8]) -> ExtractOutcome {
    let temp = TempDir::new();
    temp.write("ws/src/a.txt", content);
    extract_workspace(&temp.ws(), &manifest("src", "*.txt", &[]))
}

/// REQ-0003 (F6): every `\r` not followed by `\n` is `E_LONE_CR`, also at end of file.
#[test]
fn req_0003_lone_cr_is_rejected_including_at_end_of_file() {
    for content in [
        format!("TW:DEF:{PARENT}\r"),
        format!("TW:DEF:{PARENT}\n\r"),
        format!("TW:DEF:{PARENT}\r\r\n"),
        format!("a\rb\nTW:DEF:{PARENT}\n"),
        "\r".to_string(),
    ] {
        let outcome = lone_cr_outcome(content.as_bytes());
        assert_eq!(outcome.exit_code, 2, "{content:?}");
        assert_eq!(
            codes(&outcome),
            [("E_LONE_CR", Some("src/a.txt".to_string()))],
            "{content:?}"
        );
        assert!(outcome.intermediate.is_none());
    }
}

/// REQ-0003 (F6): CRLF endings stay valid.
#[test]
fn req_0003_crlf_endings_are_not_lone_cr() {
    let outcome = lone_cr_outcome(format!("TW:DEF:{PARENT}\r\nx\r\n").as_bytes());
    assert_eq!(outcome.exit_code, 0, "{:?}", outcome.diagnostics);
}

/// REQ-0010 (F8): scanning is linear, also when valid tokens are separated by punctuation.
#[test]
fn req_0010_punctuation_separated_tokens_scan_in_linear_time() {
    let count = 20_000;
    let line = format!("TW:DEF:{PARENT};").repeat(count);
    let start = std::time::Instant::now();
    let found = scan_line(&line);
    let elapsed = start.elapsed();
    assert_eq!(found.len(), count);
    assert!(elapsed.as_secs_f64() < 1.0, "scan took {elapsed:?}");
    let line = format!("TW:DEF:{PARENT};TW:BAD:x ").repeat(count / 2);
    assert_eq!(scan_line(&line).len(), count);
}

/// REQ-0003 (F1): identities come from the handle read during extraction, not from a later stat.
#[test]
fn req_0003_outcome_records_identity_of_the_file_that_was_read() {
    let temp = TempDir::new();
    temp.write("ws/src/a.txt", format!("TW:DEF:{PARENT}\n"));
    let original = fs::File::open(temp.ws().join("src/a.txt")).expect("open");
    let expected = FileIdentity::of(&original).expect("identity");
    let outcome = extract_workspace(&temp.ws(), &manifest("src", "*.txt", &[]));
    assert_eq!(outcome.source_identities, [Some(expected)]);
    // The path now names another file. The recorded identity still names the one that was read.
    temp.write("ws/src/new.tmp", "other");
    fs::rename(temp.ws().join("src/new.tmp"), temp.ws().join("src/a.txt")).expect("swap");
    let swapped = fs::File::open(temp.ws().join("src/a.txt")).expect("open");
    assert_ne!(FileIdentity::of(&swapped), Some(expected));
    assert_eq!(FileIdentity::of(&original), Some(expected));
}

/// REQ-0003 (F1): two names of one file give one identity.
#[test]
fn req_0003_hard_links_share_one_identity() {
    let temp = TempDir::new();
    temp.write("ws/a.txt", "x");
    fs::hard_link(temp.ws().join("a.txt"), temp.ws().join("b.txt")).expect("link");
    let a = FileIdentity::of(&fs::File::open(temp.ws().join("a.txt")).expect("open"));
    let b = FileIdentity::of(&fs::File::open(temp.ws().join("b.txt")).expect("open"));
    assert!(a.is_some());
    assert_eq!(a, b);
}

/// REQ-0001, ADR-0002 (issue #9): the `TW:DEF` heading ID must end at whitespace or end of line.
/// This pins the rule in `specs/spec.md`. The extractor already followed it, so this test guards
/// coverage and is not a reproduction of a defect.
#[test]
fn req_0001_markdown_heading_with_overlong_def_id_is_malformed_and_defines_nothing() {
    use tracewerk_core::adapters::markdown::extract_markdown;
    let found = extract_markdown("doc.md", "# TW:DEF:0123456789ABCDEF0 Title\n").expect("extract");
    assert!(found.requirements.is_empty(), "no requirement is defined");
    assert!(found.links.is_empty(), "no DEF link and no other link");
    assert_eq!(
        found.malformed_tokens,
        [MalformedToken {
            raw: "TW:DEF:0123456789ABCDEF0".to_string(),
            file: "doc.md".to_string(),
            line: 1,
        }]
    );
}

/// REQ-0001: whitespace or end of line after the 16-character ID still defines a requirement.
#[test]
fn req_0001_markdown_heading_with_def_id_at_boundary_still_defines_requirement() {
    use tracewerk_core::adapters::markdown::extract_markdown;
    for (heading, title) in [
        ("# TW:DEF:0123456789ABCDEF Title\n", "Title"),
        ("# TW:DEF:0123456789ABCDEF\n", ""),
        ("# TW:DEF:0123456789ABCDEF", ""),
    ] {
        let found = extract_markdown("doc.md", heading).expect("extract");
        assert!(found.malformed_tokens.is_empty(), "{heading:?}");
        assert_eq!(found.requirements.len(), 1, "{heading:?}");
        assert_eq!(found.requirements[0].id, "0123456789ABCDEF");
        assert_eq!(found.requirements[0].title, title);
    }
}
