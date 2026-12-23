use std::path::{Path, PathBuf};

use gpui::App;

use crate::search::services::recent_files::RecentFiles;

/// The file `path` of the project `root` is in front of the user. Called on every change of the
/// window: the same file again costs a comparison.
pub(crate) fn record(root: &Path, path: &Path, cx: &mut App) {
    let known = cx
        .try_global::<RecentFiles>()
        .is_some_and(|recent| recent.is_latest(root, path));
    if !known {
        cx.default_global::<RecentFiles>().record(root, path);
    }
}

/// The last files of the project (paths inside it), the latest first.
pub(crate) fn recent(root: &Path, cx: &App) -> Vec<PathBuf> {
    cx.try_global::<RecentFiles>()
        .map(|recent| recent.of(root))
        .unwrap_or_default()
}
