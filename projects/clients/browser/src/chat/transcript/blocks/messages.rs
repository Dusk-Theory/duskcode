//! User and assistant messages and their inline actions.

use super::*;

#[component]
pub(super) fn ItemView(
    id: u64,
    part: Signal<Part>,
    pictures: Memo<Vec<u64>>,
    source: Source,
    thread: Option<String>,
    read_only: bool,
) -> impl IntoView {
    let rev = revision(source, id);
    // An answer is drawn once and its words follow; anything else is drawn again when
    // it changes, which is rare.
    let answer = Memo::new(move |_| {
        let _ = rev.get();
        source.with_untracked(|c| {
            c.index_of(id)
                .map(|at| matches!(c.items[at], Item::Assistant { .. }))
        })
    });
    let thread = StoredValue::new(thread);
    move || match answer.get() {
        Some(true) => {
            let thinking = Signal::derive(move || part.get() == Part::Whole);
            assistant_view(id, thinking, rev, pictures, source, thread.get_value()).into_any()
        }
        Some(false) => (move || {
            let _ = rev.get();
            item_now(source, id)
                .map(|item| item_view(id, item, source, thread.get_value(), read_only))
        })
        .into_any(),
        None => ().into_any(),
    }
}

fn item_view(
    id: u64,
    item: Item,
    source: Source,
    thread: Option<String>,
    read_only: bool,
) -> impl IntoView {
    let chat = source.chat();
    match item {
        Item::User { answered, .. } if !answered.is_empty() => view! {
            <div class="msg user"><div class="answered">
                {answered.into_iter().map(|answer| view! {
                    <div class="answered-row">
                        <div>{answer.question.clone()}</div>
                        {answer.lines().into_iter().map(|line| view! {
                            <div class="answered-text"><KeyedText text=line /></div>
                        }).collect_view()}
                    </div>
                }).collect_view()}
            </div></div>
        }
        .into_any(),
        Item::User { text, .. } => {
            let sent = sent(source, id);
            let message = dusk_protocol::thread::display::sent(&text);
            let attachments = attachments::render(thread.clone(), &message);
            let words = message.words.into_owned();
            let fresh = RwSignal::new(());
            view! {
            <div class="msg user" on:mouseenter=move |_| fresh.set(())>
                {attachments}
                {(!words.trim().is_empty()).then(||view!{<div class="bubble"><Fold text=words.clone()><KeyedText text=words /></Fold></div>})}
                <div class="msg-actions">
                    <Stamp time=sent fresh />
                    {fork_button(id, source, thread.clone())}
                </div>
            </div>
            }
            .into_any()
        }
        Item::Job(result) => {
            let title = result.title();
            let class = if result.failed() {
                "steps error"
            } else {
                "steps"
            };
            let output = result.output;
            view! { <details class=class><summary>{title}</summary><Fold text=output.clone()><pre class="tool-out"><KeyedText text=output /></pre></Fold></details> }.into_any()
        }
        Item::Agent { from, text, .. } => view! {
            <div class="msg agent">
                <div class="muted">{format!("From {from}")}</div>
                <Markdown text=text />
            </div>
        }
        .into_any(),
        // Drawn by `ItemView` with words that follow the stream.
        Item::Assistant { .. } | Item::Tool(_) | Item::Local(_) => ().into_any(),
        Item::Summary(text) => {
            view! { <div class="msg assistant"><Markdown text=text /></div> }.into_any()
        }
        Item::Block(block) => view! { <ShownBlock block id chat thread read_only /> }.into_any(),
        Item::Suggestion(card) => {
            view! { <crate::pages::customize::SuggestedCard card /> }.into_any()
        }
        Item::Proposal { proposal, state } => {
            view! { <ProposalCard proposal settled=state thread read_only /> }.into_any()
        }
        Item::Image { card, .. } => view! { <ImageCard card /> }.into_any(),
        Item::Audio(card) => view! { <AudioCard card /> }.into_any(),
        Item::Run(_) => view! { <RunCardView id source /> }.into_any(),
        Item::Notice(text) => view! { <div class="notice"><KeyedText text /></div> }.into_any(),
        // The evaluator's verdict on the goal; its reason unfolds under it.
        Item::Goal(evaluation) => {
            let tone = match evaluation.verdict {
                GoalVerdict::NotMet => "",
                GoalVerdict::Met => "good",
                GoalVerdict::Impossible => "bad",
            };
            view! {
                <details class=format!("notice goal-verdict {tone}")>
                    <summary>{format!("\u{25CE} {}", evaluation.title())}</summary>
                    <div class="goal-reason"><KeyedText text=evaluation.reason /></div>
                </details>
            }
            .into_any()
        }
        Item::Error(text) => view! { <ErrorRow id text source thread /> }.into_any(),
    }
}

