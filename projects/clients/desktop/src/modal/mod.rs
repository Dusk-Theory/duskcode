//! What opens over the window: the chat search, the project form, the file viewer and
//! the source reader.
//! One at a time; a click on the dimmed backdrop or the close button shuts it.

mod arbiter;
mod chat_menu;
pub mod detail;
mod layer;
mod message_actions;
mod project;
mod search;
mod subagents;
mod viewers;
mod whats_new;
use layer::{layer, shade};
use message_actions::{delete_message, rollback};

use crate::ui::Reported;
use subagents::{agent_chat, agents, task_card, team};
use viewers::picture;
pub use viewers::source;
pub use viewers::viewer;

use crate::ui::elevation::{Elevation, Level};
use crate::ui::{Type, motion};
use std::path::PathBuf;

use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
        input::{InputState, TextareaState},
    },
    prelude::FluentBuilder,
    *,
};

use crate::workspace::Workspace;

pub use agent_chat::AgentList;
pub use agents::StepCounts;
pub use chat_menu::{FADE, render as chat_menu};

use crate::pages::customize::plugins::workshop::detail as listing;
use crate::ui::controls::{Fit, Height};
pub use viewer::ViewerContent;

pub enum Modal {
    Search,
    /// The list the interface is chosen from.
    Interface,
    /// The settings' card that connects a provider, opened from the model menu.
    ConnectProvider,
    Project(ProjectForm),
    Viewer {
        path: PathBuf,
        content: ViewerContent,
    },
    Detail(detail::Detail),
    Quote(SharedString),
    /// A source of the shown chat, opened from the side panel to read.
    Source(source::SourceView),
    DeleteFile {
        path: PathBuf,
    },
    /// Every artifact a tab shows, deleted at once after a yes.
    DeleteFiles {
        paths: Vec<PathBuf>,
    },
    AgentChat {
        agent: String,
        name: String,
    },
    /// The arbiter of one chat; another chat shown meanwhile does not change it.
    Arbiter {
        thread_id: String,
    },
    /// The chat's subagents by role.
    Agents {
        thread_id: String,
    },
    Rename {
        thread_id: String,
        title: Entity<InputState>,
    },
    Delete {
        thread_id: String,
        title: String,
    },
    /// Deleting several entries of the archive for good; asks first.
    DeleteArchived {
        entries: Vec<crate::pages::archive::Entry>,
        /// Each project among them, by name, with what its removal takes and keeps.
        removals: Vec<(String, dusk_protocol::project::ProjectRemoval)>,
    },
    /// Archiving a chat or a project in which something runs; asks first, saying what
    /// stops.
    Archive {
        entry: crate::pages::archive::Entry,
        name: String,
        effect: dusk_protocol::project::ArchiveEffect,
    },
    /// Deleting a project with its chats; asks first, saying what goes.
    RemoveProject {
        id: String,
        removal: dusk_protocol::project::ProjectRemoval,
    },
    /// What the update brought, once after it; `from` is the version left behind.
    WhatsNew {
        from: Option<String>,
    },
    /// A picture over the whole window, to zoom and move; a click beside it closes it.
    Picture {
        image: ImageSource,
        /// Its pixel size, when its bytes were at hand.
        size: Option<(u32, u32)>,
        view: picture::PictureView,
    },
    /// A speech button was pressed with no server connected for it.
    VoiceMissing {
        speech: crate::pages::settings::ai::voice::Speech,
    },
    /// Making or changing a scheduled task.
    Schedule(crate::pages::schedules::editor::Editor),
    /// Removing duskcode from the machine, in steps.
    Uninstall(crate::pages::settings::uninstall::Uninstall),
    /// Forgetting every connected provider, after a yes.
    RemoveProviders,
    /// A push or a discard of the review page, after a yes.
    Git(crate::pages::review::GitConfirm),
    /// Installing or removing a plugin of the store, after a yes.
    Workshop(crate::pages::customize::plugins::Confirm),
    /// A listing of the Workshop as a store page, by its source and name.
    Listing {
        source: String,
        name: String,
    },
    /// A plugin's part that opens as a window.
    Plugin(crate::plugins::Key),
    /// A task of the shown chat's plan, opened from its row.
    TaskCard {
        task_id: String,
    },
    /// Deleting a plan of the shown chat, or its old ones; asks first.
    DeletePlan(crate::columns::inspector::plan::PlanDelete),
    /// Stopping the shown chat's team; asks first.
    StopTeam {
        thread_id: String,
    },
    /// How many members of the shown chat's running team work at once, being changed.
    TeamAtOnce(team::AtOnceForm),
    /// Going back to a message of the chat erases it and all after it; asks first.
    DeleteMessage {
        thread_id: String,
        message_id: String,
    },
    Rollback {
        thread_id: String,
        sequence: u64,
        /// The item the view is cut at.
        at: usize,
        text: String,
    },
}

