use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

use flux_agent::{EntryId, ToolCall, ToolEntry};
use gpui::prelude::*;
use gpui::{Context, RenderImage};

use crate::agents::chat::ClaudeChat;
use crate::agents::ui::transcript::{DecodedThumb, PictureJob, TranscriptState};

/// A transcript not drawn this long lets all its thumbnails go.
pub(in crate::agents::ui::transcript) const THUMB_IDLE: Duration = Duration::from_secs(30);

/// Decodes the thumbnails asked for while drawing (in the background, read from the picture
/// cache), lets the least recently drawn go beyond [`THUMB_BUDGET`](crate::agents::ui::transcript::implementations::transcript_state::THUMB_BUDGET), and while any is held checks
/// every [`THUMB_IDLE`] whether the chat is still drawn — out of sight, all of them go.
pub(in crate::agents::ui::transcript) fn start_pictures(
    state: &mut TranscriptState,
    cx: &mut Context<ClaudeChat>,
) {
    let jobs: Vec<PictureJob> = state
        .wanted
        .borrow_mut()
        .drain()
        .map(|(_, job)| job)
        .collect();
    let scope = state.scope;
    for job in jobs {
        let key = job.key;
        let next = match state.images.get(&key) {
            None => DecodedThumb::Loading,
            Some(DecodedThumb::Released { width, height }) => DecodedThumb::Reloading {
                width: *width,
                height: *height,
            },
            Some(_) => continue,
        };
        state.images.insert(key, next);
        cx.spawn(async move |chat, cx| {
            let decoded = cx
                .background_spawn(async move {
                    decode_thumbnail(&job.data.load(), &job.media_type, job.max_side)
                })
                .await;
            chat.update(cx, |chat, cx| {
                let Some(state) = chat.transcript_for_scope_mut(scope) else {
                    return;
                };
                let thumb = match decoded {
                    Some((image, width, height)) => DecodedThumb::Ready {
                        image,
                        width,
                        height,
                    },
                    None => DecodedThumb::Failed,
                };
                if let Some(DecodedThumb::Ready { image: old, .. }) =
                    state.images.insert(key, thumb)
                {
                    cx.drop_image(old, None);
                }
                state.invalidate();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    state.trim_thumbnails(false, cx);
    let held = |state: &TranscriptState| {
        state
            .images
            .values()
            .any(|thumb| matches!(thumb, DecodedThumb::Ready { .. }))
    };
    if state.thumb_sweep || !held(state) {
        return;
    }
    state.thumb_sweep = true;
    cx.spawn(async move |chat, cx| {
        loop {
            cx.background_executor().timer(THUMB_IDLE).await;
            let done = chat
                .update(cx, |chat, cx| {
                    let Some(state) = chat.transcript_for_scope_mut(scope) else {
                        return true;
                    };
                    // Not drawn for a while: a chat in sight that didn't change, or one out of
                    // sight. Asked to draw; still not drawn at the next check — out of sight.
                    if state.last_drawn.get().elapsed() >= THUMB_IDLE {
                        if state.thumb_probe.get() {
                            state.trim_thumbnails(true, cx);
                        } else {
                            state.thumb_probe.set(true);
                            cx.notify();
                        }
                    }
                    let done = !held(state);
                    if done {
                        state.thumb_sweep = false;
                    }
                    done
                })
                .unwrap_or(true);
            if done {
                break;
            }
        }
    })
    .detach();
}

pub(in crate::agents::ui::transcript) fn hash_thumb_states(
    entry_id: EntryId,
    count: usize,
    state: &TranscriptState,
    hasher: &mut DefaultHasher,
) {
    for index in 0..count {
        let tag = state
            .images
            .get(&(entry_id, index))
            .map_or(0u8, DecodedThumb::tag);
        tag.hash(hasher);
    }
}

/// Decodes an encoded image off the UI thread into a downscaled BGRA [`RenderImage`] suitable for
/// gpui's sprite atlas, returning `(render_image, natural_width, natural_height)`.
fn decode_thumbnail(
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
pub(in crate::agents::ui::transcript) fn preview_dimensions(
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
pub(crate) fn image_extension(media_type: &str) -> &'static str {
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
