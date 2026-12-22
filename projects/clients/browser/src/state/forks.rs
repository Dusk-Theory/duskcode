//! Branch a conversation or accept a proposed session.

use super::{AppState, View};
use crate::{api, chat::data::ChatData};
use leptos::{prelude::*, task::spawn_local};

impl AppState {
    pub(super) fn fork(self, from: String, summary: String) {
        let navigation = self.navigation.get_untracked();
        spawn_local(async move {
            let cwd = self.cwd_of(&from);
            match api::fork(summary, cwd).await {
                Ok(thread_id) => {
                    self.chats.update(|chats| {
                        chats.insert(thread_id.clone(), RwSignal::new(ChatData::default()));
                    });
                    if self.navigation.get_untracked() == navigation {
                        self.show(View::Chat(Some(thread_id)));
                    }
                    self.refresh();
                }
                Err(error) => self.fail(error),
            }
        });
    }

    /// A new chat from `from`'s history up to and including `message_id`, shown once made.
    pub fn fork_at(self, from: String, message_id: String) {
        if self.refuses_archived(&from) {
            return;
        }
        let navigation = self.navigation.get_untracked();
        spawn_local(async move {
            let cwd = self.cwd_of(&from);
            let made = async {
                let thread_id = api::fork_at(&from, &message_id, cwd).await?;
                let history = api::messages(&thread_id).await?;
                api::Res::Ok((thread_id, history))
            };
            match made.await {
                Ok((thread_id, history)) => {
                    let data = ChatData::from_history(&history);
                    self.chats.update(|chats| {
                        chats.insert(thread_id.clone(), RwSignal::new(data));
                    });
                    if self.navigation.get_untracked() == navigation {
                        self.show(View::Chat(Some(thread_id)));
                    }
                    self.refresh();
                }
                Err(error) => self.fail(error),
            }
        });
    }

    /// Starts the session the agent of `from` proposed as `proposal_id`, shown once made.
    pub fn start_proposal(self, from: String, proposal_id: String) {
        let navigation = self.navigation.get_untracked();
        spawn_local(async move {
            let made = async {
                let thread_id = api::start_proposal(&from, &proposal_id).await?;
                let history = api::messages(&thread_id).await?;
                api::Res::Ok((thread_id, history))
            };
            match made.await {
                Ok((thread_id, history)) => {
                    let data = ChatData::from_history(&history);
                    self.chats.update(|chats| {
                        chats.insert(thread_id.clone(), RwSignal::new(data));
                    });
                    if self.navigation.get_untracked() == navigation {
                        self.show(View::Chat(Some(thread_id)));
                    }
                    self.refresh();
                }
                Err(error) => self.fail(error),
            }
        });
    }

    /// Drops the session the agent of `thread_id` proposed as `proposal_id`.
    pub fn dismiss_proposal(self, thread_id: String, proposal_id: String) {
        spawn_local(async move {
            if let Err(error) = api::dismiss_proposal(&thread_id, &proposal_id).await {
                self.fail(error);
            }
        });
    }
}
