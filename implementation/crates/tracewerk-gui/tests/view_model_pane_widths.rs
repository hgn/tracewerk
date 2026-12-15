use tracewerk_gui::model::{SidePane, ViewModel};

#[test]
fn dragged_pane_widths_apply_within_limits_and_reset() {
    let mut model = ViewModel::default();
    let default = model.resize(3840.0, 2160.0);

    model.set_pane_width(SidePane::Explorer, Some(900.0));
    model.set_pane_width(SidePane::Inspector, Some(700.0));
    let m = model.resize(3840.0, 2160.0);
    assert_eq!(m.explorer_width, 900.0);
    assert_eq!(m.inspector_width, 700.0);
    assert_eq!(
        m.work_surface_width,
        3840.0 - m.rail_width - 900.0 - 700.0,
        "the work surface takes the rest"
    );

    model.set_pane_width(SidePane::Explorer, Some(5000.0));
    let m = model.resize(3840.0, 2160.0);
    assert!(
        m.explorer_width <= 3840.0 * 0.45,
        "a pane never takes more than 45%"
    );

    model.set_pane_width(SidePane::Explorer, None);
    model.set_pane_width(SidePane::Inspector, None);
    assert_eq!(model.resize(3840.0, 2160.0), default);
}

#[test]
fn default_explorer_width_fits_the_widest_tree_row() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = tracewerk_gui::model::ViewModel::open(&manifest);
    let fit = model.fit_explorer_width();
    assert!(
        fit > 300.0,
        "fit width {fit} too small for the pickup titles"
    );
    // REQ-0094 / ADR-0015: the default fits the widest row, capped at 30 % of the window.
    let wide = model.resize(2560.0, 1440.0);
    assert!((wide.explorer_width - fit.min(2560.0 * 0.3).floor()).abs() < 1.0);
    let narrow = model.resize(1280.0, 800.0);
    assert!(narrow.explorer_width <= 1280.0 * 0.3 + 0.5);
    assert!(narrow.explorer_width >= 280.0);
}
