//! The system's sandbox for the programs of plugins: each runs confined so it writes only
//! in its own folders and never reads the config folder, where the keys are. Commands of
//! the agent are not confined here: a plugin that wraps commands does that
//! (`tools::console::run::wrapper`), and plain `sh -c` runs them otherwise.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
pub use linux::{netns, sandbox::every_file_right};

use std::path::{Path, PathBuf};

use anyhow::Result;
use tokio::process::Command;

/// Where a confined command may write, and what it may not touch at all.
#[derive(Debug, Clone)]
pub struct Confinement {
    pub writable: Vec<PathBuf>,
    pub hidden: Vec<PathBuf>,
    /// Folders inside a hidden one that stay open: read-only, or writable too when they
    /// are also in `writable`.
    pub reopened: Vec<PathBuf>,
    pub network: Network,
    /// The system keychain open. Only macOS can close it: on Linux it is a D-Bus service
    /// Landlock does not reach.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub keychain: bool,
    /// When set, besides the system's own programs only these files, or the programs
    /// under these folders, may be started.
    pub programs: Option<Vec<PathBuf>>,
    /// Folders whose Unix sockets it may connect to while the network is closed. Only
    /// macOS keeps to them; on Linux Landlock does not reach Unix sockets.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub sockets: Vec<PathBuf>,
    /// May hand work to the system to run outside this confinement (macOS: launchd's
    /// `launchctl`, LaunchServices' `open`, Apple events). Only macOS can close it.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub hand_off: bool,
    /// Folders whose own entry, not what is in them, may be looked at inside a hidden
    /// one: the way down to a reopened folder that a program resolves step by step, as
    /// git does its git dir. Landlock never closes that, so only macOS needs it.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub stat: Vec<PathBuf>,
    /// Folders whose list of entries, not the files in them, may be read inside a hidden
    /// one: the top of a repository git moves to and asks its own path. Every name there
    /// shows, those of entries git does not track or ignores too. Only macOS needs it:
    /// git on Linux learns its path from the kernel, and Landlock keeps the list closed.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub listed: Vec<PathBuf>,
    /// Linux: every file right the running Landlock knows is handled (truncation and
    /// device ioctls among them), and a Landlock too old to handle truncation refuses.
    /// macOS closes them all anyway.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub every_file_right: bool,
}

/// What a confined program may reach over the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    Open,
    /// No socket opened or bound at all.
    Closed,
    /// Only this port on this machine: the core's broker for the program.
    Broker(u16),
    /// Linux: a network namespace of its own, whose only socket is the broker's, made
    /// by `namespaced_program`. Never built on other systems.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Namespace,
}

// Read by the Seatbelt profile; Landlock cannot keep a single port, so Linux does not.
#[cfg_attr(target_os = "linux", allow(dead_code))]
impl Network {
    pub fn is_open(self) -> bool {
        self == Self::Open
    }

    pub fn only_port(self) -> Option<u16> {
        match self {
            Self::Broker(port) => Some(port),
            Self::Open | Self::Closed | Self::Namespace => None,
        }
    }
}

impl Default for Confinement {
    /// Closed: nothing writable, no network, no keychain, only system programs.
    fn default() -> Self {
        Self {
            writable: Vec::new(),
            hidden: Vec::new(),
            reopened: Vec::new(),
            network: Network::Closed,
            keychain: false,
            programs: Some(Vec::new()),
            sockets: Vec::new(),
            hand_off: false,
            stat: Vec::new(),
            listed: Vec::new(),
            every_file_right: false,
        }
    }
}

/// `program` with `arguments`, no shell, confined. Fails when this system cannot
/// confine it, so nothing starts unconfined.
pub fn confined_program(
    program: &Path,
    arguments: &[String],
    confinement: &Confinement,
) -> Result<Command> {
    anyhow::ensure!(
        available(),
        "this system has no sandbox, so the program is not started"
    );
    confined(program, arguments, confinement)
}

/// `program` with `arguments`, no shell, confined, in a user and network namespace of
/// its own whose only socket is the one the receiver hands over once it has started:
/// the broker's. It may open no Unix or vsock socket. Fails where this Linux cannot
/// make one.
#[cfg(target_os = "linux")]
pub fn namespaced_program(
    program: &Path,
    arguments: &[String],
    confinement: &Confinement,
) -> Result<(Command, linux::netns::Receiver)> {
    anyhow::ensure!(
        available() && confinement.network == Network::Namespace,
        "this system cannot confine the program in a network of its own"
    );
    let mut command = Command::new(program);
    command.args(arguments);
    // First: Landlock, applied after it, would close /proc to the namespace's maps.
    let receiver = linux::netns::enter(&mut command)?;
    linux::sandbox::confine(&mut command, confinement)?;
    // Last: no Unix or vsock socket, which the namespace does not close.
    linux::seccomp::confine(command.as_std_mut())?;
    Ok((command, receiver))
}

#[cfg(target_os = "macos")]
fn confined(program: &Path, arguments: &[String], confinement: &Confinement) -> Result<Command> {
    macos::sandbox::command(program, arguments, confinement)
}

#[cfg(target_os = "linux")]
fn confined(program: &Path, arguments: &[String], confinement: &Confinement) -> Result<Command> {
    linux::sandbox::command(program, arguments, confinement)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn confined(_: &Path, _: &[String], _: &Confinement) -> Result<Command> {
    anyhow::bail!("this system has no sandbox for the programs of plugins")
}

pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    return macos::sandbox::available();
    #[cfg(target_os = "linux")]
    return linux::sandbox::available();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    false
}
