use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use tracewerk_gui::icons::{ALL_ICONS, IconName, icon_spec};
use tracewerk_gui::layout::{SUPPORTED_DISPLAYS, layout_for_display};
use tracewerk_gui::model::{
    ActiveView, Clipboard, NewIdReloadNotice, Shortcut, ViewModel, WorkMode,
};
use tracewerk_gui::tokens::{
    self, ArtifactKind, DisplayScale, Theme, artifact_kind_color_value, color_value,
    contrast_ratio, display_scale_for, length_for, line_height_for, type_spec_for,
};

static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct TestClipboard {
    last: Option<String>,
}

impl Clipboard for TestClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.last = Some(text.to_string());
        Ok(())
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create temp workspace dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target);
        } else {
            fs::copy(&path, &target).expect("copy workspace file");
        }
    }
}

fn temp_northline_copy() -> PathBuf {
    let n = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk-ref4k-northline-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios/northline/workspace");
    copy_dir_recursive(&src, &dir);
    dir
}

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

    // State 05b: New ID after Reload (copy child definition, save externally, reload, jump)
    verify_new_id_after_reload_flow(OPS_003013_ID);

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

fn verify_new_id_after_reload_flow(parent_id: &str) {
    let temp_root = temp_northline_copy();
    let manifest = temp_root.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    assert!(model.open_work_mode(WorkMode::Specify));
    model.select_category(Some("scheduling:dispatch:river-terminal"));
    let initial_count = model.category_view().total_rows;

    model.select(parent_id);
    model.open_new_id_modal().expect("open new id modal");
    model.set_draft_title("Schedule river terminal dispatch confirmation");
    let new_id = model.active_draft().expect("active draft").id.clone();
    let preview = model.new_id_preview().expect("new id preview");
    let snippet = preview.snippet.clone();
    let target_file = temp_root.join(&preview.paste_target.as_ref().expect("paste target").file);

    let mut clipboard = TestClipboard::default();
    model
        .copy_and_close_with(&mut clipboard)
        .expect("copy and close");
    assert_eq!(
        model.new_id_reload_notice(),
        Some(&NewIdReloadNotice::Pending { id: new_id.clone() })
    );

    let existing = fs::read_to_string(&target_file).expect("read target file");
    fs::write(&target_file, format!("{existing}\n{snippet}\n")).expect("save pasted child");

    assert!(model.handle_shortcut(Shortcut::CtrlR));
    match model.new_id_reload_notice() {
        Some(NewIdReloadNotice::Found { id, file, line }) => {
            assert_eq!(id, &new_id);
            assert!(!file.is_empty());
            assert!(*line >= 1);
        }
        other => panic!("expected Found notice after reload, got {other:?}"),
    }

    let updated_count = model.category_view().total_rows;
    assert_eq!(updated_count, initial_count + 1);

    let loaded_req = model
        .requirements()
        .iter()
        .find(|r| r.id == new_id)
        .expect("new requirement indexed after reload");
    assert!(
        !loaded_req.covered,
        "newly pasted child should show missing evidence before verification"
    );

    assert!(model.jump_to_new_id_item());
    assert_eq!(model.selected_id(), Some(new_id.as_str()));
    assert!(model.selected_requirement().is_some());
    assert!(model.new_id_reload_notice().is_none());

    let _ = fs::remove_dir_all(&temp_root);
}

#[test]
fn req_0125_req_0126_req_0127_mode_views_4k_repair_and_matrix_clear_conformance() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mode_views = fs::read_to_string(src.join("mode-views.rs")).expect("read src/mode-views.rs")
        + &fs::read_to_string(src.join("repair-view.rs")).expect("read src/repair-view.rs");

    // 153-01: Repair mode must place queue/controls on left and selected details/navigation on right at 4K.
    assert!(
        mode_views.contains("repair-split")
            && mode_views.contains("repair-queue-left")
            && mode_views.contains("repair-details-right"),
        "repair_mode_panel must provide side-by-side repair-queue-left and repair-details-right at 4K (REQ-0125)"
    );

    // 153-02: repair queue rows must use scale-aware caption_at and space-2 for 4K captions.
    let card_start = mode_views.find("fn repair_row(").expect("repair_row");
    let card_end = mode_views[card_start..]
        .find("fn repair_location_row(")
        .map(|i| card_start + i)
        .expect("repair_location_row");
    let card_src = &mode_views[card_start..card_end];
    assert!(
        !card_src.contains("Self::caption("),
        "repair_row must use Self::caption_at(..., scale) instead of unscaled Self::caption (REQ-0126)"
    );
    assert!(
        !card_src.contains("size(\"space-2\")")
            && card_src.contains("size_for(\"space-2\", scale)"),
        "repair_row must use size_for(\"space-2\", scale) (REQ-0126)"
    );

    // 153-03: Matrix scope/site clear controls must use Lucide Clear icon rather than literal '×'.
    assert!(
        !mode_views.contains("Scope: {group} ×") && !mode_views.contains("Site: {site} ×"),
        "matrix clear controls must not append literal '×' (REQ-0127)"
    );
    let release_src =
        fs::read_to_string(src.join("matrix-view.rs")).expect("read src/matrix-view.rs");
    assert!(
        release_src.contains("pub(super) fn release_mode_panel(")
            && release_src.contains("IconName::Clear"),
        "release_mode_panel must render Lucide IconName::Clear for scope/site clear controls (REQ-0127)"
    );
}
