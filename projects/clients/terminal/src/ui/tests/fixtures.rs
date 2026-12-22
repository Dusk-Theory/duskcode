//! Chat histories, agent state and project changes for layout tests.

use super::*;

pub(super) fn thread(id: &str, title: &str) -> Thread {
    Thread {
        id: id.into(),
        source: "tui".into(),
        created_at: 0,
        title: Some(title.into()),
        active_at: dusk_protocol::system::now_ms() - 3_600_000,
        parent_thread_id: None,
        agent: None,
        name: None,
        project: Some("shop".into()),
        temporary: false,
        owner: None,
        unread: false,
        pulls: Vec::new(),
        branch: None,
    }
}

/// A chat with a question, an answer with a list, code and a table, and a notice.
pub(super) fn chat() -> App {
    let mut app = test_app();
    app.title = Some("Fix the flaky checkout test".into());
    app.provider_available = true;
    app.mode = "MAIN".into();
    app.folder = "shop".into();
    app.transcript
        .add_user("Why does the checkout test fail on CI but pass here?");
    app.apply(ThreadEvent::Model(ModelEvent::Text(
        "The test reads the clock twice.\n\n- `cart.rs` rounds to seconds\n- CI is slower\n\n\
         ```rust\nlet now = Clock::now();\nassert_eq!(order.at, now);\n```\n\n\
         | file | change |\n| --- | --- |\n| cart.rs | freeze the clock |\n"
            .into(),
    )));
    app.activity = Activity::Idle;
    app.transcript
        .notice("the tests pass now", crate::app::Tone::Success);
    app
}

pub(super) fn tabbed() -> App {
    let mut app = chat();
    for title in ["Release notes", "Billing export", "Night build", "Scratch"] {
        app.new_tab();
        app.title = Some(title.into());
    }
    app
}

pub(super) fn asked() -> App {
    let mut app = chat();
    app.activity = Activity::Tool("shell".into());
    app.approvals
        .push(approval_batch(2, "cargo test --workspace"));
    app
}

pub(super) fn questioned() -> App {
    let mut app = chat();
    app.ask_question(Question {
        question: "Which database should the migration target first?".into(),
        options: ["staging", "production", "both", "neither", "ask ops"]
            .map(String::from)
            .to_vec(),
        multiple: false,
    });
    app
}

pub(super) fn with(panel: Panel) -> App {
    let mut app = chat();
    app.panel = Some(panel);
    app
}

pub(super) fn providers() -> Vec<ProviderStatus> {
    vec![ProviderStatus {
        name: "openai".into(),
        kind: Default::default(),
        models: Ok(vec![
            Model {
                id: "gpt-large".into(),
                context_window: Some(400_000),
                max_output: Some(32_000),
            },
            Model {
                id: "gpt-small".into(),
                context_window: None,
                max_output: None,
            },
        ]),
        balance: None,
        limits: None,
        enabled: true,
        failure: None,
        hidden: Vec::new(),
    }]
}

/// A chat that asked `count` agents: the first on a tool, the second thinking, the rest
/// done.
pub(super) fn with_agents(count: usize) -> App {
    let mut app = chat();
    app.activity = Activity::Thinking;
    let names = ["scout", "tests", "docs", "lint", "bench", "notes"];
    for (at, name) in names.iter().take(count).enumerate() {
        app.start_subagent(
            format!("agent-{name}"),
            "general".into(),
            format!("look into the {name}"),
            (None, None),
            None,
            None,
        );
        let agent = app.subagents.last_mut().expect("the agent");
        agent.started_at = at as i64;
        match at {
            0 => agent.state = AgentState::Tool("run_command".into()),
            1 => {}
            _ => {
                agent.state = AgentState::Done;
                agent.finished_at = Some(100 + at as i64);
            }
        }
    }
    app
}

/// The same with the view of its first agent open, as a click on its row opens it.
pub(super) fn agent_view(count: usize) -> App {
    let mut app = with_agents(count);
    let mut transcript = Transcript::default();
    transcript.add_user("look into the scout");
    transcript.notice(
        "The slow part is the join on orders.",
        crate::app::Tone::Info,
    );
    app.panel = Some(Panel::Agent(AgentWindow::new(
        "agent-scout".into(),
        None,
        transcript,
    )));
    app
}
/// A chat whose agent ran a command that changed files: `changes` are what the core's
/// ledger holds for that step, newest first as the core lists them.
pub(super) fn edited(changes: Vec<dusk_protocol::project::FileChange>, failed: bool) -> App {
    use dusk_protocol::{model::ToolCall, tools::ToolResult};
    let mut app = test_app();
    app.title = Some("Fix the flaky checkout test".into());
    app.provider_available = true;
    app.mode = "MAIN".into();
    app.transcript
        .add_user("Freeze the clock in the cart tests.");
    app.apply(ThreadEvent::ToolStarted(ToolCall {
        id: "call".into(),
        name: "run_command".into(),
        arguments: serde_json::json!({
            "command": "apply the patch",
            "description": "freeze the clock",
        }),
    }));
    app.apply(ThreadEvent::ToolFinished {
        call_id: "call".into(),
        result: ToolResult {
            is_error: failed,
            content: if failed {
                "error: the patch does not apply"
            } else {
                "ok"
            }
            .into(),
            exit_code: Some(i32::from(failed)),
            artifacts: Vec::new(),
        },
    });
    app.apply(ThreadEvent::Model(ModelEvent::Text(
        "The clock is frozen now.".into(),
    )));
    app.activity = Activity::Idle;
    app.transcript.set_changes(changes);
    app
}

/// The file changes the captures and tests draw, by name.
pub(super) fn change_sets() -> Vec<(&'static str, Vec<dusk_protocol::project::FileChange>)> {
    use crate::ui::text::diff::tests::{MODIFIED, change, long};
    use dusk_protocol::project::EditKind;
    let removed = "@@ -1,3 +0,0 @@\n-pub fn now() -> Instant {\n-    Instant::now()\n-}\n";
    let added = "@@ -3,0 +4,2 @@\n+\n+pub mod clock;\n";
    vec![
        (
            "modify",
            vec![change("src/cart.rs", EditKind::Modified, Some(MODIFIED))],
        ),
        (
            "add",
            vec![change("src/lib.rs", EditKind::Modified, Some(added))],
        ),
        (
            "remove",
            vec![change("src/time.rs", EditKind::Modified, Some(removed))],
        ),
        (
            "new file",
            vec![change(
                "docs/clock-notes.md",
                EditKind::Created,
                Some(&long(40)),
            )],
        ),
        (
            "delete",
            vec![change("src/time.rs", EditKind::Deleted, Some(removed))],
        ),
        // The ledger knows no rename: it is the old file deleted and the new one made.
        (
            "rename",
            vec![
                change("src/clock.rs", EditKind::Created, Some(&long(3))),
                change("src/time.rs", EditKind::Deleted, Some(removed)),
            ],
        ),
        (
            "binary",
            vec![change("assets/logo.png", EditKind::Modified, None)],
        ),
    ]
}
