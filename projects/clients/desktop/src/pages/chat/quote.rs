//! Selection actions belong to the transcript, never to the editor or terminal.
use crate::{
    ui::{
        Reported,
        elevation::{Elevation, Level},
    },
    workspace::{Center, Workspace},
};
use gpui_kit::{
    base::TextSelection,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};
use std::time::Instant;

#[derive(Default)]
pub struct Selection {
    pointer: Point<Pixels>,
    drag: Option<(String, Point<Pixels>, Instant, bool)>,
    menu: Option<(String, Point<Pixels>, String, Instant)>,
    side: Option<(String, String)>,
}

fn velocity(y: f32, height: f32) -> f32 {
    if height < 2. {
        return 0.;
    }
    let band = (height / 4.).min(46.);
    let edge = |distance: f32| ((band - distance) / band).clamp(0., 1.).powi(2);
    860. * (edge(height - y) - edge(y))
}

fn quote(text: &str) -> String {
    let mut result = String::new();
    for line in text.trim().lines() {
        result.push_str("> ");
        result.push_str(line);
        result.push('\n');
    }
    result.push('\n');
    result
}

// Keep tracking when the pointer leaves the list and crosses the composer,
// whose hitbox would otherwise swallow the move during a selection.
pub fn track(cx: &Context<Workspace>) -> impl IntoElement + use<> {
    let view = cx.weak_entity();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let up = view.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && let Some(view) = up.upgrade()
                    && view.read(cx).selection.drag.is_some()
                {
                    view.update(cx, |ws, cx| ws.finish_quote(event, window, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && let Some(view) = view.upgrade()
                    && view.read(cx).selection.drag.is_some()
                {
                    view.update(cx, |ws, cx| ws.move_quote(event, window, cx));
                }
            });
        },
    )
    .absolute()
    .w(px(0.))
    .h(px(0.))
}

impl Workspace {
    pub fn begin_quote(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selection.drag = None;
        if e.button == MouseButton::Left
            && self.center == Center::Chat
            && self.modal.is_none()
            && self.list_is_shown_chat()
            && self.list.viewport_bounds().contains(&e.position)
            && TextSelection::is_selectable_at(e.position, window, cx)
            && let Some(id) = &self.shown
        {
            self.selection.pointer = e.position;
            self.selection.drag = Some((
                id.clone(),
                e.position,
                Instant::now(),
                window.is_window_active(),
            ));
            cx.notify();
        }
    }

    fn move_quote(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.selection.drag.is_some() {
            if e.pressed_button != Some(MouseButton::Left) {
                self.selection.drag = None;
            } else {
                let bounds = self.list.viewport_bounds();
                let top = bounds.top() + px(3.);
                let bottom = (bounds.bottom() - px(super::UNDER + 3.)).max(top);
                self.selection.pointer = point(e.position.x, e.position.y.clamp(top, bottom));
            }
            cx.notify();
        }
    }

    fn finish_quote(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if e.button != MouseButton::Left {
            return;
        }
        let Some((id, _, _, _)) = self.selection.drag.take() else {
            return;
        };
        if self.shown.as_ref() != Some(&id) || self.reads_archived() {
            return;
        }
        TextSelection::end(window, cx);
        let text = TextSelection::selected_text(window, cx);
        if !text.trim().is_empty() {
            self.selection.menu = Some((id, e.position, text, Instant::now()));
            cx.notify();
        }
    }

    pub fn scroll_quote(&mut self, cx: &mut Context<Self>) {
        // An edge drag can leave a synthetic wheel event queued after mouse-up.
        if self
            .selection
            .menu
            .as_ref()
            .is_some_and(|(_, _, _, opened)| opened.elapsed().as_millis() > 90)
        {
            self.close_quote(cx);
        }
    }

    pub fn close_quote(&mut self, cx: &mut Context<Self>) {
        if self.selection.menu.take().is_some() {
            cx.notify();
        }
    }

