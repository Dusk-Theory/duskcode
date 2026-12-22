//! System directories used by subprocesses.
#[cfg(target_os = "macos")]
use std::path::Path;
use std::path::PathBuf;

/// The developer tools `xcrun` starts: Xcode's chosen folder and the private frameworks
/// its tools run from. Empty where there are none. Asked once: every plugin scan needs
/// it, and Xcode's choice seldom changes while the core runs.
pub fn developer_tools() -> Vec<PathBuf> {
    static FOLDERS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    FOLDERS.get_or_init(find_developer_tools).clone()
}

fn find_developer_tools() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let mut folders = Vec::new();
        if let Ok(output) = std::process::Command::new("/usr/bin/xcode-select")
            .arg("-p")
            .output()
            && output.status.success()
        {
            let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            folders.extend(Path::new(&chosen).canonicalize().ok());
        }
        folders.extend(
            Path::new("/Library/Developer/PrivateFrameworks")
                .canonicalize()
                .ok(),
        );
        folders
    }
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

/// The system's temporary folders, resolved.
pub fn temp_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = [std::env::temp_dir(), PathBuf::from("/tmp")]
        .into_iter()
        .filter_map(|folder| folder.canonicalize().ok())
        .collect();
    folders.dedup();
    folders
}
