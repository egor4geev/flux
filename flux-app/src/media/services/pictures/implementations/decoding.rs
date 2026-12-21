use std::path::Path;

use image::{DynamicImage, RgbaImage};

use crate::media::services::pictures::cut_to;

/// A preview (a JPEG of a few dozen pixels) is enlarged this many times and blurred.
const PREVIEW_SCALE: u32 = 4;

const PREVIEW_BLUR: f32 = 6.;

/// A file decoded, cut to the size's proportions and scaled down to it (never up), in gpui's BGRA
/// order.
pub(in crate::media::services::pictures) fn decode_file(
    path: &Path,
    max_width: u32,
    max_height: u32,
) -> Option<RgbaImage> {
    let reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let decoded = cut_to(reader.decode().ok()?, max_width, max_height);
    let decoded = if decoded.width() > max_width || decoded.height() > max_height {
        decoded.thumbnail(max_width.max(1), max_height.max(1))
    } else {
        decoded
    };
    Some(to_bgra(decoded))
}

/// A preview cut to the proportions, enlarged and blurred: it stands for the picture, not shows it.
pub(in crate::media::services::pictures) fn decode_preview(
    bytes: &[u8],
    width: u32,
    height: u32,
) -> Option<RgbaImage> {
    let decoded = cut_to(image::load_from_memory(bytes).ok()?, width, height);
    let (width, height) = (decoded.width().max(1), decoded.height().max(1));
    let larger = decoded.resize_exact(
        width * PREVIEW_SCALE,
        height * PREVIEW_SCALE,
        image::imageops::FilterType::Triangle,
    );
    Some(to_bgra(larger.blur(PREVIEW_BLUR)))
}

fn to_bgra(image: DynamicImage) -> RgbaImage {
    let mut buffer = image.into_rgba8();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    buffer
}
