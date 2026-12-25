//! The plan in waves, as the chat's plan card and the right column's Team screen both
//! draw it: a row a wave (its name, done of all, a small square a task), unfolding to its
//! tasks, and a task to who holds it, its last note and what can be done about it. The
//! waves come from the shared client crate (`team_layout::waves`); only the folds are the window's.

use crate::ui::Reported;
use std::{collections::HashMap, time::Instant};

use dusk_client_ui::team_layout;
use dusk_protocol::thread::{
    GoalCheck, RunMark, Subagent, Task, TaskBranch, TaskDuty, TaskStatus, duration_words,
    role_name, short_model,
};
use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    pages::chat::activity,
    ui::{
        Type, avatar,
        controls::{Fit, Height},
        looping::Loop,
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

mod progress;
mod task;
pub use progress::{breathe, mark_square, squares, summary};

pub use task::{branch_chip, branch_chip_as};
use task::{details, mark};

/// What Retry does, on hover wherever it is offered.
pub const RETRY_TIP: &str =
    "Run it again as it is now, its later tasks with it; a team that ended starts again";

/// A task's square.
const SQUARE: f32 = 9.;
/// How long a square of a task that just came takes to fade in.
pub const ARRIVE: std::time::Duration = std::time::Duration::from_millis(220);
/// One breath of what runs, as the mockup's.
const BREATH: std::time::Duration = std::time::Duration::from_millis(1800);

/// What is unfolded, for one chat; another chat's folds read as the defaults.
#[derive(Default)]
pub struct Folds {
    chat: Option<String>,
    /// Waves the user opened or closed, by index; the rest follow the default.
    waves: HashMap<usize, bool>,
    /// The task whose details show.
    task: Option<String>,
}

/// Where a view keeps its folds, so one widget serves two places.
pub type FoldsOf = fn(&mut Workspace) -> &mut Folds;

impl Folds {
    fn of(&self, chat: &str) -> Option<&Self> {
        (self.chat.as_deref() == Some(chat)).then_some(self)
    }

    fn mine(&mut self, chat: &str) -> &mut Self {
        if self.chat.as_deref() != Some(chat) {
            *self = Self {
                chat: Some(chat.to_owned()),
                ..Self::default()
            };
        }
        self
    }

    /// A wave is open when the user opened it, or when it is the one in work.
    fn wave_open(&self, chat: &str, wave: usize, current: Option<usize>) -> bool {
        let chosen = self.of(chat).and_then(|folds| folds.waves.get(&wave));
        chosen.copied().unwrap_or(Some(wave) == current)
    }

    fn task_open(&self, chat: &str, task_id: &str) -> bool {
        self.of(chat)
            .is_some_and(|folds| folds.task.as_deref() == Some(task_id))
    }

    /// Unfolds `task` and its wave, as a click on what needs the user does.
    pub fn show_task(&mut self, chat: &str, wave: usize, task_id: &str) {
        let folds = self.mine(chat);
        folds.waves.insert(wave, true);
        folds.task = Some(task_id.to_owned());
    }
}

/// The wave in work: the first that holds a task not done or skipped, as the core gives
/// out one wave at a time.
fn current(tasks: &[Task], waves: &[Vec<usize>]) -> Option<usize> {
    waves
        .iter()
        .position(|wave| wave.iter().any(|&at| !tasks[at].finished()))
}

/// Its review waits for the user's confirmation.
pub fn for_user(task: &Task) -> bool {
    task.status == TaskStatus::Review && task.gate == Some(GoalCheck::UserConfirmation)
}

/// The waves of the shown chat's plan. `key` keeps two views' element IDs apart, `inset`
/// is where a wave's name starts, so the rows line up with the view around them.
pub struct View<'a> {
    pub key: &'static str,
    pub folds: &'a Folds,
    pub of: FoldsOf,
    pub came: Option<&'a HashMap<String, Instant>>,
    pub inset: f32,
    /// A hairline between waves, where the view has no other rhythm to part them.
    pub lines: bool,
}

