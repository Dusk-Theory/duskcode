//! Screenshot scenarios for repository.

use super::*;

pub(super) fn branch(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    // A fake chat not in the list (`fake=pulls` shows one) becomes the first listed.
    let listed = ws.threads.iter().any(|t| Some(&t.id) == ws.shown.as_ref());
    if !listed && let Some(first) = ws.threads.first().map(|t| t.id.clone()) {
        if let Some(chat) = ws.shown.take().and_then(|id| ws.chats.remove(&id)) {
            ws.chats.insert(first.clone(), chat);
        }
        ws.shown = Some(first);
    }
    let shown = ws.shown.clone();
    if let Some(thread) = ws
        .threads
        .iter_mut()
        .find(|t| Some(&t.id) == shown.as_ref())
    {
        thread.branch = Some(dusk_protocol::project::ThreadBranch {
            branch: "agent/fix-login".to_owned(),
            base: "main".to_owned(),
            dir: "/Users/you/code/app-worktrees/agent-fix-login".into(),
        });
    }
    cx.notify();
}
/// A repository whose forge asks to sign in, or has no plugin: the quiet line in Git.
pub(super) fn fake_forge(ws: &mut Workspace, sign_in: bool, cx: &mut Context<Workspace>) {
    use dusk_protocol::project::{Forge, ForgeSignIn, RepositoryStatus};
    let host = "github.com".to_owned();
    ws.repository = Some(RepositoryStatus {
        repository: "duskcode".to_owned(),
        branch: Some("main".to_owned()),
        forge: if sign_in {
            Forge::SignIn(ForgeSignIn {
                host,
                plugin: "github".to_owned(),
                hint: "gh auth login".to_owned(),
            })
        } else {
            Forge::Unserved { host, offer: None }
        },
        ..Default::default()
    });
    cx.notify();
}

/// Pull requests in every state, for the Changes module and a chat row's icon.
/// Three loose chats at the top of the list: one unread, one read, one unread whose
/// agent works again, with a ring beside its title.
pub(super) fn fake_unread(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let chats = [
        ("fake-unread", "Answered while you were away", true),
        ("fake-read", "Read and quiet", false),
        ("fake-unread-working", "Unread but at work again", true),
    ];
    for (index, (id, title, unread)) in chats.into_iter().enumerate() {
        ws.threads.insert(
            index,
            dusk_protocol::thread::Thread {
                id: id.to_owned(),
                source: "gui".to_owned(),
                created_at: 0,
                title: Some(title.to_owned()),
                active_at: 0,
                parent_thread_id: None,
                agent: None,
                name: None,
                project: None,
                temporary: false,
                owner: None,
                unread,
                pulls: Vec::new(),
                branch: None,
            },
        );
    }
    let mut working = crate::pages::chat::transcript::Transcript::default();
    working.working = true;
    ws.chats.insert("fake-unread-working".to_owned(), working);
    cx.notify();
}

