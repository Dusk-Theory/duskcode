//! The transcript: the items of a chat, with runs of tool steps folded into one line.
//!
//! The list is drawn in pieces that each follow only what they show. Which blocks there
//! are follows the chat's shape, which a streamed piece of text does not change; each item
//! follows its own revision. So a token redraws its answer alone, and a fold the reader
//! opened stays open while the turn under it goes on.

mod attachments;
mod cards;
mod folding;
mod messages;
mod tool;
mod turns;
use super::{file_diff::FileChanges, skill_change::SkillChanges, working::Working};
use crate::chat::data::{ChatData, Item};
use crate::chat::{
    composer::voice,
    keys::{KeyedText, masked},
    markdown::Markdown,
    shown::ShownBlock,
};
use crate::{
    state::{Chat, View, state},
    ui::{Fold, Icon, IconName},
};
use cards::*;
use dusk_protocol::thread::{ChatLog, GoalVerdict, Tool, ToolState};
use dusk_protocol::tools::Card;
use folding::*;
use leptos::{html, prelude::*};
use messages::*;
use std::collections::HashMap;
use std::sync::LazyLock;
use tool::ToolStep;
use turns::*;
use wasm_bindgen::JsCast;

mod grouping;
use grouping::*;
/// The chat a transcript draws: one of the page's chats, or the chat of a subagent of it.
#[derive(Clone, Copy)]
pub struct Source {
    chat: Chat,
    agent: Option<StoredValue<String>>,
}

/// What a subagent's chat is before its first event.
static EMPTY: LazyLock<ChatLog> = LazyLock::new(ChatLog::default);

impl Source {
    pub fn of(chat: Chat) -> Self {
        Self { chat, agent: None }
    }

    pub fn subagent(chat: Chat, thread_id: String) -> Self {
        Self {
            chat,
            agent: Some(StoredValue::new(thread_id)),
        }
    }

    pub fn chat(self) -> Chat {
        self.chat
    }

    fn pick<R>(self, data: &ChatData, f: impl FnOnce(&ChatLog) -> R) -> R {
        match self.agent {
            None => f(&data.log),
            Some(agent) => agent.with_value(|id| f(data.agent_chats.get(id).unwrap_or(&EMPTY))),
        }
    }

    /// Reads the chat, following its changes but not streamed text.
    pub fn with<R>(self, f: impl FnOnce(&ChatLog) -> R) -> R {
        self.chat.with(|data| {
            if self.agent.is_some() {
                data.subagents.track();
            }
            self.pick(data, f)
        })
    }

    pub fn with_untracked<R>(self, f: impl FnOnce(&ChatLog) -> R) -> R {
        self.chat.with_untracked(|data| self.pick(data, f))
    }

    /// Follows streamed text as well as every other change.
    fn track_all(self) {
        self.chat
            .with(|data| data.track_streams(self.agent.is_some()));
    }

    /// Changes the chat and tells every view of it.
    pub fn update(self, f: impl FnOnce(&mut ChatLog)) {
        self.chat.update(|data| match self.agent {
            None => f(&mut data.log),
            Some(agent) => {
                agent.with_value(|id| f(data.agent_chats.entry(id.clone()).or_default()))
            }
        });
    }
}

use dusk_protocol::thread::duration_words as duration;

