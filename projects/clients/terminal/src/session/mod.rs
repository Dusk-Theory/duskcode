//! The client's session with the core: `event_loop` joins input and core events, `actions` what each action
//! does, `answers` what the core answers to commands, `thread` the thread on screen and
//! marking it read, `tabs` the threads of the other tabs and which were open at the last
//! exit, `web` the web server this process serves.

mod actions;
mod answers;
mod code_blocks;
mod event_loop;
mod prefs;
mod schedules;
mod tabs;
mod thread;
pub mod web;
mod welcome;

pub use event_loop::{THREAD_SOURCE, run};
