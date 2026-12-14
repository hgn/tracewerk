use std::collections::BTreeSet;
use std::path::PathBuf;

use tracewerk_core::{TraceDepth, TraceDirection, TraceQuery, query_trace_workspace};
use tracewerk_gui::model::{ActiveView, Clipboard, Shortcut, TraceLane, ViewModel, WorkMode};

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

    // Exact domain parity with public core query_trace_workspace.
    let core_trace = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::Two,
            direction: TraceDirection::Both,
        },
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

    // Copy ID, Open source, and Show impact target the selected card (OPS-000602).
    let mut clipboard = TestClipboard::default();
    let copied = model
        .copy_trace_card_id_with(&mut clipboard)
        .expect("copy trace card id");
    assert_eq!(copied, ops_0602);
    assert_eq!(clipboard.0.as_deref(), Some(ops_0602));

    let opened_source = model
        .open_trace_card_source()
        .expect("open trace card source");
    assert_eq!(opened_source.file, "requirements.md");
    assert_eq!(opened_source.line, 2345);
    assert_eq!(model.last_opened_trace_source(), Some(&opened_source));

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