#[component]
pub fn Transcript(
    source: Source,
    thread: Option<String>,
    /// Nothing here may be answered: a subagent's chat, which the user only reads.
    #[prop(optional)]
    read_only: bool,
) -> impl IntoView {
    let scroller = NodeRef::<html::Div>::new();
    // The blocks follow the chat's shape alone: streamed text leaves them be.
    let shape = Memo::new(move |_| source.with(|c| (c.shape(), c.working)));
    // The turn whose way the reader read when it ended, open until they leave it.
    let held = StoredValue::new(None::<u64>);
    let left = ArcTrigger::new();
    let folding = StoredValue::new_local(None::<Folding>);
    let all = Memo::new({
        let left = left.clone();
        move |before: Option<&Vec<Block>>| {
            // Read the lazy memo to subscribe it to the chat before the first event.
            let _ = shape.get();
            left.track();
            let mut now = source.with_untracked(|c| blocks_holding(c, held.get_value()));
            // A turn that ends on its answer folds its way into one line above it, read
            // here before the list is drawn anew: in motion at the end of the list, at
            // once out of sight, and not while the reader reads it.
            let Some((opener, answer, gone)) = before.and_then(|before| new_fold(before, &now))
            else {
                return now;
            };
            let Some(div) = scroller.get_untracked() else {
                return now;
            };
            let list: &web_sys::Element = div.unchecked_ref();
            let way = elements(list, &gone);
            match fold_way(
                near_end(list),
                in_sight(list, &way),
                reduced(),
                tall(list, &way, answer),
            ) {
                Way::Hold => {
                    held.set_value(Some(opener));
                    now = source.with_untracked(|c| blocks_holding(c, Some(opener)));
                }
                Way::Instant => hold_in_place(scroller, answer),
                Way::Animate => {
                    folding.set_value(ghost(list, &way, answer).map(|(from, nodes)| Folding {
                        opener,
                        answer,
                        from,
                        nodes,
                    }))
                }
            }
            now
        }
    });
    // A held way folds once the reader is at the end again or it is out of sight.
    let leave = move |_| {
        let Some(opener) = held.get_value() else {
            return;
        };
        let Some(div) = scroller.get_untracked() else {
            return;
        };
        let list: &web_sys::Element = div.unchecked_ref();
        let unheld = source.with_untracked(|c| blocks_holding(c, None));
        let gone = all
            .with_untracked(|now| new_fold(now, &unheld))
            .filter(|(at, ..)| *at == opener)
            .map(|(_, _, gone)| gone)
            .unwrap_or_default();
        if fold_way(
            near_end(list),
            in_sight(list, &elements(list, &gone)),
            true,
            false,
        ) != Way::Hold
        {
            held.set_value(None);
            left.notify();
        }
    };
    let index = Memo::new(move |_| {
        all.with(|all| {
            all.iter()
                .enumerate()
                .map(|(at, block)| (block.key(), at))
                .collect::<HashMap<_, _>>()
        })
    });
    let firsts = Memo::new(move |_| all.with(|all| all.iter().map(Block::key).collect::<Vec<_>>()));
    let chat = source.chat();
    let own = source.agent.is_none();
    let pending = move || {
        let pending = if own {
            chat.with(|c| c.pending.clone())
        } else {
            Vec::new()
        };
        pending
            .into_iter()
            .enumerate()
            .collect::<Vec<(usize, String)>>()
    };
    // Follow the end unless the reader scrolled up.
    Effect::new(move |_| {
        source.track_all();
        source.with(|c| (c.items.len(), c.working));
        let Some(div) = scroller.get_untracked() else {
            return;
        };
        if near_end(div.unchecked_ref()) {
            request_animation_frame(move || element_to_end(&scroller));
        }
    });
    let empty = move || source.with(|c| c.items.is_empty()) && pending().is_empty();
    let queued_thread = thread.clone();
    view! {
        <div class="transcript" node_ref=scroller on:scroll=leave>
            <Show when=empty>
                <div class="empty chat-empty"><h2>"What are we working on?"</h2><p>"Ask a question, explore your code, or start something new."</p></div>
            </Show>
            <For each=move || firsts.get() key=|key| *key let:key>
                <BlockView all index key source thread=thread.clone() read_only folding />
            </For>
            <For each=pending key=|(at, text)| (*at, text.clone()) let:pair>
                <div class="msg user queued">
                    <div class="bubble"><KeyedText text=pair.1 /></div>
                    <div class="muted">
                        "queued"
                        // The core gives back its newest: only that one can be edited.
                        {
                            let thread = queued_thread.clone();
                            let at = pair.0;
                            move || {
                                let newest = chat.with(|c| c.pending.len()) == at + 1;
                                let thread = thread.clone().filter(|_| newest && !read_only)?;
                                Some(view! {
                                    " · "
                                    <button
                                        class="link quiet"
                                        data-ui="chat.edit_unsent"
                                        title="Back into the composer; it is not sent"
                                        on:click=move |_| crate::chat::composer::message_box::take_back(thread.clone(), chat)
                                    >
                                        "Edit"
                                    </button>
                                })
                            }
                        }
                    </div>
                </div>
            </For>
            // Agents below the chat may work on after its own turn: the row stays for them.
            <Show when=move || source.with(|c| c.work(crate::chat::data::now_ms()).is_some())>
                <Working chat />
            </Show>
        </div>
    }
}