/// `fake=chat-pulls`: a chat of the chosen project, first in its list, with the three pull
/// requests its agent made, one merged, one open and one closed, and a fourth seen made
/// whose state no forge told yet (`hover=` on the icon shows their card).
pub(super) fn fake_chat_pulls(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::project::{Checks, PullState, PullStatus, ThreadPull};
    let Some(project) = ws.selected_project().cloned() else {
        eprintln!("fake=chat-pulls needs a project: project=N first");
        return;
    };
    let repository = "example/repo";
    let url = |number: u64| format!("https://github.com/{repository}/pull/{number}");
    let kept = |number: u64, title: &str, state, added, removed| ThreadPull {
        repository: repository.to_owned(),
        number,
        url: url(number),
        pull: Some(PullStatus {
            number,
            title: title.to_owned(),
            state,
            branch: "agent/chat-pulls".to_owned(),
            author: "octo-dev".to_owned(),
            created: None,
            updated: None,
            added,
            removed,
            files: Some(4),
            url: url(number),
            checks_url: String::new(),
            checks: Checks::default(),
        }),
    };
    let pulls = vec![
        kept(
            31,
            "Keep pull requests an agent made for its chat",
            PullState::Merged,
            412,
            37,
        ),
        kept(
            34,
            "Show the state of a pull request not read yet",
            PullState::Open,
            128,
            9,
        ),
        kept(
            33,
            "Try a forge client in the core",
            PullState::Closed,
            905,
            0,
        ),
        ThreadPull {
            repository: repository.to_owned(),
            number: 36,
            pull: None,
            url: url(36),
        },
    ];
    ws.threads.insert(
        0,
        dusk_protocol::thread::Thread {
            id: "fake-chat-pulls".to_owned(),
            source: "gui".to_owned(),
            created_at: 0,
            title: Some("Detect the pull requests of a chat".to_owned()),
            active_at: 0,
            parent_thread_id: None,
            agent: None,
            name: None,
            project: Some(project.dir.to_string_lossy().into_owned()),
            temporary: false,
            owner: None,
            unread: false,
            pulls,
            branch: None,
        },
    );
    cx.notify();
}

