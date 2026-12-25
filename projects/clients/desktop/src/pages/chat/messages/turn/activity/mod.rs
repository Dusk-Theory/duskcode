//! A group of activity folded into one row, and the foldable texts inside it: thoughts,
//! agent reports, background results.

mod disclosure;
mod text;
use crate::ui::press::Press;
use crate::ui::{OwnsPress, Reported};
pub use disclosure::{disclosure, disclosure_icon, fold_foot, long, step_muted};
use dusk_protocol::thread::ToolState;
use gpui_kit::{
    component::{ActiveTheme, Colorize, IconName},
    prelude::FluentBuilder,
    *,
};
pub use text::{activity_text, agent_report, growing, notice, selectable};

use super::super::{ACTIVITY, TURN, Texts, step::step};
use crate::{
    pages::chat::{
        keys, links,
        transcript::{Item, Transcript},
    },
    ui::{
        Type, sticky,
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

/// A group of the turn's steps and thoughts, folded into its heading; or, with `answer`,
/// a finished turn's whole way to its final answer (that item), folded into the line that
/// says how long it worked, its words in order among its steps.
#[allow(clippy::too_many_arguments)]
pub fn turn_activity(
    ws: &Workspace,
    shown: &str,
    start: usize,
    items: &[Item],
    span: Option<crate::pages::chat::timing::Span>,
    spend: Option<(String, bool)>,
    live: bool,
    answer: Option<usize>,
    cx: &mut Context<Workspace>,
) -> Div {
    let key = start | if answer.is_some() { TURN } else { ACTIVITY };
    let open = ws.unfolded.contains(&(shown.to_owned(), key));
    // A turn's way folding or opening in motion is drawn open, its way at this opacity.
    let fading = answer.and_then(|_| ws.fold_detail(shown, key));
    let ended = matches!(span, Some((_, Some(_))));
    let working = ws.chats.get(shown).filter(|chat| chat.working && !ended);
    // The group the turn works in now, when it is the last row, is the working row: one
    // line of the kind's mark and its words, the clock and the step, on the row
    // that unfolds the group's steps. Folded, that line is all it shows, so nothing
    // under it is laid out anew with every step.
    let live = working.filter(|_| live).and_then(|chat| {
        Some((
            chat,
            super::working_row::status(chat, dusk_protocol::system::now_ms())?,
        ))
    });
    let latest = items.iter().rev().find_map(|item| match item {
        Item::Tool(tool) => Some(tool),
        _ => None,
    });
    // A group says its latest step, finished or not, and the row unfolds the rest; a turn
    // under way says what it does now on the live line: its step's description, else
    // the kind's words.
    let title = match &live {
        Some((_, status)) => status.work.said().to_owned(),
        None => heading_phrase(latest).to_owned(),
    };
    let id = shown.to_owned();
    let foot_id = id.clone();
    let header = disclosure(
        SharedString::from(format!("activity-{shown}-{start}")),
        open,
        cx,
    );
    let (header, foot_title) = match (answer, span) {
        // Above a finished turn's answer: how long it worked, then the chevron.
        (Some(_), Some((began, Some(ended)))) => (
            // As wide as its words, which stand in line with the answer's.
            header
                .self_start()
                .ml(px(-8.))
                .aria_label(crate::i18n::UI_HOW_THE_TURN_WORKED.get())
                .child(worked(began, ended, spend.clone(), cx))
                .child(disclosure_icon(open, step_muted(cx))),
            "How the turn worked".to_owned(),
        ),
        _ => (
            group_heading(header, open, &live, working, (start, &title, items), cx),
            title,
        ),
    };
    let header = header.on_press(
        "chat.fold_turn",
        cx.listener(move |ws, _, _, cx| ws.fold(&id, key, cx)),
    );
    let mut block = div().flex().flex_col().gap_1().child(header);
    // A change to a file or a skill stays in sight when the turn is folded; open, its
    // step shows it. While the turn works in this group, they wait for it to end.
    if !open && live.is_none() && fading.is_none() {
        for item in items {
            if let Item::Tool(tool) = item {
                block = block.children(super::super::file_diff::rows(ws, shown, &tool.call_id, cx));
                block = block.children(super::super::skill_change::rows(
                    ws,
                    shown,
                    &tool.call_id,
                    cx,
                ));
            }
        }
    }
    if open || fading.is_some() {
        let opacity = fading.unwrap_or(1.);
        block =
            match answer {
                // A turn's way comes and goes with its fold's motion (`fold`).
                Some(answer) => block
                    .child(worked_history(ws, shown, (start, items), answer, cx).opacity(opacity)),
                None => block.child(widgets::unfold(
                    SharedString::from(format!("unfold-{shown}-{start}")),
                    rail(cx).children(items.iter().enumerate().filter_map(|(offset, item)| {
                        quiet_item(ws, shown, start + offset, item, cx)
                    })),
                )),
            };
        if items.len() > 3 {
            block = block.child(
                fold_foot(
                    SharedString::from(format!("activity-foot-{shown}-{start}")),
                    foot_title,
                    cx,
                )
                .opacity(opacity)
                .on_press(
                    "chat.fold_turn",
                    cx.listener(move |ws, _, _, cx| ws.fold(&foot_id, key, cx)),
                ),
            );
        }
    }
    // A finished turn that ends on its steps, with no answer after them, says how long it
    // worked under them, plainly; one with an answer says it on its fold.
    if let (None, Some((began, Some(ended)))) = (answer, span) {
        block = block.child(div().px_2().child(worked(began, ended, spend, cx)));
    }
    block
}

/// The rail the folded steps stand on: a thin line at the left, the steps a little in
/// from it.
fn rail(cx: &App) -> Div {
    div()
        .ml_4()
        .pl_2()
        .border_l_1()
        .border_color(cx.theme().primary.opacity(0.35))
        .py_1()
        .pr_1()
        .rounded_r_md()
        .bg(cx.theme().primary.opacity(0.025))
        .flex()
        .flex_col()
        .gap_1()
}

/// What a finished turn did and said on its way to its answer. What it said reads as the
/// chat's own text, in line with the answer; each run of steps and thoughts between two of
/// its words stands apart on a rail of its own, smaller and quieter, under a line that
/// counts its steps.
fn worked_history(
    ws: &Workspace,
    shown: &str,
    (start, items): (usize, &[Item]),
    answer: usize,
    cx: &mut Context<Workspace>,
) -> Div {
    let mut history = div().flex().flex_col().gap_3();
    let mut run: Vec<Div> = Vec::new();
    let mut steps = 0;
    let flush = |history: Div, run: &mut Vec<Div>, steps: &mut usize, cx: &App| {
        if run.is_empty() {
            return history;
        }
        let count = std::mem::take(steps);
        let label = (count > 0).then(|| {
            div()
                .px_2()
                .meta()
                .text_color(cx.theme().muted_foreground)
                .child(match count {
                    1 => "1 step".to_owned(),
                    count => format!("{count} steps"),
                })
        });
        history.child(
            div()
                .ml_1()
                .pl_2()
                .border_l_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_0p5()
                .children(label)
                .children(std::mem::take(run)),
        )
    };
    for (offset, item) in items.iter().enumerate() {
        let index = start + offset;
        if let Item::Tool(_) = item {
            steps += 1;
        }
        run.extend(quiet_item(ws, shown, index, item, cx));
        if let Item::Assistant { text, .. } = item
            && index != answer
            && !text.trim().is_empty()
        {
            history = flush(history, &mut run, &mut steps, cx);
            let key = SharedString::from(format!("said-{shown}-{index}"));
            history = history.child(
                div()
                    .text_color(cx.theme().foreground)
                    .child(ws.texts.message(key, index, text, cx)),
            );
        }
    }
    flush(history, &mut run, &mut steps, cx)
}

/// An item of a fold drawn as one of its quiet rows: a step, a thought, a subagent's
/// report, a background task's result. The words the agent said are not among them.
fn quiet_item(
    ws: &Workspace,
    shown: &str,
    index: usize,
    item: &Item,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    match item {
        Item::Tool(tool) => Some(step(ws, shown, index, tool, cx)),
        Item::Assistant { reasoning, .. } => (!reasoning.trim().is_empty()).then(|| {
            let growing = growing(ws, shown, index);
            activity_text(
                ws,
                shown,
                index,
                ("Thinking", IconName::Asterisk),
                reasoning,
                |cx| selectable(format!("thought-{shown}-{index}"), reasoning, growing, cx),
                cx,
            )
        }),
        Item::Agent { from, text, .. } => Some(agent_report(
            ws,
            shown,
            index,
            (from, text),
            Some(&ws.texts),
            cx,
        )),
        Item::User {
            text,
            sequence: None,
            ..
        } => Some(activity_text(
            ws,
            shown,
            index,
            ("Background task result", IconName::SquareTerminal),
            text,
            |cx| selectable(format!("background-{shown}-{index}"), text, false, cx),
            cx,
        )),
        _ => None,
    }
}

/// A group's heading: the live line of the step the turn works on now, else the phrase of
/// its latest step, with the live mark when a step of it still runs.
fn group_heading(
    header: Stateful<Div>,
    open: bool,
    live: &Option<(&Transcript, super::working_row::Status)>,
    working: Option<&Transcript>,
    (start, title, items): (usize, &str, &[Item]),
    cx: &App,
) -> Stateful<Div> {
    let header = header
        .flex_1()
        .aria_label(format!("Turn activity, {title}"))
        .child(disclosure_icon(open, step_muted(cx)));
    match live {
        Some((chat, status)) => header
            .child(crate::pages::chat::activity::mark_swapping(
                super::working_row::PLACE,
                &status.work,
                &chat.swaps,
                cx,
            ))
            .children(super::working_row::server_tag(status, cx))
            .child(super::working_row::line(status, chat, cx).text_color(cx.theme().foreground)),
        None => header.child(
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().foreground)
                // The phrase of a turn under way changes with its steps: one takes the
                // other's place in a short swap, as the working row's words do.
                .child(match working {
                    Some(chat) => crate::pages::chat::activity::phrase_swapping(
                        SharedString::from(format!("heading-{start}")),
                        title.to_owned().into(),
                        &chat.swaps,
                        cx,
                    )
                    .into_any_element(),
                    None => title.to_owned().into_any_element(),
                }),
        ),
    }
    // An earlier group of the turn whose step still runs carries the step's live mark.
    .children(
        (live.is_none()
            && working.is_some()
            && items
                .iter()
                .any(|item| matches!(item, Item::Tool(tool) if tool.state == ToolState::Running)))
        .then(|| crate::pages::chat::activity::live_mark(cx)),
    )
}

/// How long a finished turn worked and what it spent, as plain quiet text.
fn worked(began: i64, ended: i64, spend: Option<(String, bool)>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w_0()
        .meta()
        .text_color(theme.muted_foreground)
        .child(format!(
            "Worked for {}",
            crate::pages::chat::timing::duration(ended - began)
        ))
        .children(spend.map(|(text, dear)| {
            div()
                .flex_none()
                .when(dear, |chip| chip.text_color(theme.warning))
                .child(format!("\u{00B7}  {text}"))
        }))
}

/// What the heading of a group says when it is not the live line: the phrase of its
/// latest step's tool, "Thinking" before any step.
fn heading_phrase(latest: Option<&dusk_protocol::thread::Tool>) -> &'static str {
    latest.map_or("Thinking", |tool| {
        dusk_protocol::tools::phrase(&tool.name, &tool.call_id)
    })
}

#[cfg(test)]
mod tests {
    use dusk_protocol::{
        model::ToolCall,
        thread::{Tool, ToolState},
    };

    use super::heading_phrase;

    #[test]
    fn a_heading_says_the_tools_phrase_and_never_the_calls_description() {
        assert_eq!(heading_phrase(None), "Thinking");
        let call = ToolCall {
            id: "a".into(),
            name: "run_command".into(),
            arguments: serde_json::json!({
                "command": "cargo test",
                "description": "Run the cache tests",
            }),
        };
        let tool = Tool::new(&call, ToolState::Running);
        assert_eq!(tool.description.as_deref(), Some("Run the cache tests"));
        assert_eq!(
            heading_phrase(Some(&tool)),
            dusk_protocol::tools::phrase("run_command", "a")
        );
    }
}
