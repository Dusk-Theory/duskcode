//! Media, errors, team runs and proposals in the transcript.

use super::*;

#[component]
pub(super) fn ImageCard(card: Card) -> impl IntoView {
    let alt = card
        .title
        .clone()
        .or(card.description.clone())
        .unwrap_or_else(|| "picture".to_owned());
    // Its words can be selected, or copied whole from a button that comes up on hover.
    let words = card.text();
    let actions = (!words.is_empty()).then(|| {
        view! {
            <div class="msg-actions"><CopyButton text=words label="Copy the caption" /></div>
        }
    });
    let caption = (card.title.is_some() || card.description.is_some()).then(|| {
        view! {
            <figcaption>
                {card.title.map(|t| view! { <div class="card-title"><KeyedText text=t /></div> })}
                {card.description.map(|d| view! { <div class="muted"><KeyedText text=d /></div> })}
            </figcaption>
        }
    });
    view! {
        <figure class="card">
            <img src=format!("/api/card/{}/image", card.id) alt=alt.clone() loading="lazy" />
            {caption}
            {actions}
        </figure>
    }
}

#[component]
pub(super) fn AudioCard(card: Card) -> impl IntoView {
    view! {
        <div class="card">
            <div class="muted">{card.title.clone().unwrap_or_else(|| "Sound".to_owned())}</div>
            <audio controls src=format!("/api/card/{}/audio", card.id)></audio>
        </div>
    }
}

/// A failure said quietly: the words in the text color on a raised row with a thin edge
/// in the danger color. The error the chat ends with while no turn runs offers to send
/// the last message once more.
#[component]
pub(super) fn ErrorRow(
    id: u64,
    text: String,
    source: Source,
    thread: Option<String>,
) -> impl IntoView {
    let last_sent = move || {
        source.with(|c| {
            let last = c.items.len().checked_sub(1)?;
            let ends_here = !c.working && c.id(last) == id;
            ends_here.then(|| {
                c.items.iter().rev().find_map(|item| match item {
                    Item::User { text, .. } => Some(text.clone()),
                    _ => None,
                })
            })?
        })
    };
    let thread = StoredValue::new(thread);
    view! {
        <div class="error-row" role="alert">
            <Icon name=IconName::TriangleAlert />
            <span class="error-text"><KeyedText text /></span>
            {move || thread.get_value().and(last_sent()).map(|again| view! {
                <button class="ghost quiet" data-ui="chat.send_again" title="Send your last message once more" on:click=move |_| {
                    crate::state::state().send(thread.get_value(), again.clone(), false, Vec::new());
                }>"Send again"</button>
            })}
        </div>
    }
}

/// A team or subagents the chat started, as a card where it began: its title, "Team ·
/// 5 agents · 1m 12s" and a square a task or agent. A click opens its tab in the right
/// column: the tasks for a team, the agents for subagents. While it runs, its clock is
/// read once a second, and not while the page is hidden.
#[component]
pub(super) fn RunCardView(id: u64, source: Source) -> impl IntoView {
    use dusk_protocol::thread::{RunKind, RunMark};
    let now = RwSignal::new(crate::chat::data::now_ms());
    let card = Memo::new(move |_| {
        source.with(|c| c.index_of(id).and_then(|at| c.run_card(at, now.get())))
    });
    let handle = set_interval_with_handle(
        move || {
            let hidden = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| d.hidden());
            let running =
                card.with_untracked(|card| card.as_ref().is_some_and(|card| card.running));
            if running && !hidden {
                now.set(crate::chat::data::now_ms());
            }
        },
        std::time::Duration::from_secs(1),
    )
    .ok();
    on_cleanup(move || {
        if let Some(handle) = handle {
            handle.clear();
        }
    });
    move || {
        let card = card.get()?;
        let tab = match card.kind {
            RunKind::Team => crate::chat::inspector::Tab::Tasks,
            RunKind::Subagents => crate::chat::inspector::Tab::Agents,
        };
        let marks = card
            .marks
            .iter()
            .map(|mark| {
                let class = match mark {
                    RunMark::Done => "run-mark done",
                    RunMark::Running => "run-mark running",
                    RunMark::Waiting | RunMark::Confirm => "run-mark waiting",
                    RunMark::Open => "run-mark open",
                    RunMark::Blocked => "run-mark blocked",
                    RunMark::Failed => "run-mark failed",
                };
                view! { <i class=class></i> }
            })
            .collect_view();
        let line = card.line();
        let shown = !card.marks.is_empty();
        // The row takes the chat's lane, so the card stands at its start at any width.
        Some(view! {
            <div class="run-row">
                <button class="run-card" data-ui="chat.open_run" title=masked(&card.title)
                    on:click=move |_| state().show_inspector(tab)>
                    <span class="run-card-head">
                        <span class="run-card-title">{masked(&card.title)}</span>
                        <Icon name=IconName::ChevronRight />
                    </span>
                    <span class="run-card-line">{masked(&line)}</span>
                    {shown.then(|| view! { <span class="run-marks" aria-hidden="true">{marks}</span> })}
                </button>
            </div>
        })
    }
}