/// Whether the list is read at its end, which it then follows.
fn near_end(element: &web_sys::Element) -> bool {
    element.scroll_height() - element.scroll_top() - element.client_height() < 160
}

#[component]
fn BlockView(
    all: Memo<Vec<Block>>,
    index: Memo<HashMap<BlockKey, usize>>,
    key: BlockKey,
    source: Source,
    thread: Option<String>,
    read_only: bool,
    folding: StoredValue<Option<Folding>, LocalStorage>,
) -> impl IntoView {
    let block = Memo::new(move |_| {
        let at = index.with(|index| index.get(&key).copied())?;
        all.with(|all| all.get(at).cloned())
    });
    match key {
        (Kind::Steps, opener) => view! { <TurnView block source opener /> }.into_any(),
        (Kind::Worked, opener) => view! { <WorkedView block source opener folding /> }.into_any(),
        (Kind::Item, id) => {
            let part = Signal::derive(move || match block.get() {
                Some(Block::One(_, part) | Block::Final(_, part, _)) => part,
                _ => Part::Whole,
            });
            let pictures = Memo::new(move |_| match block.get() {
                Some(Block::Final(_, _, pictures)) => pictures,
                _ => Vec::new(),
            });
            view! { <ItemView id part pictures source thread read_only /> }.into_any()
        }
    }
}

/// The revision of the item `id`, following streamed text: what an item's view redraws by.
fn revision(source: Source, id: u64) -> Memo<Option<u64>> {
    Memo::new(move |_| {
        source.track_all();
        source.with(|c| c.index_of(id).map(|at| c.revision(at)))
    })
}

/// The item `id` as it is now, read without following anything.
fn item_now(source: Source, id: u64) -> Option<Item> {
    source.with_untracked(|c| c.index_of(id).map(|at| c.items[at].clone()))
}

/// The words or the thinking of the answer `id`, following its revision.
fn answer_text(source: Source, id: u64, rev: Memo<Option<u64>>, said: bool) -> Signal<String> {
    Signal::derive(move || {
        let _ = rev.get();
        source.with_untracked(|c| match c.index_of(id).map(|at| &c.items[at]) {
            Some(Item::Assistant { text, reasoning }) => match said {
                true => text.clone(),
                false => reasoning.clone(),
            },
            _ => String::new(),
        })
    })
}

/// A button that copies `text` and shows a check mark for a moment; it comes up with
/// the other actions of what it sits in.
///
/// Copying keys: this button copies the real text, keys and all, since the message is the
/// user's own and copying it whole is asking for it. A selection copies what is drawn,
/// so a key still hidden copies as its dots and a revealed one as itself.
#[component]
fn CopyButton(#[prop(into)] text: Signal<String>, label: &'static str) -> impl IntoView {
    let copied = RwSignal::new(false);
    let on_click = move |_| {
        copy(&text.get_untracked());
        copied.set(true);
        leptos::task::spawn_local(async move {
            crate::ui::sleep(1500).await;
            copied.set(false);
        });
    };
    view! {
        <button class="icon" data-ui="chat.copy" class:copied=move || copied.get() title=label aria-label=label on:click=on_click>
            {move || if copied.get() {
                view! { <Icon name=IconName::Check /> }.into_any()
            } else {
                view! { <Icon name=IconName::Copy /> }.into_any()
            }}
        </button>
    }
}

pub(in crate::chat) fn copy(text: &str) {
    // The clipboard API is still unstable in web-sys, so it is reached by name.
    let Some(window) = web_sys::window() else {
        return;
    };
    let clipboard = js_sys::Reflect::get(&window.navigator(), &"clipboard".into()).ok();
    if let Some(clipboard) = clipboard
        && let Ok(write) = js_sys::Reflect::get(&clipboard, &"writeText".into())
        && let Some(write) = write.dyn_ref::<js_sys::Function>()
    {
        let _ = write.call1(&clipboard, &text.into());
    }
}

#[cfg(test)]
mod tests;
