//! Git for Windows provides the POSIX shell assumed by the command tool.
use std::{env, path::PathBuf, sync::OnceLock};

pub fn git_shell() -> Option<&'static PathBuf> {
    static SH: OnceLock<Option<PathBuf>> = OnceLock::new();
    SH.get_or_init(|| {
        let installs = ["ProgramFiles", "ProgramW6432"]
            .into_iter()
            .filter_map(env::var_os)
            .map(|dir| PathBuf::from(dir).join("Git"))
            .chain(env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Programs/Git")));
        let path = env::var_os("PATH").unwrap_or_default();
        installs
            .map(|dir| dir.join("bin/sh.exe"))
            .chain(env::split_paths(&path).filter_map(|dir| {
                if dir.join("git.exe").is_file() && dir.file_name()?.eq_ignore_ascii_case("cmd") {
                    Some(dir.parent()?.join("bin/sh.exe"))
                } else {
                    Some(dir.join("sh.exe"))
                }
            }))
            .find(|p| p.is_absolute() && p.is_file())
    })
    .as_ref()
}
