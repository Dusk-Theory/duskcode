//! Session attachment, reconnect and incoming core events.

use super::AppState;
use crate::{
    api,
    chat::data::ChatData,
    link::{self, Conn, Handlers},
};
use dusk_protocol::{client::Event, thread::ThreadEvent};
use leptos::{prelude::*, task::spawn_local};

impl AppState {
    /// Opens the stream to the core and keeps the lists fresh.
    /// `signed_out` runs when the stream keeps failing because the session is gone, as
    /// after the server restarted.
    pub fn connect(self, signed_out: impl Fn() + 'static) {
        let signed_out = std::rc::Rc::new(signed_out);
        link::connect(Handlers {
            on_event: Box::new(move |event| self.on_event(event)),
            on_status: Box::new(move |status| {
                // A plan asked back in Main mode hides again on the next switch to it.
                let moved = self
                    .status
                    .with_untracked(|was| was.as_ref().is_some_and(|was| was.mode != status.mode));
                if moved {
                    self.plan_reopened.set(false);
                }
                // What this start of the core has to say once: on the first status only.
                if self.status.with_untracked(Option::is_none) {
                    for notice in &status.notices {
                        self.tell(notice.clone());
                    }
                }
                self.status.set(Some(status));
            }),
            on_conn: Box::new(move |conn| {
                self.conn.set(conn);
                match conn {
                    Conn::Online => self.after_connect(),
                    Conn::Lost => {
                        let signed_out = std::rc::Rc::clone(&signed_out);
                        spawn_local(async move {
                            if !crate::auth::is_signed_in().await {
                                signed_out();
                            }
                        });
                    }
                    Conn::Connecting => {}
                }
            }),
        });
    }

    fn after_connect(self) {
        self.refresh();
        // A stream that broke took its open threads with it; join them again.
        let open: Vec<String> = self
            .chats
            .with_untracked(|chats| chats.keys().cloned().collect());
        for thread_id in open {
            // An archived chat on the page is read, never opened.
            if self.reads_archived(&thread_id) {
                continue;
            }
            spawn_local(async move {
                let cwd = self.cwd_of(&thread_id);
                if let Some(chat) = self.chat(&thread_id) {
                    chat.update(ChatData::reopening);
                }
                if api::resume(&thread_id, cwd).await.is_ok()
                    && let Ok(history) = api::messages(&thread_id).await
                    && let Some(chat) = self.chat(&thread_id)
                {
                    chat.update(|data| data.reloaded(&history));
                }
            });
        }
    }

    fn on_event(self, event: Event) {
        match event {
            Event::Thread { thread_id, event } => {
                let listed = self
                    .threads
                    .with_untracked(|threads| threads.iter().any(|t| t.id == thread_id));
                let renamed = matches!(*event, ThreadEvent::TitleChanged { .. });
                if let ThreadEvent::Unread(unread) = *event {
                    crate::chat::seen::heard(self, &thread_id, unread);
                }
                if let ThreadEvent::Pulls(pulls) = &*event {
                    self.threads.update(|threads| {
                        if let Some(thread) = threads.iter_mut().find(|t| t.id == thread_id) {
                            thread.pulls = pulls.clone();
                        }
                    });
                }
                if let ThreadEvent::Branch(branch) = &*event {
                    self.threads.update(|threads| {
                        if let Some(thread) = threads.iter_mut().find(|t| t.id == thread_id) {
                            thread.branch = branch.clone();
                        }
                    });
                }
                // /fork wrote its summary: the new chat starts from it.
                if let ThreadEvent::Forked { summary } = &*event {
                    self.fork(thread_id.clone(), summary.clone());
                }
                match self.chat(&thread_id) {
                    // Streamed text is told to its item alone; the rest to the whole chat.
                    Some(chat) => {
                        let applied = chat.try_update_untracked(|data| data.apply(*event));
                        let told = applied.is_some_and(|applied| {
                            chat.with_untracked(|data| data.told(&applied))
                        });
                        if !told {
                            chat.notify();
                        }
                    }
                    None if !listed => self.refresh(),
                    None => {}
                }
                if renamed {
                    self.refresh();
                }
            }
            // A terminal is the desktop window's; the core never sends one to a browser.
            // Terminals and plugin parts are drawn by the desktop app only.
            Event::Terminal { .. }
            | Event::TerminalClosed { .. }
            | Event::TerminalOpened { .. }
            | Event::PluginView { .. }
            | Event::PluginFrame { .. }
            | Event::PluginNotice { .. }
            // A describe run is shown by the Project Graph plugin, in the desktop app.
            | Event::GraphRun(_)
            // The page notices the closing socket itself.
            | Event::CoreStopping { .. }
            // The project page reads the repository when it opens.
            | Event::GitChanged { .. } => {}
            // Something went into the archive or out of it, here or in another client.
            Event::MessageDeleted{thread_id,message_id}=>{
 if let Some(chat)=self.chat(&thread_id){chat.update(|data|{data.log.delete_message(&message_id);data.suggestion.clear();});}
 self.refresh();
 }
 Event::SettingsChanged=>self.settings_revision.update(|v|*v=v.wrapping_add(1)),
            Event::ArchiveChanged { .. } => self.refresh(),
            Event::RepositoryStatus { project_id, status } => {
                self.repository.set(Some((project_id, *status)))
            }
            Event::Ended { thread_id } => {
                if let Some(chat) = self.chat(&thread_id) {
                    chat.update(|data| {
                        data.ended = true;
                        data.working = false;
                        data.live = Default::default();
                    });
                }
            }
        }
    }
}
