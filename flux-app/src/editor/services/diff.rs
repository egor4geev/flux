//! The disk of the diff viewer: a file's path as the git hub knows it, the working copy read.

use std::path::{Path, PathBuf};

use crate::editor::model::diff::{RevisionText, revision_text};

/// The path as the git hub knows it: canonical, or, for a deleted file, its canonical directory and
/// its name.
pub(in crate::editor) fn canonical(path: &Path) -> PathBuf {
    if let Ok(path) = flux_platform::path_style::canonicalize(path) {
        return path;
    }
    match (
        path.parent()
            .and_then(|dir| flux_platform::path_style::canonicalize(dir).ok()),
        path.file_name(),
    ) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}

/// The working copy's content for a comparison, read from disk; runs in the background task of
/// `DiffView::read_side`.
pub(in crate::editor) fn read_working(path: &Path) -> RevisionText {
    revision_text(std::fs::read(path).ok())
}
