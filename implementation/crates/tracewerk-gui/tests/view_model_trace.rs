use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tracewerk_core::{TraceDepth, TraceDirection, TraceQuery, query_trace_expanded_workspace};
use tracewerk_gui::model::{
    ActiveView, Clipboard, Shortcut, SourceOpener, TraceLane, ViewModel, WorkMode,
};

fn northline_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios/northline/workspace/tracewerk.toml")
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
struct TestSourceOpener {
    fail_with: Option<String>,
    opened: Vec<(PathBuf, u32)>,
}

impl SourceOpener for TestSourceOpener {
    fn open(&mut self, path: &Path, line: u32) -> Result<(), String> {
        if let Some(err) = &self.fail_with {
            return Err(err.clone());
        }
        self.opened.push((path.to_path_buf(), line));
        Ok(())
    }
}

#[test]
fn req_0134_req_0141_five_lanes_two_hop_state_branch_expansion_and_core_parity() {
    let manifest = northline_manifest();
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";
    let ops_0120 = "3F4B1A70C074718E";

    let mut model = ViewModel::open(&manifest);
    model.select(ops_3013);
    assert!(model.open_work_mode(WorkMode::Trace));
    assert_eq!(model.active_view(), ActiveView::Trace);

    // Default depth is 1; switch to depth 2 and expand parent OPS-000602.
    assert_eq!(model.trace_depth(), TraceDepth::One);
    model.set_trace_depth(TraceDepth::Two);
    assert!(model.toggle_trace_branch(ops_0602));

    let view = model.layered_trace_view().expect("layered trace view");
    assert_eq!(view.focus_id, ops_3013);
    assert_eq!(view.depth, TraceDepth::Two);
    assert_eq!(view.direction, TraceDirection::Both);
    assert_eq!(view.breadcrumbs, vec![ops_3013.to_string()]);
    assert!(view.expanded_branches.contains(&ops_0602.to_string()));

    // All five lanes are present in canonical order.
    let lane_order: Vec<TraceLane> = view.lanes.iter().map(|l| l.lane).collect();
    assert_eq!(
        lane_order,
        vec![
            TraceLane::HlrOrParent,
            TraceLane::Req,
            TraceLane::Arch,
            TraceLane::Impl,
            TraceLane::Ver,
        ]
    );

    // Parent OPS-000602 and grandparent OPS-000120 are in HLR / Parent lane;
    // OPS-003013 is in REQ; ARCH, IMPL, and VER lanes are populated.
    let hlr_ids: BTreeSet<&str> = view.lanes[0].cards.iter().map(|c| c.id.as_str()).collect();
    assert!(hlr_ids.contains(ops_0602));
    assert!(hlr_ids.contains(ops_0120));
    assert!(view.lanes[1].cards.iter().any(|c| c.id == ops_3013));
    assert!(!view.lanes[2].cards.is_empty(), "ARCH lane must have cards");
    assert!(!view.lanes[3].cards.is_empty(), "IMPL lane must have cards");
    assert!(!view.lanes[4].cards.is_empty(), "VER lane must have cards");

    // Labeled edges, active-path emphasis, preview, and legend are present.
    assert!(!view.edges.is_empty());
    assert!(view.edges.iter().any(|e| e.active_path));
    assert!(view.preview.is_some());
    assert!(!view.legend.is_empty());

    // Exact domain parity with public core query_trace_expanded_workspace.
    let core_trace = query_trace_expanded_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::Two,
            direction: TraceDirection::Both,
        },
        &BTreeSet::from([ops_0602.to_string()]),
    )
    .expect("core trace");
    assert_eq!(view.core_result, core_trace);
    assert_eq!(view.hidden_upstream, core_trace.hidden_upstream);
    assert_eq!(view.hidden_downstream, core_trace.hidden_downstream);
}

