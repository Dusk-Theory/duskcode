//! Screenshot scenarios for tasks.

use super::*;

pub(super) fn plans(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let plan =
        |name: &str, bytes: u64, current: bool, finished: bool| dusk_protocol::thread::PlanFile {
            source_id: format!("plan-{name}"),
            name: name.to_owned(),
            bytes,
            written_at: 0,
            current,
            finished,
        };
    ws.plan.text = Some(
        "# Ship the settings profiles\n\n- [x] Read how config layers load\n\
                 - [x] Profiles in their own folders\n- [ ] Switch a chat's profile from \
                 the composer\n- [ ] Migrate the old project layers\n"
            .to_owned(),
    );
    ws.plan.plans = vec![
        plan("plan.md", 212, true, false),
        plan("settings-scoping.md", 1840, false, false),
        plan("first-pass.md", 960, false, true),
        plan("spike-notes.md", 3120, false, false),
    ];
    ws.plan.chat = ws.shown.clone();
    cx.notify();
}
pub(super) fn overview(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    ws.overview.chat = ws.shown.clone();
    ws.overview.overview = Some(Default::default());
    ws.overview.plan = Some(dusk_protocol::thread::PlanCounts {
        open: 120,
        claimed: 4,
        running: 6,
        blocked: 10,
        review: 5,
        done: 50,
        failed: 5,
    });
    cx.notify();
}
pub(super) fn fake_jobs(ws: &mut Workspace, open: bool, cx: &mut Context<Workspace>) {
    let now = dusk_protocol::system::now_ms();
    let job = |id: &str, name: &str, command: &str, status: &str, ran: i64, done: bool| {
        dusk_protocol::thread::JobInfo {
            job_id: id.to_owned(),
            name: name.to_owned(),
            command: command.to_owned(),
            status: status.to_owned(),
            running: !done,
            stoppable: !done,
            started_at: now - ran,
            finished_at: done.then_some(now - 5_000),
        }
    };
    ws.jobs = vec![
        job(
            "job-1",
            "Build the release binary",
            "cargo build --release -p dusk_desktop",
            "completed",
            182_000,
            true,
        ),
        job(
            "job-2",
            "Run the test suite",
            "cargo test --workspace -- --test-threads 4 2>&1 | tail -40",
            "failed",
            95_000,
            true,
        ),
        job(
            "job-3",
            "Watch the web client",
            "cd projects/clients/browser && trunk watch --release",
            "running",
            41_000,
            false,
        ),
        job(
            "job-4",
            "npm run lint",
            "npm run lint",
            "cancelled",
            12_000,
            true,
        ),
    ];
    // A home without a provider would show the welcome over the chat.
    ws.welcome.page = None;
    ws.job_open = open.then(|| {
        (
            "job-2".to_owned(),
            Some(
                "exit code: 101\nstdout:\nrunning 214 tests\ntest thread::job::tests::a_job_name_is_one_short_line ... ok\n\
                 test runtime::jobs::manager::tests::a_finished_job_is_announced_once ... FAILED\n\
                 test result: FAILED. 213 passed; 1 failed\nstderr:\nerror: test failed, to rerun pass `-p dusk_core --lib`"
                    .to_owned(),
            ),
        )
    });
    cx.notify();
}

