//! A generated image: its tool call and its bytes, inline, from a data URI or from the file
//! Codex saved.

use std::path::{Path, PathBuf};

use base64::Engine;
use flux_agent::{ImageAttachment, ToolCall};
use serde_json::Value;

/// Maximum size of a generated image read back from `savedPath` on disk when inline base64 is absent.
const MAX_SAVED_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

pub(in crate::model::translate) fn build_image_generation_call(
    item: &Value,
    last_user_prompt: &str,
) -> ToolCall {
    let revised_prompt = item["revisedPrompt"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let saved_path = item["savedPath"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let prompt = item["prompt"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| last_user_prompt.to_string());
    ToolCall::ImageGeneration {
        prompt,
        revised_prompt,
        saved_path,
    }
}

/// The generated image's bytes: inline base64, else the file Codex saved (`savedPath`), else the
/// file it keeps in its images folder (`stored`) — the one way to the picture when the item names
/// only a remote `fileId`.
pub(in crate::model::translate) fn extract_generated_images(
    item: &Value,
    stored: Option<PathBuf>,
) -> Vec<ImageAttachment> {
    if let Some(raw) = item["result"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && let Some(attachment) = decode_image_payload(raw)
    {
        return vec![attachment];
    }
    let saved = item["savedPath"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    saved
        .into_iter()
        .chain(stored)
        .find_map(|path| read_saved_image(&path))
        .into_iter()
        .collect()
}

fn read_saved_image(path: &Path) -> Option<ImageAttachment> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_SAVED_IMAGE_BYTES {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let media_type = sniff_image_media_type(&data).to_string();
    // Read back from the file when needed, not held (`picture_store`).
    let data = flux_agent::picture_store::from_file(path.to_path_buf(), data.len());
    Some(ImageAttachment { media_type, data })
}

fn decode_image_payload(raw: &str) -> Option<ImageAttachment> {
    if let Some(rest) = raw.strip_prefix("data:") {
        return decode_data_uri(rest);
    }
    let cleaned: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let data = base64::engine::general_purpose::STANDARD
        .decode(cleaned)
        .ok()?;
    if data.is_empty() {
        return None;
    }
    let media_type = sniff_image_media_type(&data).to_string();
    let data = flux_agent::picture_store::from_bytes(&media_type, data);
    Some(ImageAttachment { media_type, data })
}

pub(in crate::model::translate) fn decode_data_uri(
    after_data_colon: &str,
) -> Option<ImageAttachment> {
    let (header, payload) = after_data_colon.split_once(',')?;
    let mime = header
        .split(';')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("image/png");
    if !header.contains(";base64") {
        return None;
    }
    let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
    let data = base64::engine::general_purpose::STANDARD
        .decode(cleaned)
        .ok()?;
    if data.is_empty() {
        return None;
    }
    Some(ImageAttachment {
        media_type: mime.to_string(),
        data: flux_agent::picture_store::from_bytes(mime, data),
    })
}

pub(in crate::model::translate) fn sniff_image_media_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else {
        "image/png"
    }
}