#[test]
fn req_0134_keyboard_and_pointer_selection_details_pin_copy_source_impact_and_breadcrumb_return() {
    let manifest = northline_manifest();
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";

    let mut model = ViewModel::open(&manifest);
    model.select(ops_3013);
    assert!(model.open_work_mode(WorkMode::Trace));
    model.set_trace_depth(TraceDepth::Two);

    // ArrowLeft moves from REQ lane to HLR / Parent lane; ArrowDown/Up cycles cards in lane.
    assert!(model.handle_shortcut(Shortcut::ArrowLeft));
    let first_parent = model
        .focused_trace_card_id()
        .expect("focused parent card")
        .to_string();
    assert!(first_parent == ops_0602 || first_parent == "3F4B1A70C074718E");

    assert!(model.handle_shortcut(Shortcut::ArrowDown));
    let second_parent = model
        .focused_trace_card_id()
        .expect("second parent card")
        .to_string();
    assert_ne!(first_parent, second_parent);

    // Hover and Space on the same card produce identical TraceCardDetails.
    model.hover_trace_card(Some(ops_0602));
    let hover_details = model
        .hovered_trace_card_details()
        .expect("hover details for OPS-000602");
    model.hover_trace_card(None);

    assert!(model.focus_trace_card(ops_0602));
    assert!(model.handle_shortcut(Shortcut::Space));
    let space_details = model
        .selected_trace_card_details()
        .expect("space details for OPS-000602");
    assert_eq!(hover_details, space_details);

    // Enter pins the selected card.
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert_eq!(model.pinned_trace_card_id(), Some(ops_0602));
    assert!(model.handle_shortcut(Shortcut::ArrowRight));
    assert_eq!(model.focused_trace_card_id(), Some(ops_3013));
    assert_eq!(model.pinned_trace_card_id(), Some(ops_0602));
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert_eq!(model.pinned_trace_card_id(), Some(ops_3013));
    assert!(model.handle_shortcut(Shortcut::ArrowLeft));
    assert_eq!(model.focused_trace_card_id(), Some(ops_0602));
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert_eq!(model.pinned_trace_card_id(), Some(ops_0602));

    // Copy ID, Open source, and Show impact target the selected card (OPS-000602).
    let mut clipboard = TestClipboard::default();
    let copied = model
        .copy_trace_card_id_with(&mut clipboard)
        .expect("copy trace card id");
    assert_eq!(copied, ops_0602);
    assert_eq!(clipboard.0.as_deref(), Some(ops_0602));

    let mut failing_opener = TestSourceOpener {
        fail_with: Some("editor missing".to_string()),
        opened: Vec::new(),
    };
    assert!(
        model
            .open_trace_card_source_with(&mut failing_opener)
            .is_err()
    );
    assert_eq!(model.last_opened_trace_source(), None);

    let mut opener = TestSourceOpener::default();
    let opened_source = model
        .open_trace_card_source_with(&mut opener)
        .expect("open trace card source");
    assert_eq!(opened_source.file, "requirements.md");
    assert_eq!(opened_source.line, 2345);
    assert_eq!(model.last_opened_trace_source(), Some(&opened_source));
    assert_eq!(opener.opened.len(), 1);
    assert!(opener.opened[0].0.ends_with("requirements.md"));
    assert_eq!(opener.opened[0].1, 2345);

    assert!(model.open_trace_card_impact());
    assert_eq!(model.active_work_mode(), Some(WorkMode::Change));
    assert_eq!(model.selected_id(), Some(ops_0602));

    // Return to Trace, follow OPS-000602, then return to OPS-003013 via breadcrumb.
    assert!(model.open_work_mode(WorkMode::Trace));
    model.select(ops_3013);
    assert!(model.follow_trace_node(ops_0602));
    assert_eq!(model.selected_id(), Some(ops_0602));
    assert_eq!(
        model.trace_breadcrumbs(),
        vec![ops_3013.to_string(), ops_0602.to_string()]
    );

    assert!(model.return_to_trace_breadcrumb(0));
    assert_eq!(model.selected_id(), Some(ops_3013));
    assert_eq!(model.trace_breadcrumbs(), vec![ops_3013.to_string()]);
}

