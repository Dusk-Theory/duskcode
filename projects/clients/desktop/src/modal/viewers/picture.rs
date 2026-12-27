//! A picture over the whole window. The wheel, a pinch or + and - zoom it, 0 fits it
//! again, a drag moves it; a click beside it or Escape closes it.

use crate::ui::elevation::{Level, shadows};
use std::io::Cursor;

use crate::{
    pages::chat::messages::SentPicture,
    ui::{Reported, Type, widgets},
};
use gpui_kit::{component::IconName, *};
use std::sync::Arc;
type Album = Arc<[(String, String)]>;

use super::super::Modal;
use crate::workspace::Workspace;

const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 10.;
/// How much one key press zooms.
const KEY_STEP: f32 = 1.25;
/// The room left around a picture fitted to the window.
const MARGIN: f32 = 32.;

/// How the picture is zoomed and moved, from fitted and centred.
pub struct PictureView {
    album: Option<(Album, usize)>,
    pub zoom: f32,
    pub pan: Point<Pixels>,
    /// Where the pointer was at the last move of a drag.
    pub drag: Option<Point<Pixels>>,
}

impl Default for PictureView {
    fn default() -> Self {
        Self {
            album: None,
            zoom: 1.,
            pan: Point::default(),
            drag: None,
        }
    }
}

