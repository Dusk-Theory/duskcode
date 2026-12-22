//! Operating system integrations. Isolation enforces OS boundaries for plugin
//! processes. The access mode of a chat is handled by modes::access.

mod detect;
mod isolation;
pub mod notify;
mod paths;
pub mod permissions;
mod shell;
pub mod usage;

pub use detect::{Needs, Platform};
pub use isolation::{Confinement, Network, available as sandbox_available, confined_program};
#[cfg(target_os = "linux")]
pub use isolation::{every_file_right, namespaced_program, netns};
pub use paths::{developer_tools, temp_folders};
pub use shell::{login_path, shell};
