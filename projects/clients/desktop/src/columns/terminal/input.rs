//! Keys, paste, scrolling and selection on the terminal grid.

use super::*;

impl Workspace {
    pub(super) fn terminal_key(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        // Copy is the platform's own too; Control-C alone stays the shell's interrupt.
        let copy = keystroke.key == "c"
            && (modifiers.platform
                || (modifiers.control && modifiers.shift && !cfg!(target_os = "macos")));
        if copy {
            cx.stop_propagation();
            let selected = self
                .terminal
                .tabs
                .get(self.terminal.active)
                .and_then(|tab| tab.screen.selected_text());
            if let Some(text) = selected {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            return;
        }
        // Paste is the platform's own: Command-V on a Mac, Control-Shift-V elsewhere.
        let paste = keystroke.key == "v"
            && (modifiers.platform
                || (modifiers.control && modifiers.shift && !cfg!(target_os = "macos")));
        if paste {
            cx.stop_propagation();
            self.paste_in_terminal(cx);
            return;
        }
        let app_cursor = self
            .terminal
            .tabs
            .get(self.terminal.active)
            .is_some_and(|tab| tab.screen.app_cursor());
        if let Some(data) = keys::bytes(keystroke, app_cursor) {
            cx.stop_propagation();
            self.type_in_terminal(data, cx);
        }
    }

    fn paste_in_terminal(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if text.len() > MAX_PASTE {
            self.fail(anyhow::anyhow!("the paste is too long for a terminal"), cx);
            return;
        }
        let fenced = self
            .terminal
            .tabs
            .get(self.terminal.active)
            .is_some_and(|tab| tab.screen.bracketed_paste());
        // A paste must not close its own fence and go on as typed commands, and a line
        // end is the Return key, as a terminal sends it.
        let text = text
            .replace("\x1b[201~", "")
            .replace("\r\n", "\r")
            .replace('\n', "\r");
        let data = match fenced {
            true => format!("\x1b[200~{text}\x1b[201~").into_bytes(),
            false => text.into_bytes(),
        };
        self.type_in_terminal(data, cx);
    }

    pub(super) fn terminal_wheel(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let line = paint::metrics(window, cx).cell.height;
        let lines = (event.delta.pixel_delta(line).y / line).round() as i32;
        if lines == 0 {
            return;
        }
        cx.stop_propagation();
        let Some(tab) = self.terminal.tabs.get_mut(self.terminal.active) else {
            return;
        };
        if tab.screen.alt_screen() {
            // A full-screen program scrolls itself: the wheel is its arrow keys.
            let arrow: &[u8] = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
            let data = arrow.repeat(lines.unsigned_abs().min(20) as usize);
            self.type_in_terminal(data, cx);
        } else {
            tab.screen.scroll(lines);
            cx.notify();
        }
    }

    /// A press on the grid takes the keyboard and starts a selection: one click from the
    /// cell, two the word, three the line; with Shift it moves the end of the one there is.
    pub(super) fn terminal_press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminal.focus.focus(window, cx);
        let spot = self.terminal_spot(event.position, window, cx);
        if let (Some(spot), Some(tab)) = (spot, self.terminal.tabs.get_mut(self.terminal.active)) {
            if event.modifiers.shift {
                tab.screen.extend_selection(spot);
            } else {
                let reach = match event.click_count {
                    0 | 1 => Reach::Cells,
                    2 => Reach::Word,
                    _ => Reach::Line,
                };
                tab.screen.select(spot, reach);
            }
            self.terminal.selecting = true;
        }
        cx.notify();
    }

    /// The cell under `position`, held to the grid so a drag past its edge keeps going.
    pub(super) fn terminal_spot(
        &self,
        position: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Option<Spot> {
        let area = self.terminal.measured.get()?;
        let cell = paint::metrics(window, cx).cell;
        let at = |from: Pixels, cell: Pixels| ((from / cell).max(0.)).floor();
        let x = position.x - area.origin.x;
        let col = at(x, cell.width);
        Some(Spot {
            row: at(position.y - area.origin.y, cell.height) as usize,
            col: col as usize,
            right: x / cell.width - col >= 0.5,
        })
    }
}
