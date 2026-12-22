//! Tabs: threads kept open side by side, like a terminal's tabs. The shown tab's thread
//! lives in the `App` fields as before; every other tab keeps the same fields in a `Tab`
//! and trades them with the `App` to be shown or to take one of its events. Which tabs
//! are open is presentation: the client keeps their thread ids to open them again at the
//! next start, and nothing else.

mod strip;

use std::{
    collections::{HashSet, VecDeque},
    time::Instant,
};

use dusk_core::app::ArtifactStore;
use dusk_protocol::{
    thread::{Goal, JobInfo, LocalUnsent, Task, ThreadTokens},
    tools::QuestionQueue,
};

use super::{Action, Activity, App, Asked, Focus, Input, Panel, Poll, SubagentView, Transcript};

pub use strip::{PLUS, Strip, TabHit, TabTarget};

/// More tabs than this do not fit a terminal's top line with their titles readable.
pub const MAX_TABS: usize = 5;
pub const TAB_LIMIT: &str = "5 tabs is the limit \u{2014} close one first";

/// What a tab key or `/tab` asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabMove {
    New,
    Close,
    /// Close the tab at this place on the strip, once confirmed.
    CloseAt(usize),
    Next,
    Previous,
    /// The tab at this place on the strip, from 0.
    Go(usize),
}

impl TabMove {
    /// `/tab`, `/tab close`, `/tab next`, `/tab prev` or `/tab 2`.
    pub fn parse(argument: &str) -> Option<Self> {
        match argument.trim() {
            "" | "new" => Some(Self::New),
            "close" => Some(Self::Close),
            "next" => Some(Self::Next),
            "prev" | "previous" => Some(Self::Previous),
            number => match number.parse::<usize>() {
                Ok(place @ 1..) => Some(Self::Go(place - 1)),
                _ => None,
            },
        }
    }
}

/// Declares `Tab` with the per-thread fields of `App`, and the trade of the two. A field
/// of `App` that belongs to the thread on screen is listed here, or another tab's thread
/// would show it.
macro_rules! per_thread {
    ($($field:ident: $type:ty,)*) => {
        /// A tab's thread while another one shows.
        #[derive(Default)]
        pub struct Tab {
            $(pub $field: $type,)*
            /// It finished in the background and has not been looked at since.
            pub unseen: bool,
            /// Its turn failed in the background and has not been looked at since.
            pub failed: bool,
            /// Closed while its agent worked: off the strip until the work ends, or back
            /// on it when the agent asks something.
            pub closed: bool,
        }

        impl Tab {
            fn trade(&mut self, app: &mut App) {
                $(std::mem::swap(&mut self.$field, &mut app.$field);)*
            }
        }
    };
}

per_thread! {
    thread_id: Option<String>,
    temporary_next: bool,
    temporary: bool,
    mode: String,
    chat_access: Option<dusk_protocol::config::ApprovalPolicy>,
    title: Option<String>,
    transcript: Transcript,
    input: Input,
    focus: Focus,
    panel: Option<Panel>,
    activity: Activity,
    tokens: ThreadTokens,
    scroll: usize,
    drawn_size: (usize, usize),
    queued: Vec<String>,
    forked: Option<String>,
    undone: Option<String>,
    own_model: Option<super::OwnModel>,
    poll: Option<Poll>,
    questions: QuestionQueue,
    suggestion: dusk_protocol::thread::Suggestion,
    approvals: Vec<Asked>,
    local_unsent: Vec<LocalUnsent>,
    jobs: Vec<JobInfo>,
    jobs_stale: bool,
    subagents: Vec<SubagentView>,
    cleared_agents: HashSet<String>,
    tasks: Vec<Task>,
    unfolded_tasks: Vec<String>,
    task_scroll: usize,
    agent_scroll: usize,
    goal: Option<Goal>,
    pulls: Vec<dusk_protocol::project::ThreadPull>,
    turn_started_at: Option<i64>,
    chat_dir: Option<std::path::PathBuf>,
    branch: Option<dusk_protocol::project::ThreadBranch>,
    git: Option<dusk_protocol::project::GitSummary>,
    team: Option<dusk_protocol::thread::Team>,
    last_turn_duration_ms: Option<i64>,
    turn_spend: Option<dusk_protocol::thread::TurnSpend>,
    last_turn_spend: Option<dusk_protocol::thread::TurnSpend>,
    turn_running: bool,
    compacting: bool,
    sent: Vec<String>,
    sent_ids: HashSet<String>,
    recall: Option<usize>,
    recall_draft: Option<Input>,
    output_samples: VecDeque<(Instant, usize)>,
}

impl Tab {
    /// Its agent, or one it asked, is at work.
    pub fn working(&self) -> bool {
        self.activity != Activity::Idle
            || self.turn_running
            || self.compacting
            || self.subagents.iter().any(SubagentView::is_working)
    }

