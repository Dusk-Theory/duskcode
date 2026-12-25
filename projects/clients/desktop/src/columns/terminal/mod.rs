//! The terminal panel at the foot of the work area: the user's own shells in tabs, for
//! working in the project without leaving the window. Each shell runs in the core, in a
//! pseudo-terminal; this draws what it writes and sends it the keys. The agent reaches
//! these shells through the core with its `terminal` tool, asking before it types; a
//! shell it opens comes here as a tab of its own.
//!
//! - `sessions` owns tab lifecycle and shell input queues.
//! - `input` handles keyboard, mouse and paste events.
//! - `resize` negotiates the grid size and panel height.
//! - `screen`: the bytes a shell wrote, as a grid of cells;
//! - `keys`: a key as the bytes a terminal sends;
//! - `paint`: the grid drawn in the code font.

mod input;
mod keys;
mod paint;
mod resize;
mod screen;
mod sessions;

use crate::ui::{Reported, motion::divider};
use std::{cell::Cell, path::PathBuf, rc::Rc};

use gpui_kit::{
    component::{
        ActiveTheme, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use tokio::sync::mpsc;

use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};
use screen::{Reach, Screen, Size as Cells, Spot};

/// The panel's height at first, and the bounds a drag keeps it in.
const HEIGHT: f32 = 280.;
const HEIGHTS: (f32, f32) = (120., 720.);
const TABS: f32 = 36.;
/// Around the grid; the tabs start at the same left edge.
const PADDING: f32 = crate::ui::size::GAP_M;
/// The size a shell starts with, before the panel was measured.
const FIRST: Cells = Cells { cols: 80, rows: 24 };
/// Past this, a paste is refused rather than cut in the middle.
const MAX_PASTE: usize = 60 * 1024;

/// What is sent to a shell, kept in the order it was typed.
enum Sent {
    Input(String, Vec<u8>),
    Resize(String, Cells),
    Close(String),
}

struct Tab {
    /// Which tab this is, for the answer to its opening.
    key: u64,
    /// The core's name for the shell, once it has started.
    id: Option<String>,
    title: String,
    screen: Screen,
    /// The shell ended, with this code when it gave one.
    ended: Option<Option<i32>>,
}

pub struct Panel {
    pub open: bool,
    height: f32,
    tabs: Vec<Tab>,
    active: usize,
    pub focus: FocusHandle,
    next_key: u64,
    /// Where the grid was drawn last, to tell how many cells fit and which is under the
    /// pointer.
    measured: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The pointer's height and the panel's when a drag of its edge began.
    drag: Option<(Pixels, f32)>,
    /// The button went down on the grid and is still held: moves extend the selection.
    selecting: bool,
    /// The queue to the shells; one task empties it, so keys arrive as they were typed.
    sent: Option<mpsc::UnboundedSender<Sent>>,
}

impl Panel {
    pub fn new(cx: &mut App) -> Self {
        Self {
            open: false,
            height: HEIGHT,
            tabs: Vec::new(),
            active: 0,
            focus: cx.focus_handle(),
            next_key: 0,
            measured: Rc::new(Cell::new(None)),
            drag: None,
            selecting: false,
            sent: None,
        }
    }

    pub fn resizing(&self) -> bool {
        self.drag.is_some()
    }

    /// The edge or a selection is being dragged, so the whole window follows the pointer.
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.selecting
    }

    /// Selects cells `from..=to` of `row` in the shown shell, as a drag over them would.
    #[cfg(feature = "screenshot")]
    pub fn select_cells(&mut self, row: usize, from: usize, to: usize) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let spot = |col, right| Spot { row, col, right };
            tab.screen.select(spot(from, false), Reach::Cells);
            tab.screen.extend_selection(spot(to, true));
        }
    }
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Option<Div> {
    if !ws.terminal.open {
        return None;
    }
    ws.fit_terminal(window, cx);
    let theme = cx.theme();
    let (border, muted, accent, surface, foreground) = (
        theme.border,
        theme.muted_foreground,
        theme.primary,
        theme.background,
        theme.foreground,
    );
    let focused = ws.terminal.focus.is_focused(window);
    let mut tabs = div()
        .id("terminal-tabs")
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .h(px(TABS))
        .px(px(PADDING))
        .overflow_x_scroll();
    for (index, tab) in ws.terminal.tabs.iter().enumerate() {
        let chosen = index == ws.terminal.active;
        let title = match (&tab.ended, tab.title.is_empty()) {
            (Some(_), _) => format!("{} (ended)", index + 1),
            (None, true) => format!("Terminal {}", index + 1),
            (None, false) => tab.title.clone(),
        };
        tabs = tabs.child(
            div()
                .id(("terminal-tab", tab.key as usize))
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .h(px(28.))
                .pl_3()
                .pr_1()
                .rounded(px(crate::ui::radius::S))
                .small()
                .cursor_pointer()
                .text_color(if chosen { foreground } else { muted })
                .when(chosen, |tab| tab.bg(accent.opacity(0.14)))
                .child(div().max_w(px(180.)).truncate().child(title))
                .child(
                    Button::new(("terminal-close", tab.key as usize))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip(crate::i18n::UI_CLOSE_THIS_TERMINAL.get())
                        .on_press(
                            "terminal.close",
                            cx.listener(move |ws, _, window, cx| {
                                cx.stop_propagation();
                                ws.close_terminal(index, window, cx);
                            }),
                        ),
                )
                .on_press(
                    "terminal.tab",
                    cx.listener(move |ws, _, window, cx| {
                        ws.terminal.active = index;
                        ws.terminal.focus.focus(window, cx);
                        cx.notify();
                    }),
                ),
        );
    }
    let bar = div()
        .flex()
        .flex_row()
        .items_center()
        .child(div().flex_1().min_w_0().child(tabs))
        .child(
            Button::new("terminal-new")
                .ghost()
                .small()
                .icon(IconName::Plus)
                .tooltip(crate::i18n::UI_NEW_TERMINAL.get())
                .on_press(
                    "terminal.new",
                    cx.listener(|ws, _, window, cx| ws.new_terminal(window, cx)),
                ),
        )
        .child(
            Button::new("terminal-hide")
                .ghost()
                .small()
                .icon(IconName::ChevronDown)
                .tooltip(crate::i18n::UI_HIDE_THE_TERMINAL_THE_SHELLS_GO_ON.get())
                .on_press(
                    "terminal.hide",
                    cx.listener(|ws, _, window, cx| ws.toggle_terminal(window, cx)),
                ),
        )
        .child(div().w_2());
    let body = match ws.terminal.tabs.get(ws.terminal.active) {
        Some(tab) => paint::grid(
            tab.screen.picture(),
            paint::metrics(window, cx),
            paint::Palette::of(cx),
            focused,
            Rc::clone(&ws.terminal.measured),
        )
        .into_any_element(),
        None => widgets::muted(crate::i18n::UI_NO_TERMINAL_IS_OPEN.get(), cx).into_any_element(),
    };
    Some(
        div()
            .flex_none()
            .relative()
            .h(px(ws.terminal.height))
            .flex()
            .flex_col()
            .bg(surface)
            .child(
                div()
                    .flex_none()
                    .h(px(divider::REACH))
                    .border_t_1()
                    .border_color(if focused { accent.opacity(0.5) } else { border }),
            )
            .child(bar)
            .child(
                div()
                    .id("terminal-screen")
                    .relative()
                    .children(crate::effects::shaders::layer(ws, "Terminal", window, cx))
                    .flex_1()
                    .min_h_0()
                    .p(px(PADDING))
                    .overflow_hidden()
                    .track_focus(&ws.terminal.focus)
                    .key_context("Terminal")
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, cx.listener(Workspace::terminal_press))
                    .on_key_down(cx.listener(Workspace::terminal_key))
                    .on_scroll(cx.listener(Workspace::terminal_wheel))
                    .child(body),
            )
            .child({
                let watch = divider::watch("terminal-edge", ws.terminal.drag.is_some(), window, cx);
                let edge = div()
                    .id("terminal-edge")
                    .absolute()
                    .top(-px(divider::REACH))
                    .left_0()
                    .right_0()
                    .h(px(divider::REACH * 2.))
                    .occlude()
                    .child(watch.row_line(accent).top(px(divider::REACH - 1.)));
                watch.bind(edge, false).cursor_row_resize().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |ws, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        ws.terminal.drag = Some((event.position.y, ws.terminal.height));
                        cx.notify();
                    }),
                )
            }),
    )
}
