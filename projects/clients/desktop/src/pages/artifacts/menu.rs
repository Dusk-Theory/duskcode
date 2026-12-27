//! What a right click on a tile offers.

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use gpui_kit::{
    component::{ActiveTheme, IconName},
    *,
};

use crate::{ui::widgets, workspace::Workspace};

/// Tall enough for the four rows, the rule and the padding.
const MENU_HEIGHT: f32 = 168.;

/// What a right click on a tile offers: open, copy the path, show it in the system's file
/// manager, delete. Delete asks first.
pub fn menu(
    ws: &Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Stateful<Div>> {
    // Closed, it stays a moment to fade; see `linger`.
    let shown = crate::ui::motion::linger(
        "artifact-menu-shown",
        ws.artifact_menu.clone(),
        (crate::ui::motion::OPEN, crate::ui::motion::CLOSE),
        window,
        cx,
    )?;
    let (path, at) = shown.value.clone();
    let image =
        ws.outputs.iter().any(|file| {
            file.path == path && file.kind == dusk_protocol::project::OutputKind::Image
        }) || crate::modal::viewer::kind(&path) == dusk_protocol::project::OutputKind::Image;
    let height = MENU_HEIGHT + if image { 36. } else { 0. };
    let original = path.clone();
    // Near the bottom the menu opens upward, so it stays whole on screen.
    let room = window.viewport_size().height - at.y;
    let top = if room < px(height + 8.) {
        at.y - px(height)
    } else {
        at.y
    };
    let theme = cx.theme();
    let (muted, danger, border) = (theme.muted_foreground, theme.danger, theme.border);
    let (open, copy, reveal, delete) = (path.clone(), path.clone(), path.clone(), path);
    Some(
        shown.dress(
            div()
                .id("artifact-menu")
                .absolute()
                .left(at.x)
                .top(top)
                .occlude()
                .w(px(234.))
                .p_1()
                .flex()
                .flex_col()
                .rounded(px(crate::ui::radius::M))
                .elevation(Level::Floating, cx)
                .child(
                    widgets::menu_item("artifact-menu-open", cx)
                        .child(widgets::icon(IconName::Eye, muted))
                        .child(crate::i18n::UI_OPEN.get())
                        .on_press(
                            "artifacts.open",
                            cx.listener(move |ws, _, _, cx| {
                                ws.artifact_menu = None;
                                ws.view_file(open.clone(), cx);
                            }),
                        ),
                )
                .children(image.then(|| {
                    widgets::menu_item("artifact-menu-image", cx)
                        .child(widgets::icon(IconName::Copy, muted))
                        .child(crate::i18n::UI_COPY_IMAGE.get())
                        .on_press(
                            "artifacts.copy_image",
                            cx.listener(move |ws, _, _, cx| {
                                ws.artifact_menu = None;
                                ws.copy_picture(
                                    crate::pages::chat::messages::picture_menu::Bytes::File(
                                        original.clone(),
                                    ),
                                    cx,
                                );
                                cx.notify();
                            }),
                        )
                }))
                .child(
                    widgets::menu_item("artifact-menu-copy", cx)
                        .child(widgets::icon(IconName::Copy, muted))
                        .child(crate::i18n::UI_COPY_PATH.get())
                        .on_press(
                            "artifacts.copy_path",
                            cx.listener(move |ws, _, _, cx| {
                                ws.artifact_menu = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy.display().to_string(),
                                ));
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    widgets::menu_item("artifact-menu-reveal", cx)
                        .child(widgets::icon(IconName::FolderOpen, muted))
                        .child(if cfg!(target_os = "macos") {
                            "Show in Finder"
                        } else {
                            "Show in files"
                        })
                        .on_press(
                            "artifacts.reveal",
                            cx.listener(move |ws, _, _, cx| {
                                ws.artifact_menu = None;
                                cx.reveal_path(&reveal);
                                cx.notify();
                            }),
                        ),
                )
                // What cannot be undone stands apart.
                .child(div().h(px(1.)).mx_2().my_1().bg(border))
                .child(
                    widgets::menu_item("artifact-menu-delete", cx)
                        .text_color(danger)
                        .child(widgets::icon(IconName::Delete, danger))
                        .child(crate::i18n::UI_DELETE.get())
                        .on_press(
                            "artifacts.delete",
                            cx.listener(move |ws, _, _, cx| {
                                ws.artifact_menu = None;
                                ws.modal = Some(crate::modal::Modal::DeleteFile {
                                    path: delete.clone(),
                                });
                                cx.notify();
                            }),
                        ),
                )
                .on_mouse_down_out(cx.listener(|ws, _, _, cx| {
                    ws.artifact_menu = None;
                    cx.notify();
                })),
            crate::ui::motion::RISE,
        ),
    )
}
