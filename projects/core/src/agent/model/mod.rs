//! The models a thread talks to: `selection`, the provider and model each chat is on,
//! and `tiers`, the strong, default and weak models a subagent may be asked on.

pub mod chat;
pub(crate) mod discovery;
pub mod selection;
mod sizes;
pub mod tiers;
