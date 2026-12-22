//! Thread lifecycle. A launcher starts a thread under a lock and the runner
//! schedules its turns. The agent owns model selection and message preparation.

mod launcher;
mod lock;
mod runner;
pub mod start;
#[cfg(test)]
mod tests;

pub use launcher::Launcher;
pub use lock::ThreadLock;
pub use runner::{ThreadInput, ThreadOutput, ThreadRunner, ThreadSetup};
