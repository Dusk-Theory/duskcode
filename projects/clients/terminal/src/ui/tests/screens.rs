//! Build the screen matrix once per tested terminal size.

use super::*;

/// What makes a screen's app anew, for each size it is drawn at.
pub(super) type Make = Box<dyn Fn() -> App>;

pub(super) fn screens() -> Vec<(&'static str, Make)> {
    let panel = |make: fn() -> Panel| -> Make { Box::new(move || with(make())) };
    vec![
        ("new thread", Box::new(test_app)),
        ("chat", Box::new(chat)),
        (
            "shell line",
            Box::new(|| {
                let mut app = chat();
                app.input.set("!cargo test --workspace".into());
                app
            }),
        ),
        ("five tabs", Box::new(tabbed)),
        ("approval", Box::new(asked)),
        ("question", Box::new(questioned)),
        (
            "reply row",
            Box::new(|| {
                let mut app = chat();
                app.ask_question(Question {
                    question: "Go on?".into(),
                    options: vec!["Yes".into(), "No".into()],
                    multiple: false,
                });
                app
            }),
        ),
        (
            "busy with a queue",
            Box::new(|| {
                let mut app = chat();
                app.activity = Activity::Thinking;
                app.queued = vec!["then run the linter".into(), "and push".into()];
                app.input
                    .insert("a draft that is long enough to wrap in a narrow split");
                app
            }),
        ),
        (
            "commands",
            Box::new(|| {
                let mut app = chat();
                app.input.insert("/");
                app
            }),
        ),
        (
            "rail overlay",
            Box::new(|| {
                let mut app = chat();
                app.sidebar_overlay_open = true;
                app
            }),
        ),
        ("one agent", Box::new(|| with_agents(1))),
        ("three agents", Box::new(|| with_agents(3))),
        ("six agents", Box::new(|| with_agents(6))),
        ("agent view of one", Box::new(|| agent_view(1))),
        ("agent view of three", Box::new(|| agent_view(3))),
        ("agent view of six", Box::new(|| agent_view(6))),
        (
            "agent view with a draft",
            Box::new(|| {
                let mut app = agent_view(3);
                app.agent_draft("agent-scout")
                    .insert("check the index on orders too, and say which query it was");
                app
            }),
        ),
        ("diff failed", Box::new(|| edited(Vec::new(), true))),
        ("help", panel(|| Panel::Help)),
        ("effort", panel(|| Panel::Effort { selected: 1 })),
        (
            "chats",
            panel(|| {
                Panel::Threads(ThreadList::new(
                    vec![
                        thread("a", "Fix the flaky checkout test"),
                        thread("b", "Release notes for 2.4"),
                        thread("c", "Billing export"),
                    ],
                    Some("a"),
                    vec!["b".into()],
                ))
            }),
        ),
        (
            "settings",
            panel(|| Panel::Settings(Box::new(settings_view()))),
        ),
        (
            "settings page",
            panel(|| {
                let mut view = settings_view();
                view.category = Some(crate::app::SettingCategory::Chat);
                Panel::Settings(Box::new(view))
            }),
        ),
        (
            "welcome",
            panel(|| {
                Panel::Sheet(Box::new(Sheet::Welcome(Welcome::new(
                    Page::Access,
                    true,
                    dusk_protocol::config::ApprovalPolicy::Ask,
                    None,
                ))))
            }),
        ),
        (
            "what's new",
            panel(|| Panel::Sheet(Box::new(Sheet::WhatsNew { from: None, row: 0 }))),
        ),
        (
            "run pick",
            panel(|| {
                Panel::Sheet(Box::new(Sheet::RunPick {
                    blocks: vec!["cargo test".into(), "cargo fmt --all\ncargo clippy".into()],
                    selected: 1,
                    hits: Vec::new(),
                }))
            }),
        ),
        (
            "tasks",
            panel(|| Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default())))),
        ),
        (
            "activity log",
            panel(|| Panel::Work(Box::new(WorkPanel::Log(EventLog::default())))),
        ),
        (
            "pull requests",
            panel(|| Panel::Work(Box::new(WorkPanel::Pulls(PullList::default())))),
        ),
        (
            "projects",
            panel(|| {
                Panel::Projects(Box::new(ProjectsView {
                    projects: vec![ProjectRow {
                        project: dusk_protocol::project::Project {
                            id: "a".into(),
                            name: "shop".into(),
                            description: String::new(),
                            dir: "/work/shop".into(),
                            created_at: 0,
                        },
                        chats: 12,
                    }],
                    here: Some("a".into()),
                    ..ProjectsView::default()
                }))
            }),
        ),
        (
            "diff",
            panel(|| {
                Panel::Diff(DiffView {
                    files: vec![dusk_protocol::project::FileDiff {
                        path: "src/cart/checkout/rounding.rs".into(),
                        kind: dusk_protocol::project::ChangeKind::Modified,
                        added: 3,
                        removed: 1,
                        binary: false,
                        hunks: Vec::new(),
                    }],
                    selected: 0,
                    open: false,
                    scroll: 0,
                    git: GitBar::default(),
                })
            }),
        ),
        (
            "files",
            panel(|| {
                Panel::Files(Box::new(FilesView {
                    root: Some("/work/shop".into()),
                    project_id: Some("a".into()),
                    entries: vec![
                        dusk_protocol::project::FileEntry {
                            path: "src".into(),
                            is_dir: true,
                            change: None,
                        },
                        dusk_protocol::project::FileEntry {
                            path: "README.md".into(),
                            is_dir: false,
                            change: None,
                        },
                    ],
                    ..FilesView::default()
                }))
            }),
        ),
        (
            "file viewer",
            panel(|| {
                Panel::Files(Box::new(FilesView {
                    viewer: Some(Viewer::new(
                        "main.rs".into(),
                        Some(
                            "fn main() {\n    println!(\"a long line of code to cut\");\n}".into(),
                        ),
                    )),
                    ..FilesView::default()
                }))
            }),
        ),
        (
            "schedule form",
            panel(|| {
                Panel::ScheduleEdit(Box::new(ScheduleEditor::new(
                    vec![("a".into(), "shop".into())],
                    Some("a"),
                )))
            }),
        ),
        (
            "schedules",
            panel(|| Panel::Schedules {
                tasks: Vec::new(),
                selected: 0,
                removing: false,
            }),
        ),
        (
            "models",
            panel(|| {
                Panel::Models(ModelList::checked(
                    Some("openai/gpt-large".into()),
                    providers(),
                ))
            }),
        ),
        ("connect", panel(|| Panel::Connect(Connection::default()))),
        (
            "connect form",
            panel(|| {
                let mut form = Connection::default();
                form.pick(form.preset_at(2).expect("Anthropic"));
                Panel::Connect(form)
            }),
        ),
        (
            "plugins",
            panel(|| Panel::Plugins {
                selected: 0,
                entry: None,
            }),
        ),
        ("workshop", panel(|| Panel::Workshop(Box::default()))),
        (
            "update",
            panel(|| Panel::Update {
                info: None,
                note: Some("checking".into()),
                progress: None,
                button: None,
            }),
        ),
        (
            "paste editor",
            panel(|| Panel::Paste(PasteEditor::new(0, "one\ntwo\nthree".into()))),
        ),
        (
            "agent window",
            panel(|| {
                let mut transcript = Transcript::default();
                transcript.add_user("look for the slow query");
                transcript.add_summary("It is the join on orders.");
                Panel::Agent(AgentWindow::new("sub".into(), None, transcript))
            }),
        ),
        (
            "context",
            panel(|| Panel::Context {
                report: ContextReport {
                    total: 42_000,
                    limit: 200_000,
                    sections: Vec::new(),
                    sources: Vec::new(),
                    compactions: 1,
                    saved_tokens: 0,
                },
                row: 0,
            }),
        ),
        (
            "overview",
            panel(|| {
                Panel::Overview(Box::new(OverviewView::new(
                    Overview::default(),
                    ContextReport {
                        total: 42_000,
                        limit: 200_000,
                        sections: Vec::new(),
                        sources: Vec::new(),
                        compactions: 0,
                        saved_tokens: 0,
                    },
                )))
            }),
        ),
        (
            "jobs",
            panel(|| {
                Panel::Jobs(JobsView {
                    jobs: vec![JobInfo {
                        job_id: "j".into(),
                        name: "dev server".into(),
                        command: "npm run dev -- --port 4000".into(),
                        status: "running".into(),
                        running: true,
                        stoppable: true,
                        started_at: 0,
                        finished_at: None,
                    }],
                    selected: 0,
                    open: true,
                    output: "listening on 4000\n".into(),
                    stale: false,
                })
            }),
        ),
        (
            "sources",
            panel(|| Panel::Sources {
                sources: vec![Source {
                    source_id: "s".into(),
                    name: "requirements-for-the-checkout.md".into(),
                    file: "requirements.md".into(),
                    bytes: 12_000,
                    pinned: true,
                    delivered: false,
                    plan: false,
                }],
                selected: 0,
                removing: false,
            }),
        ),
        (
            "plans",
            panel(|| Panel::Plans {
                plans: vec![PlanFile {
                    source_id: "p".into(),
                    name: "checkout plan".into(),
                    bytes: 900,
                    written_at: 0,
                    current: true,
                    finished: false,
                }],
                selected: 0,
                asking: None,
            }),
        ),
        (
            "undo",
            panel(|| Panel::Undo {
                points: vec![UndoPoint {
                    sequence: 1,
                    text: "Why does the checkout test fail on CI but pass here?".into(),
                }],
                selected: 0,
            }),
        ),
        ("unsent", panel(|| Panel::Unsent { selected: 0 })),
    ]
}
