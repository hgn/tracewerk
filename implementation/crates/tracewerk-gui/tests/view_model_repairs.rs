use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};
use tracewerk_core::RepairGroupBy;
use tracewerk_gui::model::{
    Clipboard, RepairLocationAction, SourceOpener, ViewModel, WorkMode, build_editor_invocation,
    resolve_editor_command_with,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk_gui_repairs_{name}_{}_{}",
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write file");
}

fn northline_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios/northline/workspace/tracewerk.toml")
}

fn tree_digests(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .expect("strip prefix")
                    .to_string_lossy()
                    .replace('\\', "/");
                let bytes = fs::read(&path).expect("read file");
                out.insert(rel, format!("{:x}", Sha256::digest(bytes)));
            }
        }
    }
    out
}

#[derive(Default)]
struct TestClipboard(Option<String>);

impl Clipboard for TestClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.0 = Some(text.to_string());
        Ok(())
    }
}

#[derive(Default)]
struct RecordingOpener {
    opened: Vec<(PathBuf, u32)>,
}

impl SourceOpener for RecordingOpener {
    fn open(&mut self, path: &Path, line: u32) -> Result<(), String> {
        self.opened.push((path.to_path_buf(), line));
        Ok(())
    }
}

#[test]
fn req_0136_repair_queue_grouping_filters_next_previous_position_and_total_count() {
    let mut model = ViewModel::open(&northline_manifest());
    assert!(model.open_work_mode(WorkMode::Repair));

    model.set_repair_group_by(RepairGroupBy::Source);
    model.set_repair_category_filter(Some("failed"));
    model.set_repair_search(Some("test_dispatch.py"));

    let view = model.repair_queue_view().expect("repair queue view");
    assert_eq!(view.group_by, RepairGroupBy::Source);
    assert!(view.total_items >= 1);
    assert_eq!(view.position, Some(1));

    let total = view.total_items;
    if total > 1 {
        assert!(model.repair_next());
        assert_eq!(model.repair_queue_view().unwrap().position, Some(2));
        assert!(model.repair_prev());
        assert_eq!(model.repair_queue_view().unwrap().position, Some(1));
    }
    assert!(!model.repair_prev());
}

