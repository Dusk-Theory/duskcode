//! The expandable, reorderable list of inspector sections.

use super::*;

/// The column's list: a row a module with its icon, name and one line of how it stands.
/// A heavy module's row opens its screen; a light one's unfolds its body under it.
pub(super) fn list(
    ws: &mut Workspace,
    width: f32,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let mut column =
        div().flex().flex_col().pt_2().pb_6().on_drop(
            cx.listener(|ws, dragged: &order::Dragged, _, cx| ws.drop_module(dragged, cx)),
        );
    let shown: Vec<Right> = ws
        .right_order
        .iter()
        .copied()
        .filter(|module| ws.has_content(*module))
        .collect();
    for (index, module) in shown.into_iter().enumerate() {
        let title = title(module);
        let screen = heavy(ws, module);
        let open = !screen && !ws.folded.contains(&module);
        let group = SharedString::from(format!("module-head-{}", module.key()));
        let line = summary(ws, module);
        let compact = matches!(
            module,
            Right::Outputs | Right::Touched | Right::Todo | Right::Screenshots | Right::Arbiter
        ) || (module == Right::Sources && line.as_ref().is_some_and(|t| t.len() < 6));
        let hint = match module {
            Right::Outputs if line.is_none() => "Files and pictures created in this chat".into(),
            Right::Changes if line.is_none() => "Files, branches and pull requests".into(),
            _ => line
                .as_ref()
                .map_or_else(|| title.to_owned(), |s| format!("{title} · {s}")),
        };
        let indicator = if module == Right::Todo {
            ws.shown_chat().map(todo_progress)
        } else {
            None
        };
        let header = div()
            // Named by the module, not its place, so the focus follows it when it moves.
            .id(group.clone())
            .group(group.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .mx_1()
            .px_2()
            .py(px(8.))
            .min_h(px(40.))
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(window, cx)
            })
            .rounded(px(crate::ui::radius::M))
            .cursor_pointer()
            .hover(|header| header.bg(cx.theme().list_hover))
            .focusable_row(cx)
            .child(
                module_icon(module)
                    .size(px(crate::ui::size::ICON))
                    .text_color(if open { cx.theme().primary } else { muted }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .small()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title),
                    )
                    .children(line.as_ref().filter(|_| !compact).map(|line| {
                        div()
                            .meta()
                            .text_color(muted)
                            .truncate()
                            .child(line.clone())
                    })),
            )
            .children(line.filter(|_| compact).map(|count| {
                div()
                    .flex_none()
                    .rounded_full()
                    .px_2()
                    .py(px(2.))
                    .meta()
                    .font_features(crate::pages::chat::working::tabular())
                    .text_color(muted)
                    .bg(cx.theme().foreground.opacity(0.06))
                    .child(count)
            }))
            .child(order::grip(module, title, group, cx))
            .child(widgets::icon(
                if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                muted,
            ))
            .on_key_down(cx.listener(move |ws, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                let alt_only = keys.modifiers.alt
                    && !keys.modifiers.control
                    && !keys.modifiers.platform
                    && !keys.modifiers.shift;
                if alt_only && matches!(keys.key.as_str(), "up" | "down") {
                    cx.stop_propagation();
                    ws.step_module(module, keys.key == "up", cx);
                }
            }))
            .on_press(
                "inspector.module",
                cx.listener(move |ws, _, _, cx| {
                    if screen {
                        return ws.open_right(module, cx);
                    }
                    if !ws.folded.remove(&module) {
                        ws.folded.insert(module);
                    } else {
                        ws.refresh_module(module, cx);
                    }
                    let kept: Vec<String> = ws.folded.iter().map(|m| m.key().to_owned()).collect();
                    crate::ui::theme::change(cx, |prefs| prefs.right_folded = Some(kept));
                    cx.notify();
                }),
            );
        let rule = (index > 0).then(|| {
            div()
                .absolute()
                .top_0()
                .left_4()
                .right_4()
                .h(px(1.))
                .bg(cx.theme().border.opacity(0.65))
        });
        let mut section = div()
            .relative()
            .flex()
            .flex_col()
            .children(rule)
            .child(header)
            .children(indicator.filter(|(_, all)| *all > 0).map(|(done, all)| {
                div()
                    .mx_3()
                    .mb_1()
                    .h(px(3.))
                    .rounded_full()
                    .bg(cx.theme().foreground.opacity(0.08))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(relative(done as f32 / all as f32))
                            .bg(cx.theme().success),
                    )
            }));
        if open {
            let body = match module {
                Right::Arbiter => arbiter_summary(ws, cx),
                Right::Screenshots => screenshots::render(ws, cx),
                Right::Touched => touched::render(ws, cx),
                Right::Todo => todo::render(ws, cx),
                Right::Outputs => outputs::render(ws, cx),
                Right::Changes => changes::render(ws, cx),
                Right::Jobs => jobs::render(ws, cx),
                Right::Sources => sources::render(ws, false, cx),
                Right::Files => tall(module, files::render(ws, cx)),
                // Heavy modules open as screens, never here.
                Right::Overview | Right::Team | Right::Plan => div(),
            };
            section = section.child(widgets::unfold(
                SharedString::from(format!("module-{}", module.key())),
                div().pt_1().pb_3().child(body),
            ));
        }
        let section = section.children(order::indicator(ws, module, cx));
        let section = order::target(section, module, cx);
        column = column.child(order::settle(ws, module, section, window, cx));
    }
    let body = div()
        .id("inspector-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&ws.right_scroll)
        .child(column);
    // Back from a screen, the list comes in from the left as the screen leaves.
    let back = ws.right_moves;
    match back {
        0 => body.into_any_element(),
        _ => div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(body)
            .with_animation(
                ("right-list", back),
                crate::ui::motion::once(SLIDE, crate::ui::motion::ease_out),
                move |list, t| {
                    list.relative()
                        .left(px(-0.28 * width * (1. - t)))
                        .opacity(t)
                },
            )
            .into_any_element(),
    }
}

/// A long body in the list, scrolling inside past `TALL`.
fn tall(module: Right, body: Div) -> Div {
    div().child(
        div()
            .id(SharedString::from(format!(
                "module-scroll-{}",
                module.key()
            )))
            .max_h(px(TALL))
            .overflow_y_scroll()
            .child(body),
    )
}
