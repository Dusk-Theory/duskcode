//! Notices, agent reports and selectable text in a turn.

use super::*;

pub fn notice(key: &str, body: Div, text: &str, cx: &App) -> Div {
    let group = SharedString::from(format!("notice-row-{key}"));
    div()
        .group(group.clone())
        .flex()
        .items_start()
        .gap_1()
        .child(body.flex_1().min_w_0().child(selectable(
            format!("notice-text-{key}"),
            text,
            false,
            cx,
        )))
        .child(widgets::copy(
            SharedString::from(format!("notice-copy-{key}")),
            &group,
            text,
            cx,
        ))
}

/// An agent's report, folded to its first line. `kept`: the texts of the list it is a row
/// of, which keep its text so the list measures it at its height.
pub fn agent_report(
    ws: &Workspace,
    shown: &str,
    index: usize,
    (from, text): (&str, &str),
    kept: Option<&Texts>,
    cx: &mut Context<Workspace>,
) -> Div {
    let open = ws.unfolded.contains(&(shown.to_owned(), index));
    let label = if open {
        format!("{from} reported")
    } else {
        let first = text.lines().next().unwrap_or_default();
        format!("{from} reported: {}", keys::mask(first, cx))
    };
    let key = SharedString::from(format!("report-{shown}-{index}"));
    let body = kept.filter(|_| open).map(|texts| {
        texts
            .message(key.clone(), index, text, cx)
            .into_any_element()
    });
    // A report is often taken whole into another chat: its copy button is in sight on
    // the folded row, not only under the pointer.
    text_row(
        ws,
        shown,
        index,
        (&label, IconName::Bot),
        text,
        |cx| body.unwrap_or_else(|| links::markdown_keyed(&key, text, cx).into_any_element()),
        true,
        cx,
    )
}

pub fn activity_text(
    ws: &Workspace,
    shown: &str,
    index: usize,
    heading: (&str, IconName),
    text: &str,
    body: impl FnOnce(&App) -> AnyElement,
    cx: &mut Context<Workspace>,
) -> Div {
    text_row(ws, shown, index, heading, text, body, false, cx)
}

#[allow(clippy::too_many_arguments)]
fn text_row(
    ws: &Workspace,
    shown: &str,
    index: usize,
    (title, icon): (&str, IconName),
    text: &str,
    body: impl FnOnce(&App) -> AnyElement,
    copy_shown: bool,
    cx: &mut Context<Workspace>,
) -> Div {
    let open = ws.unfolded.contains(&(shown.to_owned(), index));
    let long = long(text);
    let id = shown.to_owned();
    let foot_id = id.clone();
    let muted = step_muted(cx);
    let group = SharedString::from(format!("activity-text-row-{shown}-{index}"));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .group(group.clone())
                .flex()
                .items_center()
                .gap_1()
                .child(
                    disclosure(
                        SharedString::from(format!("activity-text-{shown}-{index}")),
                        open,
                        cx,
                    )
                    .flex_1()
                    .aria_label(title.to_owned())
                    .child(widgets::icon(icon, muted))
                    .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
                    // Folded, inside the row before its chevron, so the chevrons of a
                    // turn's rows stand in one column; unfolded, it moves into the text.
                    .when(!open, |row| {
                        let id = SharedString::from(format!("activity-text-copy-{shown}-{index}"));
                        row.child(if copy_shown {
                            widgets::copy_shown(id, text, cx)
                        } else {
                            widgets::copy(id, &group, text, cx)
                        })
                    })
                    .child(disclosure_icon(open, muted))
                    .on_press(
                        "chat.fold_text",
                        cx.listener(move |ws, _, _, cx| ws.fold(&id, index, cx)),
                    ),
                ),
        )
        .when(open, |block| {
            // The copy button rides at the top-right of what is in sight of the text, so
            // it is at hand wherever the reading is, not only at the heading.
            let copy = SharedString::from(format!("activity-text-copy-{shown}-{index}"));
            block.child(widgets::unfold(
                SharedString::from(format!("unfold-text-{shown}-{index}")),
                div()
                    .relative()
                    .ml_4()
                    .pl_3()
                    .pr_8()
                    .border_l_1()
                    .border_color(cx.theme().border)
                    .small()
                    .text_color(muted)
                    .child(body(cx))
                    .child(sticky::top_right(
                        widgets::copy_shown(copy, text, cx)
                            .rounded(px(crate::ui::radius::S))
                            .bg(cx.theme().background),
                    )),
            ))
        })
        .when(open && long, |block| {
            block.child(
                fold_foot(
                    SharedString::from(format!("activity-text-foot-{shown}-{index}")),
                    title.to_owned(),
                    cx,
                )
                .on_press(
                    "chat.fold_text",
                    cx.listener(move |ws, _, _, cx| ws.fold(&foot_id, index, cx)),
                ),
            )
        })
}

/// A body that can be selected in part, not only copied whole from its button. Its keys
/// are hidden under `id`, with an eye under the text when it has any; `growing` while
/// the model still writes it.
pub fn selectable(id: String, text: &str, growing: bool, cx: &App) -> AnyElement {
    let (drawn, eye) = keys::plain(&id, text, growing, cx);
    let body = crate::ui::plain_text(SharedString::from(id), drawn);
    match eye {
        None => body.into_any_element(),
        Some(eye) => div()
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .child(body)
            .child(eye)
            .into_any_element(),
    }
}

/// Whether item `index` of chat `shown` is the last while a turn runs, so its words may
/// still grow.
pub fn growing(ws: &Workspace, shown: &str, index: usize) -> bool {
    ws.chats
        .get(shown)
        .is_some_and(|chat| chat.working && index + 1 == chat.items.len())
}
