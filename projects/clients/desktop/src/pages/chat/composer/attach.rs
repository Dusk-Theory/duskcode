//! What goes with the message: files, folders, pasted pictures and long pastes, shown as a
//! strip above the text, and the menu that adds them.

use crate::ui::Reported;
use crate::ui::Type;
use crate::ui::elevation::{Elevation, Level};
use gpui_kit::{
    component::{
        ActiveTheme, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};

use crate::workspace::Workspace;

const THUMB: f32 = 64.;

/// What goes with the message, in a row above the text that scrolls sideways: pictures as
/// thumbnails, other files and long pastes as chips, each with a button that drops it.
pub fn strip(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Stateful<Div>> {
    if ws.attachments.is_empty()
        && ws.pastes.is_empty()
        && ws.quotes.is_empty()
        && !ws.copying_files()
    {
        return None;
    }
    let theme = cx.theme();
    let (muted, raised, border) = (theme.muted_foreground, theme.accent, theme.border);
    let mut row = div()
        .id("attachments")
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .pt_3()
        .overflow_x_scroll();
    let accent = theme.primary;
    let hover = theme.muted;
    for (index, text) in ws.quotes.iter().enumerate() {
        let preview = text
            .chars()
            .take(100)
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let open = div()
            .id(("quote-attachment", index))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .flex_1()
            .min_w_0()
            .h_full()
            .pl_3()
            .child(div().text_size(px(26.)).text_color(accent).child("“"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .gap_1()
                    .child(
                        div()
                            .meta()
                            .text_color(muted)
                            .child(crate::i18n::UI_QUOTE.get()),
                    )
                    .child(div().small().truncate().child(preview)),
            )
            .on_press(
                "composer.preview_quote",
                cx.listener(move |ws, _, window, cx| {
                    if let Some(text) = ws.quotes.get(index) {
                        ws.modal = Some(crate::modal::Modal::Quote(text.clone().into()));
                        ws.modal_focus.focus(window, cx);
                        cx.notify();
                    }
                }),
            );
        let remove = Button::new(("remove-quote", index))
            .ghost()
            .small()
            .icon(IconName::Close)
            .tooltip(crate::i18n::UI_REMOVE_QUOTE.get())
            .on_press(
                "composer.remove_quote",
                cx.listener(move |ws, _, _, cx| {
                    if index < ws.quotes.len() {
                        ws.quotes.remove(index);
                    }
                    cx.notify();
                }),
            );
        row = row.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .w(px(224.))
                .h(px(THUMB))
                .rounded(px(crate::ui::radius::L))
                .border_1()
                .border_color(border)
                .bg(raised)
                .hover(move |d| d.bg(hover))
                .child(open)
                .child(remove),
        );
    }
    for (index, path) in ws.attachments.iter().enumerate() {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let remove = Button::new(("unattach", index))
            .ghost()
            .small()
            .icon(IconName::Close)
            .tooltip(crate::i18n::UI_REMOVE_THE_ATTACHMENT.get())
            .on_press(
                "composer.remove_attachment",
                cx.listener(move |ws, _, _, cx| {
                    if index < ws.attachments.len() {
                        ws.attachments.remove(index);
                    }
                    cx.notify();
                }),
            );
        row = row.child(if is_picture(path) {
            crate::pages::chat::messages::picture_menu::copy_menu(
                div()
                    .id(("attached-image", index))
                    .relative()
                    .flex_none()
                    .size(px(THUMB))
                    .rounded(px(crate::ui::radius::L))
                    .overflow_hidden()
                    .border_1()
                    .border_color(border)
                    .child(img(path.clone()).size_full().object_fit(ObjectFit::Cover))
                    .child(div().absolute().top_0().right_0().child(remove)),
                path.clone().into(),
                cx,
            )
        } else {
            div()
                .flex()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1()
                .h(px(THUMB))
                .pl_3()
                .rounded(px(crate::ui::radius::L))
                .bg(raised)
                .meta()
                .child({
                    // A click on the name shows the file in Finder, as a file link does.
                    let shown = path.clone();
                    div()
                        .id(("attached", index))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .cursor_pointer()
                        .hover(|name| name.underline())
                        .child(crate::ui::widgets::icon(
                            if path.is_dir() {
                                IconName::Folder
                            } else {
                                IconName::File
                            },
                            muted,
                        ))
                        .child(name)
                        .on_press("composer.reveal_attachment", move |_, _, cx| {
                            cx.reveal_path(&shown)
                        })
                })
                .child(remove)
                .into_any_element()
        });
    }
    for (index, text) in ws.pastes.iter().enumerate() {
        row = row.child(
            div()
                .flex()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1()
                .h(px(THUMB))
                .pl_3()
                .rounded(px(crate::ui::radius::L))
                .bg(raised)
                .meta()
                .child(crate::ui::widgets::icon(IconName::FileText, muted))
                .child(paste_label(text))
                .child(
                    Button::new(("unpaste", index))
                        .ghost()
                        .small()
                        .icon(IconName::Close)
                        .tooltip(crate::i18n::UI_REMOVE_THE_PASTED_TEXT.get())
                        .on_press(
                            "composer.remove_paste",
                            cx.listener(move |ws, _, _, cx| {
                                if index < ws.pastes.len() {
                                    ws.pastes.remove(index);
                                }
                                cx.notify();
                            }),
                        ),
                ),
        );
    }
    if ws.copying_files() {
        row = row.child(
            div()
                .small()
                .text_color(muted)
                .child(crate::i18n::UI_SAVING_ATTACHMENTS.get()),
        );
    }
    Some(row)
}

fn is_picture(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp"
            )
        })
}

