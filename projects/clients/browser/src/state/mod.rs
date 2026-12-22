//! What the whole page knows: the connection, the status, the lists in the sidebar and the
//! chats that are open, as signals the views read. Everything here comes from the core.

mod chats;
mod connection;
mod drafts;
mod forks;
mod sidebar;

use crate::{
    chat::data::ChatData,
    link::Conn,
    pages::{customize::Tab, settings::Page},
    ui::theme,
};
use dusk_protocol::{
    client::Status,
    config::ApprovalPolicy,
    project::{Project, RepositoryStatus},
    thread::Thread,
};
use leptos::{prelude::*, task::spawn_local};
use std::collections::HashMap;

pub type Chat = RwSignal<ChatData>;

#[derive(Clone, PartialEq)]
pub enum View {
    /// A chat; none is a draft whose thread is made with its first message.
    Chat(Option<String>),
    Settings(Page),
    Customize(Tab),
    Artifacts,
    Schedules,
    Project(String),
    /// The chats and projects put away.
    Archive,
}

/// A message over the page for a few seconds: an error, or news that something worked.
#[derive(Clone, PartialEq)]
pub struct Toast {
    pub text: String,
    pub error: bool,
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub conn: RwSignal<Conn>,
    pub status: RwSignal<Option<Status>>,
    pub threads: RwSignal<Vec<Thread>>,
    pub projects: RwSignal<Vec<Project>>,
    /// What is in the archive; its chats are shown to read only.
    pub archive: RwSignal<dusk_protocol::project::Archive>,
    pub chats: RwSignal<HashMap<String, Chat>>,
    pub view: RwSignal<View>,
    navigation: RwSignal<u64>,
    pub draft_generation: RwSignal<u64>,
    /// The project a draft chat starts in and the sidebar highlights.
    pub project: RwSignal<Option<String>>,
    /// The chat about to start is a temporary one: kept in memory, gone with the core.
    pub temporary_next: RwSignal<bool>,
    /// The access mode picked for the chat about to start; none keeps the default. It
    /// goes to the core with the first message and is dropped for each new chat.
    pub mode_next: RwSignal<Option<String>>,
    pub access_next: RwSignal<Option<ApprovalPolicy>>,
    /// The plan asked back from the chat's menu while Main mode hides it; a mode switch
    /// clears it.
    pub plan_reopened: RwSignal<bool>,
    /// Unsent messages by chat, none for the draft chat; in memory only.
    drafts: StoredValue<HashMap<Option<String>, crate::chat::Draft>>,
    pub dictations: RwSignal<HashMap<Option<String>, Vec<String>>>,
    pub pending_pictures: RwSignal<HashMap<Option<String>, Vec<crate::chat::Picture>>>,
    pub toast: RwSignal<Option<Toast>>,
    pub theme: RwSignal<String>,
    /// A subagent chat shown in a window over the page: its parent chat and thread.
    pub subagent: RwSignal<Option<(String, String)>>,
    /// Whether an answer is being read aloud.
    pub speaking: RwSignal<bool>,
    /// The last repository status the core sent, and the project it is of.
    pub repository: RwSignal<Option<(String, RepositoryStatus)>>,
    /// The tab the chat's right column shows; a run's card in the chat opens its own.
    pub inspector_tab: RwSignal<crate::chat::inspector::Tab>,
    /// Counts the asks to show the right column, so a narrow page opens its drawer.
    pub inspector_asked: RwSignal<u64>,
    /// The chat whose model button opened the model page: the page chooses for it and
    /// for new chats. None for the draft chat or the settings opened on their own.
    pub model_chat: RwSignal<Option<String>>,
    /// What is typed in the settings search; kept while a hit opens another page.
    pub settings_revision: RwSignal<u64>,
    pub settings_query: RwSignal<String>,
    /// The settings row a search hit opened; it outlives the page, which is drawn anew.
    pub settings_focus: RwSignal<Option<dusk_protocol::config::SettingRow>>,
    /// What the Workshop of plugins opens searched for, such as a plugin saved providers
    /// wait for; taken by the Workshop as it opens.
    pub workshop_query: RwSignal<Option<String>>,
}

thread_local! {
    static APP: std::cell::Cell<Option<AppState>> = const { std::cell::Cell::new(None) };
}

/// The page's state. Kept apart from the component tree, so a handler can read it
/// wherever it runs.
pub fn state() -> AppState {
    APP.with(|app| app.get())
        .expect("the shell installs the state first")
}

