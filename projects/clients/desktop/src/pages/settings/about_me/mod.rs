//! The "About me" page: who the user is and the files `@me` attaches, then the
//! snippets each `@name` brings. The core keeps both as files under its rules folder.

use crate::ui::Reported;
use dusk_protocol::config::{Profile, ProfileFile, Snippet, is_name};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        switch::Switch,
        tooltip::Tooltip,
    },
    prelude::FluentBuilder,
    *,
};

use super::{section, section_hint_color};
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

mod profile;
mod snippets;
pub struct AboutMe {
    pub profile: Option<Profile>,
    pub snippets: Vec<Snippet>,
    pub about: Entity<TextareaState>,
    pub snippet_name: Entity<InputState>,
    pub snippet_text: Entity<TextareaState>,
    /// The snippet in the editor; none while a new one is written.
    pub open: Option<String>,
    /// Loaded text for the fields, put there on the next frame, which has the window.
    pub fill_about: Option<String>,
    pub fill_snippet: Option<(String, String)>,
    /// The profile as the core holds it; the fields are compared with it.
    stored: Profile,
    profile_save: SaveState,
    snippet_save: SaveState,
    profile_saving: bool,
    snippet_saving: bool,
    read_revision: u64,
    snippet_revision: u64,
    /// Tell when a field's text changes, so the note beside Save follows it.
    _changes: Vec<Subscription>,
}

/// What the last save came to, said beside its button until the text changes.
#[derive(Default)]
enum SaveState {
    #[default]
    Quiet,
    Saved,
    Failed(String),
}

