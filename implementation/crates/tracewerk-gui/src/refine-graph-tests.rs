use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AppContext, Bounds, Div, Global, Hsla, Pixels, Render, Window, point, px, size};
use tracewerk_gui::model::ViewModel;
use tracewerk_gui::tokens;

use super::*;

const FOCUS_ID: &str = "0EDC0E932C45A18B";
const LEAF_ID: &str = "0EDC04B9D2F718AC";
const SHOWCASE_DEADLINE_ID: &str = "0EE2923BB5AEF289";
const SHOWCASE_FLAT_ID: &str = "0EEBB73723D936DE";
const SHOWCASE_DEEP_ID: &str = "0EEBBF2D5BE49791";
const SHOWCASE_DEEP_LEAF_ID: &str = "0EEBBD5014F36CE7";
const EXPECTED_DARK_CANVAS: u32 = 0x06152a;
const EXPECTED_LIGHT_BG_0: u32 = 0xf4f6fa;

#[derive(Clone, Debug)]
struct BandRecord {
    name: String,
    token: &'static str,
    bg: Hsla,
    label: String,
    label_tone: &'static str,
    label_color: Hsla,
    bounds: Bounds<Pixels>,
}

#[derive(Clone, Debug)]
struct DividerRecord {
    bounds: Bounds<Pixels>,
    token: &'static str,
    color: Hsla,
    width_px: f32,
    dash: (f32, f32),
    solid: bool,
}

#[derive(Clone, Debug)]
struct OriginIconRecord {
    elem_id: String,
    asset_path: &'static str,
    display_name: String,
}

#[derive(Clone, Debug)]
struct ParentConnectorRecord {
    card_bounds: Bounds<Pixels>,
    connector_bounds: Bounds<Pixels>,
    has_left_rail: bool,
    has_right_rail: bool,
}

#[derive(Clone, Default)]
struct Layout {
    bounds: Rc<RefCell<BTreeMap<&'static str, Bounds<Pixels>>>>,
    colors: Rc<RefCell<BTreeMap<&'static str, Hsla>>>,
    evidence_path: Rc<RefCell<Vec<gpui::Point<Pixels>>>>,
    ver_path: Rc<RefCell<Vec<gpui::Point<Pixels>>>>,
    bands: Rc<RefCell<Vec<BandRecord>>>,
    dividers: Rc<RefCell<Vec<DividerRecord>>>,
    origin_icons: Rc<RefCell<Vec<OriginIconRecord>>>,
    parent_connectors: Rc<RefCell<Vec<ParentConnectorRecord>>>,
    unstretched: bool,
}

impl Global for Layout {}