pub(super) fn fake_pulls(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::project::{
        Check, CheckStage, CheckState, Checks, DiffStat, PullState, PullStatus, RepositoryStatus,
        ThreadPull,
    };
    use dusk_protocol::project::{Forge, ForgeStatus};
    let Some(project) = ws.selected_project().cloned() else {
        return;
    };
    let now = crate::columns::inspector::checks::now();
    let pull = |number, title: &str, state, checks: Checks| PullStatus {
        number,
        title: title.to_owned(),
        state,
        branch: "pr-status".to_owned(),
        author: "octo-dev".to_owned(),
        created: Some(now - 4 * 3600 - 60 * number as i64),
        updated: Some(now - 600),
        added: 10 * number,
        removed: 7 * number,
        files: Some(number),
        url: format!("https://github.com/example/repo/pull/{number}"),
        checks_url: format!("https://github.com/example/repo/pull/{number}/checks"),
        checks,
    };
    let check = |name: &str, stage, started: i64, finished: Option<i64>| Check {
        name: name.to_owned(),
        workflow: "ci".to_owned(),
        stage,
        url: "https://github.com/example/repo/actions/runs/1".to_owned(),
        started: Some(now - started),
        finished: finished.map(|ago| now - ago),
    };
    // A list as the core gives it: failed, running, queued, passed, skipped.
    let checks = |passed: u32, running: u32, failed: u32, queued: u32, skipped: u32, state| {
        let mut list = Vec::new();
        for n in 0..failed {
            list.push(check(
                &format!("test (shard {n})"),
                CheckStage::Failed,
                400,
                Some(200),
            ));
        }
        for n in 0..running {
            let name = format!("check (target {n})");
            list.push(check(&name, CheckStage::Running, 192 - 60 * n as i64, None));
        }
        for _ in 0..queued {
            list.push(check("web", CheckStage::Queued, 0, None));
        }
        for name in ["fmt", "deny", "clippy"].iter().take(passed as usize) {
            list.push(check(name, CheckStage::Passed, 400, Some(380)));
        }
        for _ in 0..skipped {
            list.push(check("changes", CheckStage::Skipped, 400, Some(398)));
        }
        Checks {
            total: passed + running + failed + queued + skipped,
            passed,
            running,
            failed,
            state: Some(state),
            list,
        }
    };
    let pulls = vec![
        pull(
            12,
            "Show pull requests and CI in Changes",
            PullState::Open,
            // One of each, so the checks window shows every group.
            checks(4, 2, 1, 1, 1, CheckState::Pending),
        ),
        pull(
            11,
            "Draft: a quieter sidebar",
            PullState::Draft,
            Checks::default(),
        ),
        pull(
            9,
            "Split the forge",
            PullState::Merged,
            checks(10, 0, 0, 0, 0, CheckState::Passing),
        ),
        pull(
            7,
            "Bump parking_lot",
            PullState::Closed,
            checks(8, 0, 2, 0, 1, CheckState::Failing),
        ),
    ];
    // The chat's own list, the first linked first: merged and closed ones stay, one with
    // a long title, and the last not read yet.
    let kept = |number, title: &str, state, checks: Checks| ThreadPull {
        repository: "example/repo".to_owned(),
        number,
        pull: Some(pull(number, title, state, checks)),
        url: format!("https://github.com/example/repo/pull/{number}"),
    };
    let chat_pulls = vec![
        kept(7, "Bump parking_lot", PullState::Closed, Checks::default()),
        kept(
            9,
            "Split the forge",
            PullState::Merged,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        kept(
            14,
            "Keep each chat's pull requests, merged ones too, through an undo",
            PullState::Merged,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        kept(
            16,
            "Draft: a quieter sidebar",
            PullState::Draft,
            Checks::default(),
        ),
        kept(
            18,
            "Fix the theme",
            PullState::Merged,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        kept(
            12,
            "Show pull requests and CI in Changes",
            PullState::Open,
            checks(2, 1, 0, 0, 0, CheckState::Pending),
        ),
        kept(
            21,
            "Chat pull requests in the sidebar",
            PullState::Open,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        ThreadPull {
            repository: "example/repo".to_owned(),
            number: 23,
            pull: None,
            url: "https://github.com/example/repo/pull/23".to_owned(),
        },
    ];
    ws.repository = Some(RepositoryStatus {
        repository: "duskcode".to_owned(),
        branch: Some("pr-status".to_owned()),
        stat: DiffStat {
            files: 23,
            added: 1473,
            removed: 625,
        },
        unavailable: None,
        forge: Forge::Served(Box::new(ForgeStatus {
            plugin: "github".to_owned(),
            name: "GitHub".to_owned(),
            repository: "example/repo".to_owned(),
            pull_prefix: "https://github.com/example/repo/pull/".to_owned(),
            pulls,
            unavailable: None,
        })),
    });
    if let Some(git) = ws.git.as_mut() {
        git.stat = DiffStat {
            files: 23,
            added: 1473,
            removed: 625,
        };
        git.changes = vec![dusk_protocol::project::Change {
            path: "src/lib.rs".to_owned(),
            kind: dusk_protocol::project::ChangeKind::Modified,
            staged: false,
        }];
    }
    ws.threads.insert(
        0,
        dusk_protocol::thread::Thread {
            id: "fake-pulls".to_owned(),
            source: "gui".to_owned(),
            created_at: 0,
            title: Some("Pull request status".to_owned()),
            active_at: 0,
            parent_thread_id: None,
            agent: None,
            name: None,
            project: Some(project.dir.to_string_lossy().into_owned()),
            temporary: false,
            owner: None,
            unread: false,
            pulls: chat_pulls,
            branch: None,
        },
    );
    crate::pages::chat::pull_link::show(ws, cx);
    let mut chat = crate::pages::chat::transcript::Transcript::default();
    chat.extend(
        vec![
            crate::pages::chat::transcript::Item::User {
                text: "Where is https://github.com/example/repo/pull/12 now?".into(),
                sequence: Some(1),
                answered: Vec::new(),
            },
            crate::pages::chat::transcript::Item::Assistant {
                text: "It is open: https://github.com/example/repo/pull/12 builds on \
                   https://github.com/example/repo/pull/9, which is merged. A fork has its own, \
                   https://github.com/someone/fork/pull/3, which stays a plain link."
                    .into(),
                reasoning: String::new(),
            },
        ],
        0,
    );
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    ws.chats.insert(thread_id.clone(), chat);
    ws.shown = Some(thread_id);
    ws.center = crate::workspace::Center::Chat;
    cx.notify();
}
