//! The chat's subagents as a stage: agents are grouped by role (engineering, security,
//! testing and review, infrastructure, the rest), and in it every agent stands as its 8-bit
//! figure with a bubble that says what it does this moment: thinking, writing, or the tool
//! it runs. A figure that works moves; one that is done rests. A click opens its chat.

use crate::ui::Reported;
use crate::ui::looping::Loop;
use crate::ui::press::Press;
use dusk_protocol::{
    system::now_ms,
    thread::{AgentState, clock_words},
};
use std::{cell::RefCell, collections::HashMap};

use gpui_kit::{
    component::{
        ActiveTheme, Colorize, IconName,
        button::{Button, ButtonVariants},
        tooltip::Tooltip,
    },
    prelude::FluentBuilder,
    *,
};

use dusk_client_ui::agents::RoleGroup;

use crate::{
    pages::chat::transcript::Agent,
    ui::mascot,
    ui::{
        Type,
        controls::{Fit, Height},
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

pub fn render(ws: &Workspace, thread_id: &str, wide: bool, cx: &mut Context<Workspace>) -> Div {
    let Some(chat) = ws
        .chats
        .get(thread_id)
        .filter(|chat| !chat.agents.is_empty())
    else {
        return div().p_5().child(crate::ui::empty(
            IconName::Bot,
            "No subagents yet. When the agent asks others for help, they appear here at work.",
            None,
            cx,
        ));
    };
    let theme = cx.theme();
    let muted = theme.foreground.mix_oklab(theme.muted_foreground, 0.16);
    let (signal, surface) = (theme.primary, theme.muted.opacity(0.48));
    let working = chat.agents.values().filter(|agent| agent.working()).count();
    let mut groups: Vec<(RoleGroup, Vec<(&String, &Agent)>)> = RoleGroup::ALL
        .iter()
        .map(|group| (*group, Vec::new()))
        .collect();
    for (id, agent) in &chat.agents {
        let own = RoleGroup::of(&agent.role);
        if let Some((_, members)) = groups.iter_mut().find(|(group, _)| *group == own) {
            members.push((id, agent));
        }
    }
    groups.retain(|(_, members)| !members.is_empty());
    // One group alone takes the whole width: half a window of it left the text in a strip.
    let columns = if wide && groups.len() > 1 { 2 } else { 1 };
    let mut stage = div().grid().grid_cols(columns).gap_3();
    for (name, mut members) in groups {
        // Those at work first, then the oldest.
        members.sort_by_key(|(_, agent)| (!agent.working(), agent.started_at));
        let busy = members.iter().filter(|(_, agent)| agent.working()).count();
        let mut card = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(px(crate::ui::radius::M))
            .border_1()
            .border_color(if busy > 0 {
                signal.opacity(0.32)
            } else {
                cx.theme().border
            })
            .bg(surface)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .group_name()
                            .truncate()
                            .child(crate::i18n::shared(name.name())),
                    )
                    .child(
                        div()
                            .meta()
                            .text_color(if busy > 0 { signal } else { muted })
                            .child(if busy > 0 {
                                crate::i18n::UI_N_ACTIVE
                                    .get()
                                    .replace("{n}", &busy.to_string())
                            } else {
                                crate::i18n::UI_AGENTS_N
                                    .get()
                                    .replace("{n}", &members.len().to_string())
                            }),
                    ),
            );
        for (id, agent) in members {
            let progress = chat
                .agent_chats
                .get(id.as_str())
                .map(|log| progress(&ws.agent_steps, id, log));
            let asked = chat.approval_waits_on(id);
            card = card.child(figure(id, agent, progress, asked, cx));
        }
        stage = stage.child(card);
    }
    div()
        .flex()
        .flex_col()
        .gap_4()
        .p_5()
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .body()
                .child(
                    div().font_weight(FontWeight::MEDIUM).child(
                        crate::i18n::UI_SUBAGENTS_N
                            .get()
                            .replace("{n}", &chat.agents.len().to_string()),
                    ),
                )
                .child(
                    div()
                        .small()
                        .text_color(if working > 0 { signal } else { muted })
                        .child(
                            crate::i18n::UI_N_ACTIVE
                                .get()
                                .replace("{n}", &working.to_string()),
                        ),
                )
                .child(div().flex_1())
                .children((working < chat.agents.len()).then(|| {
                    Button::new("agents-clear-finished")
                        .fit(Height::Compact)
                        .ghost()
                        .label(crate::i18n::UI_CLEAR_FINISHED.get())
                        .tooltip(crate::i18n::UI_TAKE_THE_AGENTS_THAT_ARE_DONE_OFF.get())
                        .on_press(
                            "subagents.clear_finished",
                            cx.listener(|ws, _, _, cx| ws.clear_agents(None, cx)),
                        )
                })),
        )
        .child(stage)
}

