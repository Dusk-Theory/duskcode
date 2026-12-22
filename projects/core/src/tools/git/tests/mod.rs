//! Worktree isolation, graph scope and sandboxed Git access.
mod graph;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use dusk_protocol::tools::{ApprovalRequest, Decision};
use parking_lot::Mutex;
use tokio::sync::mpsc;

use super::{follow, work};
use crate::{
    project::git,
    runtime::ThreadEvent,
    state::State,
    testing::{temp_dir, temp_state, tool_context},
    tools::{Approvals, Progress, ToolContext, ToolScope},
};

pub(super) fn run(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository on `main` with one commit, its workspace, and a chat.
pub(super) async fn repository(name: &str) -> (Arc<State>, ToolScope, PathBuf) {
    let root = temp_dir(name);
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(root.join("work")).unwrap();
    run(&repo, &["init", "-q", "-b", "main"]);
    run(&repo, &["config", "user.email", "test@example.invalid"]);
    run(&repo, &["config", "user.name", "test"]);
    run(&repo, &["config", "commit.gpgsign", "false"]);
    std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
    run(&repo, &["add", "a.txt"]);
    run(&repo, &["commit", "-qm", "first"]);
    let state = Arc::new(temp_state(name).await);
    state.create_thread("chat", "test").await.unwrap();
    let scope = ToolScope::new(&repo, &root.join("work")).unwrap();
    let repo = scope.cwd().to_owned();
    (state, scope, repo)
}

/// A context whose approval requests are answered with `answer` and kept.
pub(super) fn answering(
    state: &Arc<State>,
    scope: &ToolScope,
    answer: Decision,
) -> (ToolContext, Arc<Mutex<Vec<ApprovalRequest>>>) {
    answering_after(state, scope, answer, || {})
}

/// `answering`, with `meanwhile` done before each answer, as the user may while a
/// request waits.
fn answering_after(
    state: &Arc<State>,
    scope: &ToolScope,
    answer: Decision,
    meanwhile: impl Fn() + Send + 'static,
) -> (ToolContext, Arc<Mutex<Vec<ApprovalRequest>>>) {
    let approvals = Arc::new(Approvals::default());
    let (events, mut heard) = mpsc::unbounded_channel();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (kept, answers) = (Arc::clone(&asked), Arc::clone(&approvals));
    tokio::spawn(async move {
        while let Some(event) = heard.recv().await {
            if let ThreadEvent::Approval(request) = event {
                kept.lock().push(request.clone());
                meanwhile();
                answers.answer(request.id, answer);
            }
        }
    });
    let context = ToolContext {
        progress: Some(Progress {
            call_id: "branch-test".into(),
            events,
        }),
        approvals: Some(approvals),
        state: Some(Arc::clone(state)),
        thread_id: "chat".into(),
        ..tool_context(scope)
    };
    (context, asked)
}

pub(super) fn commit_in(dir: &Path, file: &str, text: &str) {
    std::fs::write(dir.join(file), text).unwrap();
    run(dir, &["add", "--all"]);
    run(dir, &["commit", "-qm", "change"]);
}

#[tokio::test]
async fn isolated_scope_follows_the_worktree_and_returns_home_after_removal() {
    let (state, home, repo) = repository("isolated-scope").await;
    let home = Arc::new(home);
    let made = work::start(&state, "chat", "chat", &home, Some("isolated"))
        .await
        .unwrap();
    let there = follow::scope_for(&state, "chat", &home, &home).await;
    assert_eq!(there.cwd(), Path::new(&made.dir));
    assert!(
        work::start(&state, "chat", "chat", &home, None)
            .await
            .is_err()
    );
    std::fs::write(there.cwd().join("b.txt"), "separate").unwrap();
    assert!(!repo.join("b.txt").exists());
    std::fs::remove_file(there.cwd().join("b.txt")).unwrap();
    git::remove_worktree(&work::folder(&repo), there.cwd())
        .await
        .unwrap();
    state.remove_thread_worktree("chat").await.unwrap();
    assert_eq!(
        follow::scope_for(&state, "chat", &home, &there).await.cwd(),
        repo
    );
}

/// A confined `git commit` in the worktree works with the git data the scope opens, and
/// fails without it; the shared hooks stay closed either way.
#[tokio::test]
async fn a_confined_commit_writes_only_the_git_data_it_needs() {
    if !crate::platform::sandbox_available() {
        return;
    }
    let (state, home, _) = repository("branch-confined").await;
    let made = work::start(&state, "chat", "chat", &home, Some("s"))
        .await
        .unwrap();
    let home = Arc::new(home);
    let there = follow::scope_for(&state, "chat", &home, &home).await;
    let worktree = there.cwd().to_owned();
    std::fs::write(worktree.join("b.txt"), "b\n").unwrap();
    let common = git::repository(&worktree).await.unwrap().common;
    let confined = |writable: Vec<PathBuf>, line: String| {
        // As a command in sandbox mode is confined, here by the plugins' own sandbox.
        let confinement = crate::platform::Confinement {
            writable,
            network: crate::platform::Network::Open,
            programs: None,
            ..crate::platform::Confinement::default()
        };
        let worktree = worktree.clone();
        async move {
            let arguments = ["-c".to_owned(), line];
            let mut command = crate::platform::confined_program(
                std::path::Path::new("/bin/sh"),
                &arguments,
                &confinement,
            )
            .unwrap();
            command.current_dir(&worktree);
            command.output().await.unwrap().status.success()
        }
    };
    let commit =
        "git add --all && git -c user.email=t@e.invalid -c user.name=t commit -qm b".to_owned();
    assert!(!confined(vec![worktree.clone()], commit.clone()).await);
    let mut open = vec![worktree.clone()];
    open.extend(there.git_writable().iter().cloned());
    assert!(confined(open.clone(), commit).await, "{open:?}");
    let hook = format!("echo x > '{}'", common.join("hooks/pre-commit").display());
    assert!(!confined(open, hook).await);
    assert_eq!(
        git::apart(&worktree, &made.base, &made.branch)
            .await
            .unwrap()
            .0,
        1
    );
}