impl AboutMe {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            profile: None,
            snippets: Vec::new(),
            about: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(4, 14)
                    .placeholder(crate::i18n::UI_WHO_YOU_ARE_WHAT_YOU_WORK_ON.get())
            }),
            snippet_name: cx.new(|cx| InputState::new(window, cx).placeholder("name")),
            snippet_text: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(4, 14)
                    .placeholder(crate::i18n::UI_WHAT_NAME_BRINGS_INTO_THE_MESSAGE.get())
            }),
            open: None,
            fill_about: None,
            fill_snippet: None,
            stored: Profile::default(),
            profile_save: SaveState::Quiet,
            snippet_save: SaveState::Quiet,
            profile_saving: false,
            snippet_saving: false,
            read_revision: 0,
            snippet_revision: 0,
            _changes: Vec::new(),
        }
    }

    /// The profile on the page differs from the one the core holds.
    fn profile_dirty(&self, cx: &App) -> bool {
        self.profile.as_ref().is_some_and(|profile| {
            profile.files != self.stored.files
                || self.about.read(cx).value().as_ref() != self.stored.about.as_str()
        })
    }

    /// The snippet in the editor differs from the saved one, or is a new one with text.
    fn snippet_dirty(&self, cx: &App) -> bool {
        let name = self.snippet_name.read(cx).value();
        let text = self.snippet_text.read(cx).value();
        let saved = self.open.as_deref().and_then(|open| {
            self.snippets
                .iter()
                .find(|snippet| snippet.name.as_str() == open)
        });
        match saved {
            Some(saved) => {
                name.trim().trim_start_matches('@') != saved.name
                    || text.as_ref() != saved.text.as_str()
            }
            None => !name.trim().is_empty() || !text.trim().is_empty(),
        }
    }

    /// The names a message can mention, `me` first.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(dusk_protocol::config::ME)
            .chain(self.snippets.iter().map(|snippet| snippet.name.as_str()))
    }
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    if ws.me._changes.is_empty() {
        let about = cx.subscribe(&ws.me.about, |ws, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                ws.me.profile_save = SaveState::Quiet;
                cx.notify();
            }
        });
        ws.me._changes = vec![
            about,
            cx.subscribe(&ws.me.snippet_name, snippet_changed),
            cx.subscribe(&ws.me.snippet_text, snippet_changed),
        ];
    }
    if let Some(text) = ws.me.fill_about.take() {
        ws.me
            .about
            .update(cx, |about, cx| about.set_value(text, window, cx));
        // As the field holds it, so a text the field normalizes does not read as changed.
        ws.me.stored.about = ws.me.about.read(cx).value().to_string();
    }
    if let Some((name, text)) = ws.me.fill_snippet.take() {
        ws.me
            .snippet_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        ws.me
            .snippet_text
            .update(cx, |input, cx| input.set_value(text, window, cx));
    }
    let muted = section_hint_color(cx);
    let profile_note = save_note(ws.me.profile_dirty(cx), &ws.me.profile_save, cx);
    let Some(profile) = &ws.me.profile else {
        return div().child(widgets::muted(crate::i18n::UI_READING.get(), cx).px_0());
    };
    let mut body = section(
        crate::i18n::UI_ME_PROFILE.get(),
        "Write @me in a message to send this, with the files marked to send.",
        cx,
    )
    .child(
        Textarea::new(&ws.me.about)
            .large()
            .aria_label(crate::i18n::UI_ABOUT_ME.get()),
    );
    for (index, file) in profile.files.iter().enumerate() {
        let path = file.path.display().to_string();
        let name = file.path.file_name().map_or_else(
            || file.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        body =
            body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id(("me-file", index))
                            .flex_1()
                            .min_w_0()
                            .tooltip({
                                let path = path.clone();
                                move |window, cx| Tooltip::new(path.clone()).build(window, cx)
                            })
                            .child(div().body().truncate().child(name))
                            .child(div().small().text_color(muted).truncate().child(path)),
                    )
                    .child(
                        div()
                            .small()
                            .text_color(muted)
                            .child(crate::i18n::UI_SEND.get()),
                    )
                    .child(Switch::new(("me-send", index)).checked(file.send).on_click(
                        cx.listener(move |ws, on: &bool, _, cx| {
                            crate::ui::reported::report("settings.profile_file_send", cx);
                            if let Some(file) = ws
                                .me
                                .profile
                                .as_mut()
                                .and_then(|profile| profile.files.get_mut(index))
                            {
                                file.send = *on;
                            }
                            ws.me.profile_save = SaveState::Quiet;
                            cx.notify();
                        }),
                    ))
                    .child(
                        Button::new(("me-remove", index))
                            .fit_square(Height::Inline)
                            .ghost()
                            .icon(IconName::Close)
                            .tooltip(crate::i18n::UI_REMOVE_FROM_THE_PROFILE.get())
                            .on_press(
                                "settings.profile_file_remove",
                                cx.listener(move |ws, _, _, cx| {
                                    if let Some(profile) = ws.me.profile.as_mut()
                                        && index < profile.files.len()
                                    {
                                        profile.files.remove(index);
                                    }
                                    ws.me.profile_save = SaveState::Quiet;
                                    cx.notify();
                                }),
                            ),
                    ),
            );
    }
    body = body.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("me-add")
                    .fit(Height::Form)
                    .icon(IconName::Plus)
                    .label(crate::i18n::UI_ADD_FILES.get())
                    .on_press(
                        "settings.profile_add_files",
                        cx.listener(|ws, _, _, cx| ws.add_profile_files(cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .children(profile_note)
                    .child(
                        Button::new("me-save")
                            .fit(Height::Form)
                            .primary()
                            .label(if ws.me.profile_saving {
                                "Saving..."
                            } else {
                                "Save profile"
                            })
                            .disabled(ws.me.profile_saving)
                            .on_press(
                                "settings.profile_save",
                                cx.listener(|ws, _, _, cx| ws.save_profile(cx)),
                            ),
                    ),
            ),
    );
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(body)
        .child(snippets(ws, cx))
}

/// The name is a line and the text an area, two kinds of field with one answer.
fn snippet_changed<T>(
    ws: &mut Workspace,
    _: Entity<T>,
    event: &InputEvent,
    cx: &mut Context<Workspace>,
) {
    if matches!(event, InputEvent::Change) {
        ws.me.snippet_save = SaveState::Quiet;
        cx.notify();
    }
}

