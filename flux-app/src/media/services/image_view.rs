//! Picture files, background decoding and SVG drawing.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::SystemTime;

use gpui::RenderImage;
use resvg::{tiny_skia, usvg};

use crate::media::model::image_view::{Decoded, ImageSource, Loaded, is_svg};

/// The largest side of an SVG drawn for the screen: beyond it the drawing is stretched.
pub(in crate::media) const MAX_RASTER: f32 = 8192.;

// --- Reading and decoding (background) ---

/// `display`: the largest size a still raster picture is kept at (`None`: its own size).
pub(in crate::media) fn read(
    source: &ImageSource,
    text: Option<String>,
    display: Option<(u32, u32)>,
) -> Loaded {
    let (bytes, modified, svg): (Vec<u8>, Option<SystemTime>, bool) = match source {
        ImageSource::File(path) => {
            let svg = is_svg(path);
            let modified = modified(path).ok();
            let bytes = match text {
                Some(text) if svg => text.into_bytes(),
                _ => match std::fs::read(path) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        return Loaded {
                            picture: Err(error.to_string()),
                            bytes: 0,
                            format: "",
                            modified,
                        };
                    }
                },
            };
            (bytes, modified, svg)
        }
        ImageSource::Bytes {
            media_type, data, ..
        } => (data.to_vec(), None, media_type.contains("svg")),
    };
    let size = bytes.len() as u64;
    if svg {
        return Loaded {
            picture: parse_svg(&bytes).map(Decoded::Svg),
            bytes: size,
            format: "SVG",
            modified,
        };
    }
    let format = image::guess_format(&bytes).ok();
    Loaded {
        picture: decode_raster(&bytes, format, display),
        bytes: size,
        format: format.map_or("", format_name),
        modified,
    }
}

fn format_name(format: image::ImageFormat) -> &'static str {
    match format {
        image::ImageFormat::Png => "PNG",
        image::ImageFormat::Jpeg => "JPEG",
        image::ImageFormat::Gif => "GIF",
        image::ImageFormat::WebP => "WebP",
        image::ImageFormat::Bmp => "BMP",
        image::ImageFormat::Ico => "ICO",
        image::ImageFormat::Tiff => "TIFF",
        _ => "",
    }
}