#[test]
fn req_0136_external_ref_fix_and_reload_keeps_scope_marks_cleared_and_selects_next() {
    let dir = temp_dir("reload_ref");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Req A\nTW:REF:AAAAAAAAAAAAAAAA\n\n## TW:DEF:2222222222222222 Req B\nTW:REF:BBBBBBBBBBBBBBBB\n",
    );
    let manifest = dir.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Repair));
    model.set_repair_category_filter(Some("structural_finding"));

    let before = model.repair_queue_view().expect("queue before");
    assert_eq!(before.total_items, 2);
    assert_eq!(before.position, Some(1));
    let first_target = before
        .selected_item()
        .and_then(|i| i.target_id.clone())
        .expect("first target");

    // Fix the first unresolved REF externally.
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Req A\n\n## TW:DEF:2222222222222222 Req B\nTW:REF:BBBBBBBBBBBBBBBB\n\n## TW:DEF:AAAAAAAAAAAAAAAA Fixed target\n",
    );
    model.reload();

    let after = model.repair_queue_view().expect("queue after");
    assert_eq!(model.repair_category_filter(), Some("structural_finding"));
    assert_eq!(after.cleared_count, 1);
    assert!(
        after.selected_item().and_then(|i| i.target_id.as_deref()) != Some(first_target.as_str())
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0137_editor_resolution_workspace_override_global_settings_and_editor_captures_args_and_copy_relative_path()
 {
    let dir = temp_dir("editor_res");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Req A\nTW:REF:AAAAAAAAAAAAAAAA\n",
    );
    let manifest = dir.join("tracewerk.toml");
    let config_dir = dir.join("global_cfg");
    write_file(
        &dir,
        "global_cfg/tracewerk/settings.toml",
        &format!(
            "editor = \"global-editor --wait\"\n\n[workspace_overrides]\n\"{}\" = \"ws-editor --line {{line}} {{file}}\"\n",
            manifest.display()
        ),
    );

    let ws_cmd =
        resolve_editor_command_with(Some(&manifest), Some(&config_dir), None, Some("env-editor"))
            .expect("workspace override");
    assert_eq!(ws_cmd, "ws-editor --line {line} {file}");
    let inv = build_editor_invocation(&ws_cmd, Path::new("reqs.md"), 2).expect("invocation");
    assert_eq!(inv.program, "ws-editor");
    assert!(inv.args.iter().any(|a| a.contains("reqs.md")));
    assert!(inv.args.iter().any(|a| a.contains('2')));

    write_file(
        &dir,
        "global_cfg/tracewerk/settings.toml",
        "editor = \"global-editor --wait\"\n",
    );
    let global_cmd =
        resolve_editor_command_with(Some(&manifest), Some(&config_dir), None, Some("env-editor"))
            .expect("global settings");
    assert_eq!(global_cmd, "global-editor --wait");

    let _ = fs::remove_file(dir.join("global_cfg/tracewerk/settings.toml"));
    let env_cmd =
        resolve_editor_command_with(Some(&manifest), Some(&config_dir), None, Some("env-editor"))
            .expect("env EDITOR");
    assert_eq!(env_cmd, "env-editor");

    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Repair));
    let view = model.repair_queue_view().expect("repair queue view");
    let item = view.selected_item().expect("selected item");
    let loc = item
        .locations
        .iter()
        .find(|l| l.editability == "editable")
        .expect("editable location");

    let mut opener = RecordingOpener::default();
    model
        .open_repair_location(loc, &mut opener)
        .expect("open editable location");
    assert_eq!(opener.opened.len(), 1);
    assert_eq!(opener.opened[0].1, loc.line);

    let mut clip = TestClipboard::default();
    let copied = model
        .copy_repair_location(loc, &mut clip)
        .expect("copy location");
    assert_eq!(copied, format!("{}:{}", loc.file, loc.line));
    assert_eq!(clip.0.as_deref(), Some(copied.as_str()));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0137_junit_row_has_inspect_and_copy_only_zero_edit_actions_and_unchanged_workspace_digests()
{
    let manifest = northline_manifest();
    let ws_root = manifest.parent().expect("workspace root");
    let digests_before = tree_digests(ws_root);

    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Repair));
    model.set_repair_category_filter(Some("failed"));
    let view = model.repair_queue_view().expect("repair queue view");
    let item = view.selected_item().expect("selected failed item");
    let junit_loc = item
        .locations
        .iter()
        .find(|l| l.editability == "generated")
        .expect("generated junit location");

    let actions = ViewModel::repair_location_actions(junit_loc);
    assert_eq!(
        actions,
        vec![
            RepairLocationAction::InspectReport,
            RepairLocationAction::CopyPath
        ]
    );
    assert!(!actions.contains(&RepairLocationAction::OpenInEditor));

    let mut opener = RecordingOpener::default();
    assert!(model.open_repair_location(junit_loc, &mut opener).is_err());
    assert!(opener.opened.is_empty());

    let report_preview = model
        .inspect_repair_report(junit_loc)
        .expect("inspect report");
    assert!(report_preview.contains("testcase"));
    let view_with_preview = model.repair_queue_view().expect("view with preview");
    assert!(view_with_preview.report_preview.is_some());
    model.clear_repair_report_preview();
    assert!(
        model
            .repair_queue_view()
            .expect("view after clear")
            .report_preview
            .is_none()
    );

    let mut clip = TestClipboard::default();
    let copied = model
        .copy_repair_location(junit_loc, &mut clip)
        .expect("copy junit path");
    assert_eq!(copied, format!("{}:{}", junit_loc.file, junit_loc.line));

    let digests_after = tree_digests(ws_root);
    assert_eq!(digests_before, digests_after);
}

