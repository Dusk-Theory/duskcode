//! Prompts the user edits as files: the prompt of each mode, and the profile and
//! snippets a message names with `@`.

pub mod mentions;
pub mod modes;

use anyhow::{Result, bail};
use std::{fs, io::ErrorKind, path::Path};
/// Reads a prompt file such as MAIN.md; a missing or blank file means no prompt.
pub fn read_prompt(path: &Path) -> Result<Option<String>> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let prompt = match fs::read_to_string(path) {
        Ok(prompt) => prompt,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => bail!("cannot read {name} as UTF-8 text"),
    };
    Ok(Some(prompt).filter(|prompt| !prompt.trim().is_empty()))
}
