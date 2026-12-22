//! dusk_server: the core for browsers. It serves the built web client, signs a browser in
//! with a one-run token and carries the protocol's requests, responses and events over a
//! WebSocket, so a browser sees the same chats as the GUI and the TUI.
//!
//! - `web` owns HTTP routes, authentication, browser assets and WebSocket sessions.
//! - `local` owns local sockets, handshakes and process ownership.
//! - `stream` pumps protocol frames for both transports.
//! - `media` resolves chat files for the web and plugin interfaces.
//! - `interface` hosts desktop plugin processes on Unix.

#[cfg(unix)]
pub mod interface;
pub mod local;
mod media;
mod stream;
mod web;

pub use web::{Config, DEFAULT_PORT, WebServer, start};
