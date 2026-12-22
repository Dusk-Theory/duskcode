//! Runtime lifecycle and thread orchestration. Startup wires the services,
//! thread owns launch and scheduling, jobs outlive a turn, and api exposes
//! operations on the running instance.

mod api;
pub mod jobs;
mod notices;
mod start;
mod temporary;
pub mod thread;

pub use dusk_protocol::thread::ThreadEvent;
pub use start::{Runtime, ThreadHandle};
pub use temporary::folders as temporary_folders;

/// Exercise the same temporary workspace setup as startup in an isolated directory.
pub fn check_temporary_workspace() -> anyhow::Result<()> {
    temporary::check_workspace()
}
pub use thread::{Launcher, ThreadInput, ThreadLock, ThreadOutput, ThreadRunner, ThreadSetup};

#[cfg(test)]
impl Runtime {
    pub(crate) fn test_launcher(&self) -> &Launcher {
        &self.launcher
    }

    pub(crate) fn stop_team_timer(&self) {
        self.team_tick.abort();
    }
}
