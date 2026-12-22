//! Screenshot scenarios for conversation.

use super::*;

pub(super) fn audio(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    // A chat that holds a sound card, to look at the player.
    use crate::pages::chat::transcript::{Item, Transcript};
    let mut chat = Transcript::default();
    chat.push(
        Item::User {
            text: "Say it once more, slower".into(),
            sequence: Some(1),
            answered: Vec::new(),
        },
        0,
    );
    chat.push(
        Item::Audio(dusk_protocol::tools::Card {
            id: "0192-ab".into(),
            title: Some("scales-voice-b-revised.mp3".into()),
            mime_type: "audio/mpeg".into(),
            duration_ms: 6_000,
            kind: dusk_protocol::tools::CardKind::Audio,
            ..Default::default()
        }),
        0,
    );
    // A sound the user sent, and work handed to a subagent with its model.
    chat.push(
        Item::User {
            text: format!(
                "Compare it with mine {}",
                dusk_protocol::thread::sound_tag("0192-cd", "/Users/me/voice-take.m4a")
            ),
            sequence: Some(2),
            answered: Vec::new(),
        },
        0,
    );
    chat.push(
        Item::Tool(dusk_protocol::thread::Tool {
            call_id: "ask-1".into(),
            name: "ask_agent".into(),
            detail: "Compare the two takes".into(),
            description: None,
            arguments: "{}".into(),
            output: String::new(),
            state: dusk_protocol::thread::ToolState::Running,
        }),
        0,
    );
    chat.apply(dusk_protocol::thread::ThreadEvent::SubagentStarted {
        call_id: "ask-1".into(),
        thread_id: "0000000a-fake".into(),
        agent: "general".into(),
        task: "Compare the two takes".into(),
        effort: None,
        model: Some("chatgpt/gpt-5.5".into()),
        task_id: None,
    });
    ws.chats.insert("demo".into(), chat);
    ws.shown = Some("demo".into());
    cx.notify();
}
pub(super) fn event(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        thread::ThreadEvent,
        tools::{ApprovalRequest, Question, Request},
    };
    if value == "sources" {
        crate::dev::sources::fake_sources(ws, cx);
        return;
    }
    let event = match value {
                "question" => ThreadEvent::Question(Question {
                    question: "Which cache should get() use for expired entries?".into(),
                    options: vec![
                        "Remove them when read (recommended)".into(),
                        "Keep them and mark as stale".into(),
                        "Evict on a timer".into(),
                    ],
                    multiple: false,
                }),
                // The chat tells its own model, not the one new chats start with.
                "model-own" => ThreadEvent::ModelSelected {
                    name: "deepseek/deepseek-chat".into(),
                    input_limit: 128_000,
                    effort: Some(dusk_protocol::model::Effort::High),
                },
                "approval-long" => ThreadEvent::Approval(ApprovalRequest {
                    id: 2,
                    request: Request::Command {
                        command: (0..60).fold(
                            "python3 - <<'EOF'\nimport json, pathlib\n".to_owned(),
                            |text, line| {
                                text + &format!(
                                    "print(json.dumps({{'row': {line}, 'path': str(pathlib.Path.cwd() / 'data' / 'part-{line}.json')}}))\n"
                                )
                            },
                        ) + "EOF",
                    },
                    session: None,
                    steps: Vec::new(),
                    diff: None,
                }),
                // A write outside the project, with the change a yes applies.
                "approval-diff" => ThreadEvent::Approval(ApprovalRequest {
                    id: 3,
                    request: Request::Path {
                        path: "/etc/nginx/sites-enabled/cache.conf".into(),
                        write: true,
                    },
                    session: Some("/etc/nginx/sites-enabled".into()),
                    steps: Vec::new(),
                    diff: Some(
                        "@@ -4,7 +4,8 @@\n server {\n     listen 443 ssl;\n     server_name \
                         cache.example.org;\n-    proxy_cache_valid 200 10m;\n+    \
                         proxy_cache_valid 200 60m;\n+    proxy_cache_use_stale updating;\n     \
                         location / {\n         proxy_pass http://127.0.0.1:8080;\n     }\n"
                            .into(),
                    ),
                }),
                _ => ThreadEvent::Approval(ApprovalRequest {
                    id: 1,
                    request: Request::Command {
                        command: "cargo test --workspace".into(),
                    },
                    session: Some("cargo".into()),
                    steps: Vec::new(),
                    diff: None,
                }),
            };
    if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
        chat.apply(event);
    }
    cx.notify();
}
