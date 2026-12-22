//! Where temporary chats keep their files: a private folder in the system's temporary
//! folder, removed when this process ends. A lock held for as long as the process lives
//! tells the next start which folders a crash left behind.

use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use uuid::Uuid;

use crate::init::files::new_private_dir;

const PREFIX: &str = "duskcode-temp-";
/// A folder takes its name only once its lock is held; until then it is made under this.
const MAKING: &str = "duskcode-making-";
const ALIVE: &str = "alive.lock";
/// A folder with no lock file yet may be one another process is still making.
const BEING_MADE: Duration = Duration::from_secs(60);

pub struct TemporaryRoot {
    pub path: PathBuf,
    alive: Option<File>,
}

impl TemporaryRoot {
    /// Removes the folders dead processes left, then makes this one's.
    ///
    /// Publish only once the mark is locked. Unix publishes with rename.
    /// Windows cannot reliably rename a directory with an open child, so
    /// publish a separate ready marker inside the final directory instead.
    pub fn make() -> Result<Self> {
        Self::make_in(&std::env::temp_dir())
    }

    fn make_in(base: &Path) -> Result<Self> {
        Self::create(base, cfg!(windows))
    }

    fn create(base: &Path, use_ready_file: bool) -> Result<Self> {
        sweep(base, use_ready_file);
        let id = Uuid::now_v7();
        let path = base.join(format!("{PREFIX}{id}"));
        let making = if use_ready_file {
            path.clone()
        } else {
            base.join(format!("{MAKING}{id}"))
        };
        new_private_dir(&making)?;
        let alive = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(making.join(ALIVE))
            .context("mark the temporary folder as in use")
            .and_then(|alive| {
                alive
                    .try_lock()
                    .context("lock the temporary folder's mark")?;
                if use_ready_file {
                    File::create_new(path.join("ready")).context("publish temporary folder")?;
                } else {
                    fs::rename(&making, &path).context("name the temporary folder")?;
                }
                Ok(alive)
            });
        let alive = match alive {
            Ok(alive) => alive,
            Err(error) => {
                let _ = fs::remove_dir_all(&making);
                return Err(error);
            }
        };
        Ok(Self {
            path,
            alive: Some(alive),
        })
    }

    /// The file whose lock says this process lives; it exists for as long as the folder.
    pub fn mark(&self) -> PathBuf {
        self.path.join(ALIVE)
    }
}

impl Drop for TemporaryRoot {
    fn drop(&mut self) {
        drop(self.alive.take());
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Every temporary chat's folder in the temporary folder, this process's and others',
/// resolved: what a plugin's call must not see. Only real folders, never a link.
pub fn folders() -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(PREFIX))
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.path().canonicalize().ok())
        .collect()
}

/// A folder is abandoned when nobody holds its lock. The temporary folder may be shared
/// with other users, so only real folders are touched, never a link to one.
fn sweep(base: &Path, use_ready_file: bool) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let making = name.starts_with(MAKING);
        if !making && !name.starts_with(PREFIX) {
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }
        let stale = || {
            metadata
                .modified()
                .ok()
                .and_then(|made| made.elapsed().ok())
                .is_some_and(|age| age > BEING_MADE)
        };
        // A concurrent creator may not have acquired its lock yet. Old
        // installations and crashed creators can leave an unpublished root.
        let unpublished = making || (use_ready_file && !path.join("ready").is_file());
        if unpublished && !stale() {
            continue;
        }
        let abandoned = match File::open(path.join(ALIVE)) {
            Ok(alive) => alive.try_lock().is_ok(),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound && stale(),
        };
        if abandoned {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

pub(super) fn check_workspace() -> Result<()> {
    let base = std::env::temp_dir().join(format!("dusk-install-{}", Uuid::now_v7()));
    new_private_dir(&base)?;
    let result = TemporaryRoot::make_in(&base).map(drop);
    let cleanup = fs::remove_dir(&base);
    result?;
    cleanup.context("clean up temporary workspace")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_goes_with_its_owner_and_a_live_one_is_left_alone() {
        let first = TemporaryRoot::make().unwrap();
        let kept = first.path.clone();
        fs::write(kept.join("note"), "secret").unwrap();
        // Another start sweeps: the first is alive, so it stays.
        let second = TemporaryRoot::make().unwrap();
        assert!(kept.join("note").exists());
        drop(first);
        assert!(!kept.exists());
        drop(second);
    }

    #[test]
    fn a_crash_releases_the_mark_for_the_next_sweep() {
        let base = std::env::temp_dir().join(format!("dusk-test-{}", Uuid::now_v7()));
        fs::create_dir(&base).unwrap();
        let mut root = TemporaryRoot::make_in(&base).unwrap();
        sweep(&base, cfg!(windows));
        assert!(root.mark().exists());
        drop(root.alive.take());
        sweep(&base, cfg!(windows));
        assert!(!root.path.exists());
        fs::remove_dir(&base).unwrap();
    }

    #[test]
    fn windows_publication_protects_unlocked_new_roots_and_live_owners() {
        check_workspace().unwrap();
        let base = std::env::temp_dir().join(format!("dusk-test-{}", Uuid::now_v7()));
        fs::create_dir(&base).unwrap();
        let pending = base.join(format!("{PREFIX}{}", Uuid::now_v7()));
        fs::create_dir(&pending).unwrap();
        File::create_new(pending.join(ALIVE)).unwrap();
        let mut root = TemporaryRoot::create(&base, true).unwrap();
        assert!(pending.join(ALIVE).exists());
        assert!(root.path.join("ready").is_file());
        sweep(&base, true);
        assert!(root.mark().exists());
        drop(root.alive.take());
        sweep(&base, true);
        assert!(!root.path.exists());
        fs::remove_dir_all(&base).unwrap();
    }

    /// Starts at once sweep each other's folders: none may take one whose mark its
    /// owner has made and not yet locked. In a folder of its own, so each sweep is short
    /// and the starts meet often.
    #[test]
    fn starts_at_once_never_remove_each_others_folder() {
        let base = std::env::temp_dir().join(format!("dusk_temporary_{}", Uuid::now_v7()));
        fs::create_dir(&base).unwrap();
        let starts: Vec<_> = (0..16)
            .map(|_| {
                let base = base.clone();
                std::thread::spawn(move || {
                    for _ in 0..200 {
                        let root = TemporaryRoot::make_in(&base).unwrap();
                        assert!(root.mark().exists(), "{:?}", root.path);
                    }
                })
            })
            .collect();
        let held: Vec<_> = starts.into_iter().map(|start| start.join()).collect();
        fs::remove_dir_all(&base).unwrap();
        for start in held {
            start.unwrap();
        }
    }
}
