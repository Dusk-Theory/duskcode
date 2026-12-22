//! Draft lifetimes, temporary chat scope and pending attachments.

use super::{AppState, View};
use leptos::prelude::*;

impl AppState {
    pub(super) fn advance_draft(self) {
        self.draft_generation.update(|n| *n = n.wrapping_add(1));
        self.dictations.update(|pending| {
            pending.remove(&None);
        });
        if let Some(pictures) = self
            .pending_pictures
            .try_update(|pending| pending.remove(&None).unwrap_or_default())
        {
            for picture in pictures {
                picture.forget();
            }
        }
    }

    /// A draft chat in a project, or in the workspace root without one.
    pub fn new_chat(self, project: Option<String>) {
        self.project.set(project);
        self.advance_draft();
        self.temporary_next.set(false);
        self.mode_next.set(None);
        self.access_next.set(None);
        self.show(View::Chat(None));
    }

    /// A new chat that is never written to disk, made with its first message.
    fn new_temporary_chat(self, project: Option<String>) {
        self.new_chat(project);
        self.temporary_next.set(true);
        self.tell("Temporary chat: kept in memory only");
    }

    /// Whether the chat about to start is a temporary one and is the page shown.
    pub fn temporary_draft_in(self, project: Option<&str>) -> bool {
        self.project.with(|id| id.as_deref() == project)
            && self.temporary_next.get()
            && matches!(self.view.get(), View::Chat(None))
    }

    /// The temporary chat's button: a second press on a temporary chat not started yet
    /// makes it a chat that is kept; anywhere else it opens a new temporary one. A chat
    /// already begun stays what it is: the core holds it in memory, apart from the kept.
    pub fn toggle_temporary_chat(self, project: Option<String>) {
        if self.temporary_next.get_untracked()
            && self.project.get_untracked() == project
            && matches!(self.view.get_untracked(), View::Chat(None))
        {
            self.temporary_next.set(false);
            self.tell("A chat that is kept");
        } else {
            self.new_temporary_chat(project);
        }
    }

    /// The unsent message of a chat, handed to the box that shows it.
    pub fn take_draft(self, chat: &Option<String>) -> crate::chat::Draft {
        self.drafts
            .try_update_value(|drafts| drafts.remove(chat))
            .flatten()
            .unwrap_or_default()
    }

    /// Keeps what a chat's box held when it left the page. A chat that is no longer open
    /// here was closed or deleted, and its draft goes with it.
    pub fn keep_draft(self, chat: Option<String>, draft: crate::chat::Draft) {
        let open = chat.as_deref().is_none_or(|id| self.chat(id).is_some());
        if !open || (draft.text.is_empty() && draft.pictures.is_empty() && draft.quotes.is_empty())
        {
            return draft.pictures.iter().for_each(|picture| picture.forget());
        }
        self.drafts.update_value(|drafts| {
            drafts.insert(chat, draft);
        });
    }

    /// A closed or deleted chat takes its draft with it.
    pub fn drop_draft(self, thread_id: &str) {
        self.dictations.update(|pending| {
            pending.remove(&Some(thread_id.to_owned()));
        });
        if let Some(pictures) = self.pending_pictures.try_update(|pending| {
            pending
                .remove(&Some(thread_id.to_owned()))
                .unwrap_or_default()
        }) {
            for picture in pictures {
                picture.forget();
            }
        }
        for picture in self.take_draft(&Some(thread_id.to_owned())).pictures {
            picture.forget();
        }
    }
}
