use super::*;

#[test]
fn req_0090_supported_display_matrix_and_logical_sizes() {
    assert_eq!(SUPPORTED_DISPLAYS.len(), 3);
    assert_eq!(
        SUPPORTED_DISPLAYS,
        [
            DisplayConfig::new(1920, 1080, 100),
            DisplayConfig::new(2560, 1600, 100),
            DisplayConfig::new(3840, 2160, 100),
        ]
    );

    for display in SUPPORTED_DISPLAYS {
        let (logical_w, logical_h) = display.logical_size();
        assert_eq!(logical_w, display.physical_width as f32);
        assert_eq!(logical_h, display.physical_height as f32);
        let metrics = layout_for_display(display);
        assert_eq!(metrics.mode, LayoutMode::Wide);
    }

    let scaled = DisplayConfig::new(3840, 2160, 200);
    assert_eq!(scaled.logical_size(), (1920.0, 1080.0));
}

#[test]
fn req_0093_modes_at_supported_displays_and_breakpoints() {
    for display in SUPPORTED_DISPLAYS {
        let metrics = layout_for_display(display);
        assert_eq!(metrics.mode, LayoutMode::Wide);
        assert!(metrics.panes.explorer);
        assert!(metrics.panes.work_surface);
        assert!(metrics.panes.inspector);
        assert_eq!(metrics.panes.count(), 3);
    }

    let compact = compute_layout(1079.0, 800.0);
    assert_eq!(compact.mode, LayoutMode::Compact);
    assert_eq!(compact.panes.count(), 1);
    assert!(!compact.panes.explorer);
    assert!(compact.panes.work_surface);
    assert!(!compact.panes.inspector);

    for w in [1080.0, 1279.0] {
        let two = compute_layout(w, 800.0);
        assert_eq!(two.mode, LayoutMode::TwoPane);
        assert_eq!(two.panes.count(), 2);
        assert!(two.panes.explorer);
        assert!(two.panes.work_surface);
        assert!(!two.panes.inspector);
    }

    for w in [1280.0, 1919.0] {
        let three = compute_layout(w, 900.0);
        assert_eq!(three.mode, LayoutMode::ThreePane);
        assert_eq!(three.panes.count(), 3);
        assert!(three.panes.explorer);
        assert!(three.panes.work_surface);
        assert!(three.panes.inspector);
    }

    let wide = compute_layout(1920.0, 1080.0);
    assert_eq!(wide.mode, LayoutMode::Wide);
    assert_eq!(wide.panes.count(), 3);
}

#[test]
fn req_0094_content_widths_and_gaps_within_limits() {
    for display in SUPPORTED_DISPLAYS {
        let m = layout_for_display(display);
        assert!(m.dashboard_width <= 1440.0);
        assert!(m.header_control_width <= 1440.0);
        assert!(m.form_width <= 720.0);
        assert!(m.prose_max_ch <= 72);
        assert!(m.group_gap <= 24.0);
        assert!((280.0..=400.0).contains(&m.explorer_width));
        assert!((360.0..=480.0).contains(&m.inspector_width));
        assert!(m.graph_neighbor_gap <= 96.0);
        assert!(m.explorer_width + m.work_surface_width + m.inspector_width <= m.logical_width);
    }
}

#[test]
fn req_0110_dashboard_and_form_centered_within_one_px() {
    for display in SUPPORTED_DISPLAYS {
        let m = layout_for_display(display);
        assert!(m.dashboard_margins.diff() <= 1.0);
        assert!(m.form_margins.diff() <= 1.0);
        assert_eq!(
            m.dashboard_margins.left + m.dashboard_width + m.dashboard_margins.right,
            m.logical_width
        );
        assert_eq!(
            m.form_margins.left + m.form_width + m.form_margins.right,
            m.logical_width
        );
    }

    let odd = compute_layout(1921.0, 1080.0);
    assert!(odd.dashboard_margins.diff() <= 1.0);
    assert!(odd.form_margins.diff() <= 1.0);
    assert_eq!(
        odd.dashboard_margins.left + odd.dashboard_width + odd.dashboard_margins.right,
        odd.logical_width
    );
    assert_eq!(
        odd.form_margins.left + odd.form_width + odd.form_margins.right,
        odd.logical_width
    );
}

#[test]
fn req_0091_req_0109_content_width_fits_client_width_and_4k_limits_without_horizontal_scroll() {
    for display in SUPPORTED_DISPLAYS {
        let m = layout_for_display(display);
        assert!(
            m.content_width() <= m.logical_width,
            "content width {} exceeds logical width {} for {:?}",
            m.content_width(),
            m.logical_width,
            display
        );
        assert!(
            !m.has_horizontal_shell_scroll(),
            "horizontal shell scroll active for {:?}",
            display
        );
        assert!(m.dashboard_width <= 1440.0);
        assert!(m.header_control_width <= 1440.0);
        assert!(m.form_width <= 720.0);
        assert!((280.0..=400.0).contains(&m.explorer_width));
        assert!((360.0..=480.0).contains(&m.inspector_width));
        assert!(m.dashboard_margins.diff() <= 1.0);
        assert!(m.form_margins.diff() <= 1.0);
    }

    let four_k = layout_for_display(DisplayConfig::new(3840, 2160, 100));
    assert_eq!(four_k.logical_width, 3840.0);
    assert_eq!(four_k.logical_height, 2160.0);
    assert!(four_k.content_width() <= 3840.0);
    assert!(!four_k.has_horizontal_shell_scroll());
}

#[test]
fn req_0126_uhd_layout_includes_84px_rail_and_zero_horizontal_shell_scroll() {
    for display in SUPPORTED_DISPLAYS {
        let m = layout_for_display(display);
        assert_eq!(m.rail_width, tokens::BASELINE4_RAIL_WIDTH);
        assert!(!m.has_horizontal_shell_scroll());
        assert!(
            m.rail_width + m.explorer_width + m.work_surface_width + m.inspector_width
                <= m.logical_width
        );
    }

    let d1080 = layout_for_display(DisplayConfig::new(1920, 1080, 100));
    assert_eq!(d1080.display_scale, tokens::DisplayScale::Standard);

    let d1600 = layout_for_display(DisplayConfig::new(2560, 1600, 100));
    assert_eq!(d1600.display_scale, tokens::DisplayScale::Standard);

    let d4k = layout_for_display(DisplayConfig::new(3840, 2160, 100));
    assert_eq!(d4k.display_scale, tokens::DisplayScale::Uhd4k);
    assert_eq!(d4k.rail_width, 84.0);
    assert!(!d4k.has_horizontal_shell_scroll());
}
