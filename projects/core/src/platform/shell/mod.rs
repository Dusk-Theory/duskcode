//! The user's shell environment and command construction.
pub mod login_path;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
use anyhow::Result;
use tokio::process::Command;

/// `sh -c command`, as the agent's commands run without a plugin that wraps them.
#[cfg(windows)]
pub fn shell(command: &str) -> Result<Command> {
    let program = windows::git_shell().ok_or_else(|| {
        anyhow::anyhow!("Install Git for Windows and restart Duskcode to run shell commands.")
    })?;
    let mut plain = Command::new(program);
    plain.arg("-c").arg(command);
    Ok(plain)
}

#[cfg(not(windows))]
pub fn shell(command: &str) -> Command {
    let mut plain = Command::new("sh");
    plain.arg("-c").arg(command);
    plain
}