/// One agent: its figure, its name, and a bubble with what it does now.
/// How far an agent got: its steps so far and the last thing it said.
struct Progress {
    steps: usize,
    said: Option<String>,
    /// What it does now in its model's words, while a step of it runs and said so.
    doing: Option<String>,
    /// `42% context · 1 compaction`, once known.
    context: Option<String>,
}

fn progress(
    counts: &StepCounts,
    id: &str,
    transcript: &crate::pages::chat::transcript::Log,
) -> Progress {
    use crate::pages::chat::transcript::Item;
    let steps = counts.of(id, transcript);
    // The last answer is near the end; a step between them is passed, not counted.
    let said = transcript.items.iter().rev().find_map(|item| match item {
        Item::Assistant { text, .. } => text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_owned),
        _ => None,
    });
    Progress {
        steps,
        said,
        doing: transcript.work(now_ms()).and_then(|work| work.description),
        context: transcript.context_line(),
    }
}

/// The steps each subagent took, counted once for each shape of its chat: the list is
/// drawn again for every tick of a mascot, and a long chat holds thousands of items.
#[derive(Default)]
pub struct StepCounts(RefCell<HashMap<String, (u64, usize)>>);

impl StepCounts {
    fn of(&self, id: &str, transcript: &crate::pages::chat::transcript::Log) -> usize {
        use crate::pages::chat::transcript::Item;
        let shape = transcript.shape();
        let mut counts = self.0.borrow_mut();
        if let Some(&(seen, steps)) = counts.get(id)
            && seen == shape
        {
            return steps;
        }
        let steps = transcript
            .items
            .iter()
            .filter(|item| matches!(item, Item::Tool(_)))
            .count();
        counts.insert(id.to_owned(), (shape, steps));
        steps
    }
}

fn figure(
    id: &str,
    agent: &Agent,
    progress: Option<Progress>,
    asked: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let muted = theme.foreground.mix_oklab(theme.muted_foreground, 0.16);
    let (signal, success, danger, hover) = (
        theme.primary,
        theme.success,
        theme.danger,
        theme.list_active,
    );
    let color = match agent.state {
        AgentState::Done => success.opacity(0.8),
        AgentState::Failed => danger,
        _ => signal,
    };
    // What it does now, as the chat's live line says it: its step's description while
    // a step runs and said so, else the fixed words of the kind of its state.
    use dusk_protocol::thread::LiveKind;
    let doing = progress
        .as_ref()
        .and_then(|p| p.doing.clone())
        .filter(|_| matches!(agent.state, AgentState::Tool(_)));
    let status = doing.clone().unwrap_or_else(|| {
        match &agent.state {
            AgentState::Thinking => crate::i18n::shared(LiveKind::Thinking.label()),
            AgentState::Writing => crate::i18n::shared(LiveKind::Answering.label()),
            AgentState::Tool(name) => crate::i18n::shared(LiveKind::of_tool(name).label()),
            AgentState::Done => crate::i18n::UI_DONE.get(),
            AgentState::Failed => crate::i18n::UI_FAILED.get(),
        }
        .to_owned()
    });
    let open = id.to_owned();
    div()
        .id(SharedString::from(format!("agents-row-{id}")))
        .focusable_row(cx)
        .role(Role::Button)
        .aria_label(format!("Open {}", agent.name))
        .aria_description(status.clone())
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .p_2()
        .rounded(px(crate::ui::radius::M))
        .cursor_pointer()
        .hover(move |row| row.bg(hover))
        .press(hover, cx)
        .bg(theme.background.opacity(0.65))
        .child(if agent.working() && !crate::ui::motion::still(cx) {
            div()
                .w(px(3.))
                .h(px(32.))
                .rounded_full()
                .bg(color)
                .looping(std::time::Duration::from_millis(1800), |bar, t| {
                    bar.opacity(0.65 - 0.35 * (t * std::f32::consts::TAU).cos())
                })
                .breathing()
                .into_any_element()
        } else {
            div()
                .w(px(3.))
                .h(px(32.))
                .rounded_full()
                .bg(color)
                .into_any_element()
        })
        .child(mascot::render(
            SharedString::from(format!("mascot-{id}")),
            &agent.state,
            color,
            3.0,
        ))
        // What it was asked first, then what it does now, then what it last said.
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .meta()
                                .font_weight(FontWeight::MEDIUM)
                                .child(agent.name.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .meta()
                                .text_color(muted)
                                .child(about(agent)),
                        ),
                )
                .child(
                    div().small().truncate().child(
                        crate::pages::chat::keys::mask(&headline(&agent.task), cx).into_owned(),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .id(SharedString::from(format!("agents-doing-{id}")))
                                .flex_1()
                                .min_w_0()
                                .meta()
                                .truncate()
                                .text_color(if agent.state == AgentState::Done {
                                    muted
                                } else {
                                    color
                                })
                                .when_some(doing, |line, doing| {
                                    let tip = SharedString::from(doing);
                                    line.tooltip(move |window, cx| {
                                        Tooltip::new(tip.clone()).build(window, cx)
                                    })
                                })
                                .child(status),
                        )
                        .children(progress.as_ref().filter(|p| p.steps > 0).map(|p| {
                            div().meta().flex_none().text_color(muted).child(
                                crate::i18n::UI_STEPS_N
                                    .get()
                                    .replace("{n}", &p.steps.to_string()),
                            )
                        }))
                        .children(progress.as_ref().and_then(|p| p.context.clone()).map(
                            |context| div().meta().flex_none().text_color(muted).child(context),
                        ))
                        .child(
                            div()
                                .meta()
                                .flex_none()
                                .text_color(muted)
                                .child(clock_words(agent.run_ms(now_ms()))),
                        ),
                )
                .children(progress.and_then(|p| p.said).map(|said| {
                    div().meta().text_color(muted).truncate().child(format!(
                        "\u{201C}{}\u{201D}",
                        crate::pages::chat::keys::mask(&said, cx)
                    ))
                })),
        )
        // One agent is stopped or put away from its own row; the row itself opens it. One
        // a request of the user's waits on is not put away before it is answered.
        .children((!asked || agent.working()).then(|| {
            if agent.working() {
                let id = id.to_owned();
                Button::new(SharedString::from(format!("agent-stop-{id}")))
                    .fit_square(Height::Compact)
                    .ghost()
                    .icon(IconName::Square)
                    .tooltip(crate::i18n::UI_STOP_THIS_AGENT.get())
                    .on_press(
                        "subagents.stop",
                        cx.listener(move |ws, _, _, cx| {
                            cx.stop_propagation();
                            ws.stop_agent(&id, cx);
                        }),
                    )
            } else {
                let id = id.to_owned();
                Button::new(SharedString::from(format!("agent-clear-{id}")))
                    .fit_square(Height::Compact)
                    .ghost()
                    .icon(IconName::Close)
                    .tooltip(crate::i18n::UI_TAKE_IT_OFF_THE_LIST.get())
                    .on_press(
                        "subagents.clear",
                        cx.listener(move |ws, _, _, cx| {
                            cx.stop_propagation();
                            ws.clear_agents(Some(&id), cx);
                        }),
                    )
            }
        }))
        .child(widgets::icon(IconName::ChevronRight, muted))
        .on_press(
            "subagents.open",
            cx.listener(move |ws, _, window, cx| {
                ws.open_agent_chat(&open, cx);
                ws.modal_focus.focus(window, cx);
            }),
        )
}

