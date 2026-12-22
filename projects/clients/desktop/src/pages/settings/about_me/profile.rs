//! Load the user profile and save its text and attached files.

use super::*;

impl Workspace {
    /// Reads the profile and the snippets again.
    pub fn load_about_me(&mut self, cx: &mut Context<Self>) {
        self.read_about_me(cx);
    }

    /// Reads the page again; after a save, what the core answers is what confirms it.
    pub(super) fn read_about_me(&mut self, cx: &mut Context<Self>) {
        let revision = self.me.read_revision;
        self.core.call(
            cx,
            |client| async move {
                let catalog = client.catalog();
                Ok((catalog.profile().await?, catalog.snippets().await?))
            },
            move |ws, result, cx| match result {
                Ok((profile, snippets)) => {
                    if revision != ws.me.read_revision {
                        return;
                    }
                    // Refreshing the page keeps fields that are still being written.
                    if !ws.me.profile_dirty(cx) {
                        ws.me.fill_about = Some(profile.about.clone());
                        ws.me.profile = Some(profile.clone());
                    }
                    ws.me.stored = profile;
                    ws.me.snippets = snippets;
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub(super) fn add_profile_files(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add".into()),
        });
        cx.spawn(async move |ws, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let _ = ws.update(cx, |ws, cx| {
                if let Some(profile) = ws.me.profile.as_mut() {
                    for path in paths {
                        if !profile.files.iter().any(|file| file.path == path) {
                            profile.files.push(ProfileFile { path, send: true });
                        }
                    }
                }
                ws.me.profile_save = SaveState::Quiet;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn save_profile(&mut self, cx: &mut Context<Self>) {
        if self.me.profile_saving {
            return;
        }
        let Some(mut profile) = self.me.profile.clone() else {
            return;
        };
        profile.about = self.me.about.read(cx).value().to_string();
        self.me.profile_saving = true;
        self.me.profile_save = SaveState::Quiet;
        self.me.read_revision += 1;
        self.core.call(
            cx,
            move |client| async move {
                let catalog = client.catalog();
                catalog.save_profile(profile).await?;
                catalog.profile().await
            },
            |ws, result, cx| {
                ws.me.profile_saving = false;
                ws.me.read_revision += 1;
                match result {
                    Ok(profile) => {
                        ws.me.stored = profile;
                        ws.me.profile_save = if ws.me.profile_dirty(cx) {
                            SaveState::Quiet
                        } else {
                            SaveState::Saved
                        };
                    }
                    Err(error) => {
                        tracing::warn!("{error:#}");
                        ws.me.profile_save = SaveState::Failed(format!("{error:#}"));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }
}