/// A session the agent proposed: its title, the brief's first lines that open in full,
/// and Start or Dismiss while it waits; afterwards where it went.
#[component]
pub(super) fn ProposalCard(
    proposal: dusk_protocol::thread::Proposal,
    settled: dusk_protocol::thread::ProposalState,
    thread: Option<String>,
    read_only: bool,
) -> impl IntoView {
    use dusk_protocol::thread::ProposalState;
    let lines: Vec<&str> = proposal.brief.lines().collect();
    let head = lines.iter().take(3).copied().collect::<Vec<_>>().join("\n");
    let more = lines.len() > 3;
    let mut about = Vec::new();
    about.extend(proposal.mode.clone().map(|mode| format!("mode {mode}")));
    about.extend(
        proposal
            .branch
            .clone()
            .map(|branch| format!("branch {branch}")),
    );
    about.extend(
        proposal
            .project
            .clone()
            .map(|project| format!("in {project}")),
    );
    let about = about.join(" \u{b7} ");
    let actions = match (settled, thread) {
        (ProposalState::Pending, Some(thread)) if !read_only => {
            let id = proposal.id.clone();
            let (start_thread, start_id) = (thread.clone(), id.clone());
            view! {
                <div class="proposal-actions">
                    <button class="primary" data-ui="chat.start_proposal" on:click=move |_| {
                        state().start_proposal(start_thread.clone(), start_id.clone())
                    }>"Start session"</button>
                    <button class="ghost" data-ui="chat.dismiss_proposal" on:click=move |_| {
                        state().dismiss_proposal(thread.clone(), id.clone())
                    }>"Dismiss"</button>
                </div>
            }
            .into_any()
        }
        (ProposalState::Pending, _) => {
            view! { <p class="proposal-state">"Waiting for the user"</p> }.into_any()
        }
        (ProposalState::Started { thread_id }, _) => view! {
            <button class="ghost proposal-state" data-ui="chat.open_proposal" on:click=move |_| {
                state().show(View::Chat(Some(thread_id.clone())))
            }>"Started \u{2192} open the session"</button>
        }
        .into_any(),
        (ProposalState::Dismissed, _) => {
            view! { <p class="proposal-state">"Dismissed"</p> }.into_any()
        }
    };
    let brief = proposal.brief.clone();
    view! {
        <section class="proposal" aria-label="Proposed session">
            <p class="proposal-kicker">"Proposed session"</p>
            <h3>{proposal.title}</h3>
            {(!about.is_empty()).then(|| view! { <p class="proposal-about">{about}</p> })}
            {match more {
                true => view! {
                    <details class="proposal-brief">
                        <summary>{masked(&head)}</summary>
                        <pre><KeyedText text=brief /></pre>
                    </details>
                }
                .into_any(),
                false => view! { <pre class="proposal-brief"><KeyedText text=brief /></pre> }.into_any(),
            }}
            {actions}
        </section>
    }
}