pub fn render(ws: &Workspace, view: View, cx: &mut Context<Workspace>) -> Div {
    let Some((chat_id, chat)) = ws.shown.as_deref().zip(ws.shown_chat()) else {
        return div();
    };
    let tasks = chat.tasks.as_slice();
    let waves = team_layout::waves(tasks);
    let now = current(tasks, &waves);
    let mut list = div().flex().flex_col();
    for (index, wave) in waves.iter().enumerate() {
        let open = view.folds.wave_open(chat_id, index, now);
        list = list.child(wave_block(
            chat_id,
            tasks,
            &chat.agents,
            index,
            wave,
            open,
            &view,
            cx,
        ));
    }
    list
}

#[allow(clippy::too_many_arguments)]
fn wave_block(
    chat_id: &str,
    tasks: &[Task],
    agents: &std::collections::BTreeMap<String, Subagent>,
    index: usize,
    wave: &[usize],
    open: bool,
    view: &View,
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let (muted, hover) = (theme.muted_foreground, theme.list_hover);
    let line = theme.foreground.opacity(0.05);
    let done = wave
        .iter()
        .filter(|&&at| tasks[at].status == TaskStatus::Done)
        .count();
    // The critic stands alone past the last wave: it is the check, not a wave of work.
    let name = match wave.iter().all(|&at| tasks[at].duty == TaskDuty::Critic) {
        true => "Check".to_owned(),
        false => format!("Wave {}", index + 1),
    };
    let (of, chat) = (view.of, chat_id.to_owned());
    let head = div()
        .id(SharedString::from(format!("{}-wave-{index}", view.key)))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(28.))
        .pl(px(view.inset - 24.))
        .pr(px(view.inset - 12.))
        .rounded(px(crate::ui::radius::S))
        .cursor_pointer()
        .focusable_row(cx)
        .hover(move |head| head.bg(hover))
        .child(widgets::icon(
            if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            },
            muted,
        ))
        .child(
            div()
                .flex_1()
                .small()
                .text_color(theme.foreground.opacity(0.8))
                .child(name),
        )
        .child(
            div()
                .meta()
                .text_color(muted)
                .child(format!("{done}/{}", wave.len())),
        )
        .on_press(
            "team.fold_wave",
            cx.listener(move |ws, _, _, cx| {
                // The click flips what shows now, whatever made it show.
                of(ws).mine(&chat).waves.insert(index, !open);
                cx.notify();
            }),
        );
    let dots = div()
        .pl(px(view.inset))
        .pr(px(view.inset - 12.))
        .pt_1()
        .pb_2()
        .child(squares(tasks, wave, view.came, cx));
    let mut block = div()
        .flex()
        .flex_col()
        .when(view.lines && index > 0, |block| {
            block.mt_1().pt_1().border_t_1().border_color(line)
        })
        .child(head)
        .child(dots);
    if open {
        let mut rows = div().flex().flex_col().pb_2();
        for &at in wave {
            rows = rows.child(task_block(chat_id, tasks, at, agents, view, cx));
        }
        block = block.child(widgets::unfold(
            SharedString::from(format!("{}-wave-body-{index}", view.key)),
            rows,
        ));
    }
    block
}

/// The run of the member that holds `task` last: when it started and ended.
pub fn run_of<'a>(
    task: &Task,
    agents: &'a std::collections::BTreeMap<String, Subagent>,
) -> Option<&'a Subagent> {
    agents
        .values()
        .filter(|agent| agent.task_id.as_deref() == Some(task.task_id.as_str()))
        .max_by_key(|agent| agent.started_at)
}