/// A new chat from the history up to this item; none while its stored message is not
/// known yet, as an answer still being written.
fn fork_button(id: u64, source: Source, thread: Option<String>) -> Option<impl IntoView> {
    let message_id = source.with_untracked(|c| {
        c.index_of(id)
            .and_then(|at| c.message_id(at))
            .map(str::to_owned)
    })?;
    let thread = thread?;
    let target = thread.clone();
    let id = message_id.clone();
    Some(view! {
           <button class="icon danger" title="Delete only this message" aria-label="Delete only this message"
    on:click=move |_|{if crate::ui::confirm("Permanently remove this message from future context? Later messages and files stay."){crate::ui::run(crate::api::delete_message(target.clone(),id.clone()),|()|());}}>
    <Icon name=IconName::Delete /></button>
           <button class="icon" data-ui="chat.fork" title="Fork from here" aria-label="Fork from here"
               on:click=move |_| state().fork_at(thread.clone(), message_id.clone())>
               <Icon name=IconName::GitFork />
           </button>
       })
}

fn assistant_view(
    id: u64,
    thinking: Signal<bool>,
    rev: Memo<Option<u64>>,
    pictures: Memo<Vec<u64>>,
    source: Source,
    thread: Option<String>,
) -> impl IntoView {
    let text = answer_text(source, id, rev, true);
    let reasoning = answer_text(source, id, rev, false);
    let thread = StoredValue::new(thread);
    // The answer's ID comes as its turn ends; the fork button with it.
    let fork = move || {
        let _ = rev.get();
        fork_button(id, source, thread.get_value())
    };
    // The answer being written has a soft caret at its growing end.
    let writing = writing(source, id);
    let received = received(source, id);
    let fresh = RwSignal::new(());
    view! {
        <div class="msg assistant" data-item=id class:writing=writing on:mouseenter=move |_| fresh.set(())>
            <Show when=move || thinking.get() && !reasoning.with(String::is_empty)>
                <details class="reasoning">
                    <summary>"Thinking"</summary>
                    <Markdown text=reasoning growing=writing />
                </details>
            </Show>
            <Markdown text=text marks=true growing=writing />
            // The pictures the agent showed on its way, whose steps are folded above.
            <For each=move || pictures.get() key=|picture| *picture let:picture>
                {match item_now(source, picture) {
                    Some(Item::Image { card, .. }) => Some(view! { <ImageCard card /> }),
                    _ => None,
                }}
            </For>
            <div class="msg-foot">
            <div class="msg-actions">
                <CopyButton text label="Copy the answer" />
                // A key read aloud is as good as shown, so it is read hidden.
                <button class="icon" data-ui="chat.listen" title="Listen" aria-label="Listen" on:click=move |_| voice::speak(text.with_untracked(|t| masked(t)))>
                    <Icon name=IconName::Play />
                </button>
                {fork}
                <Stamp time=received fresh />
            </div>
            </div>
        </div>
    }
}

/// When the answer `id` was received, as the user asked times written, when it is its
/// turn's final answer and the setting shows it.
fn received(source: Source, id: u64) -> Signal<Option<(String, Option<String>)>> {
    let status = state().status;
    Signal::derive(move || {
        let format =
            status.with(|s| s.as_ref().filter(|s| s.answer_time).map(|s| s.time_format))?;
        source
            .with(|c| c.index_of(id).and_then(|at| c.answered_at(at)))
            .map(|at| crate::ui::clock(at, format))
    })
}

/// When the user's message `id` was sent, as the user asked times written, when the
/// setting shows it.
pub(super) fn sent(source: Source, id: u64) -> Signal<Option<(String, Option<String>)>> {
    let status = state().status;
    Signal::derive(move || {
        let format =
            status.with(|s| s.as_ref().filter(|s| s.message_time).map(|s| s.time_format))?;
        source
            .with(|c| c.index_of(id).and_then(|at| c.sent_at(at)))
            .map(|at| crate::ui::clock(at, format))
    })
}

/// A time beside a message's actions, the whole date under the pointer when it says how
/// long ago. Written again when `fresh` is set, as the pointer comes over the message,
/// so how long ago stays true with no timer.
#[component]
fn Stamp(time: Signal<Option<(String, Option<String>)>>, fresh: RwSignal<()>) -> impl IntoView {
    move || {
        fresh.track();
        time.get()
            .map(|(words, full)| view! { <span class="msg-time" title=full>{words}</span> })
    }
}

/// Whether the answer `id` is the one being written now.
pub(super) fn writing(source: Source, id: u64) -> Signal<bool> {
    Signal::derive(move || {
        source.with(|c| {
            c.writing(crate::chat::data::now_ms())
                .is_some_and(|at| c.id(at) == id)
        })
    })
}
