//! The controls around the message box, as the desktop app has them: the access inside
//! the box, the mode and the model under it, the context ring beside it.

use crate::{
    api,
    state::{Chat as ChatSignal, View, state},
    ui::{Icon, IconName, compact, run},
};
use dusk_protocol::config::ApprovalPolicy;
use leptos::prelude::*;

/// What this chat's tools may do without asking. A chat not started yet keeps the
/// choice until its first message, which starts it with that mode.
#[component]
pub fn Access(id: Option<String>, chat: ChatSignal) -> impl IntoView {
    let app = state();
    let started = id.is_some();
    let own = move || match started {
        true => chat.with(|c| c.access),
        false => app.access_next.get(),
    };
    let access = move || match own() {
        None => "default",
        Some(ApprovalPolicy::Ask) => "ask",
        Some(ApprovalPolicy::Sandbox) => "sandbox",
        Some(ApprovalPolicy::Arbiter) => "arbiter",
        Some(ApprovalPolicy::FullAccess) => "full_access",
    };
    let set_access = move |ev| {
        let name = event_target_value(&ev);
        let policy = match name.as_str() {
            "default" => None,
            other => ApprovalPolicy::parse_stored(other).ok(),
        };
        let Some(id) = id.clone() else {
            app.access_next.set(policy);
            return;
        };
        run(
            async move { api::set_approvals(&id, policy).await },
            move |()| chat.update(|c| c.access = policy),
        );
    };
    view! {
        <select class="chip quiet" title="What this chat may do without asking" data-ui="composer.access" prop:value=access on:change=set_access>
            <option value="default">"default access"</option>
            <option value="ask">"ask"</option>
            <option value="sandbox">"sandbox"</option>
            <option value="arbiter">"auto"</option>
            <option value="full_access">"full access"</option>
        </select>
    }
}

/// The mode, under the box on the left.
#[component]
pub fn Mode(
    id: Option<String>,
    chat: ChatSignal,
    options: RwSignal<Vec<dusk_protocol::config::ModeInfo>>,
) -> impl IntoView {
    let app = state();
    let started = id.is_some();
    let mode = move || {
        if let Some(name) = if started {
            chat.with(|c| c.log.mode.clone())
        } else {
            app.mode_next.get()
        } {
            return name;
        }
        app.status
            .with(|s| s.as_ref().map(|s| s.mode.clone()).unwrap_or_default())
    };
    view! {
    <select class="under mode-picker" aria-label="Conversation mode" data-ui="composer.mode"
    on:change=move |ev|{let name=event_target_value(&ev);if let Some(id)=id.clone(){run(async move{api::set_chat_mode(&id,name).await},|()|());}else{app.mode_next.set(Some(name));}}>
    {move || ["Direct","Delegation","Custom"].into_iter().filter_map(|group|{
    let entries=options.get().into_iter().filter(|m|match m.name.as_str(){"MAIN"|"PLAN"=>group=="Direct","ORCHESTRATOR"|"TEAM"=>group=="Delegation",_=>group=="Custom"}).map(|m|{
    let name=m.name.clone();
    view!{<option value=m.name.clone() title=m.summary selected=move ||mode()==name>{format!("{} mode",m.name.to_lowercase())}</option>}
    }).collect::<Vec<_>>();
    (!entries.is_empty()).then(||view!{<optgroup label=group>{entries}</optgroup>})
    }).collect::<Vec<_>>()}
    </select>
    }
}

/// The model, under the box on the right, its name cut short: the chat's own, or for a
/// draft the one new chats start with.
#[component]
pub fn Model(id: Option<String>, chat: ChatSignal) -> impl IntoView {
    let app = state();
    let full = move || {
        chat.with(|c| c.model.clone())
            .or_else(|| {
                app.status
                    .with(|s| s.as_ref().and_then(|s| s.model.clone()))
            })
            .unwrap_or_else(|| "no model".to_owned())
    };
    let short = move || {
        let full = full();
        let name = full.rsplit('/').next().unwrap_or(&full).to_owned();
        match name.char_indices().nth(22) {
            Some((end, _)) => format!("{}\u{2026}", &name[..end]),
            None => name,
        }
    };
    view! {
        <button class="under" title=full
            data-ui="composer.model" on:click=move |_| {
                app.model_chat.set(id.clone());
                app.show(View::Settings(crate::pages::settings::Page::Models));
            }>
            {short}<Icon name=IconName::ChevronDown />
        </button>
    }
}

/// How full the context is: a ring with the share in its middle; the counts and the cost
/// on hover.
#[component]
pub fn Context(chat: ChatSignal) -> impl IntoView {
    let share = move || {
        chat.with(|c| c.tokens)
            .and_then(|(used, limit)| (used * 100).checked_div(limit))
            .map_or(0, |percent| percent.min(100))
    };
    let tip = move || {
        let counts = chat
            .with(|c| c.tokens)
            .map(|(used, limit)| format!("{} of {} tokens", compact(used), compact(limit)))
            .unwrap_or_else(|| "no context yet".to_owned());
        match chat.with(|c| c.cost.clone()) {
            Some(cost) => format!("{counts} \u{00B7} {cost}"),
            None => counts,
        }
    };
    let tone = move || match share() {
        91.. => "ring bad",
        71..=90 => "ring warn",
        _ => "ring",
    };
    view! {
        <div class=tone title=tip style:--share=move || share().to_string()>
            <span>{share}</span>
        </div>
    }
}