#[test]
fn req_0136_duplicate_missing_parent_occurrences_navigate_and_clear_independently() {
    let dir = temp_dir("dup_missing_parent");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Req A\nTW:REF:AAAAAAAAAAAAAAAA\n\n## TW:DEF:2222222222222222 Req B\nTW:REF:AAAAAAAAAAAAAAAA\n",
    );
    let manifest = dir.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Repair));
    model.set_repair_category_filter(Some("structural_finding"));

    let before = model.repair_queue_view().expect("queue before");
    assert_eq!(before.total_items, 2);
    assert_eq!(before.position, Some(1));
    assert_eq!(before.selected_item().unwrap().locations[0].line, 2);

    assert!(model.repair_next());
    let second = model.repair_queue_view().expect("queue second");
    assert_eq!(second.position, Some(2));
    assert_eq!(second.selected_item().unwrap().locations[0].line, 5);

    // Fix only the first reference (line 2) while keeping line numbers stable for the second.
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Req A\n(fixed ref)\n\n## TW:DEF:2222222222222222 Req B\nTW:REF:AAAAAAAAAAAAAAAA\n",
    );
    model.reload();

    let after = model.repair_queue_view().expect("queue after");
    assert_eq!(after.total_items, 1);
    assert_eq!(after.cleared_count, 1);
    assert_eq!(after.cleared_items.len(), 1);
    assert_eq!(after.cleared_items[0].locations[0].line, 2);
    assert_eq!(after.selected_item().unwrap().locations[0].line, 5);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0137_editor_precedence_prefers_editor_over_visual_and_launches_stub_at_all_three_levels() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("editor_stub_levels");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Req A\nTW:REF:AAAAAAAAAAAAAAAA\n",
    );
    let manifest = dir.join("tracewerk.toml");
    let config_dir = dir.join("global_cfg");
    let log_file = dir.join("recorded_args.txt");
    let stub = dir.join("editor-stub.sh");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\n",
            log_file.display()
        ),
    )
    .expect("write stub");
    let mut perms = fs::metadata(&stub).expect("meta").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&stub, perms).expect("chmod");

    struct StubOpener {
        manifest: PathBuf,
        config_dir: PathBuf,
        visual: Option<String>,
        editor: Option<String>,
    }
    impl SourceOpener for StubOpener {
        fn open(&mut self, path: &Path, line: u32) -> Result<(), String> {
            let cmd = resolve_editor_command_with(
                Some(&self.manifest),
                Some(&self.config_dir),
                self.visual.as_deref(),
                self.editor.as_deref(),
            )
            .ok_or_else(|| "no editor".to_string())?;
            let inv = build_editor_invocation(&cmd, path, line)?;
            let status = std::process::Command::new(&inv.program)
                .args(&inv.args)
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("stub failed".to_string());
            }
            Ok(())
        }
    }

    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Repair));
    let loc = model
        .repair_queue_view()
        .unwrap()
        .selected_item()
        .unwrap()
        .locations
        .iter()
        .find(|l| l.editability == "editable")
        .unwrap()
        .clone();

    // Level 1: workspace override
    write_file(
        &dir,
        "global_cfg/tracewerk/settings.toml",
        &format!(
            "editor = \"global-unused --line {{line}} {{file}}\"\n\n[workspace_overrides]\n\"{}\" = \"{} --ws --line {{line}} {{file}}\"\n",
            manifest.display(),
            stub.display()
        ),
    );
    let mut opener = StubOpener {
        manifest: manifest.clone(),
        config_dir: config_dir.clone(),
        visual: Some("gedit".to_string()),
        editor: Some("nvim".to_string()),
    };
    model.open_repair_location(&loc, &mut opener).unwrap();
    let recorded = fs::read_to_string(&log_file).unwrap();
    assert!(recorded.contains("--ws"));
    assert!(recorded.contains(&loc.line.to_string()));
    assert!(recorded.contains("reqs.md"));

    // Level 2: global Settings
    write_file(
        &dir,
        "global_cfg/tracewerk/settings.toml",
        &format!(
            "editor = \"{} --global --line {{line}} {{file}}\"\n",
            stub.display()
        ),
    );
    model.open_repair_location(&loc, &mut opener).unwrap();
    let recorded = fs::read_to_string(&log_file).unwrap();
    assert!(recorded.contains("--global"));
    assert!(recorded.contains(&loc.line.to_string()));
    assert!(recorded.contains("reqs.md"));

    // Level 3: EDITOR beats VISUAL when no settings file exists
    let _ = fs::remove_file(dir.join("global_cfg/tracewerk/settings.toml"));
    opener.editor = Some(format!("{} --env --line {{line}} {{file}}", stub.display()));
    model.open_repair_location(&loc, &mut opener).unwrap();
    let recorded = fs::read_to_string(&log_file).unwrap();
    assert!(recorded.contains("--env"));
    assert!(recorded.contains(&loc.line.to_string()));
    assert!(recorded.contains("reqs.md"));

    let _ = fs::remove_dir_all(&dir);
}