fn task_block(
    chat_id: &str,
    tasks: &[Task],
    at: usize,
    agents: &std::collections::BTreeMap<String, Subagent>,
    view: &View,
    cx: &mut Context<Workspace>,
) -> Div {
    let task = &tasks[at];
    let theme = cx.theme();
    let (muted, hover) = (theme.muted_foreground, theme.list_hover);
    let open = view.folds.task_open(chat_id, &task.task_id);
    let run = run_of(task, agents);
    let review = task.review_word(tasks);
    // A tone as a word: on a light theme the bare tone can sit under 3:1 on its page, so
    // it is mixed into the text as the chips of a message have it; a dark theme keeps it.
    let (foreground, light) = (theme.foreground, !theme.mode.is_dark());
    let word = move |tone: Hsla| {
        if light {
            foreground.blend(tone.opacity(0.65))
        } else {
            tone
        }
    };
    // Only what needs a look carries a word, in its colour; the rest a time or nothing.
    // A task the lead gave up says so, quietly; a review in work or asking for a fix
    // shows as a chip beside the task it checks.
    let right = match task.status {
        _ if task.skipped => Some(("skipped".to_owned(), muted)),
        TaskStatus::Failed => Some(("failed".to_owned(), word(theme.danger))),
        TaskStatus::Blocked => Some(("blocked".to_owned(), word(theme.warning))),
        _ if for_user(task) => Some(("confirm".to_owned(), word(theme.primary))),
        _ => None,
    };
    let chip = review.filter(|_| right.is_none()).map(|said| {
        let color = match said.starts_with("reviewed") {
            true => muted,
            false if said.starts_with("reviewing") => theme.primary,
            false => theme.warning,
        };
        let text = if color == muted { muted } else { word(color) };
        div()
            .flex_none()
            .px_1p5()
            .rounded_sm()
            .bg(color.opacity(0.12))
            .text_color(text)
            .meta()
            .child(said)
    });
    let branch = task
        .branch
        .as_ref()
        .map(|branch| branch_chip(view.key, &task.task_id, branch, cx));
    let right = match right {
        Some((word, color)) => Some(div().text_color(color).child(word)),
        None => match task.status {
            TaskStatus::Running => Some(
                div()
                    .text_color(theme.foreground.opacity(0.8))
                    .child(crate::i18n::UI_RUNNING.get()),
            ),
            // A run with no length known says nothing rather than "0s".
            TaskStatus::Done => run
                .and_then(|run| run.ended_at.map(|end| end - run.started_at))
                .filter(|&took| took > 0)
                .map(|took| div().text_color(muted).child(duration_words(took))),
            _ => None,
        },
    };
    let (of, chat, id) = (view.of, chat_id.to_owned(), task.task_id.clone());
    let row = div()
        .id(SharedString::from(format!(
            "{}-task-{}",
            view.key, task.task_id
        )))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(28.))
        .ml(px(view.inset - 26.))
        .mr(px(view.inset - 20.))
        .px_2()
        .rounded(px(crate::ui::radius::S))
        .cursor_pointer()
        .focusable_row(cx)
        .hover(move |row| row.bg(hover))
        .child(mark(task.status, cx))
        .child(
            div()
                .flex_1()
                // In a narrow card the word on the right gives way first.
                .min_w(px(40.))
                .small()
                .truncate()
                .text_color(match task.status {
                    _ if task.skipped => muted,
                    TaskStatus::Done => muted,
                    _ => theme.foreground.opacity(0.85),
                })
                .when(task.skipped, |title| title.line_through())
                .child(task.title()),
        )
        .children(chip)
        .children(branch)
        .children(right.map(|right| right.min_w_0().truncate().meta()))
        .on_press(
            "team.fold_task",
            cx.listener(move |ws, _, _, cx| {
                let folds = of(ws).mine(&chat);
                folds.task = match folds.task.as_deref() == Some(id.as_str()) {
                    true => None,
                    false => Some(id.clone()),
                };
                cx.notify();
            }),
        );
    let block = div().flex().flex_col().child(row);
    if !open {
        return block;
    }
    block.child(widgets::unfold(
        SharedString::from(format!("{}-task-body-{}", view.key, task.task_id)),
        details(task, run, view, cx),
    ))
}

/// A member's face: the first letter of its name on a disc of the colour its name picks.
pub fn face(name: &str, size: f32, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(avatar::tone(avatar::shade(name), cx).opacity(0.85))
        .text_color(theme.background)
        .text_size(px(size * 0.52))
        .font_weight(FontWeight::BOLD)
        .child(avatar::letter(name))
}

/// The wave a task is in, for unfolding it from elsewhere.
pub fn wave_of(tasks: &[Task], task_id: &str) -> Option<usize> {
    let at = tasks.iter().position(|task| task.task_id == task_id)?;
    team_layout::waves(tasks)
        .iter()
        .position(|wave| wave.contains(&at))
}

/// How long a member has run its task: "6m", "now".
pub fn running_for(run: &Subagent) -> String {
    dusk_protocol::thread::age_words(dusk_protocol::system::now_ms() - run.started_at)
}
