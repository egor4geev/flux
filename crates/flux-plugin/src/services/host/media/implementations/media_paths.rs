//! Which media files a plugin may read.

use std::path::{Component, Path, PathBuf};

use crate::runtime::State;

/// Validates that `raw` is an absolute path inside the plugin's own `data_dir` or plugin folder
/// (with symlinks resolved so a symlink inside `data_dir` can't read arbitrary files on disk).
pub(in crate::services::host::media) fn allowed_media_path(
    state: &State,
    raw: &str,
) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err("media: path must be absolute without '..' segments".into());
    }
    let canonical = std::fs::canonicalize(path)
        .map_err(|err| format!("media: cannot open {}: {err}", path.display()))?;
    let mut allowed_roots = Vec::with_capacity(2);
    if let Ok(data_root) = std::fs::canonicalize(&state.host.data_dir) {
        allowed_roots.push(data_root);
    }
    if let Some(dir) = state.host.entry.files.dir()
        && let Ok(plugin_root) = std::fs::canonicalize(dir)
    {
        allowed_roots.push(plugin_root);
    }
    if !allowed_roots.iter().any(|root| canonical.starts_with(root)) {
        return Err(format!(
            "media: {} is outside the plugin's folders",
            path.display()
        ));
    }
    Ok(canonical)
}
