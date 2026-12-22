//! Screenshot scenarios for agents.

use super::*;

pub(super) fn roster(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        model::{ModelEvent, ToolCall},
        thread::ThreadEvent,
    };
    let roles = [
        ("backend-engineer", "Add expiry to the cache"),
        ("web-security-specialist", "Check the cache key handling"),
        ("qa-engineer", "Write tests for expiry"),
        ("code-reviewer", "Review the diff of src/lib.rs"),
        ("sre-engineer", "Measure memory growth"),
        ("docs", "Read the old notes"),
        ("general", "Summarize the findings"),
        ("architect", "Plan the cache layout"),
    ];
    if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
        for (index, (role, task)) in roles.iter().enumerate() {
            let thread_id = format!("0000000{index}-fake");
            chat.apply(ThreadEvent::SubagentStarted {
                call_id: format!("call-{index}"),
                thread_id: thread_id.clone(),
                agent: (*role).into(),
                task: (*task).into(),
                // The tiers an agent picks: strong for review and plans, weak
                // for scouting, the chat's model for the rest.
                effort: match index {
                    3 | 7 => Some(dusk_protocol::model::Effort::High),
                    5 => Some(dusk_protocol::model::Effort::Low),
                    _ => Some(dusk_protocol::model::Effort::Medium),
                },
                model: Some(
                    match index {
                        3 | 7 => "chatgpt/gpt-6.1-sol",
                        5 => "openrouter/qwen3.5-plus",
                        _ => "chatgpt/gpt-5.5",
                    }
                    .into(),
                ),
                task_id: None,
            });
            let inner = match index {
                1 => Some(ThreadEvent::ToolStarted(ToolCall {
                    id: "t1".into(),
                    name: "search_files".into(),
                    arguments: serde_json::json!({"pattern": "ttl"}),
                })),
                2 => Some(ThreadEvent::Model(ModelEvent::Text("fn expired".into()))),
                3 => Some(ThreadEvent::ToolStarted(ToolCall {
                    id: "t3".into(),
                    name: "run_command".into(),
                    arguments: serde_json::json!({"command": "cargo test"}),
                })),
                4 => Some(ThreadEvent::Idle),
                5 => Some(ThreadEvent::ToolStarted(ToolCall {
                    id: "t5".into(),
                    name: "read_file".into(),
                    arguments: serde_json::json!({"path": "notes.md"}),
                })),
                6 => Some(ThreadEvent::Failed("the provider is unavailable".into())),
                7 => Some(ThreadEvent::ToolStarted(ToolCall {
                    id: "t7".into(),
                    name: "update_plan".into(),
                    arguments: serde_json::json!({}),
                })),
                _ => None,
            };
            if let Some(event) = inner {
                chat.apply(ThreadEvent::Subagent {
                    thread_id,
                    event: Box::new(event),
                });
            }
        }
    }
    cx.notify();
}
pub(super) fn chat(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    // A subagent's chat with a run of steps and an answer, in the window.
    use crate::pages::chat::transcript::Item;
    use dusk_protocol::thread::{Tool, ToolState};
    let step = |index: usize, name: &str, detail: &str| {
        Item::Tool(Tool {
            call_id: format!("c{index}"),
            name: name.into(),
            detail: detail.into(),
            description: None,
            arguments: format!("{{\"path\": \"{detail}\"}}"),
            output: "ok".into(),
            state: ToolState::Done,
        })
    };
    // A step with long arguments and a multi-line answer, to show the selectable
    // Arguments and Answer cells; it is left unfolded below.
    let long = Item::Tool(Tool {
        call_id: "c0".into(),
        name: "run_command".into(),
        detail: "cargo test -p cache --all-features".into(),
        description: Some("Run every cache test with all features".into()),
        arguments: "{\"command\": \"cargo test -p cache --all-features -- --nocapture expiry\", \
                     \"cwd\": \"/Users/me/work/cache\", \"timeout_ms\": 120000}"
            .into(),
        output: "running 3 tests\ntest ttl::expires_after_deadline ... ok\n\
                         test ttl::keeps_live_entries ... ok\ntest ttl::evicts_on_read ... ok\n\
                         test result: ok. 3 passed; 0 failed"
            .into(),
        state: ToolState::Done,
    });
    let mut inner = crate::pages::chat::transcript::Log::default();
    inner.push(
        Item::User {
            text: "Add expiry to the cache".into(),
            sequence: Some(1),
            answered: Vec::new(),
        },
        0,
    );
    inner.push(long, 0);
    inner.push(step(2, "read_file", "src/cache.rs"), 0);
    inner.push(step(2, "search_files", "ttl"), 0);
    inner.push(step(3, "run_command", "cargo test"), 0);
    inner.push(step(4, "run_command", "cargo clippy"), 0);
    inner.push(
        Item::Assistant {
            text: "Entries now expire after the time set in `ttl`; the tests pass.".into(),
            // Long enough to scroll, so the copy button rides down the open block.
            reasoning: (1..=30)
                .map(|line| {
                    format!(
                        "Line {line}: the entry keeps its deadline beside the value, \
                                 so a read can drop it without a second lookup."
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        },
        0,
    );
    // A picture it showed, whose title and caption select and copy.
    inner.push(
        Item::Image {
            card: dusk_protocol::tools::Card {
                id: "0000-face".into(),
                title: Some("Entry lifetime".into()),
                description: Some("Stored at t0, readable until t0 + ttl.".into()),
                ..Default::default()
            },
            call_id: None,
            aside: false,
        },
        0,
    );
    if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
        chat.agent_chats.insert("fake-agent".into(), inner);
    }
    // Unfold the run and its first step, so its Arguments and Answer show.
    use crate::pages::chat::messages::{RUN, STEP};
    ws.unfolded.insert(("fake-agent".into(), 1 | RUN));
    ws.unfolded.insert(("fake-agent".into(), 1 | STEP));
    ws.unfolded.insert(("fake-agent".into(), 6));
    ws.modal = Some(Modal::AgentChat {
        agent: "fake-agent".into(),
        name: "backend-engineer".into(),
    });
    cx.notify();
}

/// `fake=agentchat-N`: a subagent of the shown chat at work, whose chat holds N steps,
/// each after a thought and a short answer, with code and paths, and long wrapped lines last:
/// the window to scroll fast and to time with `frames=`.
pub(super) fn long_agent_chat(ws: &mut Workspace, count: &str, cx: &mut Context<Workspace>) {
    use crate::pages::chat::transcript::{Item, Log};
    use dusk_protocol::thread::{ThreadEvent, Tool, ToolState};
    let count: usize = count.parse().unwrap_or(300);
    let agent = "fake-long".to_owned();
    let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) else {
        eprintln!("fake=agentchat-N needs a shown chat: chat or fake=chat first");
        return;
    };
    chat.apply(ThreadEvent::SubagentStarted {
        call_id: "call-long".into(),
        thread_id: agent.clone(),
        agent: "backend-engineer".into(),
        task: "Add expiry to the cache".into(),
        effort: Some(dusk_protocol::model::Effort::Medium),
        model: Some("chatgpt/gpt-5.5".into()),
        task_id: None,
    });
    let mut inner = Log::default();
    inner.push(
        Item::User {
            text: "Add expiry to the cache, test it, and say what changed.".into(),
            sequence: Some(1),
            answered: Vec::new(),
        },
        0,
    );
    for step in 0..count {
        let text = match step % 4 {
            0 => format!(
                "Step {step}: `src/cache.rs` keeps the deadline beside the value.\n\n\
                 ```rust\nfn expired(&self, now: Instant) -> bool {{\n    self.deadline <= now\n}}\n```"
            ),
            1 => format!("Reading the tests of step {step}, then running them."),
            _ => String::new(),
        };
        inner.push(
            Item::Assistant {
                text,
                reasoning: format!(
                    "Thought {step}: a read drops an entry past its deadline.\n\
                     The writer sets it from `ttl`; nothing else touches it."
                ),
            },
            0,
        );
        let (name, detail) = match step % 3 {
            0 => ("read_file", format!("src/cache/part_{step}.rs")),
            1 => ("search_files", format!("ttl_{step}")),
            _ => ("run_command", format!("cargo test -p cache step_{step}")),
        };
        inner.push(
            Item::Tool(Tool {
                call_id: format!("long-{step}"),
                name: name.into(),
                detail: detail.clone(),
                description: None,
                arguments: format!("{{\"path\": \"{detail}\"}}"),
                output: "ok".into(),
                state: ToolState::Done,
            }),
            0,
        );
    }
    // Long lines that wrap, as a stack trace does: the row a reader scrolls up inside.
    let trace: Vec<String> = (0..60)
        .map(|line| {
            format!(
                "{line}: 0x108f15734 Builtins_CEntry_Return1_ArgvOnStack_NoBuiltinExit \
                 [/opt/homebrew/Cellar/node/25.9.0_2/lib/libnode.141.dylib] frame {line} of the trace"
            )
        })
        .collect();
    inner.push(
        Item::Assistant {
            text: trace.join("\n\n"),
            reasoning: String::new(),
        },
        0,
    );
    inner.working = true;
    chat.agent_chats.insert(agent.clone(), inner);
    ws.modal = Some(Modal::AgentChat {
        agent,
        name: "backend-engineer".into(),
    });
    cx.notify();
}
