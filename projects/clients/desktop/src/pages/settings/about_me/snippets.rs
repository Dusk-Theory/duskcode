//! Open, save and persist reusable prompt snippets.

use super::*;

impl Workspace {
    pub(super) fn open_snippet(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(snippet) = self.me.snippets.iter().find(|s| s.name == name) {
            self.me.snippet_revision += 1;
            self.me.open = Some(snippet.name.clone());
            self.me.snippet_save = SaveState::Quiet;
            self.me.fill_snippet = Some((snippet.name.clone(), snippet.text.clone()));
        }
        cx.notify();
    }

    /// Saves the editor's snippet under the name in its field.
    pub(super) fn save_snippet(&mut self, cx: &mut Context<Self>) {
        if self.me.snippet_saving {
            return;
        }
        let name = self
            .me
            .snippet_name
            .read(cx)
            .value()
            .trim()
            .trim_start_matches('@')
            .to_owned();
        let text = self.me.snippet_text.read(cx).value().to_string();
        if !is_name(&name) || name == dusk_protocol::config::ME {
            self.me.snippet_save = SaveState::Failed(
                "a snippet name is letters, digits, - and _, and not \"me\"".to_owned(),
            );
            cx.notify();
            return;
        }
        // A new name moves the snippet, leaving no copy under the old one.
        let old = self.me.open.clone().filter(|old| *old != name);
        let origin = self.me.open.clone();
        let revision = self.me.snippet_revision;
        let saved_name = name.clone();
        self.me.snippet_saving = true;
        self.me.snippet_save = SaveState::Quiet;
        self.me.read_revision += 1;
        self.core.call(
            cx,
            move |client| async move {
                let catalog = client.catalog();
                catalog.save_snippet(&name, &text).await?;
                if let Some(old) = old {
                    catalog.save_snippet(&old, "").await?;
                }
                catalog.snippets().await
            },
            move |ws, result, cx| {
                ws.me.snippet_saving = false;
                ws.me.read_revision += 1;
                match result {
                    Ok(snippets) => {
                        ws.me.snippets = snippets;
                        if ws.me.snippet_revision == revision && ws.me.open == origin {
                            ws.me.open = Some(saved_name);
                            ws.me.snippet_save = if ws.me.snippet_dirty(cx) {
                                SaveState::Quiet
                            } else {
                                SaveState::Saved
                            };
                        }
                    }
                    Err(error) => {
                        tracing::warn!("{error:#}");
                        if ws.me.snippet_revision == revision && ws.me.open == origin {
                            ws.me.snippet_save = SaveState::Failed(format!("{error:#}"));
                        }
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Empty text removes the snippet.
    pub(super) fn write_snippet(&mut self, name: String, text: String, cx: &mut Context<Self>) {
        if self.me.snippet_saving {
            return;
        }
        let removed = text.trim().is_empty();
        let target = name.clone();
        let revision = self.me.snippet_revision;
        let before = (
            self.me.snippet_name.read(cx).value().to_string(),
            self.me.snippet_text.read(cx).value().to_string(),
        );
        self.me.snippet_saving = true;
        self.me.read_revision += 1;
        self.core.call(
            cx,
            move |client| async move {
                let catalog = client.catalog();
                catalog.save_snippet(&name, &text).await?;
                catalog.snippets().await
            },
            move |ws, result, cx| {
                ws.me.snippet_saving = false;
                ws.me.read_revision += 1;
                match result {
                    Ok(snippets) => {
                        ws.me.snippets = snippets;
                        if removed
                            && ws.me.snippet_revision == revision
                            && ws.me.open.as_deref() == Some(target.as_str())
                        {
                            ws.me.open = None;
                            if ws.me.snippet_name.read(cx).value().as_ref() == before.0
                                && ws.me.snippet_text.read(cx).value().as_ref() == before.1
                            {
                                ws.me.fill_snippet = Some((String::new(), String::new()));
                            }
                            ws.me.snippet_save = SaveState::Quiet;
                        }
                    }
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
        cx.notify();
    }
}
