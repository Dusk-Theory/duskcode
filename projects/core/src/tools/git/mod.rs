//! Internal worktree support for isolated agents and team tasks.
mod follow;
#[cfg(test)]
mod tests;
mod work;

pub use follow::scope_for;
pub use work::start;
// The team's merge queue lands an isolated task's branch with the same steps.
pub(crate) use follow::in_worktree;
pub(crate) use work::{conflicts, folder, free_name, has_markers, listed};
