//! File checks, picture previews, pasting and saving files from the conversation.
use flux_plugin::api::ui::{Message, MessagePart};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The viewer's blurred preview of a picture not downloaded yet is at most this large across.
const PREVIEW_SIDE: f32 = 1280.;

/// Where Save As… starts: the Downloads folder, else the home folder.
pub(in crate::plugins) fn dirs_downloads() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let downloads = home.join("Downloads");
    if downloads.is_dir() { downloads } else { home }
}

/// A picture's tiny preview (a JPEG of a few dozen pixels) made as large as the picture
/// (`width` × `height`, at most [`PREVIEW_SIDE`] across; the preview's shape when unknown) and
/// blurred, as a JPEG: what the viewer shows until the full size comes.
pub(crate) fn blurred_preview(preview: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    use image::imageops::FilterType;
    let small = image::load_from_memory(preview).ok()?;
    let (width, height) = match (width, height) {
        (0, _) | (_, 0) => (small.width().max(1) * 20, small.height().max(1) * 20),
        size => size,
    };
    let scale = (PREVIEW_SIDE / width.max(height) as f32).min(1.);
    let (width, height) = (
        ((width as f32 * scale) as u32).max(1),
        ((height as f32 * scale) as u32).max(1),
    );
    // Up in two steps, soft both times: a tenth of the size blurred, then the whole.
    let middle = small
        .resize_exact(
            (width / 10).max(1),
            (height / 10).max(1),
            FilterType::Triangle,
        )
        .blur(1.5);
    let large = image::DynamicImage::ImageRgb8(
        middle
            .resize_exact(width, height, FilterType::Triangle)
            .to_rgb8(),
    );
    let mut bytes = std::io::Cursor::new(Vec::new());
    large.write_to(&mut bytes, image::ImageFormat::Jpeg).ok()?;
    Some(bytes.into_inner())
}

/// A pasted picture saved as a PNG file in the temporary folder (the field sends paths).
pub(in crate::plugins) fn save_pasted(image: &gpui::Image) -> Option<PathBuf> {
    let folder = std::env::temp_dir().join("flux-pasted");
    std::fs::create_dir_all(&folder).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let path = folder.join(format!("pasted-{stamp}.png"));
    if image.format == gpui::ImageFormat::Png {
        std::fs::write(&path, &image.bytes).ok()?;
    } else {
        let decoded = image::load_from_memory(&image.bytes).ok()?;
        decoded
            .save_with_format(&path, image::ImageFormat::Png)
            .ok()?;
    }
    Some(path)
}

/// Records a scenario action on the UI thread when file opening is intercepted.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn scenario_file_action(path: &Path, action: &str) -> bool {
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "{action} {}", path.display());
        }
        return true;
    }
    false
}

/// Checks for a new file on the UI thread before granting access to the plugin.
pub(in crate::plugins) fn can_attach(path: &PathBuf, attachments: &[PathBuf]) -> bool {
    path.is_file() && !attachments.contains(path)
}

/// Finds a downloaded part on the UI thread before a file action.
pub(in crate::plugins) fn part_path(
    messages: &HashMap<String, Message>,
    message: &str,
    part: usize,
) -> Option<PathBuf> {
    let path = match messages.get(message)?.parts.get(part)? {
        MessagePart::Image(spec) | MessagePart::Sticker(spec) => {
            spec.full.as_ref().or(spec.path.as_ref())
        }
        MessagePart::File(file) => file.path.as_ref(),
        _ => None,
    }?;
    let path = PathBuf::from(path);
    path.exists().then_some(path)
}

/// Copies a downloaded part on the background executor for Save As.
pub(in crate::plugins) fn copy_part(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::copy(source, target).map(|_| ())
}