/// Whether what is on the page is what the core holds: unsaved, saved, or why it was not.
fn save_note(dirty: bool, state: &SaveState, cx: &App) -> Option<Div> {
    let theme = cx.theme();
    let note = div().flex().items_center().gap_1().small();
    match state {
        SaveState::Failed(error) => Some(
            note.max_w(px(360.))
                .text_color(theme.danger)
                .child(format!("Not saved: {error}")),
        ),
        _ if dirty => Some(
            note.text_color(section_hint_color(cx))
                .child(crate::i18n::UI_UNSAVED_CHANGES.get()),
        ),
        SaveState::Saved => Some(
            note.text_color(section_hint_color(cx))
                .child(widgets::icon(IconName::Check, theme.primary))
                .child(crate::i18n::UI_SAVED.get()),
        ),
        SaveState::Quiet => None,
    }
}

/// The snippets by name, and the editor of the open one.
fn snippets(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let mut names = div().flex().flex_row().flex_wrap().gap_2();
    for (index, snippet) in ws.me.snippets.iter().enumerate() {
        let name = snippet.name.clone();
        let open = ws.me.open.as_deref() == Some(name.as_str());
        names = names.child(
            Button::new(("snippet", index))
                .fit(Height::Inline)
                .when(open, |button| button.primary())
                .when(!open, |button| button.ghost())
                .label(format!("@{name}"))
                .on_press(
                    "settings.snippet_open",
                    cx.listener(move |ws, _, _, cx| ws.open_snippet(&name, cx)),
                ),
        );
    }
    names = names.child(
        Button::new("snippet-new")
            .fit(Height::Form)
            .icon(IconName::Plus)
            .label(crate::i18n::UI_NEW_SNIPPET.get())
            .on_press(
                "settings.snippet_new",
                cx.listener(|ws, _, _, cx| {
                    ws.me.snippet_revision += 1;
                    ws.me.open = None;
                    ws.me.fill_snippet = Some((String::new(), String::new()));
                    ws.me.snippet_save = SaveState::Quiet;
                    cx.notify();
                }),
            ),
    );
    let delete = ws.me.open.is_some().then(|| {
        Button::new("snippet-delete")
            .fit(Height::Form)
            .ghost()
            .label(crate::i18n::UI_DELETE.get())
            .disabled(ws.me.snippet_saving)
            .on_press(
                "settings.snippet_delete",
                cx.listener(|ws, _, _, cx| {
                    if let Some(name) = ws.me.open.clone() {
                        ws.write_snippet(name, String::new(), cx);
                    }
                }),
            )
    });
    section(
        crate::i18n::UI_SNIPPETS.get(),
        "Write @name in a message to bring a snippet in, such as a script or a checklist.",
        cx,
    )
    .child(names)
    .child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .max_w(px(280.))
            .child(div().group_name().child(crate::i18n::UI_SNIPPET_NAME.get()))
            .child(
                Input::new(&ws.me.snippet_name)
                    .fit(Height::Form)
                    .large()
                    .aria_label(crate::i18n::UI_SNIPPET_NAME.get()),
            ),
    )
    .child(
        Textarea::new(&ws.me.snippet_text)
            .large()
            .aria_label(crate::i18n::UI_SNIPPET_TEXT.get()),
    )
    .child(
        div()
            .flex()
            .items_center()
            .justify_end()
            .flex_wrap()
            .gap_2()
            .children(save_note(ws.me.snippet_dirty(cx), &ws.me.snippet_save, cx))
            .children(delete)
            .child(
                Button::new("snippet-save")
                    .fit(Height::Form)
                    .primary()
                    .label(if ws.me.snippet_saving {
                        "Saving..."
                    } else {
                        "Save snippet"
                    })
                    .disabled(ws.me.snippet_saving)
                    .on_press(
                        "settings.snippet_save",
                        cx.listener(|ws, _, _, cx| ws.save_snippet(cx)),
                    ),
            ),
    )
}