impl AppState {
    /// The Workshop of plugins, searched for `plugin` when one is named.
    pub fn open_workshop(self, plugin: Option<String>) {
        self.workshop_query.set(Some(plugin.unwrap_or_default()));
        self.show(View::Customize(crate::pages::customize::Tab::Plugins));
    }
}

pub fn install(app: AppState) {
    APP.with(|slot| slot.set(Some(app)));
}

impl AppState {
    pub fn new() -> Self {
        Self {
            conn: RwSignal::new(Conn::Connecting),
            status: RwSignal::new(None),
            threads: RwSignal::new(Vec::new()),
            projects: RwSignal::new(Vec::new()),
            archive: RwSignal::new(Default::default()),
            chats: RwSignal::new(HashMap::new()),
            view: RwSignal::new(
                crate::pages::settings::address::view().unwrap_or(View::Chat(None)),
            ),
            navigation: RwSignal::new(0),
            draft_generation: RwSignal::new(0),
            project: RwSignal::new(None),
            temporary_next: RwSignal::new(false),
            mode_next: RwSignal::new(None),
            access_next: RwSignal::new(None),
            plan_reopened: RwSignal::new(false),
            drafts: StoredValue::new(HashMap::new()),
            dictations: RwSignal::new(HashMap::new()),
            pending_pictures: RwSignal::new(HashMap::new()),
            toast: RwSignal::new(None),
            theme: RwSignal::new(theme::stored()),
            subagent: RwSignal::new(None),
            speaking: RwSignal::new(false),
            repository: RwSignal::new(None),
            inspector_tab: RwSignal::new(crate::chat::inspector::Tab::Tasks),
            inspector_asked: RwSignal::new(0),
            model_chat: RwSignal::new(None),
            settings_revision: RwSignal::new(0),
            settings_query: RwSignal::new(String::new()),
            workshop_query: RwSignal::new(None),
            settings_focus: RwSignal::new(None),
        }
    }

    /// Shows `tab` in the chat's right column, opening its drawer on a narrow page.
    /// Main mode works without a plan, so the plan strip steps aside there until the
    /// chat's menu asks it back.
    pub fn plan_hidden(self) -> bool {
        let main = self.status.with(|s| {
            s.as_ref()
                .is_some_and(|s| s.mode.eq_ignore_ascii_case("main"))
        });
        main && !self.plan_reopened.get()
    }

    pub fn show_inspector(self, tab: crate::chat::inspector::Tab) {
        self.inspector_tab.set(tab);
        self.inspector_asked.update(|asked| *asked += 1);
    }

    /// Shows an error over the page for a few seconds.
    pub fn fail(self, message: impl Into<String>) {
        self.show_toast(message.into(), true);
    }

    /// Shows that something worked, for a few seconds.
    pub fn tell(self, message: impl Into<String>) {
        self.show_toast(message.into(), false);
    }

    fn show_toast(self, text: String, error: bool) {
        let toast = Toast { text, error };
        self.toast.set(Some(toast.clone()));
        spawn_local(async move {
            crate::ui::sleep(8000).await;
            // Only its own message goes away; a newer one stays its full time.
            self.toast.update(|now| {
                if now.as_ref() == Some(&toast) {
                    *now = None;
                }
            });
        });
    }

    pub fn chat(self, thread_id: &str) -> Option<Chat> {
        self.chats
            .with_untracked(|chats| chats.get(thread_id).copied())
    }

    /// Selecting a page supersedes pending navigation requests.
    pub fn show(self, view: View) {
        self.navigation.update(|n| *n = n.wrapping_add(1));
        crate::pages::settings::address::write(&view);
        self.view.set(view);
    }

    /// The folder a thread works in: its project's, or the workspace root.
    fn cwd_of(self, thread_id: &str) -> String {
        let project = self.threads.with_untracked(|threads| {
            threads
                .iter()
                .find(|t| t.id == thread_id)
                .and_then(|t| t.project.clone())
        });
        project.unwrap_or_else(|| self.workspace_dir())
    }

    pub fn workspace_dir(self) -> String {
        self.status.with_untracked(|status| {
            status
                .as_ref()
                .map(|s| s.workspace_dir.display().to_string())
                .unwrap_or_default()
        })
    }

    pub fn project_by_id(self, id: &str) -> Option<Project> {
        self.projects
            .with_untracked(|projects| projects.iter().find(|p| p.id == id).cloned())
    }
}
