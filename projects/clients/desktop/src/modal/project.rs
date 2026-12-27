//! The project form: a name, a description to write at length, and a folder typed in
//! or picked with the system's own folder dialog.

use crate::i18n::*;
use crate::ui::Reported;
use crate::ui::Type;
use dusk_protocol::project::{Project, ProjectRemoval};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName,
        button::{Button, ButtonVariants},
        input::{Input, InputState, Textarea, TextareaState},
    },
    *,
};
use std::path::{Path, PathBuf};

use super::{Modal, ProjectForm};
use crate::ui::controls::{Fit, Height};
use crate::workspace::Workspace;

pub fn render(form: &ProjectForm, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let label = |text: &'static str| div().meta().text_color(muted).child(text);
    let mut actions = div().flex().flex_row().gap_2().justify_end().pt_2();
    if let Some(id) = form.id.clone() {
        let archived = id.clone();
        actions = actions.child(
            Button::new("project-remove")
                .fit(Height::Form)
                .ghost()
                .label(crate::i18n::UI_DELETE_PROJECT.get())
                .tooltip(crate::i18n::UI_DELETES_ITS_CHATS_THE_FOLDER_STAYS.get())
                .on_press(
                    "project.delete",
                    cx.listener(move |ws, _, _, cx| ws.ask_remove_project(&id, cx)),
                ),
        );
        actions = actions.child(
            Button::new("project-archive")
                .fit(Height::Form)
                .ghost()
                .label(crate::i18n::UI_ARCHIVE_PROJECT.get())
                .tooltip(crate::i18n::UI_HIDES_IT_WITH_ITS_CHATS_RESTORE_BRINGS.get())
                .on_press(
                    "project.archive",
                    cx.listener(move |ws, _, _, cx| ws.archive_project(&archived, cx)),
                ),
        );
        actions = actions.child(div().flex_1());
    }
    actions = actions
        .child(
            Button::new("project-cancel")
                .fit(Height::Form)
                .ghost()
                .label(crate::i18n::UI_CANCEL.get())
                .on_press(
                    "project.cancel",
                    cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                ),
        )
        .child(
            Button::new("project-save")
                .disabled(form.saving)
                .fit(Height::Form)
                .primary()
                .label(crate::i18n::UI_SAVE.get())
                .on_press("project.save", cx.listener(|ws, _, _, cx| ws.save_form(cx))),
        );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_5()
        .child(label(UI_PROJECT_NAME.get()))
        .child(Input::new(&form.name).fit(Height::Form))
        .child(div().h_2())
        .child(label(UI_PROJECT_FOLDER.get()))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .child(Input::new(&form.dir).fit(Height::Form)),
                )
                .child(
                    Button::new("project-browse")
                        .fit(Height::Form)
                        .icon(IconName::FolderOpen)
                        .label(crate::i18n::UI_BROWSE.get())
                        .on_press(
                            "project.browse",
                            cx.listener(|ws, _, window, cx| ws.browse_folder(window, cx)),
                        ),
                ),
        )
        .child(div().h_2())
        .child(label(UI_PROJECT_DESCRIPTION.get()))
        .child(Textarea::new(&form.description).h(px(120.)))
        .children(form.id.is_some().then(|| variables(form, cx)))
        .children(form.error.as_ref().map(|message| {
            let danger = cx.theme().danger;
            div()
                .small()
                .rounded_md()
                .px_3()
                .py_2()
                .bg(danger.opacity(0.09))
                .text_color(danger)
                .whitespace_normal()
                .child(message.clone())
        }))
        .child(actions)
}

/// The yes deleting a project asks for: how many chats go, the branches with work that
/// stay, and that the folder stays.
pub fn remove(removal: &ProjectRemoval, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let question = removal.question();
    let mut lines = question.lines();
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(lines.next().unwrap_or_default().to_owned())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .small()
                .text_color(muted)
                .children(lines.map(|line| div().child(line.to_owned()))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("project-keep")
                        .fit(Height::Form)
                        .ghost()
                        .label(crate::i18n::UI_KEEP_IT.get())
                        .on_press(
                            "project.delete_keep",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("project-delete")
                        .fit(Height::Form)
                        .danger()
                        .label(crate::i18n::UI_DELETE_FOR_GOOD.get())
                        .on_press(
                            "project.delete_confirm",
                            cx.listener(|ws, _, _, cx| ws.remove_project(cx)),
                        ),
                ),
        )
}

