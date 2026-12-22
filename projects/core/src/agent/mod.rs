//! One thread's agent: the loop of model calls and tool calls, compaction of its context,
//! the `messages` that reach it (inbox, mailboxes, and the `mail` between agents), and
//! the `model_call` it makes, with what watches that call.

mod compaction;
pub mod conversation;
mod execution;
pub mod goals;
mod messages;
pub mod model;
mod model_call;
pub mod project_context;
mod repeats;
mod skill_nudge;
mod title;

pub use compaction::Keep;
pub(crate) use compaction::Loaded;
pub(crate) use execution::Admit;
pub use execution::{Agent, Decision, Recovered};
pub use messages::inbox::{Inbox, Input, Stop};
pub(crate) use messages::mail::MAX_AGENT_MESSAGES;
pub use messages::mailboxes::{Mailbox, Mailboxes};
pub use model_call::generation;
pub(crate) use repeats::TestOutcome;