/// A raster picture as gpui draws it: BGRA frames (all of a GIF's, it plays).
fn decode_raster(
    bytes: &[u8],
    format: Option<image::ImageFormat>,
    display: Option<(u32, u32)>,
) -> Result<Decoded, String> {
    use image::AnimationDecoder;
    let mut own_size = None;
    let frames: Vec<image::Frame> = if format == Some(image::ImageFormat::Gif) {
        let decoder =
            image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        decoder
            .into_frames()
            .collect_frames()
            .map_err(|e| e.to_string())?
    } else {
        let image = match format {
            Some(format) => image::load_from_memory_with_format(bytes, format),
            None => image::load_from_memory(bytes),
        }
        .map_err(|e| e.to_string())?;
        own_size = Some((image.width(), image.height()));
        let image = match display.and_then(|room| display_size(image.width(), image.height(), room))
        {
            Some((width, height)) => image.thumbnail_exact(width, height),
            None => image,
        };
        vec![image::Frame::new(image.into_rgba8())]
    };
    let mut frames = frames;
    let Some(first) = frames.first() else {
        return Err("no frames".to_string());
    };
    let (width, height) = own_size.unwrap_or_else(|| first.buffer().dimensions());
    for frame in &mut frames {
        for pixel in frame.buffer_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    Ok(Decoded::Raster(
        Arc::new(RenderImage::new(frames)),
        width,
        height,
    ))
}

/// The size a `width`×`height` picture is kept at for a screen of `room` device pixels: shrunk to
/// fit it whole, `None` when it fits already (or the screen isn't known yet).
fn display_size(width: u32, height: u32, room: (u32, u32)) -> Option<(u32, u32)> {
    if room.0 == 0 || room.1 == 0 || (width <= room.0 && height <= room.1) {
        return None;
    }
    let ratio = (room.0 as f64 / width as f64).min(room.1 as f64 / height as f64);
    Some((
        ((width as f64 * ratio).round() as u32).max(1),
        ((height as f64 * ratio).round() as u32).max(1),
    ))
}

/// The fonts an SVG's text is set in: the system's, loaded once.
static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

fn parse_svg(bytes: &[u8]) -> Result<Arc<usvg::Tree>, String> {
    let options = usvg::Options {
        fontdb: FONTS.clone(),
        ..Default::default()
    };
    usvg::Tree::from_data(bytes, &options)
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

/// The SVG drawn at `scale` device pixels per unit, as a BGRA image with straight alpha (what
/// gpui's raster pictures are).
pub(in crate::media) fn draw_svg(tree: &usvg::Tree, scale: f32) -> Option<Arc<RenderImage>> {
    let size = tree.size();
    let width = (size.width() * scale).ceil().clamp(1., MAX_RASTER) as u32;
    let height = (size.height() * scale).ceil().clamp(1., MAX_RASTER) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    let transform = tiny_skia::Transform::from_scale(
        width as f32 / size.width().max(1e-3),
        height as f32 / size.height().max(1e-3),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    let mut data = pixmap.take();
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel =
                    ((*channel as u16 * 255 + alpha as u16 / 2) / alpha as u16).min(255) as u8;
            }
        }
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(width, height, data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Reads a picture file's modification time on the background executor.
pub(in crate::media) fn modified(path: &Path) -> std::io::Result<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified())
}

/// Writes a chat picture or copies its file in the background after Save As.
pub(in crate::media) fn save_to(source: &ImageSource, target: &Path) -> std::io::Result<()> {
    match source {
        ImageSource::Bytes { data, .. } => std::fs::write(target, data),
        ImageSource::File(source) => {
            // A user can choose the original file in Save As. Copying onto itself
            // can truncate the source on some platforms.
            if target.exists() && source.canonicalize()? == target.canonicalize()? {
                return Ok(());
            }
            std::fs::copy(source, target).map(|_| ())
        }
    }
}

/// Where Save As… starts: the Downloads folder when present, else the user's home folder.
pub(crate) fn default_save_directory() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let downloads = home.join("Downloads");
    if downloads.is_dir() { downloads } else { home }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_png_is_decoded_to_its_size() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 128]))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let loaded = read(
            &ImageSource::Bytes {
                name: "x.png".into(),
                media_type: "image/png".into(),
                data: Arc::from(png.as_slice()),
            },
            None,
            None,
        );
        assert_eq!(loaded.format, "PNG");
        let Ok(Decoded::Raster(image, width, height)) = loaded.picture else {
            panic!("not decoded");
        };
        assert_eq!((width, height), (3, 2));
        // BGRA: red is in the third byte.
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[0, 0, 255, 128]);
    }

    #[test]
    fn a_large_picture_is_kept_at_the_screen_size() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(400, 100, image::Rgba([0, 255, 0, 255]))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let Ok(Decoded::Raster(image, width, height)) =
            decode_raster(&png, Some(image::ImageFormat::Png), Some((100, 100)))
        else {
            panic!("not decoded");
        };
        assert_eq!((width, height), (400, 100), "its own size");
        assert_eq!(
            (image.size(0).width.0, image.size(0).height.0),
            (100, 25),
            "the pixels kept: fit into the screen"
        );
        assert_eq!(display_size(50, 40, (100, 100)), None, "fits already");
        assert_eq!(display_size(50, 40, (0, 0)), None, "no screen known");
    }

    #[test]
    fn an_svg_is_drawn_at_the_asked_scale() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="5"><rect width="10" height="5" fill="#00f"/></svg>"##;
        let tree = parse_svg(svg).unwrap();
        let image = draw_svg(&tree, 3.).unwrap();
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (30, 15));
        // Blue, opaque, in BGRA.
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[255, 0, 0, 255]);
    }
}
