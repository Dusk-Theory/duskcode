//! Branch badges, task state and expanded task details.

use super::*;

/// Where an isolated task's merge stands, as a chip: "on branch", "merging", "merge
/// conflict"; its branch and why a merge waits show on hover.
pub fn branch_chip(key: &str, task_id: &str, branch: &TaskBranch, cx: &App) -> Stateful<Div> {
    branch_chip_as(key, task_id, branch, branch.word(), cx)
}

/// `branch_chip` with its own word, for a place too narrow for the whole one.
pub fn branch_chip_as(
    key: &str,
    task_id: &str,
    branch: &TaskBranch,
    word: &'static str,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let color = match branch.tone() {
        dusk_protocol::thread::Tone::Success => theme.muted_foreground,
        tone => widgets::tone(tone, cx),
    };
    let tip = match branch.note.trim() {
        "" => branch.name.clone(),
        note => format!("{}: {note}", branch.name),
    };
    let tip = SharedString::from(tip);
    div()
        .id(SharedString::from(format!("{key}-branch-{task_id}")))
        .flex_none()
        .px_1p5()
        .rounded_sm()
        .bg(color.opacity(0.12))
        .text_color(color)
        .meta()
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
        })
        .child(word)
}

/// A task's state as a small mark before its words: a check once done, else a dot drawn
/// as its square is.
pub(super) fn mark(status: TaskStatus, cx: &App) -> Div {
    let theme = cx.theme();
    let slot = div()
        .flex_none()
        .size(px(18.))
        .flex()
        .items_center()
        .justify_center();
    let dot = div().size(px(7.)).rounded_full();
    match status {
        TaskStatus::Done => {
            slot.child(widgets::icon(IconName::Check, theme.muted_foreground).size(px(13.)))
        }
        TaskStatus::Running => slot.child(breathe(dot.bg(theme.primary))),
        TaskStatus::Failed => slot.child(dot.bg(theme.danger)),
        TaskStatus::Claimed | TaskStatus::Review => {
            slot.child(dot.border_1().border_color(theme.primary))
        }
        TaskStatus::Blocked => slot.child(dot.border_1().border_color(theme.warning)),
        TaskStatus::Open => slot.child(dot.border_1().border_color(theme.foreground.opacity(0.3))),
    }
}

/// Who holds a task, as what, on which model and which try; its last note; and what can
/// be done: confirm it, open its member's chat, open its card.
pub(super) fn details(
    task: &Task,
    run: Option<&Subagent>,
    view: &View,
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let model = task
        .model
        .as_deref()
        .or(run.and_then(|run| run.model.as_deref()))
        .map(short_model);
    let who = match &task.owner {
        Some(owner) => {
            let meta = [
                Some(role_name(task.role.as_deref()).to_owned()),
                model,
                run.and_then(|run| run.effort)
                    .map(|effort| format!("{} effort", effort.name())),
                (task.attempts > 0).then(|| format!("attempt {}", task.attempts)),
                (task.retries > 0).then(|| format!("try {}", task.retries + 1)),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" \u{00B7} ");
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .text_color(theme.foreground.opacity(0.85))
                        .child(face(&owner.name, 18., cx))
                        .child(owner.name.clone()),
                )
                .child(div().text_color(muted).child(meta))
        }
        None => div()
            .text_color(muted)
            .child(crate::i18n::UI_NOT_GIVEN_TO_A_MEMBER_YET.get()),
    };
    // Its own branch: the name, and where its merge stands.
    let branch = task.branch.as_ref().map(|branch| {
        div().mt_1().text_color(muted).truncate().child(format!(
            "Branch {} \u{00B7} {}",
            branch.name,
            branch.word()
        ))
    });
    // The note is model or program text: drawn as plain text, a few lines at most. Why a
    // task failed, a gate's output tail with it, is what decides a retry: more of it shows.
    let failed = task.status == TaskStatus::Failed;
    let note = (!task.note.trim().is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .gap_2()
            .mt_2()
            .child(
                div()
                    .flex_none()
                    .w(px(2.))
                    .my(px(3.))
                    .rounded_full()
                    .bg(theme.foreground.opacity(0.12)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(match failed {
                        true => theme.foreground.opacity(0.8),
                        false => muted,
                    })
                    .line_clamp(if failed { 8 } else { 4 })
                    .child(task.note.clone()),
            )
    });
    // What its member reported, or a reviewer's verdict: model text, a few lines.
    let report = (!task.result.trim().is_empty()).then(|| {
        div()
            .mt_2()
            .text_color(muted)
            .line_clamp(5)
            .child(task.result.trim().to_owned())
    });
    let key = view.key;
    let mut actions = div().flex().flex_row().flex_wrap().gap_1p5().mt_2p5();
    if for_user(task) {
        let id = task.task_id.clone();
        actions = actions.child(
            Button::new(SharedString::from(format!(
                "{key}-confirm-{}",
                task.task_id
            )))
            .fit(Height::Compact)
            .primary()
            .label(crate::i18n::UI_CONFIRM.get())
            .on_press(
                "team.confirm_task",
                cx.listener(move |ws, _, _, cx| ws.confirm_task(&id, cx)),
            ),
        );
    }
    if failed && task.duty == TaskDuty::Work {
        let id = task.task_id.clone();
        actions = actions.child(
            Button::new(SharedString::from(format!("{key}-retry-{}", task.task_id)))
                .fit(Height::Compact)
                .primary()
                .label(crate::i18n::UI_RETRY.get())
                .tooltip(RETRY_TIP)
                .on_press(
                    "team.retry_task",
                    cx.listener(move |ws, _, _, cx| ws.retry_task(&id, cx)),
                ),
        );
    }
    if let Some(owner) = &task.owner {
        let thread = owner.thread_id.clone();
        actions = actions.child(
            Button::new(SharedString::from(format!("{key}-chat-{}", task.task_id)))
                .fit(Height::Compact)
                .ghost()
                .label(crate::i18n::UI_OPEN_TRANSCRIPT.get())
                .on_press(
                    "team.open_transcript",
                    cx.listener(move |ws, _, _, cx| ws.open_agent_chat(&thread, cx)),
                ),
        );
    }
    let id = task.task_id.clone();
    actions = actions.child(
        Button::new(SharedString::from(format!("{key}-card-{}", task.task_id)))
            .fit(Height::Compact)
            .ghost()
            .label(crate::i18n::UI_DETAILS.get())
            .on_press(
                "team.task_details",
                cx.listener(move |ws, _, _, cx| ws.open_task_card(&id, cx)),
            ),
    );
    div()
        .flex()
        .flex_col()
        .pl(px(view.inset + 6.))
        .pr(px(view.inset - 12.))
        .pt_1()
        .pb_3()
        .small()
        .child(who)
        .children(branch)
        .children(note)
        .children(report)
        .child(actions)
}
