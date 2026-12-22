//! The pictures a user's message carries, as thumbnails above its words. The bytes come
//! from the core by the source's name, never from a path; a click opens one large.

use crate::ui::elevation::{Elevation, Level};
use crate::ui::{OwnsPress, Reported};
use std::sync::Arc;

use gpui_kit::{component::ActiveTheme, *};

use crate::{ui::Type, workspace::Workspace};

/// A thumbnail keeps its size before its picture comes, so the list's cached row height
/// stays right.
const WIDTH: f32 = 100.;
const HEIGHT: f32 = 76.;

/// A picture asked of the core.
pub enum SentPicture {
    Loading,
    Ready(Arc<Image>),
    /// Removed from the sources, or not a picture after all.
    Gone,
}

fn format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(b"\xFF\xD8\xFF") {
        Some(ImageFormat::Jpeg)
    } else {
        None
    }
}

/// Asks the core once for each picture of a message not yet asked for.
pub fn load_sent_pictures(
    core: &crate::connection::Core,
    cache: &mut std::collections::HashMap<(String, String), SentPicture>,
    thread_id: &str,
    names: &[&str],
    cx: &mut Context<Workspace>,
) {
    for &name in names {
        let slot = (thread_id.to_owned(), name.to_owned());
        if cache.contains_key(&slot) {
            continue;
        }
        let name = name.to_owned();
        cache.insert(slot.clone(), SentPicture::Loading);
        let thread_id = thread_id.to_owned();
        core.call(
                cx,
                move |client| async move { client.work().source_picture(&thread_id, &name, None).await },
                move |ws, result, cx| {
                    let picture = match result.map(|bytes| (format(&bytes), bytes)) {
                        Ok((Some(format), bytes)) => {
                            SentPicture::Ready(Arc::new(Image::from_bytes(format, bytes)))
                        }
                        Ok((None, _)) => SentPicture::Gone,
                        Err(error) => {
                            tracing::warn!("cannot load a sent picture: {error:#}");
                            SentPicture::Gone
                        }
                    };
                    ws.sent_pictures.insert(slot, picture);
                    cx.notify();
                },
            );
    }
}

/// The thumbnails of a message's pictures, in a row at the right like its words.
pub fn sent_pictures(
    ws: &Workspace,
    thread_id: &str,
    key: &str,
    names: &[&str],
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    if names.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let album: Arc<[(String, String)]> = names
        .iter()
        .map(|name| (thread_id.to_owned(), (*name).to_owned()))
        .collect();
    let tiles = album.iter().enumerate().map(|(n, slot)| {
        let name = slot.1.clone();
        let tile = div()
            .id(SharedString::from(format!("{key}-picture-{n}")))
            .relative()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .flex_none()
            .rounded(px(crate::ui::radius::M))
            .overflow_hidden()
            .elevation(Level::Raised, cx);
        match ws.sent_pictures.get(slot) {
            Some(SentPicture::Ready(image)) => {
                let gallery = album.clone();
                let tile = tile
                    .cursor_pointer()
                    .owns_press()
                    .hover(|tile| tile.opacity(0.9))
                    .active(|tile| tile.opacity(0.8))
                    .child(
                        img(image.clone())
                            .size_full()
                            .rounded(px(crate::ui::radius::M))
                            .object_fit(ObjectFit::Cover),
                    )
                    .children((n == 0 && album.len() > 1).then(|| {
                        div()
                            .absolute()
                            .bottom(px(5.))
                            .right(px(5.))
                            .rounded_full()
                            .bg(black().opacity(0.65))
                            .px_2()
                            .meta()
                            .text_color(white())
                            .child(format!("1 / {}", album.len()))
                    }))
                    .on_press(
                        "chat.open_sent_picture",
                        cx.listener(move |ws, _, window, cx| {
                            ws.open_album(gallery.clone(), n, window, cx);
                        }),
                    );
                super::menu::with_menu(tile, name, super::menu::Bytes::Held(image.clone()), cx)
                    .into_any_element()
            }
            Some(SentPicture::Gone) => tile
                .p_2()
                .flex()
                .items_center()
                .justify_center()
                .meta()
                .text_color(muted)
                .child(div().truncate().child(name))
                .into_any_element(),
            Some(SentPicture::Loading) | None => tile.into_any_element(),
        }
    });
    Some(strip(
        format!("{key}-photos"),
        div().flex().gap_2().children(tiles),
    ))
}

fn strip(id: String, content: Div) -> Div {
    // Auto margin right-aligns short strips without making overflowing items unreachable.
    div().w_full().min_w_0().child(
        div()
            .id(SharedString::from(id))
            .w_full()
            .min_w_0()
            .flex()
            .overflow_x_scroll()
            .child(content.flex_none().ml_auto()),
    )
}

pub fn sent_files(key: &str, names: &[&str], cx: &App) -> Option<Div> {
    if names.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let chips = names.iter().map(|name| {
        let label = crate::pages::chat::keys::mask(name, cx).into_owned();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(crate::ui::radius::M))
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .px_3()
            .h(px(34.))
            .child(crate::ui::widgets::icon(
                gpui_kit::component::IconName::File,
                theme.primary,
            ))
            .child(div().small().child(label))
    });
    Some(strip(
        format!("{key}-files"),
        div().flex().gap_2().children(chips),
    ))
}
