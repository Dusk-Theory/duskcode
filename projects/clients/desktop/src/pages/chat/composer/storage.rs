//! Own the bytes before showing an attachment. Only folders remain references.
use super::{Change, Draft};
use crate::workspace::Workspace;
use anyhow::{Context as _, Result, ensure};
use gpui_kit::{Context, Image};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
};

enum Input {
    File(PathBuf, File),
    Picture(String, Vec<u8>),
    Folder(PathBuf),
}

impl Input {
    fn open(path: PathBuf) -> Result<Self> {
        let meta =
            fs::metadata(&path).with_context(|| format!("Cannot inspect {}", path.display()))?;
        if meta.is_dir() {
            return Ok(Self::Folder(path));
        }
        ensure!(
            meta.is_file(),
            "Only regular files and folders can be attached"
        );
        let file = File::open(&path).with_context(|| format!("Cannot open {}", path.display()))?;
        Ok(Self::File(path, file))
    }
    fn save(self, folder: &Path) -> Result<PathBuf> {
        match self {
            Self::Folder(path) => Ok(path),
            Self::Picture(name, data) => save(folder, &name, &data[..]),
            Self::File(path, file) => save(
                folder,
                &path.file_name().unwrap_or_default().to_string_lossy(),
                file,
            ),
        }
    }
}

fn save(folder: &Path, name: &str, mut bytes: impl Read) -> Result<PathBuf> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)?;
    ensure!(
        fs::symlink_metadata(folder)?.is_dir(),
        "Invalid attachment directory"
    );
    let clean = name.replace(['"', '\\', '\r', '\n'], "_");
    let base = Path::new(&clean);
    let stem = base.file_stem().unwrap_or_default().to_string_lossy();
    let ext = base
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    for i in 0..10000 {
        let path = folder.join(if i == 0 {
            clean.clone()
        } else {
            format!("{stem}-{i}{ext}")
        });
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = match options.open(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        if let Err(e) = io::copy(&mut bytes, &mut file).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e.into());
        }
        return Ok(path);
    }
    anyhow::bail!("Too many attachments with this name")
}

impl Workspace {
    pub fn copying_files(&self) -> bool {
        self.copying
            .iter()
            .any(|(id, g)| id == &self.shown && (id.is_some() || *g == self.drafts.generation()))
    }

    pub fn attach_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.import_files(
            self.shown.clone(),
            self.drafts.generation(),
            self.temporary_next,
            paths,
            cx,
        );
    }

    pub(super) fn import_files(
        &mut self,
        thread: Option<String>,
        generation: u64,
        temporary: bool,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        // Hold open handles so unlinking an original during a background copy is safe.
        let mut inputs = Vec::new();
        for path in paths {
            match Input::open(path) {
                Ok(input) => inputs.push(input),
                Err(e) => self.fail(e, cx),
            }
        }
        if !inputs.is_empty() {
            self.store_inputs(thread, generation, temporary, inputs, cx)
        }
    }

    pub(super) fn attach_picture(&mut self, image: &Image, cx: &mut Context<Self>) {
        let input = Input::Picture(
            format!("pasted.{}", image.format.extension()),
            image.bytes.to_vec(),
        );
        self.store_inputs(
            self.shown.clone(),
            self.drafts.generation(),
            self.temporary_next,
            vec![input],
            cx,
        )
    }

    fn store_inputs(
        &mut self,
        thread: Option<String>,
        generation: u64,
        temporary: bool,
        inputs: Vec<Input>,
        cx: &mut Context<Self>,
    ) {
        let key = (thread.clone(), generation);
        self.copying.push(key.clone());
        cx.notify();
        self.core.call_hub(
            cx,
            move |hub| async move {
                let folder = hub.attachment_folder(thread.as_deref(), temporary).await?;
                Ok(tokio::task::spawn_blocking(move || {
                    inputs
                        .into_iter()
                        .map(|input| input.save(&folder))
                        .collect::<Vec<_>>()
                })
                .await?)
            },
            move |ws, result, cx| {
                if let Some(i) = ws.copying.iter().position(|k| k == &key) {
                    ws.copying.swap_remove(i);
                }
                let mut paths = Vec::new();
                for saved in result.unwrap_or_else(|e| vec![Err(e)]) {
                    match saved {
                        Ok(path) => paths.push(path),
                        Err(e) => ws.fail(e.context("Cannot save attachment"), cx),
                    }
                }
                if ws.shown == key.0 && (key.0.is_some() || generation == ws.drafts.generation()) {
                    ws.attachments.extend(paths);
                } else {
                    ws.edit_draft_at(key.0, generation, Change::Attach(paths), cx);
                }
                cx.notify();
            },
        );
    }

    pub(super) fn deliver_new(
        &mut self,
        thread: String,
        generation: u64,
        mut draft: Draft,
        cx: &mut Context<Self>,
    ) {
        if draft.attachments.is_empty() {
            return self.deliver(thread, draft.flat(), None, generation, draft, cx);
        }
        let id = thread.clone();
        let paths = draft.attachments.clone();
        self.core.call_hub(
            cx,
            move |hub| async move {
                let folder = hub.attachment_folder(Some(&id), false).await?;
                let roots = [
                    hub.attachment_folder(None, false).await?,
                    hub.attachment_folder(None, true).await?,
                ];
                tokio::task::spawn_blocking(move || promote(paths, &folder, &roots)).await?
            },
            move |ws, result, cx| match result {
                Ok(paths) => {
                    draft.attachments = paths;
                    ws.deliver(thread, draft.flat(), None, generation, draft, cx)
                }
                Err(e) => {
                    ws.edit_draft_at(Some(thread), generation, Change::Restore(draft), cx);
                    ws.fail(e.context("Cannot move attachments to chat"), cx);
                }
            },
        );
    }
}

fn promote(paths: Vec<PathBuf>, folder: &Path, roots: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut copied = Vec::new();
    let mut ready = Vec::new();
    for path in paths {
        if path.is_file() && roots.iter().any(|root| path.parent() == Some(root)) {
            let dest = Input::open(path.clone())?.save(folder)?;
            copied.push(path);
            ready.push(dest);
        } else {
            ready.push(path)
        }
    }
    for path in copied {
        let _ = fs::remove_file(path);
    }
    Ok(ready)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_outlive_the_original_and_never_overwrite_another_attachment() {
        let base = std::env::temp_dir().join(format!(
            "dusk-attach-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&base).unwrap();
        let drafts = base.join(".drafts");
        let folder = base.join("chat/attachments");
        let original = base.join("Данные 1.txt");
        fs::write(&original, b"original").unwrap();
        let input = Input::open(original.clone()).unwrap();
        fs::remove_file(&original).unwrap();
        let saved = input.save(&drafts).unwrap();
        let second = save(&drafts, "Данные 1.txt", &b"other"[..]).unwrap();
        let image = Input::Picture("pasted.png".into(), vec![1, 2, 3])
            .save(&drafts)
            .unwrap();
        let paths = promote(vec![saved.clone(), second, image], &folder, &[drafts]).unwrap();
        assert!(!saved.exists());
        assert_eq!(fs::read(&paths[0]).unwrap(), b"original");
        assert_eq!(fs::read(&paths[1]).unwrap(), b"other");
        assert_eq!(fs::read(&paths[2]).unwrap(), vec![1, 2, 3]);
        let draft = Draft {
            attachments: paths,
            ..Draft::default()
        };
        assert!(draft.flat().contains(&folder.display().to_string()));
        assert!(!draft.flat().contains(".drafts"));
        fs::remove_dir_all(&base).unwrap();
    }
}