fn hsla_to_rgb_hex(c: Hsla) -> u32 {
    let rgba = c.to_rgb();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

pub(super) fn stretch_focus_row(row: Div, cx: &Context<TracewerkWindow>) -> Div {
    if cx.try_global::<Layout>().is_some_and(|l| !l.unstretched) {
        row.min_h(px(240.))
    } else {
        row
    }
}

pub(super) fn observe(element: Div, name: &'static str, index: usize) -> Div {
    observe_children(element, &[(name, index)])
}

pub(super) fn observe_children(element: Div, observed: &[(&'static str, usize)]) -> Div {
    let observed = observed.to_vec();
    element.on_children_prepainted(move |children, _, cx| {
        for &(name, index) in &observed {
            record_bounds(name, children[index], cx);
        }
    })
}

pub(super) fn record_bounds(name: &'static str, bounds: Bounds<Pixels>, cx: &gpui::App) {
    if let Some(layout) = cx.try_global::<Layout>() {
        layout.bounds.borrow_mut().insert(name, bounds);
    }
}

pub(super) fn record_color(name: &'static str, value: Hsla, cx: &gpui::App) {
    if let Some(layout) = cx.try_global::<Layout>() {
        layout.colors.borrow_mut().insert(name, value);
    }
}

pub(crate) fn record_origin_icon(
    elem_id: &str,
    asset_path: &'static str,
    display_name: &str,
    cx: &gpui::App,
) {
    if let Some(layout) = cx.try_global::<Layout>() {
        layout.origin_icons.borrow_mut().push(OriginIconRecord {
            elem_id: elem_id.to_string(),
            asset_path,
            display_name: display_name.to_string(),
        });
    }
}

pub(super) fn observe_evidence_path(points: &[gpui::Point<Pixels>], cx: &gpui::App) {
    if let Some(layout) = cx.try_global::<Layout>() {
        *layout.evidence_path.borrow_mut() = points.to_vec();
    }
}

#[allow(dead_code)]
pub(super) fn observe_ver_path(points: &[gpui::Point<Pixels>], cx: &gpui::App) {
    if let Some(layout) = cx.try_global::<Layout>() {
        *layout.ver_path.borrow_mut() = points.to_vec();
    }
}

#[allow(dead_code)]
pub(super) fn observe_band(
    element: Div,
    name: String,
    token: &'static str,
    bg: Hsla,
    label: String,
    label_tone: &'static str,
    label_color: Hsla,
) -> Div {
    let record_name = name.clone();
    div()
        .w_full()
        .child(element)
        .on_children_prepainted(move |children, _, cx| {
            if let Some(layout) = cx.try_global::<Layout>() {
                layout.bands.borrow_mut().push(BandRecord {
                    name: record_name.clone(),
                    token,
                    bg,
                    label: label.clone(),
                    label_tone,
                    label_color,
                    bounds: children[0],
                });
            }
        })
}

#[allow(dead_code)]
pub(super) fn observe_parent_cell(cell: Div, first: bool, last: bool) -> Div {
    cell.on_children_prepainted(move |children, _, cx| {
        if let (Some(&card_wrap), Some(&connector)) = (children.first(), children.get(1))
            && let Some(layout) = cx.try_global::<Layout>()
        {
            layout
                .parent_connectors
                .borrow_mut()
                .push(ParentConnectorRecord {
                    card_bounds: card_wrap,
                    connector_bounds: connector,
                    has_left_rail: !first,
                    has_right_rail: !last,
                });
        }
    })
}

#[allow(dead_code)]
pub(super) fn record_divider(
    bounds: Bounds<Pixels>,
    token: &'static str,
    color: Hsla,
    width_px: f32,
    dash: (f32, f32),
    solid: bool,
    cx: &gpui::App,
) {
    if let Some(layout) = cx.try_global::<Layout>() {
        layout.dividers.borrow_mut().push(DividerRecord {
            bounds,
            token,
            color,
            width_px,
            dash,
            solid,
        });
    }
}

struct GraphView {
    window: gpui::Entity<TracewerkWindow>,
    narrow_card: bool,
}

impl Render for GraphView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.window.update(cx, |window, cx| {
            if self.narrow_card {
                let parent = window.model.requirement_by_id(FOCUS_ID).unwrap().clone();
                observe(
                    div().child(window.refine_card(&parent, Role::Child, cx).w(px(120.))),
                    "card",
                    0,
                )
            } else {
                window.graph_panel(cx).expect("refinement graph")
            }
        })
    }
}

fn layout_graph(focus_id: &str, narrow_card: bool) -> Layout {
    layout_graph_themed(focus_id, narrow_card, Theme::Light)
}

fn layout_graph_themed(focus_id: &str, narrow_card: bool, theme: Theme) -> Layout {
    layout_scenario_themed(
        "../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml",
        focus_id,
        narrow_card,
        theme,
    )
}

fn layout_showcase_themed(focus_id: &str, theme: Theme) -> Layout {
    layout_scenario_themed(
        "../../../tests/scenarios/small-startup-showcase/workspace/tracewerk.toml",
        focus_id,
        false,
        theme,
    )
}

fn layout_scenario_themed(
    manifest_rel: &str,
    focus_id: &str,
    narrow_card: bool,
    theme: Theme,
) -> Layout {
    layout_scenario_themed_opts(manifest_rel, focus_id, narrow_card, theme, false)
}

fn layout_scenario_themed_opts(
    manifest_rel: &str,
    focus_id: &str,
    narrow_card: bool,
    theme: Theme,
    unstretched: bool,
) -> Layout {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join(manifest_rel);
    let mut model = ViewModel::open(&manifest);
    model.select(focus_id);
    model.set_session_reduced_motion(true);

    let layout = Layout {
        unstretched,
        ..Layout::default()
    };
    let captured = layout.clone();
    let result = Rc::new(RefCell::new(None));
    let opened_result = result.clone();
    gpui_kit::platform::headless().run(move |cx| {
        gpui_kit::init(cx);
        cx.text_system()
            .add_fonts(
                tracewerk_gui::fonts::embedded_fonts()
                    .into_iter()
                    .map(std::borrow::Cow::Borrowed)
                    .collect(),
            )
            .expect("embedded fonts load");
        cx.set_global(captured);
        let opened = cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(400.), px(800.)),
                ))),
                ..Default::default()
            },
            move |_, cx| {
                let window = cx.new(|cx| {
                    let mut w = TracewerkWindow::new(model, None, Instant::now(), cx);
                    w.theme = theme;
                    w
                });
                cx.new(|_| GraphView {
                    window,
                    narrow_card,
                })
            },
        );
        cx.spawn(async move |cx| {
            *opened_result.borrow_mut() = Some(opened.await);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    result.borrow_mut().take().expect("window opened").unwrap();
    layout
}

#[test] // REQ-0158
fn refined_by_starts_at_focus_before_evidence() {
    let layout = layout_graph(FOCUS_ID, false);
    let bounds = layout.bounds.borrow();
    let edge = bounds["refined by"];
    let focus = bounds["focus card"];
    assert_eq!(edge.top(), focus.bottom());
    assert!((edge.center().x - focus.center().x).abs() <= px(1.));
    assert_eq!(
        bounds["refinement end"].bottom(),
        bounds["child rail"].top()
    );
    assert!(bounds["refinement end"].bottom() <= bounds["evidence"].top());
}

#[test] // REQ-0158
fn evidence_connector_starts_at_focus_without_children() {
    let layout = layout_graph(LEAF_ID, false);
    let bounds = layout.bounds.borrow();
    let focus = bounds["focus card"];
    let edge = bounds["evidence edge"];
    assert_eq!(edge.top(), focus.bottom());
    assert!((edge.center().x - focus.center().x).abs() <= px(1.));
    let target = bounds
        .get("evidence")
        .or_else(|| bounds.get("ver"))
        .expect("leaf focus has an evidence or ver band");
    assert!(bounds["evidence edge end"].bottom() <= target.top());
}

#[test] // REQ-0158
fn evidence_connector_bypasses_refining_descendants() {
    let layout = layout_graph(FOCUS_ID, false);
    let bounds = layout.bounds.borrow();
    let junction = bounds["refinement end"];
    let evidence = bounds["evidence"];
    let path = layout.evidence_path.borrow();
    assert!(
        !path.is_empty(),
        "the focus with children needs an evidence connector"
    );
    assert_eq!(path[0], junction.center());
    assert!((path[0].x - bounds["refined by"].center().x).abs() <= px(1.));
    assert!(path[1].x > bounds["child rail"].right());
    assert_eq!(path[1].x, path[2].x);
    assert!(path[2].y > bounds["child rail"].bottom());
    assert_eq!(
        path.last(),
        Some(&point(evidence.center().x, evidence.top()))
    );
}

#[test] // REQ-0158
fn subtree_health_stays_inside_narrow_card() {
    let layout = layout_graph(FOCUS_ID, true);
    let bounds = layout.bounds.borrow();
    assert!(bounds["summary"].right() < bounds["card"].right());
    assert!(bounds["summary text"].right() < bounds["card"].right());
    assert!(bounds["summary text"].size.width >= px(80.));
}

#[test] // REQ-0158
fn light_graph_canvas_is_normal_surface() {
    let expected = tokens::color_value("bg-0", Theme::Light).expect("bg-0 light token");
    assert_eq!(expected, EXPECTED_LIGHT_BG_0);
    assert_eq!(hsla_to_rgb_hex(graph_canvas_bg(Theme::Light)), expected);
}

#[test] // REQ-0158
fn dark_graph_canvas_unchanged() {
    let dark_bg_0 = tokens::color_value("bg-0", Theme::Dark).expect("bg-0 dark token");
    let light_bg_0 = tokens::color_value("bg-0", Theme::Light).expect("bg-0 light token");
    assert_eq!(dark_bg_0, EXPECTED_DARK_CANVAS);
    assert_eq!(light_bg_0, EXPECTED_LIGHT_BG_0);
    assert_eq!(
        hsla_to_rgb_hex(graph_canvas_bg(Theme::Dark)),
        EXPECTED_DARK_CANVAS
    );
}

#[test] // REQ-0158, REQ-0089, REQ-0105
fn connector_token_per_theme() {
    assert_eq!(graph_connector_token(Theme::Light), "ink-faint");
    assert_eq!(graph_connector_token(Theme::Dark), "line-strong");
    for (theme, pairs) in [
        (Theme::Light, tokens::BAND_CONNECTOR_PAIRS_LIGHT),
        (Theme::Dark, tokens::BAND_CONNECTOR_PAIRS_DARK),
    ] {
        for pair in pairs {
            let fg = tokens::color_value(pair.fg, theme).expect("connector token");
            let bg = tokens::color_value(pair.bg, theme).expect("band token");
            let ratio = tokens::contrast_ratio(fg, bg);
            assert!(
                ratio >= 3.0,
                "{theme:?} {} ({} #{fg:06x}) on {} (#{bg:06x}): {ratio:.2}:1 < 3.0:1",
                pair.role,
                pair.fg,
                pair.bg
            );
        }
    }
}

#[test] // REQ-0089, REQ-0105
fn graph_caption_and_connector_contrast_on_canvas() {
    for theme in Theme::ALL {
        let canvas = hsla_to_rgb_hex(graph_canvas_bg(theme));
        let caption_tok = graph_caption_token(theme);
        let connector_tok = graph_connector_token(theme);
        let caption_hex = tokens::color_value(caption_tok, theme).expect("caption token exists");
        let connector_hex =
            tokens::color_value(connector_tok, theme).expect("connector token exists");
        let card_bg = tokens::color_value("bg-1", theme).expect("bg-1 token exists");

        assert_eq!(hsla_to_rgb_hex(graph_caption_color(theme)), caption_hex);
        assert_eq!(hsla_to_rgb_hex(graph_connector_color(theme)), connector_hex);

        let caption_ratio = tokens::contrast_ratio(caption_hex, canvas);
        assert!(
            caption_ratio >= 4.5,
            "{theme:?} caption ({caption_tok} #{caption_hex:06x}) on canvas #{canvas:06x}: {caption_ratio:.2}:1 < 4.5:1"
        );
        let connector_ratio = tokens::contrast_ratio(connector_hex, canvas);
        assert!(
            connector_ratio >= 3.0,
            "{theme:?} connector ({connector_tok} #{connector_hex:06x}) on canvas #{canvas:06x}: {connector_ratio:.2}:1 < 3.0:1"
        );
        let connector_on_card = tokens::contrast_ratio(connector_hex, card_bg);
        assert!(
            connector_on_card >= 3.0,
            "{theme:?} connector ({connector_tok} #{connector_hex:06x}) on card bg-1 #{card_bg:06x}: {connector_on_card:.2}:1 < 3.0:1"
        );
        let band_pairs = match theme {
            Theme::Light => tokens::BAND_CONNECTOR_PAIRS_LIGHT,
            Theme::Dark => tokens::BAND_CONNECTOR_PAIRS_DARK,
        };
        for pair in band_pairs {
            let bg = tokens::color_value(pair.bg, theme).expect("band token exists");
            let ratio = tokens::contrast_ratio(connector_hex, bg);
            assert!(
                ratio >= 3.0,
                "{theme:?} connector on {}: {ratio:.2}:1 < 3.0:1",
                pair.bg
            );
        }
    }
}

#[test] // REQ-0158, REQ-0089
fn headless_render_paints_themed_graph_colors() {
    let light = layout_graph_themed(FOCUS_ID, false, Theme::Light);
    let dark = layout_graph_themed(FOCUS_ID, false, Theme::Dark);

    let light_colors = light.colors.borrow();
    let dark_colors = dark.colors.borrow();

    let light_canvas = hsla_to_rgb_hex(light_colors["canvas bg"]);
    let light_caption = hsla_to_rgb_hex(light_colors["caption"]);
    let light_connector = hsla_to_rgb_hex(light_colors["connector"]);
    assert_eq!(light_canvas, EXPECTED_LIGHT_BG_0);
    assert!(
        tokens::contrast_ratio(light_caption, light_canvas) >= 4.5,
        "rendered light caption #{light_caption:06x} on #{light_canvas:06x}"
    );
    assert!(
        tokens::contrast_ratio(light_connector, light_canvas) >= 3.0,
        "rendered light connector #{light_connector:06x} on #{light_canvas:06x}"
    );
    assert_eq!(
        light_caption,
        tokens::color_value("ink", Theme::Light).unwrap()
    );
    assert_eq!(
        light_connector,
        tokens::color_value("ink-faint", Theme::Light).unwrap()
    );

    let dark_canvas = hsla_to_rgb_hex(dark_colors["canvas bg"]);
    let dark_caption = hsla_to_rgb_hex(dark_colors["caption"]);
    let dark_connector = hsla_to_rgb_hex(dark_colors["connector"]);
    assert_eq!(dark_canvas, EXPECTED_DARK_CANVAS);
    assert!(
        tokens::contrast_ratio(dark_caption, dark_canvas) >= 4.5,
        "rendered dark caption #{dark_caption:06x} on #{dark_canvas:06x}"
    );
    assert!(
        tokens::contrast_ratio(dark_connector, dark_canvas) >= 3.0,
        "rendered dark connector #{dark_connector:06x} on #{dark_canvas:06x}"
    );
    assert_eq!(
        dark_caption,
        tokens::color_value("ink-muted", Theme::Dark).unwrap()
    );
    assert_eq!(
        dark_connector,
        tokens::color_value("line-strong", Theme::Dark).unwrap()
    );

    // Card fill and selected state tokens remain unchanged.
    assert_eq!(tokens::color_value("bg-1", Theme::Light), Some(0xffffff));
    assert_eq!(
        tokens::color_value("accent-soft", Theme::Light),
        Some(0xdbecfa)
    );
    assert_eq!(tokens::color_value("bg-1", Theme::Dark), Some(0x0b1d36));
    assert_eq!(
        tokens::color_value("accent-soft", Theme::Dark),
        Some(0x0f3b5e)
    );

    // Geometry is identical in Light and Dark.
    let light_bounds = light.bounds.borrow();
    let dark_bounds = dark.bounds.borrow();
    assert_eq!(light_bounds["focus card"], dark_bounds["focus card"]);
    assert_eq!(light_bounds["evidence"], dark_bounds["evidence"]);
}

#[test] // REQ-0158, REQ-0105
fn band_tokens_by_depth() {
    let expected = [
        ("band-l0", 0xf6f9fc, 0x0a1b33),
        ("band-l1", 0xeff4fa, 0x08182e),
        ("band-l2", 0xe8eff8, 0x071529),
        ("band-l3", 0xe1eaf5, 0x061224),
        ("band-l4", 0xdae5f2, 0x050f1f),
    ];
    for (depth, (tok, light_hex, dark_hex)) in expected.iter().enumerate() {
        assert_eq!(band_token(depth), *tok);
        assert_eq!(tokens::color_value(tok, Theme::Light), Some(*light_hex));
        assert_eq!(tokens::color_value(tok, Theme::Dark), Some(*dark_hex));
    }
    assert_eq!(band_token(5), "band-l4");
    assert_eq!(band_token(10), "band-l4");
    assert_eq!(DIVIDER_DASH, (5.0, 4.0));
}

#[test] // REQ-0158, REQ-0105
fn bands_render_in_depth_order_without_empty_levels() {
    let expected_counts = [
        (SHOWCASE_DEADLINE_ID, 4usize),
        (SHOWCASE_FLAT_ID, 1usize),
        (SHOWCASE_DEEP_ID, 3usize),
        (SHOWCASE_DEEP_LEAF_ID, 5usize),
    ];
    for theme in Theme::ALL {
        for (focus_id, expected_req_bands) in expected_counts {
            let layout = layout_showcase_themed(focus_id, theme);
            let bands = layout.bands.borrow();
            let req_bands: Vec<_> = bands
                .iter()
                .filter(|b| b.name.starts_with("band L"))
                .collect();
            assert_eq!(
                req_bands.len(),
                expected_req_bands,
                "{theme:?} {focus_id}: expected {expected_req_bands} requirement bands, got {req_bands:?}"
            );
            for (ix, band) in req_bands.iter().enumerate() {
                let expected_name = format!("band L{ix}");
                assert_eq!(band.name, expected_name);
                let expected_tok = match ix {
                    0 => "band-l0",
                    1 => "band-l1",
                    2 => "band-l2",
                    3 => "band-l3",
                    _ => "band-l4",
                };
                assert_eq!(band.token, expected_tok);
                assert_eq!(
                    hsla_to_rgb_hex(band.bg),
                    tokens::color_value(expected_tok, theme).unwrap()
                );
                if ix > 0 {
                    assert!(
                        band.bounds.top() >= req_bands[ix - 1].bounds.bottom(),
                        "{theme:?} {focus_id}: {expected_name} overlaps previous band"
                    );
                }
            }
        }
    }
}

#[test] // REQ-0158, REQ-0105
fn dividers_between_adjacent_levels() {
    for theme in Theme::ALL {
        let layout = layout_showcase_themed(SHOWCASE_DEEP_ID, theme);
        let bands = layout.bands.borrow();
        let req_bands: Vec<_> = bands
            .iter()
            .filter(|b| b.name.starts_with("band L"))
            .collect();
        assert!(
            req_bands.len() >= 2,
            "{theme:?}: expected multiple requirement bands"
        );
        let dividers = layout.dividers.borrow();
        assert_eq!(
            dividers.len(),
            req_bands.len().saturating_sub(1),
            "{theme:?}: expected {} dividers, got {}",
            req_bands.len().saturating_sub(1),
            dividers.len()
        );
        for (ix, d) in dividers.iter().enumerate() {
            assert_eq!(d.token, "band-divider");
            assert_eq!(
                hsla_to_rgb_hex(d.color),
                tokens::color_value("band-divider", theme).unwrap()
            );
            assert_eq!(d.width_px, 1.0);
            assert_eq!(d.dash, (5.0, 4.0));
            assert!(!d.solid);
            assert!(
                d.bounds.top() >= req_bands[ix].bounds.bottom()
                    && d.bounds.bottom() <= req_bands[ix + 1].bounds.top(),
                "{theme:?}: divider {ix} not between band L{ix} and band L{}",
                ix + 1
            );
        }
    }
}

#[test] // REQ-0158, REQ-0089, REQ-0105
fn level_labels_and_evidence_bands_at_showcase_foci() {
    for theme in Theme::ALL {
        // Deep branch root has requirement bands L0..L2 and no direct evidence links.
        let deep = layout_showcase_themed(SHOWCASE_DEEP_ID, theme);
        let deep_bands = deep.bands.borrow();
        for b in deep_bands.iter() {
            if b.name.starts_with("band L") {
                let level = b.name.trim_start_matches("band ");
                assert!(
                    b.label.starts_with(level),
                    "{theme:?}: label {:?} should start with {level}",
                    b.label
                );
                assert_eq!(b.label_tone, "ink-muted");
                assert_eq!(
                    hsla_to_rgb_hex(b.label_color),
                    tokens::color_value("ink-muted", theme).unwrap()
                );
            }
        }
        assert!(
            !deep_bands.iter().any(|b| b.name == "band evidence"),
            "deep root has no direct ARCH/IMPL evidence"
        );
        assert!(
            !deep_bands.iter().any(|b| b.name == "band ver"),
            "deep root has no direct VER evidence"
        );

        // Flat branch REQ has both IMPL (band-evidence) and VER (band-ver).
        let flat = layout_showcase_themed(SHOWCASE_FLAT_ID, theme);
        let flat_bands = flat.bands.borrow();
        let req0 = flat_bands.iter().find(|b| b.name == "band L0").unwrap();
        let ev = flat_bands
            .iter()
            .find(|b| b.name == "band evidence")
            .expect("flat branch has IMPL band");
        let ver = flat_bands
            .iter()
            .find(|b| b.name == "band ver")
            .expect("flat branch has VER band");
        assert_eq!(ev.token, "band-evidence");
        assert_eq!(
            hsla_to_rgb_hex(ev.bg),
            tokens::color_value("band-evidence", theme).unwrap()
        );
        assert_eq!(ev.label_tone, "partial");
        assert_eq!(
            hsla_to_rgb_hex(ev.label_color),
            tokens::color_value("partial", theme).unwrap()
        );
        assert_eq!(ver.token, "band-ver");
        assert_eq!(
            hsla_to_rgb_hex(ver.bg),
            tokens::color_value("band-ver", theme).unwrap()
        );
        assert_eq!(ver.label_tone, "covered");
        assert_eq!(
            hsla_to_rgb_hex(ver.label_color),
            tokens::color_value("covered", theme).unwrap()
        );
        assert!(ev.bounds.top() >= req0.bounds.bottom());
        assert!(ver.bounds.top() >= ev.bounds.bottom());

        // VER links route along a right rail around the ARCH/IMPL band.
        let ver_path = flat.ver_path.borrow();
        assert!(
            ver_path.len() >= 4,
            "{theme:?}: expected VER right-rail path, got {ver_path:?}"
        );
        assert!(
            ver_path[1].x > ev.bounds.right() - px(16.0),
            "{theme:?}: VER rail x={} should route near right edge of ARCH/IMPL band {}",
            ver_path[1].x,
            ev.bounds.right()
        );
        assert_eq!(
            hsla_to_rgb_hex(flat.colors.borrow()["connector"]),
            tokens::color_value(graph_connector_token(theme), theme).unwrap()
        );
    }
}

#[test] // REQ-0160
fn evidence_cards_render_origin_icons_at_showcase_leaf() {
    let layout = layout_showcase_themed(SHOWCASE_DEEP_LEAF_ID, Theme::Dark);
    let icons = layout.origin_icons.borrow();
    let arch = icons
        .iter()
        .find(|r| r.elem_id.starts_with("origin-icon-architecture-"));
    let impl_icon = icons
        .iter()
        .find(|r| r.elem_id.starts_with("origin-icon-implementation-"));
    let ver = icons
        .iter()
        .find(|r| r.elem_id.starts_with("origin-icon-verification-"));

    assert_eq!(
        arch.map(|r| (r.asset_path, r.display_name.as_str())),
        Some(("origin/origin-code.svg", "Workspace")),
        "ARCH card should render workspace code origin icon; saw {icons:?}"
    );
    assert_eq!(
        impl_icon.map(|r| (r.asset_path, r.display_name.as_str())),
        Some(("origin/origin-code.svg", "Workspace")),
        "IMPL card should render workspace code origin icon; saw {icons:?}"
    );
    assert_eq!(
        ver.map(|r| (r.asset_path, r.display_name.as_str())),
        Some(("origin/origin-test.svg", "Workspace")),
        "VER card should render workspace test origin icon; saw {icons:?}"
    );
}

#[test] // REQ-0158, REQ-0089
fn ver_rail_starts_below_evidence_label_at_showcase_leaf() {
    for theme in Theme::ALL {
        let layout = layout_scenario_themed_opts(
            "../../../tests/scenarios/small-startup-showcase/workspace/tracewerk.toml",
            SHOWCASE_DEEP_LEAF_ID,
            false,
            theme,
            true,
        );
        let bounds = layout.bounds.borrow();
        let edge_top = bounds["evidence edge"];
        let label = bounds["evidence label"];
        let edge_end = bounds["evidence edge end"];

        // Both vertical stem segments must stay clear of the "evidence" label.
        assert!(
            edge_top.bottom() <= label.top(),
            "{theme:?}: upper evidence stem bottom={} overlaps label top={}",
            edge_top.bottom(),
            label.top()
        );
        assert!(
            edge_end.top() >= label.bottom(),
            "{theme:?}: lower evidence stem top={} overlaps label bottom={}",
            edge_end.top(),
            label.bottom()
        );

        let ver_path = layout.ver_path.borrow();
        assert!(
            ver_path.len() >= 4,
            "{theme:?}: expected VER right-rail path, got {ver_path:?}"
        );
        assert!(
            ver_path[0].y > label.bottom(),
            "{theme:?}: VER connector starts at y={}, crossing evidence label top={}..bottom={}",
            ver_path[0].y,
            label.top(),
            label.bottom()
        );
        assert_eq!(
            ver_path[1].y, ver_path[0].y,
            "{theme:?}: VER horizontal rail leaves horizontally from start"
        );
        assert!(
            (ver_path[0].y - edge_end.center().y).abs() <= px(1.0),
            "{theme:?}: VER rail starts at y={}, expected lower stem center y={}",
            ver_path[0].y,
            edge_end.center().y
        );
        assert!(
            ver_path[1].x > label.right(),
            "{theme:?}: VER rail elbow x={} must sit right of label right={}",
            ver_path[1].x,
            label.right()
        );

        // For a leaf requirement need_arch_rail is false, so evidence_path is normally empty.
        // If an ARCH/IMPL right rail is ever emitted, its first horizontal segment must also
        // stay below the "evidence" label.
        let evidence_path = layout.evidence_path.borrow();
        if !evidence_path.is_empty() {
            assert!(
                evidence_path.len() >= 2,
                "{theme:?}: expected ARCH/IMPL rail path, got {evidence_path:?}"
            );
            assert_eq!(
                evidence_path[1].y, evidence_path[0].y,
                "{theme:?}: ARCH/IMPL horizontal rail leaves horizontally from start"
            );
            assert!(
                evidence_path[0].y > label.bottom(),
                "{theme:?}: ARCH/IMPL connector starts at y={}, crossing evidence label top={}..bottom={}",
                evidence_path[0].y,
                label.top(),
                label.bottom()
            );
        }
    }
}

#[test] // REQ-0158
fn two_parents_join_on_shared_rail_to_focus() {
    let dir = tempfile::tempdir().expect("tempdir");
    let reqs_dir = dir.path().join("requirements");
    std::fs::create_dir_all(&reqs_dir).expect("create requirements dir");
    std::fs::write(
        dir.path().join("tracewerk.toml"),
        "coverage_threshold = 0.0\ngate_mode = \"strict\"\n\n[[sources]]\nname = \"reqs\"\nkind = \"markdown\"\nroot = \"requirements\"\ninclude = [\"multi.md\"]\n",
    )
    .expect("write tracewerk.toml");
    std::fs::write(
        reqs_dir.join("multi.md"),
        "# Multi-parent workflow\n\n## TW:DEF:0F00000000000001 Parent A\nFirst direct parent requirement.\n\n## TW:DEF:0F00000000000002 Parent B\nSecond direct parent requirement.\n\n## TW:DEF:0F00000000000003 Child with two parents\nSelected requirement with two direct parents and no siblings.\nTW:REF:0F00000000000001\nTW:REF:0F00000000000002\n",
    )
    .expect("write multi.md");
    let manifest = dir.path().join("tracewerk.toml");
    let manifest_str = manifest.to_str().expect("utf-8 manifest path");

    let layout = layout_scenario_themed(manifest_str, "0F00000000000003", false, Theme::Light);
    let connectors = layout.parent_connectors.borrow();
    assert_eq!(
        connectors.len(),
        2,
        "expected one bottom rail cell per direct parent, got {connectors:?}"
    );
    let (left, right) = (&connectors[0], &connectors[1]);
    assert!(
        !left.has_left_rail && left.has_right_rail,
        "first parent should connect rightward along the shared rail: {left:?}"
    );
    assert!(
        right.has_left_rail && !right.has_right_rail,
        "second parent should connect leftward along the shared rail: {right:?}"
    );
    assert_eq!(
        left.connector_bounds.top(),
        left.card_bounds.bottom(),
        "left parent stub starts at bottom of card wrapper"
    );
    assert_eq!(
        right.connector_bounds.top(),
        right.card_bounds.bottom(),
        "right parent stub starts at bottom of card wrapper"
    );
    assert!(
        (left.connector_bounds.right() - right.connector_bounds.left()).abs() <= px(1.),
        "parent rail cells must sit edge to edge: left right={}, right left={}",
        left.connector_bounds.right(),
        right.connector_bounds.left()
    );
    assert!(
        (left.connector_bounds.bottom() - right.connector_bounds.bottom()).abs() <= px(1.),
        "both parent stubs must meet the same horizontal rail y"
    );
    let bounds = layout.bounds.borrow();
    let refines = bounds["refines"];
    let focus = bounds["focus card"];
    assert!(
        (refines.top() - left.connector_bounds.bottom()).abs() <= px(1.),
        "refines stem top={} must meet shared parent rail bottom={}",
        refines.top(),
        left.connector_bounds.bottom()
    );
    assert!(
        (refines.center().x - focus.center().x).abs() <= px(1.),
        "refines stem x={} must align with focus card center x={}",
        refines.center().x,
        focus.center().x
    );
}