/// The names of the variables the project's commands run with, and a pair of boxes to
/// add one. A value is typed masked and never read back.
fn variables(form: &ProjectForm, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let mut column = div().flex().flex_col().gap_1().child(div().h_2()).child(
        div()
            .meta()
            .text_color(muted)
            .child(crate::i18n::UI_VARIABLES_FOR_THE_COMMANDS_THAT_RUN_IN.get()),
    );
    for (index, name) in form.env.iter().enumerate() {
        let target = name.clone();
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .small()
                .child(div().flex_1().child(name.clone()))
                .child(div().text_color(muted).child("••••••"))
                .child(
                    Button::new(("env-remove", index))
                        .fit_square(Height::Inline)
                        .ghost()
                        .icon(IconName::Close)
                        .tooltip(crate::i18n::UI_REMOVE_THE_VARIABLE.get())
                        .on_press(
                            "project.remove_env",
                            cx.listener(move |ws, _, _, cx| ws.remove_env(&target, cx)),
                        ),
                ),
        );
    }
    column.child(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(
                div()
                    .w(px(180.))
                    .child(Input::new(&form.env_name).fit(Height::Form)),
            )
            .child(
                div()
                    .flex_1()
                    .child(Input::new(&form.env_value).fit(Height::Form)),
            )
            .child(
                Button::new("env-add")
                    .fit(Height::Form)
                    .label(crate::i18n::UI_SET.get())
                    .on_press(
                        "project.set_env",
                        cx.listener(|ws, _, window, cx| ws.set_env(window, cx)),
                    ),
            ),
    )
}

