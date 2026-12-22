//! Size negotiation with the shells and panel edge dragging.

use super::*;

impl Workspace {
    /// Gives every shell the size that fits the panel as it was last drawn.
    pub(super) fn fit_terminal(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(area) = self.terminal.measured.get().map(|bounds| bounds.size) else {
            return;
        };
        let cell = paint::metrics(window, cx).cell;
        let fit = |space: Pixels, cell: Pixels| ((space / cell).floor() as u16).clamp(2, 500);
        let size = Cells {
            cols: fit(area.width, cell.width),
            rows: fit(area.height, cell.height),
        };
        let mut resized = Vec::new();
        for tab in &mut self.terminal.tabs {
            if tab.screen.size != size {
                tab.screen.resize(size);
                resized.extend(tab.id.clone().filter(|_| tab.ended.is_none()));
            }
        }
        for id in resized {
            self.send_terminal(Sent::Resize(id, size), cx);
        }
    }

    /// The pointer moved while the panel's edge is held, and the panel follows it; or
    /// while a selection is, and its end follows.
    pub fn drag_terminal(
        &mut self,
        event: &MouseMoveEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // Released outside the window, the button is up without a word: stop here.
        if event.pressed_button != Some(MouseButton::Left) {
            self.drop_terminal_edge(cx);
            return;
        }
        if self.terminal.selecting {
            let spot = self.terminal_spot(event.position, window, cx);
            if let (Some(spot), Some(tab)) =
                (spot, self.terminal.tabs.get_mut(self.terminal.active))
            {
                tab.screen.extend_selection(spot);
                cx.notify();
            }
            return;
        }
        let Some((from, height)) = self.terminal.drag else {
            return;
        };
        let moved = (from - event.position.y).as_f32();
        self.terminal.height = (height + moved).clamp(HEIGHTS.0, HEIGHTS.1);
        cx.notify();
    }

    pub fn drop_terminal_edge(&mut self, cx: &mut Context<Self>) {
        self.terminal.drag = None;
        self.terminal.selecting = false;
        cx.notify();
    }
}
