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
const APPROVED_LIGHT_CANVAS: u32 = 0x92c9f4;
const EXPECTED_DARK_CANVAS: u32 = 0x06152a;
const EXPECTED_LIGHT_BG_0: u32 = 0xf4f6fa;

#[derive(Clone, Default)]
struct Layout {
    bounds: Rc<RefCell<BTreeMap<&'static str, Bounds<Pixels>>>>,
    colors: Rc<RefCell<BTreeMap<&'static str, Hsla>>>,
    evidence_path: Rc<RefCell<Vec<gpui::Point<Pixels>>>>,
}

impl Global for Layout {}

fn hsla_to_rgb_hex(c: Hsla) -> u32 {
    let rgba = c.to_rgb();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

fn assert_rgb_near(actual: u32, expected: u32, tolerance: i32, label: &str) {
    let ar = ((actual >> 16) & 0xff) as i32;
    let ag = ((actual >> 8) & 0xff) as i32;
    let ab = (actual & 0xff) as i32;
    let er = ((expected >> 16) & 0xff) as i32;
    let eg = ((expected >> 8) & 0xff) as i32;
    let eb = (expected & 0xff) as i32;
    assert!(
        (ar - er).abs() <= tolerance
            && (ag - eg).abs() <= tolerance
            && (ab - eb).abs() <= tolerance,
        "{label}: expected #{expected:06x} (±{tolerance}/ch), got #{actual:06x}"
    );
}

pub(super) fn stretch_focus_row(row: Div, cx: &Context<TracewerkWindow>) -> Div {
    if cx.try_global::<Layout>().is_some() {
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

pub(super) fn observe_evidence_path(points: &[gpui::Point<Pixels>], cx: &gpui::App) {
    if let Some(layout) = cx.try_global::<Layout>() {
        *layout.evidence_path.borrow_mut() = points.to_vec();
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
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.select(focus_id);
    model.set_session_reduced_motion(true);

    let layout = Layout::default();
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
    assert!(bounds["evidence edge end"].bottom() <= bounds["evidence"].top());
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
fn light_graph_canvas_matches_approved_preview() {
    let actual = hsla_to_rgb_hex(graph_canvas_bg(Theme::Light));
    assert_rgb_near(actual, APPROVED_LIGHT_CANVAS, 1, "light graph canvas");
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
    assert_rgb_near(
        light_canvas,
        APPROVED_LIGHT_CANVAS,
        1,
        "rendered light canvas",
    );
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
        tokens::color_value("ink-muted", Theme::Light).unwrap()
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
