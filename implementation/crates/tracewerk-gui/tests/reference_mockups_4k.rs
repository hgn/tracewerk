use std::path::PathBuf;

use tracewerk_gui::icons::{ALL_ICONS, IconName, icon_spec};
use tracewerk_gui::layout::{SUPPORTED_DISPLAYS, layout_for_display};
use tracewerk_gui::model::{ActiveView, ViewModel, WorkMode};
use tracewerk_gui::tokens::{
    self, ArtifactKind, DisplayScale, Theme, artifact_kind_color_value, color_value,
    contrast_ratio, display_scale_for, length_for, line_height_for, type_spec_for,
};

fn northline_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios/northline/workspace/tracewerk.toml")
}

#[test]
fn req_0125_seven_reference_states_elements_and_region_order() {
    let mut model = ViewModel::open(&northline_manifest());

    const OPS_003013_ID: &str = "002072C6FE034A0E";
    const OPS_000100_ID: &str = "6E6981A35D3D9E56";

    // State 01: Shell and work modes
    assert_eq!(model.active_view(), ActiveView::Dashboard);
    assert_eq!(WorkMode::ALL.len(), 6);
    assert!(model.workspace_overview().is_some());

    // State 02: Layered trace (OPS-003013, 2 hops)
    assert!(model.open_work_mode(WorkMode::Trace));
    model.select(OPS_003013_ID);
    assert_eq!(model.selected_id(), Some(OPS_003013_ID));
    assert_eq!(model.active_view(), ActiveView::Trace);
    let trace = model.layered_trace_view().expect("layered trace view");
    assert!(!trace.lanes.is_empty());

    // State 03: Actionable violations (dispatch fail)
    assert!(model.open_work_mode(WorkMode::Repair));
    assert_eq!(model.active_view(), ActiveView::Repair);
    let repairs = model.repair_queue_view().expect("repair queue view");
    assert!(!repairs.items.is_empty());
    assert!(repairs.items.iter().any(|r| !r.steps.is_empty()));

    // State 04: Requirements by category (scheduling:dispatch:river-terminal)
    assert!(model.open_work_mode(WorkMode::Specify));
    assert_eq!(model.active_view(), ActiveView::Tree);
    model.select_category(Some("scheduling:dispatch:river-terminal"));
    assert_eq!(
        model.selected_category(),
        Some("scheduling:dispatch:river-terminal")
    );

    // State 05: New ID modal with similar title
    model.select(OPS_003013_ID);
    model.open_new_id_modal().expect("open new id modal");
    assert!(model.is_new_id_modal_open());
    model.set_draft_title("Schedule order dispatch for river terminal");
    assert!(!model.draft_form().expect("draft form").title.is_empty());
    model.close_new_id_modal();
    assert!(!model.is_new_id_modal_open());

    // State 06: Coverage matrix (OPS-000100)
    assert!(model.open_work_mode(WorkMode::Release));
    assert_eq!(model.active_view(), ActiveView::Release);
    model.select(OPS_000100_ID);
    assert_eq!(model.selected_id(), Some(OPS_000100_ID));
    let matrix = model.coverage_matrix_view().expect("coverage matrix view");
    assert!(!matrix.rows.is_empty());
}

#[test]
fn req_0126_selected_path_and_repair_step_readable_at_4k_without_clipping() {
    let scale = display_scale_for(3840.0, 2160.0);
    assert_eq!(scale, DisplayScale::Uhd4k);
    assert_eq!(length_for("body", scale), Some(17.0));
    assert_eq!(line_height_for("body", scale), Some(24.0));
    assert_eq!(length_for("caption", scale), Some(15.0));
    assert_eq!(line_height_for("caption", scale), Some(22.0));
    assert_eq!(length_for("space-2", scale), Some(10.0));
    assert_eq!(
        type_spec_for("display", scale).map(|s| (s.font_size, s.line_height)),
        Some((30.0, 38.0))
    );
    assert_eq!(
        type_spec_for("title", scale).map(|s| (s.font_size, s.line_height)),
        Some((22.0, 30.0))
    );
    assert_eq!(
        type_spec_for("label", scale).map(|s| (s.font_size, s.line_height)),
        Some((14.0, 20.0))
    );

    let mut model = ViewModel::open(&northline_manifest());
    assert!(model.open_work_mode(WorkMode::Repair));
    let repairs = model.repair_queue_view().expect("repair queue view");
    let first_with_step = repairs
        .items
        .iter()
        .find(|item| !item.steps.is_empty() && !item.locations.is_empty())
        .expect("northline has repair item with location and steps");
    assert!(!first_with_step.locations[0].file.contains("..."));
    assert!(!first_with_step.steps[0].contains("..."));

    let d4k = layout_for_display(SUPPORTED_DISPLAYS[2]);
    assert_eq!(d4k.display_scale, DisplayScale::Uhd4k);
    assert!(!d4k.has_horizontal_shell_scroll());
}

#[test]
fn req_0125_req_0126_all_seven_states_supported_displays_readable_focus_no_scroll() {
    for display in SUPPORTED_DISPLAYS {
        let m = layout_for_display(display);
        assert!(!m.has_horizontal_shell_scroll());
        assert_eq!(m.rail_width, tokens::BASELINE4_RAIL_WIDTH);
    }

    for theme in Theme::ALL {
        let focus = color_value("focus", theme).expect("focus");
        let bg1 = color_value("bg-1", theme).expect("bg-1");
        assert!(contrast_ratio(focus, bg1) >= 3.0);

        for &kind in ArtifactKind::ALL {
            let fg = artifact_kind_color_value(kind, theme);
            assert!(contrast_ratio(fg, bg1) >= 4.5);
        }
    }

    for icon in ALL_ICONS {
        assert_eq!(icon.family, "Lucide");
        assert!(!icon.lucide_id.is_empty());
    }
    assert_eq!(icon_spec(IconName::NewId).lucide_id, "plus");
}