    /// The agent waits for an approval or an answer.
    pub fn asks(&self) -> bool {
        !self.approvals.is_empty() || self.poll.is_some()
    }

    /// See `App::holds_the_screen`.
    fn holds_the_screen(&self) -> bool {
        self.working()
            || holds(
                self.team.as_ref(),
                &self.jobs,
                self.asks() || !self.questions.is_empty(),
            )
    }
}

/// A chat's team runs or asks about its branch, a job of it runs, or it asks the user.
fn holds(team: Option<&dusk_protocol::thread::Team>, jobs: &[JobInfo], asks: bool) -> bool {
    use dusk_protocol::thread::TeamStatus;
    asks || team.is_some_and(|team| team.status == TeamStatus::Running)
        || super::work::delivery_asked(team)
        || jobs.iter().any(|job| job.running)
}

impl App {
    /// The shown thread's agent, or one it asked, is at work.
    pub fn working(&self) -> bool {
        self.is_busy() || self.turn_running || self.compacting || self.agents_at_work()
    }

    /// Any tab not on screen is at work, closed ones too.
    pub fn tabs_working(&self) -> bool {
        self.tabs.iter().any(Tab::working)
    }

    /// Something of a chat of the session goes on or waits for the user, the shown one
    /// or another tab's: a turn, its agents, a team, a job, a question, an approval or
    /// the team's delivery. The idle screen must not cover it.
    pub fn holds_the_screen(&self) -> bool {
        let asks = !self.approvals.is_empty() || self.poll.is_some() || !self.questions.is_empty();
        self.working()
            || holds(self.team.as_ref(), &self.jobs, asks)
            || self.tabs.iter().any(Tab::holds_the_screen)
    }

    /// The tabs on the strip, in order, by index into `tabs`.
    pub fn strip(&self) -> Vec<usize> {
        (0..self.tabs.len())
            .filter(|&index| !self.tabs[index].closed)
            .collect()
    }