#[test]
fn req_0133_req_0134_branch_expansion_updates_hidden_counts_and_full_active_path() {
    let manifest = northline_manifest();
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";
    let ops_0120 = "3F4B1A70C074718E";

    let mut model = ViewModel::open(&manifest);
    model.select(ops_3013);
    assert!(model.open_work_mode(WorkMode::Trace));

    // At default depth 1, OPS-000120 is hidden upstream.
    let base_view = model.layered_trace_view().expect("base view");
    assert_eq!(base_view.hidden_upstream, 1);

    // Expanding OPS-000602 reveals OPS-000120, and expanding OPS-000120 reveals its parent
    // while hidden_upstream always equals the remaining omitted ancestors from core.
    assert!(model.toggle_trace_branch(ops_0602));
    let expanded_view = model.layered_trace_view().expect("expanded view");
    assert!(
        expanded_view.lanes[0]
            .cards
            .iter()
            .any(|c| c.id == ops_0120)
    );
    assert_eq!(
        expanded_view.hidden_upstream,
        expanded_view.core_result.hidden_upstream
    );
    assert!(model.toggle_trace_branch(ops_0120));
    let fully_expanded_view = model.layered_trace_view().expect("fully expanded view");
    assert!(fully_expanded_view.lanes[0].cards.len() > expanded_view.lanes[0].cards.len());
    let all_up = query_trace_expanded_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::All,
            direction: TraceDirection::Upstream,
        },
        &BTreeSet::new(),
    )
    .expect("all upstream");
    let visible_ids: BTreeSet<&str> = fully_expanded_view
        .core_result
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    let expected_hidden_up = all_up
        .nodes
        .iter()
        .filter(|n| !visible_ids.contains(n.id.as_str()))
        .count();
    assert_eq!(fully_expanded_view.hidden_upstream, expected_hidden_up);

    // Selecting two-hop ancestor OPS-000120 emphasizes the full path
    // OPS-003013 -> OPS-000602 -> OPS-000120 and excludes unrelated downstream edges.
    assert!(model.focus_trace_card(ops_0120));
    let path_view = model.layered_trace_view().expect("path view");
    let link_1 = path_view
        .edges
        .iter()
        .find(|e| e.source == ops_3013 && e.target == ops_0602)
        .expect("first hop edge");
    let link_2 = path_view
        .edges
        .iter()
        .find(|e| e.source == ops_0602 && e.target == ops_0120)
        .expect("second hop edge");
    assert!(link_1.active_path, "first hop must be on active path");
    assert!(link_2.active_path, "second hop must be on active path");
    for edge in &path_view.edges {
        if edge.source == ops_3013 && edge.role != "REF" {
            assert!(
                !edge.active_path,
                "unrelated evidence edge {:?} must not be active",
                edge
            );
        }
    }
}

#[test]
fn editor_command_resolution_and_invocation_order() {
    use tracewerk_gui::model::{build_editor_invocation, resolve_editor_command_with};

    let tmp = tempfile::tempdir().expect("tempdir");
    let config_dir = tmp.path().join("config");
    let tw_dir = config_dir.join("tracewerk");
    std::fs::create_dir_all(&tw_dir).expect("create config dir");

    let ws_manifest = tmp.path().join("ws").join("tracewerk.toml");
    let other_manifest = tmp.path().join("other").join("tracewerk.toml");
    let settings_toml = format!(
        "editor = \"code --goto {{file}}:{{line}}\"\n\n[workspace_overrides]\n\"{}\" = \"hx {{file}}:{{line}}\"\n",
        ws_manifest.display()
    );
    std::fs::write(tw_dir.join("settings.toml"), settings_toml).expect("write settings");

    // 1. Workspace override takes precedence over global Settings and VISUAL/EDITOR.
    assert_eq!(
        resolve_editor_command_with(
            Some(&ws_manifest),
            Some(&config_dir),
            Some("vim"),
            Some("nano"),
        )
        .as_deref(),
        Some("hx {file}:{line}")
    );

    // 2. Global Settings is used when no workspace override matches.
    assert_eq!(
        resolve_editor_command_with(
            Some(&other_manifest),
            Some(&config_dir),
            Some("vim"),
            Some("nano"),
        )
        .as_deref(),
        Some("code --goto {file}:{line}")
    );

    // 3. VISUAL / EDITOR are used when no settings file exists.
    assert_eq!(
        resolve_editor_command_with(Some(&ws_manifest), None, None, Some("nvim")).as_deref(),
        Some("nvim")
    );
    assert_eq!(
        resolve_editor_command_with(Some(&ws_manifest), None, None, None),
        None
    );

    // 4. Template substitution and bare editor argument construction.
    let target = tmp.path().join("requirements.md");
    let templated = build_editor_invocation("code --goto {file}:{line}", &target, 42)
        .expect("templated invocation");
    assert_eq!(templated.program, "code");
    assert_eq!(
        templated.args,
        vec!["--goto".to_string(), format!("{}:42", target.display())]
    );

    let bare = build_editor_invocation("nvim", &target, 42).expect("bare invocation");
    assert_eq!(bare.program, "nvim");
    assert_eq!(
        bare.args,
        vec!["+42".to_string(), target.display().to_string()]
    );
}

