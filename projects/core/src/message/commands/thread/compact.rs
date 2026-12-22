//! `/compact [instructions]`: summarizes the thread so far to free the context; with
//! `limits.compact_tail` the newest messages stay as they are. Text after the command goes
//! to the model as extra instructions for this summary.

use crate::agent::{Agent, Inbox};

pub async fn run(agent: &Agent, instructions: Option<&str>, inbox: &mut Inbox) {
    // A stop only ends the compaction; the client decides what comes next.
    agent.manual_compact(instructions, inbox).await;
}