/// Pastes longer than this, in characters, become a chip, as in the terminal client.
pub const PASTE_THRESHOLD: usize = 1500;

/// `pasted text · 120 lines`.
pub fn paste_label(text: &str) -> String {
    format!(
        "pasted text \u{00B7} {}",
        crate::ui::widgets::count(text.lines().count(), "line")
    )
}

/// Files first, then folders; each opens the system's own picker.
pub fn attach_menu(has_chat: bool, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    div()
        .id("attach-menu")
        .absolute()
        .occlude()
        .bottom(px(64.))
        .left(px(24.))
        .w(px(220.))
        .p_1()
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Floating, cx)
        .child(
            crate::ui::widgets::row("attach-files", false, cx)
                .child(crate::ui::widgets::icon(
                    IconName::File,
                    theme.muted_foreground,
                ))
                .child(crate::i18n::UI_FILES.get())
                .on_press(
                    "composer.attach_files",
                    cx.listener(|ws, _, window, cx| ws.attach(false, window, cx)),
                ),
        )
        .children(has_chat.then(|| {
            crate::ui::widgets::row("attach-plan", false, cx)
                .child(crate::ui::widgets::icon(
                    IconName::FileText,
                    theme.muted_foreground,
                ))
                .child(crate::i18n::UI_PLAN.get())
                .on_press(
                    "composer.attach_plan",
                    cx.listener(|ws, _, _, cx| {
                        ws.attach_open = false;
                        ws.edit_plan(cx);
                    }),
                )
        }))
        .child(
            crate::ui::widgets::row("attach-folders", false, cx)
                .child(crate::ui::widgets::icon(
                    IconName::Folder,
                    theme.muted_foreground,
                ))
                .child(crate::i18n::UI_FOLDERS.get())
                .on_press(
                    "composer.attach_folders",
                    cx.listener(|ws, _, window, cx| ws.attach(true, window, cx)),
                ),
        )
        .on_mouse_down_out(cx.listener(|ws, _, _, cx| {
            ws.attach_open = false;
            cx.notify();
        }))
}

impl Workspace {
    /// Adds the picked files or folders to the next message.
    pub fn attach(&mut self, folders: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.attach_open = false;
        let temporary = self.temporary_next;
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        let thread_id = self.shown.clone();
        let generation = self.drafts.generation();
        cx.spawn(async move |ws, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let _ = ws.update(cx, |ws, cx| {
                ws.import_files(thread_id, generation, temporary, paths, cx);
            });
        })
        .detach();
        cx.notify();
    }
}
