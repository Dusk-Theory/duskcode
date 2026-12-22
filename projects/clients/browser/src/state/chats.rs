//! Open and close chats, submit messages and start new threads.

use super::{AppState, View};
use crate::{api, chat::data::ChatData};
use dusk_protocol::config::ApprovalPolicy;
use leptos::{prelude::*, task::spawn_local};

const ARCHIVED: &str = "this chat is archived";

impl AppState {
    /// Opens a listed chat: its history first, then the thread itself.
    pub fn open_chat(self, thread_id: String) {
        self.navigation.update(|n| *n = n.wrapping_add(1));
        let navigation = self.navigation.get_untracked();
        if self.chat(&thread_id).is_some() {
            self.show(View::Chat(Some(thread_id)));
            return;
        }
        let archived = self
            .archive
            .with_untracked(|archive| archive.hides(&thread_id));
        spawn_local(async move {
            let cwd = self.cwd_of(&thread_id);
            let history = match api::messages(&thread_id).await {
                Ok(history) => history,
                Err(error) => return self.fail(error),
            };
            // The chat is in place before the thread opens, so the answer to that and
            // the turn another client already runs are applied, not dropped.
            self.chats.update(|chats| {
                chats
                    .entry(thread_id.clone())
                    .or_insert_with(|| RwSignal::new(ChatData::from_history(&history)));
            });
            // An archived chat is read, not opened: nothing in the archive runs.
            if archived {
                return self.show(View::Chat(Some(thread_id)));
            }
            if let Err(error) = api::resume(&thread_id, cwd).await {
                // Archived, and the archive was not read yet, as right after a reload:
                // it is shown to read, and the lists are read so the bar comes up.
                if error.contains(ARCHIVED) {
                    self.show(View::Chat(Some(thread_id)));
                    return self.refresh();
                }
                self.chats.update(|chats| {
                    chats.remove(&thread_id);
                });
                return self.fail(error);
            }
            if self.navigation.get_untracked() == navigation {
                self.show(View::Chat(Some(thread_id.clone())));
            }
            let tasks = api::tasks(&thread_id).await.unwrap_or_default();
            let access = api::get_approvals(&thread_id).await.unwrap_or_default();
            if let Some(chat) = self.chat(&thread_id) {
                chat.update(|data| {
                    data.tasks = tasks;
                    data.access = access;
                });
            }
        });
    }

    /// Sends a message with its pictures. From a draft the thread is made first, with
    /// this message; the pictures go to the thread before the text that names them.
    pub fn send(
        self,
        thread_id: Option<String>,
        text: String,
        now: bool,
        pictures: Vec<crate::chat::Picture>,
    ) {
        let navigation = self.navigation.get_untracked();
        let cwd = match self.project.get_untracked() {
            Some(id) => self
                .project_by_id(&id)
                .map(|p| p.dir.display().to_string())
                .unwrap_or_else(|| self.workspace_dir()),
            None => self.workspace_dir(),
        };
        let temporary = self.temporary_next.get_untracked();
        let mode = self.mode_next.get_untracked();
        let access = self.access_next.get_untracked();
        if thread_id.is_none() {
            self.advance_draft();
            self.temporary_next.set(false);
            self.mode_next.set(None);
            self.access_next.set(None);
        }
        spawn_local(async move {
            let thread_id = match thread_id {
                Some(id) => id,
                None => match self
                    .start_thread(cwd, temporary, access, mode, navigation)
                    .await
                {
                    Ok(id) => id,
                    Err(error) => return self.fail(error),
                },
            };
            let mut text = text;
            for picture in pictures {
                picture.forget();
                match api::upload_picture(&thread_id, picture.name, picture.bytes).await {
                    Ok(tag) => {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(&tag);
                    }
                    Err(error) => return self.fail(error),
                }
            }
            if let Some(chat) = self.chat(&thread_id) {
                chat.update(|data| data.sent(text.clone()));
                if chat.with_untracked(|data| data.ended) {
                    let cwd = self.cwd_of(&thread_id);
                    let _ = api::resume(&thread_id, cwd).await;
                    chat.update(|data| data.ended = false);
                }
            }
            if let Err(error) = api::send(&thread_id, text, now).await {
                self.fail(error);
            }
        });
    }

    async fn start_thread(
        self,
        cwd: String,
        temporary: bool,
        access: Option<ApprovalPolicy>,
        mode: Option<String>,
        navigation: u64,
    ) -> Result<String, String> {
        let thread_id = match temporary {
            true => api::new_temporary_thread(cwd, access).await?,
            false => api::new_thread(cwd, access).await?,
        };
        if let Some(name) = mode.clone() {
            api::set_chat_mode(&thread_id, name).await?;
        }
        let mut data = ChatData {
            access,
            ..ChatData::default()
        };
        data.log.mode = mode;
        self.chats.update(|chats| {
            chats.insert(thread_id.clone(), RwSignal::new(data));
        });
        if self.navigation.get_untracked() == navigation {
            self.show(View::Chat(Some(thread_id.clone())));
        }
        self.refresh();
        Ok(thread_id)
    }

    /// Stops using a chat on this page; the core closes it when no client keeps it.
    pub fn close_chat(self, thread_id: String) {
        spawn_local(async move {
            let _ = api::close(&thread_id).await;
            self.chats.update(|chats| {
                chats.remove(&thread_id);
            });
            self.drop_draft(&thread_id);
            if self.view.get_untracked() == View::Chat(Some(thread_id)) {
                self.show(View::Chat(None));
            }
        });
    }
}
