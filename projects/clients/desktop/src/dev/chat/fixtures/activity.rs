//! Simulate live agent work, tool calls and queued drafts.

use super::*;

/// `fake=activity-thinking|stalled|writing|planning|steps|command|command-open|mcp|agents|waiting|compacting`: a
/// turn of the shown chat in each kind of work the working row tells apart (`fake=retry`
/// and `fake=unreachable` are the held one).
pub(super) fn activity(
    ws: &mut Workspace,
    shown: &str,
    kind: &str,
    turn: dusk_protocol::thread::Turn,
) {
    use dusk_protocol::{
        model::{ModelEvent, ToolCall},
        thread::{LiveTurn, ThreadEvent},
        tools::{ApprovalRequest, Request, ToolResult},
    };
    let Some(chat) = ws.chats.get_mut(shown) else {
        return;
    };
    let call = |id: &str, name: &str, arguments: serde_json::Value| {
        ThreadEvent::ToolStarted(ToolCall {
            id: id.into(),
            name: name.into(),
            arguments,
        })
    };
    let done = |id: &str, failed: bool| {
        let mut result = ToolResult::text(if failed { "exit 1" } else { "ok" }.into());
        result.is_error = failed;
        ThreadEvent::ToolFinished {
            call_id: id.into(),
            result,
        }
    };
    let started = ThreadEvent::TurnStarted(turn);
    // One kind after another in the same turn, so the row's words swap as they do live.
    if !chat.working {
        chat.apply(started.clone());
    }
    let steps = chat.items.len();
    let events = match kind {
        // A thought with a title: the line says Thinking, whatever the title is.
        "thinking" => vec![ThreadEvent::Model(ModelEvent::Reasoning(
            "**Tracing why the cache misses after a restart**\n\nLet me look.".into(),
        ))],
        "stalled" => Vec::new(),
        "writing" => vec![ThreadEvent::Model(ModelEvent::Text(
            "The list measures a row again whenever its text grows, and a reader inside \
             that row is sent back to its top. Keeping the scroll anchor through the measure"
                .into(),
        ))],
        // The call of an edit is still streaming: the row says its description already.
        "editing" => vec![
            ThreadEvent::Model(ModelEvent::ToolCall {
                index: 0,
                id: "edit".into(),
                name: "edit_file".into(),
            }),
            ThreadEvent::Model(ModelEvent::ToolArguments {
                index: 0,
                fragment: "{\"path\": \"src/cache.rs\", \"description\": \"Keep entries \
                           past their deadline\", \"old\": \"fn get"
                    .into(),
            }),
        ],
        "planning" => vec![
            ThreadEvent::Tasks(tasks(now_ms())),
            call("plan", "tasks", serde_json::json!({ "action": "add" })),
        ],
        "steps" => vec![
            call(
                "read",
                "read_file",
                serde_json::json!({
                    "path": "src/cache.rs",
                    "description": "Read how the cache stores its entries",
                }),
            ),
            done("read", false),
            call(
                "test",
                "run_command",
                serde_json::json!({ "command": "cargo test -p cache", "description": "Run the cache tests" }),
            ),
            done("test", true),
            // Two calls of an MCP server's tools, with and without a description.
            call(
                "note",
                "pentacore__remember",
                serde_json::json!({
                    "text": "The cache keeps entries past their deadline",
                    "description": "Note why the cache misses after a restart",
                }),
            ),
            done("note", false),
            call(
                "notes",
                "pentacore__list_notes",
                serde_json::json!({ "topic": "cache" }),
            ),
            done("notes", false),
            call(
                "find",
                "search_files",
                serde_json::json!({
                    "query": "deadline",
                    "description": "Find every place that sets or reads an entry's deadline \
                                    across the workspace, including the tests",
                }),
            ),
        ],
        // A command runs: unfolded, its step carries the button that sends it away.
        "command" | "command-open" => vec![
            call(
                "read",
                "read_file",
                serde_json::json!({
                    "path": "src/cache.rs",
                    "description": "Read how the cache stores its entries",
                }),
            ),
            done("read", false),
            call(
                "test",
                "run_command",
                serde_json::json!({
                    "command": "cargo test -p cache -- --nocapture",
                    "description": "Run the cache tests with their output",
                }),
            ),
        ],
        // An MCP server's tool runs: the live line names its server.
        "mcp" => vec![
            call(
                "read",
                "read_file",
                serde_json::json!({
                    "path": "src/cache.rs",
                    "description": "Read how the cache stores its entries",
                }),
            ),
            done("read", false),
            call(
                "note",
                "pentacore__remember",
                serde_json::json!({
                    "text": "The cache keeps entries past their deadline",
                    "description": "Note why the cache misses after a restart",
                }),
            ),
        ],
        "agents" => {
            let mut events = Vec::new();
            for agent in ["a", "b", "c"] {
                let id = format!("ask-{agent}");
                events.push(call(
                    &id,
                    "ask_agent",
                    serde_json::json!({ "task": "Review" }),
                ));
                events.push(ThreadEvent::SubagentStarted {
                    call_id: id,
                    thread_id: format!("agent-{agent}"),
                    agent: "general".into(),
                    task: "Review the change".into(),
                    effort: None,
                    model: None,
                    task_id: None,
                });
            }
            events.push(ThreadEvent::AgentsWorking(true));
            events.push(ThreadEvent::Subagent {
                thread_id: "agent-b".into(),
                event: Box::new(ThreadEvent::Idle),
            });
            events
        }
        "waiting" => vec![
            call(
                "publish",
                "run_command",
                serde_json::json!({ "command": "cargo publish" }),
            ),
            ThreadEvent::Approval(ApprovalRequest {
                id: 91,
                request: Request::Command {
                    command: "cargo publish -p cache".into(),
                },
                session: None,
                steps: Vec::new(),
                diff: None,
            }),
        ],
        "compacting" => vec![ThreadEvent::CompactionStarted],
        other => {
            eprintln!("no such activity: {other}");
            Vec::new()
        }
    };
    for event in events {
        chat.apply(event);
    }
    match kind {
        // Nothing came for a long while: the turn's only event is forty seconds old.
        "stalled" => {
            chat.live = LiveTurn::default();
            chat.live.apply(&started, now_ms() - 40_000);
        }
        // The steps unfolded, so each state's mark is in sight.
        "steps" | "command-open" => {
            ws.unfolded.insert((
                shown.to_owned(),
                steps | crate::pages::chat::messages::ACTIVITY,
            ));
        }
        _ => {}
    }
}
