use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AppContext, Bounds, Div, Global, Pixels, Render, Window, point, px, size};
use tracewerk_gui::model::ViewModel;

use super::*;

const FOCUS_ID: &str = "0EDC0E932C45A18B";
const LEAF_ID: &str = "0EDC04B9D2F718AC";

#[derive(Clone, Default)]
struct Layout(Rc<RefCell<BTreeMap<&'static str, Bounds<Pixels>>>>);

impl Global for Layout {}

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
        if let Some(layout) = cx.try_global::<Layout>() {
            for &(name, index) in &observed {
                layout.0.borrow_mut().insert(name, children[index]);
            }
        }
    })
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
                let window = cx.new(|cx| TracewerkWindow::new(model, None, Instant::now(), cx));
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
    let bounds = layout.0.borrow();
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
    let bounds = layout.0.borrow();
    let focus = bounds["focus card"];
    let edge = bounds["evidence edge"];
    assert_eq!(edge.top(), focus.bottom());
    assert!((edge.center().x - focus.center().x).abs() <= px(1.));
    assert!(bounds["evidence edge end"].bottom() <= bounds["evidence"].top());
}

#[test] // REQ-0158
fn subtree_health_stays_inside_narrow_card() {
    let layout = layout_graph(FOCUS_ID, true);
    let bounds = layout.0.borrow();
    assert!(bounds["summary"].right() < bounds["card"].right());
    assert!(bounds["summary text"].right() < bounds["card"].right());
    assert!(bounds["summary text"].size.width >= px(80.));
}
