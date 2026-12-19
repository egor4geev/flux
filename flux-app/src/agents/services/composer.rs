//! Files dropped or pasted into the composer and scenario chip inputs.

#[cfg(feature = "scenario")]
use crate::agents::model::composer::EditorContext;
use crate::agents::model::composer::{image_format, mention_path};
use gpui::Image;
use std::path::Path;
#[cfg(feature = "scenario")]
use std::sync::Arc;

/// Loads scenario chips from the environment and disk on the UI thread.
#[cfg(feature = "scenario")]
pub(in crate::agents) fn scenario_chips(
    editor_context: &mut Option<EditorContext>,
    images: &mut Vec<Arc<Image>>,
) {
    if let Ok(spec) = std::env::var("FLUX_SCENARIO_CLAUDE_CONTEXT") {
        let mut parts = spec.split(':');
        let path = parts.next().unwrap_or_default().to_string();
        let first = parts.next().and_then(|line| line.parse().ok());
        let last = parts.next().and_then(|line| line.parse().ok());
        *editor_context = Some(EditorContext {
            path,
            lines: first.map(|first| (first, last.unwrap_or(first))),
        });
    }
    if let Ok(paths) = std::env::var("FLUX_SCENARIO_CLAUDE_IMAGES") {
        for path in std::env::split_paths(&paths) {
            if let (Some(format), Ok(bytes)) = (image_format(&path), std::fs::read(&path)) {
                images.push(Arc::new(Image::from_bytes(format, bytes)));
            }
        }
    }
}

/// Checks for a scenario context override on the UI thread.
#[cfg(feature = "scenario")]
pub(in crate::agents) fn scenario_context_set() -> bool {
    std::env::var_os("FLUX_SCENARIO_CLAUDE_CONTEXT").is_some()
}

/// Adds a mention or reads an image for a pasted or dropped path on the UI thread.
pub(in crate::agents) fn read_path(
    path: &Path,
    root: &Path,
    mentions: &mut Vec<String>,
) -> Option<std::io::Result<Image>> {
    if path.is_dir() {
        mentions.push(crate::agents::actions::path_mention(path, Some(root)));
        return None;
    }
    match image_format(path) {
        Some(format) => Some(std::fs::read(path).map(|bytes| Image::from_bytes(format, bytes))),
        None => {
            let shown = path
                .strip_prefix(root)
                .map(Path::to_path_buf)
                .unwrap_or_else(|_| path.to_path_buf());
            mentions.push(format!("@{}", mention_path(&shown.to_string_lossy())));
            None
        }
    }
}