#[test]
fn trace_preview_actions_match_previewed_card_after_hover_leave() {
    let manifest = northline_manifest();
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";

    let mut model = ViewModel::open(&manifest);
    model.select(ops_3013);
    assert!(model.open_work_mode(WorkMode::Trace));
    assert!(model.focus_trace_card(ops_3013));

    model.hover_trace_card(Some(ops_0602));
    model.hover_trace_card(None);

    let preview = model
        .selected_trace_card_details()
        .expect("preview should persist for hovered card");
    assert_eq!(preview.id, ops_0602);

    let mut clipboard = TestClipboard::default();
    let copied = model
        .copy_trace_card_id_with(&mut clipboard)
        .expect("copy previewed card id");
    assert_eq!(copied, preview.id);
    assert_eq!(clipboard.0.as_deref(), Some(ops_0602));

    let mut opener = TestSourceOpener::default();
    let opened = model
        .open_trace_card_source_with(&mut opener)
        .expect("open previewed card source");
    assert_eq!(
        Some(&opened),
        preview.primary_location.as_ref(),
        "open source must act on the previewed card"
    );

    assert!(model.open_trace_card_impact());
    assert_eq!(model.active_work_mode(), Some(WorkMode::Change));
    assert_eq!(model.selected_id(), Some(ops_0602));
}

#[test]
fn req_0128_req_0133_northline_open_trace_mode_from_dashboard_without_panic() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert_eq!(model.active_view(), ActiveView::Dashboard);

    assert!(model.open_work_mode(WorkMode::Trace));
    assert_eq!(model.active_view(), ActiveView::Trace);
    assert!(
        model.layered_trace_view().is_some(),
        "layered trace view should build from dashboard without panicking"
    );
}

#[test]
fn req_0134_trace_surfaces_replace_decorative_lines() {
    // The headless view model cannot inspect GPUI styles. Guard these
    // renderer bindings here and check the visible result in the captures.
    let renderer = include_str!("../src/trace-view.rs");
    let lane = renderer
        .split_once("let mut lane = div()")
        .expect("lane renderer")
        .1
        .split_once("if col.cards.is_empty()")
        .expect("end of lane header")
        .0;
    assert!(
        !lane.contains(".border_"),
        "lane fill already groups the lane"
    );

    let card = renderer
        .split_once("fn trace_card(")
        .expect("card renderer")
        .1
        .split_once("fn trace_preview(")
        .expect("end of card renderer")
        .0;
    assert!(
        !card.contains("tone == \"uncovered\"") && !card.contains(".border_t_1()"),
        "status belongs in its label and card metadata needs no divider"
    );
}

#[test]
fn req_0134_trace_state_marks_contrast_with_their_surfaces() {
    use tracewerk_gui::tokens::{Theme, color_value, contrast_ratio};

    for theme in Theme::ALL {
        let contrast = |fg, bg| {
            contrast_ratio(
                color_value(fg, theme).expect("foreground token"),
                color_value(bg, theme).expect("background token"),
            )
        };
        let lane = contrast("bg-2", "bg-1");
        assert!(
            lane > 1.0,
            "{theme:?}: lane fill must differ from its surround"
        );
        for (mark, surface) in [
            ("focus", "bg-0"),
            ("focus", "bg-1"),
            ("focus", "bg-2"),
            ("accent", "bg-0"),
            ("accent", "bg-1"),
            ("accent", "bg-2"),
        ] {
            let ratio = contrast(mark, surface);
            assert!(
                ratio >= 3.0 && ratio > lane,
                "{theme:?}: {mark} on {surface} has {ratio:.2}:1 contrast"
            );
        }
        for (text, surface) in [
            ("ink", "bg-2"),
            ("ink-muted", "bg-2"),
            ("accent", "accent-soft"),
        ] {
            let ratio = contrast(text, surface);
            assert!(
                ratio >= 4.5,
                "{theme:?}: {text} on {surface} has {ratio:.2}:1 contrast"
            );
        }
        for text in ["covered", "uncovered", "partial", "accent", "ink-muted"] {
            for surface in ["bg-0", "bg-1"] {
                let ratio = contrast(text, surface);
                assert!(
                    ratio >= 4.5,
                    "{theme:?}: {text} on {surface} has {ratio:.2}:1 contrast"
                );
            }
        }
    }
}
