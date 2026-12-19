use super::*;
use gpui::{
    App, Bounds, Entity, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Render,
    Window, WindowBounds, WindowOptions, point, px,
};
use std::{path::Path, time::Instant};
use tracewerk_gui::model::ViewModel;

struct RequirementTree(Entity<TracewerkWindow>);

impl Render for RequirementTree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col().child(
            self.0
                .update(cx, |view, cx| view.rows(cx).into_any_element()),
        )
    }
}

#[test]
fn req_0061_click_either_occurrence() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-showcase/workspace/tracewerk.toml");
    let model = ViewModel::open(&manifest);
    let id = "0EE2959AD1099232";
    let rows = model.visible_rows();
    let indices: Vec<_> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| (row.id == id).then_some(index))
        .collect();
    assert_eq!(indices.len(), 2);

    let observed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let results = observed.clone();
    gpui_kit::platform::headless()
        .with_assets(tracewerk_gui::icons::TracewerkAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        point(px(0.), px(0.)),
                        gpui::size(px(600.), px(800.)),
                    ))),
                    ..Default::default()
                },
                move |_, cx| {
                    let tree = cx.new(|cx| TracewerkWindow::new(model, None, Instant::now(), cx));
                    cx.new(|_| RequirementTree(tree))
                },
            );
            cx.spawn(async move |cx| {
                let opened = opened.await;
                cx.update(|cx| {
                    cx.quit();
                    let opened = opened.expect("open headless requirement tree");
                    let tree = opened.read(cx).expect("read headless root").0.clone();
                    gpui::AnyWindowHandle::from(opened)
                        .update(cx, |_, window, cx| {
                            for (index, previous) in indices
                                .into_iter()
                                .zip(["0EE2923BB5AEF289", "0EE29B129ADF18AC"])
                            {
                                tree.update(cx, |view, cx| {
                                    view.model.select(previous);
                                    cx.notify();
                                });
                                window.draw(cx).clear(cx);
                                let position = point(
                                    px(300.),
                                    size("space-1") + size("row-height") * (index as f32 + 0.5),
                                );
                                for event in [
                                    PlatformInput::MouseMove(MouseMoveEvent {
                                        position,
                                        ..Default::default()
                                    }),
                                    PlatformInput::MouseDown(MouseDownEvent {
                                        position,
                                        click_count: 1,
                                        ..Default::default()
                                    }),
                                    PlatformInput::MouseUp(MouseUpEvent {
                                        position,
                                        click_count: 1,
                                        ..Default::default()
                                    }),
                                ] {
                                    window.dispatch_event(event, cx);
                                    window.draw(cx).clear(cx);
                                }
                                let model = &tree.read(cx).model;
                                results.borrow_mut().push((
                                    model.selected_id().map(str::to_owned),
                                    model.inspector(),
                                    model.visible_rows() == rows,
                                ));
                            }
                        })
                        .expect("update headless requirement tree");
                });
            })
            .detach();
        });

    let observed = observed.borrow();
    assert_eq!(observed.len(), 2);
    for (selected, inspector, tree_preserved) in observed.iter() {
        assert_eq!(selected.as_deref(), Some(id));
        assert!(tree_preserved);
        let inspector = inspector.as_ref().expect("selected requirement Inspector");
        assert_eq!(inspector.id, id);
        assert_eq!(inspector.title, "Show order status to the customer");
    }
}