impl Workspace {
    pub fn open_form(
        &mut self,
        project: Option<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, name, description, dir) = match project {
            Some(project) => (
                Some(project.id),
                project.name,
                project.description,
                project.dir.display().to_string(),
            ),
            None => Default::default(),
        };
        let field = |placeholder: &'static str,
                     value: String,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder);
                state.set_value(value, window, cx);
                state
            })
        };
        let description = cx.new(|cx| {
            let mut state =
                TextareaState::new(window, cx).placeholder(crate::i18n::UI_OPTIONAL.get());
            state.set_value(description, window, cx);
            state
        });
        let env_name = field("NAME", String::new(), window, cx);
        let env_value = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("value")
                .masked(true)
        });
        let known = id.clone();
        self.modal = Some(Modal::Project(ProjectForm {
            error: None,
            saving: false,
            id,
            name: field(UI_PROJECT_EXAMPLE.get(), name, window, cx),
            description,
            dir: field(
                if known.is_none() {
                    UI_PROJECT_DEFAULT.get()
                } else {
                    UI_PROJECT_FOLDER.get()
                },
                dir,
                window,
                cx,
            ),
            env: Vec::new(),
            env_name,
            env_value,
        }));
        if let Some(id) = known {
            self.core.call(
                cx,
                move |client| async move { client.projects().env(&id).await },
                |ws, result, cx| match result {
                    Ok(names) => ws.show_env(names, cx),
                    Err(error) => ws.fail(error, cx),
                },
            );
        }
        cx.notify();
    }

    fn show_env(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        if let Some(Modal::Project(form)) = &mut self.modal {
            form.env = names;
        }
        cx.notify();
    }

    /// Sets the variable in the boxes, then empties them.
    fn set_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Project(form)) = &self.modal else {
            return;
        };
        let Some(id) = form.id.clone() else {
            return;
        };
        let name = form.env_name.read(cx).value().trim().to_owned();
        let value = form.env_value.read(cx).value().to_string();
        for field in [&form.env_name, &form.env_value] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        self.core.call(
            cx,
            move |client| async move { client.projects().set_env(&id, &name, &value).await },
            |ws, result, cx| match result {
                Ok(names) => ws.show_env(names, cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn remove_env(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(Modal::Project(form)) = &self.modal else {
            return;
        };
        let (Some(id), name) = (form.id.clone(), name.to_owned()) else {
            return;
        };
        self.core.call(
            cx,
            move |client| async move { client.projects().remove_env(&id, &name).await },
            |ws, result, cx| match result {
                Ok(names) => ws.show_env(names, cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn browse_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn_in(window, async move |ws, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = ws.update_in(cx, |ws, window, cx| {
                if let Some(Modal::Project(form)) = &ws.modal {
                    let shown = path.display().to_string();
                    let name_empty = form.name.read(cx).value().is_empty();
                    form.dir
                        .update(cx, |dir, cx| dir.set_value(shown, window, cx));
                    if name_empty && let Some(folder) = path.file_name() {
                        let folder = folder.to_string_lossy().into_owned();
                        form.name
                            .update(cx, |name, cx| name.set_value(folder, window, cx));
                    }
                }
            });
        })
        .detach();
    }

    pub fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Project(form)) = &mut self.modal else {
            return;
        };
        if form.saving {
            return;
        }
        let id = form.id.clone();
        let added = id.is_none();
        let name = form.name.read(cx).value().trim().to_owned();
        let description = form.description.read(cx).value().to_string();
        let folder = form.dir.read(cx).value().trim().to_owned();
        if name.is_empty() || (!added && folder.is_empty()) {
            form.error = Some(
                if name.is_empty() {
                    UI_PROJECT_REQUIRED
                } else {
                    UI_PROJECT_PATH_REQUIRED
                }
                .get()
                .into(),
            );
            cx.notify();
            return;
        }
        let field = form.name.entity_id();
        form.error = None;
        form.saving = true;
        cx.notify();
        self.core.call(
            cx,
            move |client| async move {
                let automatic = folder.is_empty();
                let dir = if automatic {
                    let documents = dirs::document_dir()
                        .or_else(|| dirs::home_dir().map(|home| home.join("Documents")))
                        .ok_or_else(|| anyhow::anyhow!(UI_PROJECT_PATH_REQUIRED.get()))?;
                    create_folder(&documents, &name).await?
                } else {
                    dusk_core::app::expand_home(&folder)
                };
                let result = client
                    .projects()
                    .save(id, name, description, dir.clone())
                    .await;
                if automatic && result.is_err() {
                    // Only remove an empty directory created by this request.
                    let _ = tokio::fs::remove_dir(dir).await;
                }
                result
            },
            move |ws, result, cx| {
                let Some(Modal::Project(form)) = &mut ws.modal else {
                    ws.reload_projects(cx);
                    return;
                };
                if form.name.entity_id() != field {
                    ws.reload_projects(cx);
                    return;
                }
                form.saving = false;
                match result {
                    Ok(project) => {
                        ws.drop_modal();
                        ws.project = None;
                        // A new project may sort out of sight: the sidebar shows it.
                        if added {
                            ws.reveal = Some(crate::columns::sidebar::Reveal::new(&project.id));
                        }
                        ws.select_project(Some(&project.id), cx);
                        ws.reload_projects(cx);
                    }
                    Err(error) => {
                        form.error = Some(format!("{error:#}"));
                        cx.notify();
                    }
                }
            },
        );
    }

    /// Asks the core what deleting the project takes, then asks the user.
    pub(crate) fn ask_remove_project(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.core.call(
            cx,
            {
                let id = id.clone();
                move |client| async move { client.projects().removal(&id).await }
            },
            move |ws, result, cx| match result {
                Ok(removal) => {
                    ws.modal = Some(Modal::RemoveProject { id, removal });
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn remove_project(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::RemoveProject { id, .. }) = &self.modal else {
            return;
        };
        let (id, removed) = (id.clone(), id.clone());
        // The chats the window shows of the project, to drop once they are gone.
        let dir = (self.projects.iter())
            .find(|project| project.id == id)
            .map(|project| project.dir.to_string_lossy().into_owned());
        let chats: Vec<String> = (self.threads.iter())
            .filter(|thread| dir.is_some() && thread.project == dir)
            .map(|thread| thread.id.clone())
            .collect();
        self.core.call(
            cx,
            move |client| async move { client.projects().remove(&id).await },
            move |ws, result, cx| match result {
                Ok(()) => {
                    ws.drop_modal();
                    for chat in &chats {
                        ws.forget_chat(chat, cx);
                    }
                    ws.reload_threads(cx);
                    // Files, git and the inspector still show the removed project otherwise.
                    if ws.project.as_deref() == Some(removed.as_str()) {
                        ws.select_project(None, cx);
                    }
                    ws.reload_projects(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}

/// A project label must never become a path outside Documents. A pre-existing
/// directory requires explicit selection, even if it is empty.
async fn create_folder(documents: &Path, name: &str) -> anyhow::Result<PathBuf> {
    anyhow::ensure!(
        !name.is_empty()
            && !name.ends_with(['.', ' '])
            && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            && !name.chars().any(char::is_control),
        "{}",
        UI_PROJECT_INVALID_FOLDER.get()
    );
    let path = documents.join(name);
    tokio::fs::create_dir_all(documents).await.map_err(|e| {
        anyhow::anyhow!(
            "{}: {e}",
            UI_PROJECT_CREATE_FAILED
                .get()
                .replace("{}", &documents.display().to_string())
        )
    })?;
    tokio::fs::create_dir(&path).await.map_err(|e| {
        let shown = path.display().to_string();
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow::anyhow!("{}", UI_PROJECT_EXISTS.get().replace("{}", &shown))
        } else {
            anyhow::anyhow!(
                "{}: {e}",
                UI_PROJECT_CREATE_FAILED.get().replace("{}", &shown)
            )
        }
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn automatic_project_folder_is_new_and_stays_in_documents() {
        let docs = std::env::temp_dir().join(format!("dusk-form-{}", std::process::id()));
        for invalid in ["", ".", "..", "../outside", "a/b", r"a\b", "C:outside"] {
            assert!(create_folder(&docs, invalid).await.is_err());
        }
        let path = create_folder(&docs, "Мой проект").await.unwrap();
        assert_eq!(path, docs.join("Мой проект"));
        assert!(path.is_dir());
        assert!(create_folder(&docs, "Мой проект").await.is_err());
        std::fs::remove_dir(path).unwrap();
        std::fs::remove_dir(docs).unwrap();
    }
}
