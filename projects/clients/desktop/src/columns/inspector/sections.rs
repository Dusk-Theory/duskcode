//! Section headings, status summaries and progress indicators.

use super::*;

pub(super) fn title(module: Right) -> &'static str {
    match module {
        Right::Arbiter => crate::i18n::UI_ARBITER.get(),
        Right::Overview => crate::i18n::UI_OVERVIEW.get(),
        Right::Team => crate::i18n::UI_TEAM.get(),
        Right::Screenshots => crate::i18n::UI_SCREENSHOTS.get(),
        Right::Files => crate::i18n::UI_FILES.get(),
        Right::Touched => crate::i18n::UI_TOUCHED.get(),
        Right::Plan => crate::i18n::UI_PLAN.get(),
        Right::Todo => crate::i18n::UI_TODO.get(),
        Right::Outputs => crate::i18n::UI_OUTPUTS.get(),
        Right::Changes => crate::i18n::UI_CHANGES.get(),
        Right::Jobs => crate::i18n::UI_BACKGROUND_TASKS.get(),
        Right::Sources => crate::i18n::UI_SOURCES.get(),
    }
}

pub(super) fn module_icon(module: Right) -> Icon {
    match module {
        Right::Arbiter => IconName::Eye.into(),
        Right::Overview => IconName::LayoutDashboard.into(),
        Right::Team => IconName::Bot.into(),
        Right::Screenshots => IconName::Frame.into(),
        Right::Files => IconName::Folder.into(),
        Right::Touched => IconName::FileText.into(),
        Right::Plan => IconName::Map.into(),
        Right::Todo => IconName::CircleCheck.into(),
        Right::Outputs => IconName::Inbox.into(),
        Right::Changes => Icon::default().path(crate::ui::icons::GIT_COMPARE),
        Right::Jobs => IconName::SquareTerminal.into(),
        Right::Sources => IconName::File.into(),
    }
}

pub(super) fn todo_progress(chat: &crate::pages::chat::transcript::Transcript) -> (usize, usize) {
    let mut all = 0;
    let mut done = 0;
    for task in &chat.tasks {
        if task.items.is_empty() {
            all += 1;
            done += usize::from(task.done);
        } else {
            all += task.items.len();
            done += task.items.iter().filter(|i| i.done).count();
        }
    }
    (done, all)
}

/// One line under a module's name in the list: its count or how it stands.
pub(super) fn summary(ws: &Workspace, module: Right) -> Option<String> {
    let chat = ws.shown_chat();
    match module {
        Right::Arbiter => {
            let count = chat.map_or(0, |chat| chat.exchanges.len());
            (count > 0).then(|| dusk_protocol::thread::plural(count as u32, "exchange"))
        }
        Right::Overview => ws
            .context
            .as_ref()
            .map(|report| format!("{}% of context", report.total * 100 / report.limit.max(1))),
        Right::Screenshots => chat.map(|chat| {
            dusk_protocol::thread::plural(chat.screenshots().count() as u32, "picture")
        }),
        Right::Files => None,
        // The pinned plan's first line, as its title.
        Right::Plan => (ws.plan.chat == ws.shown)
            .then_some(ws.plan.text.as_deref())
            .flatten()
            .and_then(|text| text.lines().map(str::trim).find(|line| !line.is_empty()))
            .map(|line| line.trim_start_matches('#').trim().to_owned()),
        Right::Team => team::summary(ws),
        Right::Touched => Some(ws.touched.len().to_string()),
        Right::Todo => chat.map(|chat| {
            let (done, all) = todo_progress(chat);
            format!("{done} / {all}")
        }),
        Right::Outputs => {
            let count = outputs::outputs(ws).len();
            (count > 0).then(|| count.to_string())
        }
        Right::Changes => ws.chat_changes.as_ref().and_then(changes::summary),
        Right::Jobs => {
            let tasks = jobs::background(ws);
            let running = (!tasks.running.is_empty()).then(|| {
                crate::i18n::UI_N_RUNNING
                    .get()
                    .replace("{n}", &tasks.running.len().to_string())
            });
            let parts: Vec<String> = running
                .into_iter()
                .chain((!tasks.finished.is_empty()).then(|| {
                    crate::i18n::UI_N_FINISHED
                        .get()
                        .replace("{n}", &tasks.finished.len().to_string())
                }))
                .chain((tasks.failed() > 0).then(|| {
                    crate::i18n::UI_N_FAILED
                        .get()
                        .replace("{n}", &tasks.failed().to_string())
                }))
                .collect();
            (!parts.is_empty()).then(|| parts.join(" \u{00B7} "))
        }
        Right::Sources => {
            let count = ws.sources.len() + chat.map_or(0, |c| c.web_links().len());
            let pinned = ws.sources.iter().filter(|source| source.pinned).count();
            Some(match pinned {
                0 => count.to_string(),
                pinned => format!("{} \u{00B7} {pinned} every time", count),
            })
        }
    }
}

/// The arbiter's tally, and the way into its window.
pub(super) fn arbiter_summary(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    use crate::pages::chat::transcript::ExchangeKind;
    let muted = cx.theme().muted_foreground;
    let (mut asked, mut allowed, mut denied) = (0, 0, 0);
    if let Some(chat) = ws.shown_chat() {
        for exchange in &chat.exchanges {
            match exchange.kind {
                ExchangeKind::Approval => asked += 1,
                ExchangeKind::Allowed => allowed += 1,
                ExchangeKind::Denied => denied += 1,
                _ => {}
            }
        }
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .small()
        .child(div().flex_1().text_color(muted).child(format!(
            "{asked} asked · {allowed} allowed · {denied} denied"
        )))
        // The module stays a light tally; the full view with the agents, the sphere and
        // the timeline is one small button away.
        .child(
            gpui_kit::component::button::Button::new("arbiter-open")
                .ghost()
                .xsmall()
                .icon(Icon::default().path(crate::ui::icons::MAXIMIZE))
                .tooltip(crate::i18n::UI_OPEN_THE_FULL_ARBITER_VIEW.get())
                .on_press(
                    "inspector.open_arbiter",
                    cx.listener(|ws, _, _, cx| {
                        if let Some(thread_id) = ws.shown.clone() {
                            ws.modal = Some(crate::modal::Modal::Arbiter { thread_id });
                        }
                        cx.notify();
                    }),
                ),
        )
}