    fn use_quote(&mut self, side: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((parent, _, text, _)) = self.selection.menu.take() else {
            return;
        };
        if self.shown.as_ref() != Some(&parent) {
            return;
        }
        TextSelection::clear(window, cx);
        let excerpt = quote(&text);
        self.composer
            .update(cx, |input, cx| input.focus(window, cx));
        if !side {
            let current = self.composer.read(cx).value();
            let separator = if current.trim().is_empty() {
                ""
            } else {
                "\n\n"
            };
            self.write_composer(
                &format!("{}{separator}{excerpt}", current.trim_end()),
                window,
                cx,
            );
            cx.notify();
            return;
        }
        let dir = self.project_dir().unwrap_or_else(|| self.home.clone());
        let temporary = self.temporary_shown();
        let navigation = self.history.navigation();
        self.core.call(
            cx,
            move |client| async move {
                let threads = client.threads();
                if temporary {
                    threads.start_temporary(dir, None).await
                } else {
                    threads.start_with(dir, None).await
                }
            },
            move |ws, result, cx| match result {
                Ok(id) => {
                    ws.chats.entry(id.clone()).or_default();
                    ws.edit_draft(
                        Some(id.clone()),
                        super::composer::Change::Append(excerpt),
                        cx,
                    );
                    if ws.shown.as_ref() == Some(&parent)
                        && ws.center == Center::Chat
                        && ws.history.navigation() == navigation
                    {
                        ws.selection.side = Some((id.clone(), parent));
                        ws.show(id, cx);
                    }
                    ws.reload_threads(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}

pub fn back(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<AnyElement> {
    let (side, parent) = ws.selection.side.as_ref()?;
    if ws.shown.as_ref() != Some(side) {
        return None;
    }
    let parent = parent.clone();
    Some(
        div()
            .flex()
            .justify_center()
            .child(
                Button::new("quote-back")
                    .ghost()
                    .small()
                    .label("← Back to original chat")
                    .on_press(
                        "chat.quote_back",
                        cx.listener(move |ws, _, _, cx| ws.open_chat(&parent, cx)),
                    ),
            )
            .into_any_element(),
    )
}

pub fn render(
    ws: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<AnyElement> {
    if let Some((id, start, last, active)) = &mut ws.selection.drag {
        if ws.shown.as_ref() != Some(id) || (*active && !window.is_window_active()) {
            ws.selection.drag = None;
        } else {
            let now = Instant::now();
            let dt = now.duration_since(*last).as_secs_f32().min(0.05);
            *last = now;
            let p = ws.selection.pointer;
            let bounds = ws.list.viewport_bounds();
            let speed = velocity(
                (p.y - bounds.top()).into(),
                f32::from(bounds.size.height) - super::UNDER,
            );
            if speed != 0.
                && (p.y - start.y).abs() > px(3.)
                && TextSelection::has_selection(window, cx)
            {
                ws.glide = None;
                let before = ws.list.scroll_px_offset_for_scrollbar().y;
                ws.list.scroll_by(px(speed * dt));
                // After layout, re-hit-test the stationary pointer against the newly
                // visible text. Do not synthesize a press or revive an ended drag.
                let weak = cx.weak_entity();
                let tick = *last;
                window.on_next_frame(move |window, cx| {
                    let Some(view) = weak.upgrade() else {
                        return;
                    };
                    let state = view.read(cx);
                    if state
                        .selection
                        .drag
                        .as_ref()
                        .is_none_or(|(_, _, at, _)| *at != tick)
                        || state.selection.pointer != p
                        || state.list.scroll_px_offset_for_scrollbar().y == before
                    {
                        return;
                    }
                    window.dispatch_event(
                        PlatformInput::MouseMove(MouseMoveEvent {
                            position: p,
                            pressed_button: Some(MouseButton::Left),
                            modifiers: window.modifiers(),
                        }),
                        cx,
                    );
                    cx.notify(view.entity_id());
                });
            }
        }
    }
    let (id, at, _, _) = ws.selection.menu.as_ref()?;
    if ws.shown.as_ref() != Some(id) || ws.modal.is_some() {
        ws.selection.menu = None;
        return None;
    }
    let border = cx.theme().border;
    let mut bar = div()
        .id("quote-menu")
        .flex()
        .items_center()
        .p_1()
        .rounded(px(11.))
        .elevation(Level::Floating, cx)
        .occlude()
        .on_mouse_down_out(cx.listener(|ws, _, _, cx| ws.close_quote(cx)));
    for (side, label) in [(false, "Add to chat"), (true, "Ask in side chat")] {
        if side {
            bar = bar.child(div().mx_1().h(px(18.)).w(px(1.)).bg(border));
        }
        bar = bar.child(Button::new(label).ghost().small().label(label).on_press(
            "chat.use_quote",
            cx.listener(move |ws, _, window, cx| ws.use_quote(side, window, cx)),
        ));
    }
    let bounds = ws.list.viewport_bounds();
    let below = at.y < bounds.top() + px(52.);
    let y = if below {
        at.y.max(bounds.top()) + px(16.)
    } else {
        at.y.min(bounds.bottom() - px(super::UNDER)) - px(16.)
    };
    Some(
        deferred(
            anchored()
                .anchor(if below {
                    Anchor::TopLeft
                } else {
                    Anchor::BottomLeft
                })
                .position(point(at.x - px(96.), y))
                .snap_to_window_with_margin(Edges::all(px(8.)))
                .child(bar),
        )
        .with_priority(2)
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn edges_accelerate_and_stop_in_the_middle() {
        assert_eq!(super::velocity(150., 300.), 0.);
        assert!(super::velocity(290., 300.) > super::velocity(270., 300.));
        assert_eq!(super::velocity(-50., 300.), -super::velocity(350., 300.));
        assert_eq!(super::quote("one\n\n/two"), "> one\n> \n> /two\n\n");
    }
}
