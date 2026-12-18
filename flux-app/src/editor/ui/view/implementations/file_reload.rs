//! A file read again from disk: its modification time, where a position goes.

/// Where a position of the text before a reload is after it, `range` (of the old text) replaced
/// by `inserted` characters: before the change it stays, after it (or where text was only
/// inserted) it moves along, inside it keeps its offset within what is there now.
pub(in crate::editor::ui::view) fn reloaded_position(
    pos: usize,
    range: &std::ops::Range<usize>,
    inserted: usize,
) -> usize {
    if pos >= range.end {
        pos - range.end + range.start + inserted
    } else if pos <= range.start {
        pos
    } else {
        pos.min(range.start + inserted)
    }
}

/// When a file was last modified; `None` if it can't be read.
pub(crate) fn file_mtime(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
