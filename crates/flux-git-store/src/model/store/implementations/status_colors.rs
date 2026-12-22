//! The colors of a file's status, and of a directory by the files in it.

use std::path::Path;

use flux_git::FileStatus;
use gpui::{App, Entity, Hsla};

use crate::model::store::GitStore;
use flux_base::theme::UiColors;

/// The color of a file name for its change: modified blue, added green, untracked coral, deleted
/// gray, renamed teal, conflicted red (JetBrains' scheme).
pub fn status_color(status: FileStatus, ui: &UiColors) -> Hsla {
    match status {
        FileStatus::Modified | FileStatus::TypeChanged => ui.vcs_modified,
        FileStatus::Added => ui.vcs_added,
        FileStatus::Deleted => ui.vcs_deleted,
        FileStatus::Renamed => ui.vcs_renamed,
        FileStatus::Untracked => ui.vcs_untracked,
        FileStatus::Conflicted => ui.vcs_conflict,
    }
}

/// The color of a file's name in a tab or the tree; `None` — unchanged.
pub fn file_color<E: crate::api::GitDocument>(
    git: &Entity<GitStore<E>>,
    path: &Path,
    ui: &UiColors,
    cx: &App,
) -> Option<Hsla> {
    git.read(cx)
        .status_of(path)
        .map(|status| status_color(status, ui))
}
