//! Isolated agent checkout creation and helpers shared with the TEAM merge queue.
use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::project::{ChangeKind, Project};
use std::path::{Path, PathBuf};

use crate::{
    project::git,
    state::{State, ThreadWorktree},
    tools::ToolScope,
};

/// The longest list of files a result names.
const MAX_LISTED: usize = 20;
/// What git needs of a folder; the rest of a project does not matter to it.
pub(crate) fn folder(dir: &Path) -> Project {
    Project {
        id: String::new(),
        name: String::new(),
        description: String::new(),
        dir: dir.to_owned(),
        created_at: 0,
    }
}

/// Makes a branch from the one checked out where `from` works, a worktree for it beside
/// the repository, and the record that moves `thread_id` there. `made_by` is the thread
/// that asked: `thread_id` itself, or the thread that asked it as an agent.
pub async fn start(
    state: &State,
    thread_id: &str,
    made_by: &str,
    from: &ToolScope,
    name: Option<&str>,
) -> Result<ThreadWorktree> {
    if let Some(open) = state.thread_worktree(thread_id).await? {
        bail!(
            "this thread works on branch {} in {} already: merge or abandon it first",
            open.branch,
            open.dir
        );
    }
    let repository = git::repository(from.cwd())
        .await
        .context("the folder is not in a git repository, so it cannot branch")?;
    let base = repository.branch.clone().context(
        "the folder has no branch checked out (a detached HEAD): nothing to merge back into",
    )?;
    let taken = git::names(from.cwd()).await?;
    let branch = free_name(name, thread_id, &taken)?;
    git::add_worktree(&folder(from.cwd()), &branch, Some(&base)).await?;
    let made = git::info(&folder(from.cwd()))
        .await?
        .worktrees
        .into_iter()
        .find(|tree| tree.branch.as_deref() == Some(branch.as_str()))
        .context("git made no worktree")?;
    let top = made
        .path
        .canonicalize()
        .context("the new worktree is not there")?;
    // A project inside a repository keeps its place inside the new checkout.
    let inner = top.join(&repository.prefix);
    let dir = match inner.is_dir() {
        true => inner.canonicalize()?,
        false => top.clone(),
    };
    let worktree = ThreadWorktree {
        thread_id: thread_id.to_owned(),
        dir: text(&dir)?,
        worktree_of: text(from.cwd())?,
        project: text(from.project_dir())?,
        branch,
        base,
        made_by: made_by.to_owned(),
    };
    if let Err(error) = state.add_thread_worktree(&worktree).await {
        // Nothing is in the new checkout yet, so it goes again without a trace.
        let _ = git::remove_worktree(&folder(from.cwd()), &top).await;
        let _ = git::remove_merged(from.cwd(), &worktree.branch).await;
        return Err(error);
    }
    Ok(worktree)
}

/// `agent/<name>`, the name cut to plain characters, or the thread's own when none
/// is given; a number is added while git has the name already.
pub(crate) fn free_name(name: Option<&str>, thread_id: &str, taken: &[String]) -> Result<String> {
    let wanted = name.unwrap_or(thread_id);
    let mut slug: String = wanted
        .chars()
        .map(|c| match c.is_ascii_alphanumeric() {
            true => c.to_ascii_lowercase(),
            false => '-',
        })
        .collect();
    slug = slug
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if name.is_none() {
        // A thread's ID begins with its time; its end tells threads apart.
        let start = slug.len().saturating_sub(8);
        slug = slug[start..].trim_start_matches('-').to_owned();
    }
    slug.truncate(40);
    let slug = slug.trim_end_matches('-');
    ensure!(!slug.is_empty(), "the branch name needs letters or digits");
    for number in 1..100 {
        let branch = match number {
            1 => format!("agent/{slug}"),
            _ => format!("agent/{slug}-{number}"),
        };
        git::check_branch(&branch)?;
        if !taken.contains(&branch) {
            return Ok(branch);
        }
    }
    bail!("every name for agent/{slug} is taken; give another name")
}

/// The top of the checkout `dir` is in.
async fn top(dir: &Path) -> Result<PathBuf> {
    Ok(git::repository(dir)
        .await
        .context("the worktree is no repository")?
        .top)
}

/// Whether a file still has the lines git marks a conflict with. A file that cannot be
/// read, such as one deleted on a side, has none.
pub(crate) fn has_markers(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| {
        String::from_utf8_lossy(&bytes)
            .lines()
            .any(|line| line.starts_with("<<<<<<< ") || line.starts_with(">>>>>>> "))
    })
}

pub(crate) async fn conflicts(dir: &Path) -> Result<Vec<String>> {
    Ok(git::info(&folder(&top(dir).await?))
        .await?
        .changes
        .into_iter()
        .filter(|change| change.kind == ChangeKind::Conflicted)
        .map(|change| change.path)
        .collect())
}

pub(crate) fn listed(files: &[String]) -> String {
    let mut shown: Vec<&str> = files.iter().take(MAX_LISTED).map(String::as_str).collect();
    let more = files.len().saturating_sub(MAX_LISTED);
    let more = format!("and {more} more");
    if files.len() > MAX_LISTED {
        shown.push(&more);
    }
    match shown.is_empty() {
        true => "none".to_owned(),
        false => shown.join(", "),
    }
}

fn text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .context("the folder is not valid UTF-8")
}

#[cfg(test)]
mod tests {
    use super::free_name;

    #[test]
    fn a_branch_name_is_plain_and_free() {
        let taken = vec!["agent/fix-login".to_owned()];
        assert_eq!(
            free_name(Some("Fix login!"), "t", &taken).unwrap(),
            "agent/fix-login-2"
        );
        assert_eq!(free_name(Some("../../-x"), "t", &[]).unwrap(), "agent/x");
        assert_eq!(
            free_name(None, "0195f00d-1234-7abc-8def-0123456789ab", &[]).unwrap(),
            "agent/456789ab"
        );
        assert!(free_name(Some("--"), "t", &[]).is_err());
    }
}
