//! Mouse resizing of the side panes: a drag handle on the inner edge of each pane.
use gpui::{Context, CursorStyle, DragMoveEvent, MouseButton, div, prelude::*};
use tracewerk_gui::model::SidePane;
use tracewerk_gui::tokens::Theme;

use super::{TracewerkWindow, color, size_for};

impl TracewerkWindow {
    /// A thin handle on the inner edge of a side pane. Drag it to resize, double-click to reset.
    pub(super) fn pane_resize_handle(
        pane: SidePane,
        theme: Theme,
        scale: tracewerk_gui::tokens::DisplayScale,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = match pane {
            SidePane::Explorer => "explorer-resize-handle",
            SidePane::Inspector => "inspector-resize-handle",
        };
        let handle = div()
            .id(id)
            .absolute()
            .top_0()
            .bottom_0()
            .w(size_for("space-1", scale))
            .cursor(CursorStyle::ResizeColumn)
            .hover(move |s| s.bg(color("accent", theme)))
            .on_drag(pane, |_, _, _, cx| cx.new(|_| gpui::EmptyView))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.model.set_pane_width(pane, None);
                    this.model.save_pane_widths();
                    cx.notify();
                }
            }));
        match pane {
            SidePane::Explorer => handle.right_0(),
            SidePane::Inspector => handle.left_0(),
        }
    }

    pub(super) fn on_pane_drag_move(
        &mut self,
        event: &DragMoveEvent<SidePane>,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let pane = *event.drag(cx);
        let x = f32::from(event.event.position.x);
        let layout = self.model.layout();
        let width = match pane {
            SidePane::Explorer => x - layout.rail_width,
            SidePane::Inspector => f32::from(window.viewport_size().width) - x,
        };
        self.model.set_pane_width(pane, Some(width));
        cx.notify();
    }
}