    /// The tab that holds `thread_id` while another shows.
    pub fn tab_of(&self, thread_id: &str) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.thread_id.as_deref() == Some(thread_id))
    }

    /// Trades tab `index`'s thread with the shown one. Called in pairs: once to bring the
    /// tab's thread in, once more to put both back.
    pub fn trade_tab(&mut self, index: usize) {
        let mut tab = std::mem::take(&mut self.tabs[index]);
        tab.trade(self);
        self.tabs[index] = tab;
    }

    /// Runs `apply` with tab `index`'s thread in place of the shown one.
    pub fn in_tab<R>(&mut self, index: usize, apply: impl FnOnce(&mut App) -> R) -> R {
        self.trade_tab(index);
        let result = apply(self);
        self.trade_tab(index);
        result
    }

    /// Opens a tab for a new thread and shows it; at the limit it says so instead.
    pub fn new_tab(&mut self) -> bool {
        if !self.room_for_tab() {
            return false;
        }
        self.tabs.push(self.fresh_tab());
        self.select_tab(self.tabs.len() - 1);
        true
    }

    /// Another tab fits on the strip; when not, the status line says why.
    pub fn room_for_tab(&mut self) -> bool {
        let room = self.strip().len() < MAX_TABS;
        if !room {
            self.flash = Some(TAB_LIMIT.into());
        }
        room
    }

    /// The shown tab's place on the strip.
    pub fn shown_place(&self) -> usize {
        let strip = self.strip();
        strip
            .iter()
            .position(|&index| index == self.tab)
            .unwrap_or(0)
    }

    /// What a tab key, click or `/tab` asks for, once the limit and a working chat have
    /// had their say.
    pub fn tab_action(&mut self, step: TabMove) -> Action {
        match step {
            TabMove::Close => self.ask_close(self.shown_place()),
            TabMove::CloseAt(place) => self.ask_close(place),
            TabMove::New if !self.room_for_tab() => Action::None,
            step => Action::Tab(step),
        }
    }

    /// Closes the tab at `place`; one whose chat works asks for `y` first, as its tab
    /// is all that shows the work going on.
    fn ask_close(&mut self, place: usize) -> Action {
        let Some(&index) = self.strip().get(place) else {
            return Action::None;
        };
        let working = match index == self.tab {
            true => self.working(),
            false => self.tabs[index].working(),
        };
        if working && self.closing != Some(place) {
            self.closing = Some(place);
            self.flash = Some("this chat is working: press y to close its tab, it goes on".into());
            return Action::None;
        }
        self.closing = None;
        Action::Tab(TabMove::CloseAt(place))
    }

    /// The threads of the tabs on the strip to open again at the next start, and the
    /// place of the shown one among them. New and temporary chats leave nothing to open.
    pub fn saved_tabs(&self) -> (Vec<String>, usize) {
        let mut threads = Vec::new();
        let mut shown = 0;
        for index in self.strip() {
            let (thread_id, temporary) = match index == self.tab {
                true => (&self.thread_id, self.temporary),
                false => (&self.tabs[index].thread_id, self.tabs[index].temporary),
            };
            let Some(thread_id) = thread_id.as_ref().filter(|_| !temporary) else {
                continue;
            };
            if index == self.tab {
                shown = threads.len();
            }
            threads.push(thread_id.clone());
        }
        (threads, shown)
    }

    /// Tab `index`, not the shown one, lost its chat to the archive: it starts a new
    /// chat and says why, as the shown tab does.
    pub fn empty_tab(&mut self, index: usize, why: &str) {
        let mut tab = self.fresh_tab();
        tab.closed = self.tabs[index].closed;
        tab.transcript.notice(why, super::Tone::Info);
        self.tabs[index] = tab;
    }

    /// A tab for a new thread, its pictures read from the core's store.
    fn fresh_tab(&self) -> Tab {
        let mut tab = Tab {
            mode: self.status.mode.clone(),
            ..Tab::default()
        };
        let store = ArtifactStore::new(self.status.artifacts_dir.clone());
        tab.transcript.set_artifact_store(store);
        tab
    }

    pub fn step_tab(&mut self, forward: bool) {
        let strip = self.strip();
        let Some(at) = strip.iter().position(|&index| index == self.tab) else {
            return;
        };
        let next = match forward {
            true => (at + 1) % strip.len(),
            false => (at + strip.len() - 1) % strip.len(),
        };
        self.select_tab(strip[next]);
    }

    /// Shows the tab at `place` on the strip.
    pub fn go_tab(&mut self, place: usize) {
        match self.strip().get(place) {
            Some(&index) => self.select_tab(index),
            None => self.flash = Some(format!("no tab {}", place + 1)),
        }
    }

    pub fn select_tab(&mut self, index: usize) {
        if index == self.tab || self.tabs.get(index).is_none_or(|tab| tab.closed) {
            return;
        }
        self.trade_tab(self.tab);
        self.show_tab(index);
    }

    /// Closes the shown tab, keeping its thread off the strip while `keep`; the last tab
    /// gives way to a new thread. False when there is nothing to close.
    pub fn close_tab(&mut self, keep: bool) -> bool {
        let strip = self.strip();
        let at = strip.iter().position(|&index| index == self.tab);
        let neighbour = at.and_then(|at| {
            strip
                .get(at + 1)
                .or(at.checked_sub(1).and_then(|before| strip.get(before)))
        });
        if neighbour.is_none() && self.thread_id.is_none() {
            self.flash = Some("a new thread is all this tab holds".into());
            return false;
        }
        let closing = self.tab;
        self.trade_tab(closing);
        let mut neighbour = neighbour.copied();
        if keep {
            self.tabs[closing].closed = true;
        } else {
            self.tabs.remove(closing);
            neighbour = neighbour.map(|index| index - usize::from(index > closing));
        }
        let index = neighbour.unwrap_or_else(|| {
            self.tabs.push(self.fresh_tab());
            self.tabs.len() - 1
        });
        self.show_tab(index);
        true
    }

    /// Drops the closed tabs whose work has ended; their threads are for the session to
    /// close.
    pub fn forget_closed(&mut self) -> Vec<String> {
        let mut gone = Vec::new();
        let mut index = 0;
        while index < self.tabs.len() {
            let tab = &self.tabs[index];
            if index == self.tab || !tab.closed || tab.working() || tab.asks() {
                index += 1;
                continue;
            }
            gone.extend(self.tabs.remove(index).thread_id);
            if index < self.tab {
                self.tab -= 1;
            }
        }
        gone
    }

    /// Brings in tab `index`, whose slot holds the hollow the shown one left.
    fn show_tab(&mut self, index: usize) {
        self.trade_tab(index);
        self.tab = index;
        self.tabs[index].unseen = false;
        self.tabs[index].failed = false;
        self.tabs[index].closed = false;
        self.closing = None;
        self.jobs_stale = true;
        // Its folder, git line and team came with it; git and the plan are read again
        // for it at once.
        self.git_stale = true;
        self.plan = None;
        self.overview_stale = true;
        // What the last frame drew belongs to the thread shown before.
        self.layout = None;
        self.tail_text.clear();
        self.entry_lines.clear();
        self.drawn_top = 0;
        self.transcript_hits.clear();
        self.button_hits.clear();
        self.previews.clear();
        self.hover = None;
        self.selection = None;
        self.command_popup = None;
        self.paths = None;
    }
}

#[cfg(test)]
pub(crate) mod tests;
