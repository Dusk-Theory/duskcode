//! Refresh lists and reconcile open chats with the archive.

use super::{AppState, View};
use crate::api;
use leptos::{prelude::*, task::spawn_local};

impl AppState {
    /// Reloads the sidebar lists.
    pub fn refresh(self) {
        spawn_local(async move {
            match api::threads().await {
                Ok(threads) => self.threads.set(threads),
                Err(error) => self.fail(error),
            }
            match api::projects().await {
                Ok(projects) => self.projects.set(projects),
                Err(error) => self.fail(error),
            }
            match api::archived().await {
                Ok(archive) => self.follow_archive(archive),
                Err(error) => self.fail(error),
            }
        });
    }

    /// Takes the archive just read, after the chats. A chat on the page that was shown
    /// to read and is archived no more came back, here or in another client: it is
    /// opened again as a chat to write to. One that is gone, deleted from the archive,
    /// leaves the page.
    fn follow_archive(self, archive: dusk_protocol::project::Archive) {
        let back: Vec<String> = self.chats.with_untracked(|chats| {
            self.archive.with_untracked(|old| {
                (chats.keys())
                    .filter(|id| old.hides(id) && !archive.hides(id))
                    .cloned()
                    .collect()
            })
        });
        self.archive.set(archive);
        for id in back {
            self.chats.update(|chats| {
                chats.remove(&id);
            });
            let shown = self.view.get_untracked() == View::Chat(Some(id.clone()));
            let listed = self
                .threads
                .with_untracked(|threads| threads.iter().any(|thread| thread.id == id));
            match (shown, listed) {
                (true, true) => self.open_chat(id),
                (true, false) => self.show(View::Chat(None)),
                (false, _) => {}
            }
        }
    }

    /// Whether the chat is archived: it is read, and nothing is done in it.
    pub fn reads_archived(self, thread_id: &str) -> bool {
        self.archive
            .with_untracked(|archive| archive.hides(thread_id))
    }

    /// For an action an archived chat does not take: says so and answers true.
    pub fn refuses_archived(self, thread_id: &str) -> bool {
        let archived = self.reads_archived(thread_id);
        if archived {
            self.tell("This chat is archived. Restore it first.");
        }
        archived
    }
}