/// The form that adds a project, or changes the one with `id`.
pub struct ProjectForm {
    error: Option<String>,
    saving: bool,
    pub id: Option<String>,
    pub name: Entity<InputState>,
    pub description: Entity<TextareaState>,
    pub dir: Entity<InputState>,
    /// The names of the project's variables; their values stay in the core.
    pub env: Vec<String>,
    pub env_name: Entity<InputState>,
    pub env_value: Entity<InputState>,
}

/// The window over the page, its shade, and for a moment after it closed the two of them
/// leaving: the shade always, the window itself where `close_modal` kept it.
pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Option<Div> {
    if ws.modal.is_some() {
        // A window opened while the last one was leaving takes its place at once.
        ws.modal_leaving = None;
    }
    let shown = motion::linger(
        "modal",
        ws.modal.is_some().then_some(()),
        (motion::OPEN_WINDOW, motion::CLOSE_WINDOW),
        window,
        cx,
    );
    let Some(shown) = shown else {
        ws.modal_leaving = None;
        return None;
    };
    if !shown.leaving {
        return layer(ws, &shown, window, cx);
    }
    let Some(kept) = ws.modal_leaving.take() else {
        return Some(div().absolute().inset_0().child(shade(shown.t)));
    };
    // Drawn as if it were open, for this call only: to the rest of the program it is
    // closed, and `layer` gives a leaving window nothing that can be pressed.
    ws.modal = Some(kept);
    let drawn = layer(ws, &shown, window, cx);
    ws.modal_leaving = ws.modal.take();
    drawn
}

/// The dimmed page behind a window, as much of it as the window is there.
impl Workspace {
    pub fn close_modal_from_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.modal, Some(Modal::Quote(_))) {
            self.composer
                .update(cx, |input, cx| input.focus(window, cx));
        }
        if matches!(
            self.modal,
            Some(Modal::Agents { .. } | Modal::AgentChat { .. })
        ) {
            self.agents_trigger_focus.focus(window, cx);
        }
        self.close_modal(cx);
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        // The app is taking itself away; its last word stays until it closes.
        if self.uninstall_busy() {
            return;
        }
        // A plugin's window that closes tells its plugin.
        if let Some(Modal::Plugin(key)) = &self.modal {
            let key = key.clone();
            self.close_plugin_part(key, cx);
        }
        // The next connection starts from the kinds again.
        if matches!(self.modal, Some(Modal::ConnectProvider)) {
            self.providers_page.forget_connected();
        }
        self.drop_modal();
        self.team_unpick(cx);
        cx.notify();
    }

    /// Takes the window off the page and nothing more. It is kept to be drawn while it
    /// leaves (see `render`), but for a plugin's window, whose view goes with it, and a
    /// picture, which has the whole window and no panel to see off.
    pub fn drop_modal(&mut self) {
        // The models list of a scheduled task goes with its window.
        if self.picker == Some(crate::workspace::Picker::Schedule) {
            self.picker = None;
        }
        match self.modal.take() {
            Some(Modal::Plugin(_) | Modal::Picture { .. }) | None => {}
            kept => self.modal_leaving = kept,
        }
    }
}
