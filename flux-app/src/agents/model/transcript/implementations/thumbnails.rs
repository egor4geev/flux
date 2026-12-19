use flux_agent::{ToolCall, ToolEntry};
use gpui::RenderImage;
use std::sync::Arc;

/// Decodes an encoded image off the UI thread into a downscaled BGRA [`RenderImage`] suitable for
/// gpui's sprite atlas, returning `(render_image, natural_width, natural_height)`.
pub(in crate::agents) fn decode_thumbnail(
    bytes: &[u8],
    media_type: &str,
    max_side: u32,
) -> Option<(Arc<RenderImage>, u32, u32)> {
    let format = match media_type.trim().to_ascii_lowercase().as_str() {
        "image/png" => Some(image::ImageFormat::Png),
        "image/jpeg" | "image/jpg" => Some(image::ImageFormat::Jpeg),
        "image/gif" => Some(image::ImageFormat::Gif),
        "image/webp" => Some(image::ImageFormat::WebP),
        _ => None,
    };
    let decoded = match format {
        Some(fmt) => image::load_from_memory_with_format(bytes, fmt)
            .or_else(|_| image::load_from_memory(bytes)),
        None => image::load_from_memory(bytes),
    }
    .ok()?;
    let (width, height) = (decoded.width().max(1), decoded.height().max(1));
    let scaled = if width.max(height) > max_side {
        decoded.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let mut rgba = scaled.into_rgba8();
    // gpui expects BGRA pixel order inside RenderImage.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let render = Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]));
    Some((render, width, height))
}

/// Scales `(width, height)` proportionally to fit within `(max_w, max_h)` while keeping small
/// icons legible (minimum 56 px on the longer edge when smaller).
pub(in crate::agents) fn preview_dimensions(
    width: u32,
    height: u32,
    max_w: f32,
    max_h: f32,
) -> (f32, f32) {
    let w = (width.max(1)) as f32;
    let h = (height.max(1)) as f32;
    let scale = (max_w / w).min(max_h / h).min(1.0);
    let shown_w = (w * scale).clamp(48.0, max_w);
    let shown_h = (h * scale).clamp(48.0, max_h);
    (shown_w, shown_h)
}

/// Extension string for an image MIME type.
fn image_extension(media_type: &str) -> &'static str {
    match media_type.trim().to_ascii_lowercase().as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

/// Suggests a clean display/save filename for the `index`th image returned by `tool`.
pub(crate) fn tool_image_filename(tool: &ToolEntry, index: usize, media_type: &str) -> String {
    if index == 0
        && let ToolCall::ImageGeneration {
            saved_path: Some(path),
            ..
        } = &tool.call
        && let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned())
        && !name.is_empty()
    {
        return name;
    }
    let ext = image_extension(media_type);
    match &tool.call {
        ToolCall::ImageGeneration { .. } => {
            if index == 0 {
                format!("generated-image.{ext}")
            } else {
                format!("generated-image-{}.{ext}", index + 1)
            }
        }
        _ => format!("image-{}.{ext}", index + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_thumbnail_decodes_png_scales_and_handles_corrupt_bytes() {
        let mut img = image::RgbaImage::new(64, 32);
        for pixel in img.pixels_mut() {
            // Solid red in RGBA (R=255, G=10, B=20, A=255)
            *pixel = image::Rgba([255, 10, 20, 255]);
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();

        let (render, w, h) = decode_thumbnail(&png, "image/png", 32).expect("valid png");
        assert_eq!((w, h), (64, 32));
        // Downscaled to max_side=32 keeping 2:1 aspect ratio.
        let size = render.size(0);
        assert_eq!((size.width.0, size.height.0), (32, 16));
        // Corrupt bytes return None instead of panicking.
        assert!(decode_thumbnail(b"not an image", "image/png", 64).is_none());
    }

    #[test]
    fn preview_dimensions_keep_aspect_ratio_within_bounds() {
        let (w, h) = preview_dimensions(1254, 1254, 280.0, 260.0);
        assert!((w - 260.0).abs() < 0.5);
        assert!((h - 260.0).abs() < 0.5);

        let (w, h) = preview_dimensions(1600, 800, 280.0, 260.0);
        assert!((w - 280.0).abs() < 0.5);
        assert!((h - 140.0).abs() < 0.5);

        let (w, h) = preview_dimensions(200, 100, 280.0, 260.0);
        assert!((w - 200.0).abs() < 0.5);
        assert!((h - 100.0).abs() < 0.5);
    }
}