/// `backend-engineer · gpt-5.5 · high`: the row is narrow, so the model goes without its
/// provider and the effort without its word; the agent's own chat names both in full.
fn about(agent: &Agent) -> String {
    let model = agent
        .model
        .as_deref()
        .map(dusk_protocol::thread::short_model);
    let effort = agent.effort.map(|effort| effort.name().to_owned());
    [Some(agent.role.clone()), model, effort]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{00B7} ")
}

/// A task in one line: its first line that says something, markdown marks off. A brief
/// is pages long, and the row is for telling the agents apart.
fn headline(task: &str) -> String {
    task.lines()
        .map(|line| line.trim().trim_start_matches(['#', '-', '*', ' ']))
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned()
}

impl Workspace {
    /// Asks the core how full the context of each subagent of the shown chat is, or of
    /// agent `only`, when this window heard nothing of it: an agent that worked before
    /// the chat was open here sent its numbers to no one.
    pub fn read_agent_contexts(&mut self, only: Option<&str>, cx: &mut Context<Self>) {
        use dusk_protocol::client::{Answer, Command};
        let Some(parent) = self.shown.clone() else {
            return;
        };
        let Some(chat) = self.chats.get(&parent) else {
            return;
        };
        let unknown: Vec<String> = chat
            .agents
            .keys()
            .filter(|id| only.is_none_or(|only| only == id.as_str()))
            .filter(|id| {
                chat.agent_chats
                    .get(id.as_str())
                    .is_none_or(|log| log.context_unknown())
            })
            .cloned()
            .collect();
        for agent in unknown {
            let (asked, parent) = (agent.clone(), parent.clone());
            self.core.call(
                cx,
                move |client| async move {
                    let thread_id = Some(asked);
                    client.command(Command::Context { thread_id }).await
                },
                move |ws, result, cx| match result {
                    Ok(Answer::Context(report)) => {
                        if let Some(chat) = ws.chats.get_mut(&parent) {
                            let log = chat.agent_chats.entry(agent).or_default();
                            log.context_report(&report);
                            cx.notify();
                        }
                    }
                    Ok(_) => {}
                    // The line is an extra: the list stands without it.
                    Err(error) => tracing::warn!("no context for agent {agent}: {error:#}"),
                },
            );
        }
    }
}
