//! A file read again from disk: its modification time.

/// When a file was last modified; `None` if it can't be read.
pub(crate) fn file_mtime(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
