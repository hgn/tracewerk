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
