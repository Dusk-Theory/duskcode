//! The menu a picture in the chat opens on a right click: save it where the user picks,
//! its own bytes under its own name, or copy it as a picture.

use std::{path::PathBuf, sync::Arc};

use anyhow::Context as _;
use gpui_kit::{
    component::menu::{ContextMenuExt, PopupMenuItem},
    *,
};

use crate::workspace::Workspace;

/// Where a picture's bytes are: a file of the pictures folder, or held already.
#[derive(Clone)]
pub enum Bytes {
    File(PathBuf),
    Held(Arc<Image>),
    Rendered(Arc<RenderImage>),
}

impl Bytes {
    fn read(&self) -> anyhow::Result<Image> {
        match self {
            Self::Held(image) => Ok((**image).clone()),
            Self::Rendered(frame) => {
                use image::ImageEncoder;
                let mut rgba = frame.as_bytes(0).context("image has no frame")?.to_vec();
                for pixel in rgba.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                let size = frame.size(0);
                let mut bytes = Vec::new();
                image::codecs::png::PngEncoder::new(&mut bytes).write_image(
                    &rgba,
                    size.width.into(),
                    size.height.into(),
                    image::ExtendedColorType::Rgba8,
                )?;
                Ok(Image::from_bytes(ImageFormat::Png, bytes))
            }
            Self::File(path) => {
                let bytes = std::fs::read(path)
                    .with_context(|| format!("cannot read {}", path.display()))?;
                let format = format_of(&bytes)
                    .or_else(|| {
                        path.extension()?
                            .eq_ignore_ascii_case("svg")
                            .then_some(ImageFormat::Svg)
                    })
                    .context("the picture's kind is not known")?;
                Ok(Image::from_bytes(format, bytes))
            }
        }
    }
}

/// `tile` with the menu on a right click. `name` is the file name the save offers; one
/// with no extension takes the one of the picture's kind.
pub fn with_menu(
    tile: Stateful<Div>,
    name: String,
    bytes: Bytes,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let workspace = cx.weak_entity();
    tile.context_menu(move |menu, _, _| {
        let (save, copy) = (workspace.clone(), workspace.clone());
        let (name, saved, copied) = (name.clone(), bytes.clone(), bytes.clone());
        menu.item(
            PopupMenuItem::new(crate::i18n::UI_SAVE_IMAGE_AS.get()).on_click(move |_, _, cx| {
                let (name, bytes) = (name.clone(), saved.clone());
                let _ = save.update(cx, |ws, cx| ws.save_picture(name, bytes, cx));
            }),
        )
        .item(
            PopupMenuItem::new(crate::i18n::UI_COPY_IMAGE.get()).on_click(move |_, _, cx| {
                let bytes = copied.clone();
                let _ = copy.update(cx, |ws, cx| ws.copy_picture(bytes, cx));
            }),
        )
    })
}

pub fn copy_menu(
    tile: Stateful<Div>,
    source: ImageSource,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let workspace = cx.weak_entity();
    tile.context_menu(move |menu, _, _| {
        let workspace = workspace.clone();
        let source = source.clone();
        menu.item(
            PopupMenuItem::new(crate::i18n::UI_COPY_IMAGE.get()).on_click(move |_, _, cx| {
                let _ = workspace.update(cx, |ws, cx| {
                    let bytes = match &source {
                        ImageSource::Resource(Resource::Path(path)) => {
                            Bytes::File(path.to_path_buf())
                        }
                        ImageSource::Image(image) => Bytes::Held(image.clone()),
                        ImageSource::Resource(resource) => {
                            let Some(Ok(frame)) = cx.fetch_asset::<ImgResourceLoader>(resource)
                            else {
                                return ws.fail(anyhow::anyhow!(crate::i18n::UI_LOADING.get()), cx);
                            };
                            Bytes::Rendered(frame)
                        }
                        ImageSource::Render(frame) => Bytes::Rendered(frame.clone()),
                        _ => return,
                    };
                    ws.copy_picture(bytes, cx);
                });
            }),
        )
    })
    .into_any_element()
}

impl Workspace {
    pub(crate) fn copy_picture(&mut self, bytes: Bytes, cx: &mut Context<Self>) {
        let task = cx.background_executor().spawn(async move { bytes.read() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |ws, cx| match result {
                Ok(image) => cx.write_to_clipboard(ClipboardItem::new_image(&image)),
                Err(error) => ws.fail(error, cx),
            });
        })
        .detach();
    }

    /// Asks where to save a picture of the chat, then writes its bytes there unchanged.
    fn save_picture(&mut self, name: String, bytes: Bytes, cx: &mut Context<Self>) {
        let image = match bytes.read() {
            Ok(image) => image,
            Err(error) => return self.fail(error, cx),
        };
        let name = named(&name, image.format());
        let downloads = self.home.join("Downloads");
        let folder = if downloads.is_dir() {
            downloads
        } else {
            self.home.clone()
        };
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            let written = match chosen.await {
                Ok(Ok(Some(path))) => std::fs::write(&path, image.bytes())
                    .with_context(|| format!("cannot save the picture to {}", path.display())),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => Err(error),
            };
            if let Err(error) = written {
                let _ = this.update(cx, |ws, cx| ws.fail(error, cx));
            }
        })
        .detach();
    }
}

/// The kind of a picture by its first bytes.
fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    Some(match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => ImageFormat::Png,
        image::ImageFormat::Jpeg => ImageFormat::Jpeg,
        image::ImageFormat::WebP => ImageFormat::Webp,
        image::ImageFormat::Gif => ImageFormat::Gif,
        image::ImageFormat::Bmp => ImageFormat::Bmp,
        image::ImageFormat::Tiff => ImageFormat::Tiff,
        image::ImageFormat::Ico => ImageFormat::Ico,
        _ => return None,
    })
}

/// `name` as a file name to save under: what a file name cannot hold left out, and the
/// extension of `format` added when it has none.
fn named(name: &str, format: ImageFormat) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "picture" } else { clean };
    if std::path::Path::new(clean).extension().is_some() {
        return clean.to_owned();
    }
    let extension = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Svg => "svg",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tiff",
        ImageFormat::Ico => "ico",
        ImageFormat::Pnm => "pnm",
    };
    format!("{clean}.{extension}")
}

#[cfg(test)]
mod tests {
    use gpui_kit::ImageFormat;

    use super::{Bytes, named};

    #[test]
    fn copied_rendered_image_preserves_color_and_alpha() {
        let pixels = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 200, 128]));
        let frame = gpui_kit::RenderImage::new(vec![image::Frame::new(pixels)]);
        let image = Bytes::Rendered(std::sync::Arc::new(frame)).read().unwrap();
        let copied = image::load_from_memory(image.bytes()).unwrap().into_rgba8();
        assert_eq!(copied.get_pixel(0, 0).0, [200, 2, 1, 128]);
    }

    #[test]
    fn a_saved_picture_keeps_its_name_or_takes_its_kinds_extension() {
        assert_eq!(named("screenshot.png", ImageFormat::Png), "screenshot.png");
        assert_eq!(named("The plan: v2", ImageFormat::Jpeg), "The plan v2.jpg");
        assert_eq!(named(" / ", ImageFormat::Png), "picture.png");
    }
}
