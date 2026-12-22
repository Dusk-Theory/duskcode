//! Remote widget screen, pointer gestures and keyboard events.

use super::*;

/// A live picture in the widget's own units, in a phone when it asks; a click is a tap
/// and a drag a swipe.
pub(super) fn screen(
    ws: &Workspace,
    key: &Key,
    id: &str,
    units: (f32, f32),
    in_phone: bool,
    room: Room,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let slot: Slot = (key.clone(), id.to_owned());
    let Some(drawn) = ws.plugins.drawn.get(&slot) else {
        // Its place is measured from the next draw.
        return div().into_any_element();
    };
    let body = phone::fit(room.width, room.height, units, PHONE);
    // A picture is not clipped by its frame's corners: it is rounded as the frame is.
    let corner = if in_phone {
        px(body * phone::CORNER)
    } else {
        px(8.)
    };
    let content = match ws.plugins.frames.get(&slot) {
        Some(picture) => img(ImageSource::Render(picture.clone()))
            .size_full()
            .rounded(corner)
            .object_fit(ObjectFit::Fill)
            .into_any_element(),
        None => phone::centered(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child("Waiting for the screen"),
        ),
    };
    let focus = ws.plugins.screen_focus.get(&slot).cloned();
    if in_phone {
        let screen = phone::screen(eid(&slot.0, "screen", id), body, units, content, drawn);
        let screen = touchable(screen, &slot, units, focus, cx);
        return div()
            .w_full()
            .flex()
            .justify_center()
            .child(phone::body(body, units, screen))
            .into_any_element();
    }
    let width = room
        .width
        .min(units.0)
        .min(room.height * units.0 / units.1)
        .max(1.);
    let screen = div()
        .id(eid(&slot.0, "screen", id))
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(width * units.1 / units.0))
        .rounded(px(crate::ui::radius::M))
        .overflow_hidden()
        .bg(rgb(0x000000))
        .child(content)
        .child(phone::measure(drawn));
    touchable(screen, &slot, units, focus, cx).into_any_element()
}

/// A screen the pointer and keys drive: a press, its moves and its lift go to the
/// plugin as they happen, so a held press is a long press and a drag follows the
/// pointer; the wheel scrolls, and keys typed while it has focus go to the device.
fn touchable(
    screen: Stateful<Div>,
    slot: &Slot,
    units: (f32, f32),
    focus: Option<FocusHandle>,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let touch = |phase: TouchPhase| {
        let slot = slot.clone();
        move |ws: &mut Workspace, position: Point<Pixels>, cx: &mut Context<Workspace>| {
            let Some(drawn) = ws.plugins.drawn.get(&slot) else {
                return;
            };
            let at = match phase {
                TouchPhase::Down => phone::units_at(drawn, position, units),
                _ => phone::units_held(drawn, position, units),
            };
            let Some((x, y)) = at else { return };
            match phase {
                TouchPhase::Down => ws.plugins.pressed = Some((slot.clone(), (x, y))),
                TouchPhase::Move => match &mut ws.plugins.pressed {
                    Some((pressed, last)) if *pressed == slot && *last != (x, y) => *last = (x, y),
                    _ => return,
                },
                TouchPhase::Up => match ws.plugins.pressed.take() {
                    Some((pressed, _)) if pressed == slot => {}
                    other => {
                        ws.plugins.pressed = other;
                        return;
                    }
                },
            }
            ws.plugin_event(&slot.0, &slot.1, UiEvent::Touch { phase, x, y }, cx);
        }
    };
    let (down, moved, up, up_out) = (
        touch(TouchPhase::Down),
        touch(TouchPhase::Move),
        touch(TouchPhase::Up),
        touch(TouchPhase::Up),
    );
    let focused = focus.clone();
    let scrolled = slot.clone();
    let typed = slot.clone();
    let mut screen = screen
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |ws, event: &MouseDownEvent, window, cx| {
                if let Some(focus) = &focused {
                    window.focus(focus, cx);
                }
                down(ws, event.position, cx);
            }),
        )
        .on_mouse_move(cx.listener(move |ws, event: &MouseMoveEvent, _, cx| {
            if event.pressed_button == Some(MouseButton::Left) {
                moved(ws, event.position, cx);
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |ws, event: &MouseUpEvent, _, cx| up(ws, event.position, cx)),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(move |ws, event: &MouseUpEvent, _, cx| up_out(ws, event.position, cx)),
        )
        .on_scroll(cx.listener(move |ws, event: &ScrollEvent, _, cx| {
            let Some(drawn) = ws.plugins.drawn.get(&scrolled) else {
                return;
            };
            let by = event.delta.pixel_delta(px(16.));
            let (Some((x, y)), Some((dx, dy))) = (
                phone::units_at(drawn, event.position, units),
                phone::units_by(drawn, by, units),
            ) else {
                return;
            };
            if (dx, dy) != (0, 0) {
                let event = UiEvent::Scroll { x, y, dx, dy };
                ws.plugin_event(&scrolled.0, &scrolled.1, event, cx);
            }
        }))
        .on_key_down(cx.listener(move |ws, event: &KeyDownEvent, _, cx| {
            if let Some(event) = key_event(&event.keystroke, cx) {
                ws.plugin_event(&typed.0, &typed.1, event, cx);
                cx.stop_propagation();
            }
        }));
    if let Some(focus) = &focus {
        screen = screen.track_focus(focus);
    }
    screen
}

/// What a key pressed on a screen sends: a named key, a shortcut the device knows, the
/// pasteboard's text for a paste, or the text the key types.
fn key_event(keystroke: &Keystroke, cx: &App) -> Option<UiEvent> {
    let modifiers = &keystroke.modifiers;
    let named = |key: &str| Some(UiEvent::Key { key: key.into() });
    if modifiers.platform {
        return match (keystroke.key.as_str(), modifiers.shift) {
            ("a", false) => named("select_all"),
            ("z", false) => named("undo"),
            ("z", true) => named("redo"),
            ("v", false) => cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .filter(|text| !text.is_empty())
                .map(|text| UiEvent::Text { text }),
            _ => None,
        };
    }
    if modifiers.control || modifiers.alt {
        return None;
    }
    let key = match keystroke.key.as_str() {
        "enter" => "return",
        "backspace" => "delete",
        "delete" => "forward_delete",
        "tab" => "tab",
        "escape" => "escape",
        "left" => "left",
        "right" => "right",
        "up" => "up",
        "down" => "down",
        "home" => "home",
        "end" => "end",
        "pageup" => "page_up",
        "pagedown" => "page_down",
        _ => {
            return keystroke
                .key_char
                .clone()
                .filter(|text| !text.is_empty())
                .map(|text| UiEvent::Text { text });
        }
    };
    named(key)
}