/// The shown chat's background tasks, outputs and changes, made up; or none at all.
pub(super) fn fake_session(ws: &mut Workspace, full: bool, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        project::{
            ChangeKind, ChatBranch, ChatChanges, Checks, DiffStat, FileDiff, OutputFile,
            OutputKind, PullState, PullStatus, ThreadPull,
        },
        thread::{AgentState, Subagent, transcript::Item},
        tools::{Card, CardKind},
    };
    ws.welcome.page = None;
    if !full {
        ws.jobs.clear();
        ws.job_open = None;
        ws.chat_outputs.clear();
        ws.chat_changes = Some(ChatChanges::default());
        ws.chat_files.clear();
        if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
            chat.agents.clear();
        }
        cx.notify();
        return;
    }
    fake_jobs(ws, false, cx);
    let now = dusk_protocol::system::now_ms();
    let agent =
        |id: &str, name: &str, state: AgentState, team: bool, ran: i64, ago: i64| Subagent {
            thread_id: id.to_owned(),
            name: name.to_owned(),
            role: "general".to_owned(),
            model: None,
            effort: None,
            call_id: format!("call-{id}"),
            task: "Look into it".to_owned(),
            task_id: team.then(|| "t4".to_owned()),
            ended_at: (!state.working()).then_some(now - ago),
            started_at: now - ago - ran,
            running: Vec::new(),
            state,
        };
    let agents = [
        agent(
            "fake-a1",
            "Workshop catalog tolerates",
            AgentState::Thinking,
            false,
            1_212_000,
            0,
        ),
        agent(
            "fake-a2",
            "Ember-0c",
            AgentState::Tool("run_command".into()),
            true,
            39_000,
            0,
        ),
        agent("fake-a3", "Sagan", AgentState::Done, false, 250_000, 60_000),
        agent(
            "fake-a4",
            "Averroes",
            AgentState::Failed,
            true,
            80_000,
            120_000,
        ),
    ];
    let home = ws.home.clone();
    let file = |path: &str, kind, ago: i64| OutputFile {
        path: home.join(path),
        kind,
        preview: Default::default(),
        bytes: 2048,
        modified: now - ago,
    };
    ws.chat_outputs = vec![
        file("code/app/docs/release-notes.md", OutputKind::Text, 60_000),
        file(
            "code/app/exports/usage-report.pdf",
            OutputKind::Document,
            300_000,
        ),
        file("code/app/src/cache/expiry.rs", OutputKind::Text, 900_000),
        file("Desktop/chart.png", OutputKind::Image, 1_800_000),
    ];
    if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
        for agent in agents {
            chat.agents.insert(agent.thread_id.clone(), agent);
        }
        chat.push(
            Item::Image {
                card: Card {
                    id: "0a1b2c3d".into(),
                    title: Some("Login flow".into()),
                    kind: CardKind::Image,
                    ..Card::default()
                },
                call_id: Some("call-show".into()),
                aside: false,
            },
            now - 120_000,
        );
    }
    let pull = |number: u64, title: &str, state, branch: &str| ThreadPull {
        repository: "example/app".to_owned(),
        number,
        url: format!("https://github.com/example/app/pull/{number}"),
        pull: Some(PullStatus {
            number,
            title: title.to_owned(),
            state,
            branch: branch.to_owned(),
            author: "octo-dev".to_owned(),
            created: None,
            updated: None,
            added: 44 * number,
            removed: 23 * number,
            files: Some(number),
            url: format!("https://github.com/example/app/pull/{number}"),
            checks_url: String::new(),
            checks: Checks::default(),
        }),
    };
    let changed = |path: &str, kind, added, removed| FileDiff {
        path: path.to_owned(),
        kind,
        added,
        removed,
        binary: false,
        hunks: Vec::new(),
    };
    ws.chat_files = vec![
        changed("src/cache/expiry.rs", ChangeKind::Modified, 31, 12),
        changed("src/cache/mod.rs", ChangeKind::Modified, 4, 11),
        changed("docs/release-notes.md", ChangeKind::Added, 9, 0),
    ];
    ws.chat_changes = Some(ChatChanges {
        branches: vec![
            ChatBranch {
                branch: Some("main".to_owned()),
                base: None,
                dir: ws.project_dir().unwrap_or_else(|| home.join("code/app")),
                stat: DiffStat {
                    files: 3,
                    added: 44,
                    removed: 23,
                },
            },
            ChatBranch {
                branch: Some("agent/cache-expiry".to_owned()),
                base: Some("main".to_owned()),
                dir: home.join("code/app-worktrees/agent-cache-expiry"),
                stat: DiffStat {
                    files: 9,
                    added: 177,
                    removed: 50,
                },
            },
        ],
        pulls: vec![
            pull(
                3,
                "Expire cached sessions after a day",
                PullState::Open,
                "agent/cache-expiry",
            ),
            pull(
                2,
                "Measure the cache's memory",
                PullState::Merged,
                "agent/measure",
            ),
            ThreadPull {
                repository: "example/app".to_owned(),
                number: 4,
                url: "https://github.com/example/app/pull/4".to_owned(),
                pull: None,
            },
        ],
    });
    cx.notify();
}