/// None for a source whose bytes are not at hand; it is then fitted as a square box.
fn natural_size(image: &ImageSource) -> Option<(u32, u32)> {
    let reader = match image {
        ImageSource::Resource(Resource::Path(path)) => image::ImageReader::open(path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .into_dimensions(),
        ImageSource::Image(image) => image::ImageReader::new(Cursor::new(image.bytes()))
            .with_guessed_format()
            .ok()?
            .into_dimensions(),
        _ => return None,
    };
    reader
        .ok()
        .filter(|(width, height)| *width > 0 && *height > 0)
}

pub fn render(
    ws: &Workspace,
    image: &ImageSource,
    size: Option<(u32, u32)>,
    view: &PictureView,
    window: &Window,
    cx: &mut Context<Workspace>,
) -> Div {
    let room = window.viewport_size();
    let (room_w, room_h) = (room.width.as_f32(), room.height.as_f32());
    let (natural_w, natural_h) = size.map_or((room_w, room_h), |(w, h)| (w as f32, h as f32));
    // Fitted means as large as the window allows, but a small picture is not blown up.
    let fit = ((room_w - 2. * MARGIN) / natural_w)
        .min((room_h - 2. * MARGIN) / natural_h)
        .clamp(0.01, 1.);
    let (width, height) = (natural_w * fit * view.zoom, natural_h * fit * view.zoom);
    let left = (room_w - width) / 2. + view.pan.x.as_f32();
    let top = (room_h - height) / 2. + view.pan.y.as_f32();
    let picture = div()
        .id("picture-view")
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .h(px(height))
        .cursor_grab()
        .shadow(shadows(Level::Floating, cx))
        .child(crate::pages::chat::messages::picture_menu::copy_menu(
            div().id("zoomed-image").size_full().child(
                img(image.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),
            image.clone(),
            cx,
        ))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|ws, event: &MouseDownEvent, _, cx| {
                // A press on the picture starts a drag; it must not reach the backdrop.
                cx.stop_propagation();
                if let Some(view) = ws.picture_view() {
                    view.drag = Some(event.position);
                }
            }),
        );
    let controls = view
        .album
        .as_ref()
        .filter(|(album, _)| album.len() > 1)
        .map(|(album, index)| {
            let arrow = |next: bool| {
                let (id, icon, label) = if next {
                    ("photo-next", IconName::ChevronRight, "Next photo")
                } else {
                    ("photo-back", IconName::ChevronLeft, "Previous photo")
                };
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(label)
                    .size(px(32.))
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|d| d.bg(white().opacity(0.18)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(widgets::icon(icon, white()))
                    .on_press(
                        "chat.browse_photo",
                        cx.listener(move |ws, _, _, cx| ws.step_photo(next, cx)),
                    )
            };
            div()
                .absolute()
                .bottom(px(14.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded_full()
                        .p_1()
                        .bg(black().opacity(0.78))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(arrow(false))
                        .child(div().small().text_color(white()).child(format!(
                            "{} / {}",
                            index + 1,
                            album.len()
                        )))
                        .child(arrow(true)),
                )
        });
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(black().opacity(0.85))
        // Nothing behind takes the mouse, scrolling included.
        .occlude()
        .track_focus(&ws.modal_focus)
        .on_key_down(cx.listener(|ws, event: &KeyDownEvent, _, cx| {
            match event.keystroke.key.as_str() {
                "left" | "right" if ws.picture_view().is_some_and(|view| view.album.is_some()) => {
                    cx.stop_propagation();
                    ws.step_photo(event.keystroke.key == "right", cx);
                }
                "+" | "=" => ws.zoom_picture(KEY_STEP, cx),
                "-" => ws.zoom_picture(1. / KEY_STEP, cx),
                "0" => {
                    if let Some(view) = ws.picture_view() {
                        *view = PictureView {
                            album: view.album.take(),
                            ..Default::default()
                        };
                    }
                    cx.notify();
                }
                _ => {}
            }
        }))
        .on_scroll(cx.listener(|ws, event: &ScrollEvent, _, cx| {
            let dy = event.delta.pixel_delta(px(16.)).y.as_f32();
            ws.zoom_picture((dy / 240.).exp(), cx);
        }))
        .on_pinch(cx.listener(|ws, event: &PinchEvent, _, cx| {
            ws.zoom_picture(1. + event.delta, cx);
        }))
        .on_mouse_move(cx.listener(|ws, event: &MouseMoveEvent, _, cx| {
            let Some(view) = ws.picture_view() else {
                return;
            };
            if let Some(last) = view.drag {
                if event.pressed_button != Some(MouseButton::Left) {
                    view.drag = None;
                    return;
                }
                view.pan += event.position - last;
                view.drag = Some(event.position);
                cx.notify();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|ws, _, _, _| {
                if let Some(view) = ws.picture_view() {
                    view.drag = None;
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|ws, _, window, cx| ws.close_modal_from_window(window, cx)),
        )
        .child(picture)
        .children(controls)
}

impl Workspace {
    /// Opens a picture over the window. Its pixel size is read from its header once,
    /// here; the backdrop takes the keys so + and - zoom at once.
    pub fn open_picture(
        &mut self,
        image: ImageSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = natural_size(&image);
        self.modal = Some(Modal::Picture {
            image,
            size,
            view: PictureView::default(),
        });
        self.modal_focus.focus(window, cx);
        cx.notify();
    }

    pub fn open_album(
        &mut self,
        album: Album,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(SentPicture::Ready(image)) = self.sent_pictures.get(&album[index]) else {
            return;
        };
        self.open_picture(image.clone().into(), window, cx);
        if let Some(view) = self.picture_view() {
            view.album = Some((album, index));
        }
    }

    fn step_photo(&mut self, next: bool, cx: &mut Context<Self>) {
        let Some(Modal::Picture { image, size, view }) = &mut self.modal else {
            return;
        };
        let Some((album, current)) = &view.album else {
            return;
        };
        for offset in 1..album.len() {
            let index = (current + if next { offset } else { album.len() - offset }) % album.len();
            if let Some(SentPicture::Ready(photo)) = self.sent_pictures.get(&album[index]) {
                *image = photo.clone().into();
                *size = natural_size(image);
                *view = PictureView {
                    album: Some((album.clone(), index)),
                    ..Default::default()
                };
                cx.notify();
                break;
            }
        }
    }

    fn picture_view(&mut self) -> Option<&mut PictureView> {
        match &mut self.modal {
            Some(Modal::Picture { view, .. }) => Some(view),
            _ => None,
        }
    }

    fn zoom_picture(&mut self, by: f32, cx: &mut Context<Self>) {
        if !by.is_finite() {
            return;
        }
        if let Some(view) = self.picture_view() {
            view.zoom = (view.zoom * by).clamp(MIN_ZOOM, MAX_ZOOM);
            cx.notify();
        }
    }
}
