use std::path::{Path, PathBuf};

use flux_fs::EntryKind;
use flux_fs::tree::{FileTree, Row};

/// Finds a path in the panel's visible rows on the UI thread.
pub(in crate::project) fn row_index(rows: &[Row], path: &Path) -> Option<usize> {
    rows.iter().position(|row| row.path == path)
}

/// Locates the new-file field in the visible rows on the UI thread.
pub(in crate::project) fn new_entry_slot(
    rows: &[Row],
    root: &Path,
    dir: &Path,
    kind: EntryKind,
) -> Option<(usize, usize, EntryKind)> {
    if dir == root {
        return Some((0, 0, kind));
    }
    let index = row_index(rows, dir)?;
    Some((index + 1, rows[index].depth + 1, kind))
}

/// On the UI thread, computes the list index for a tree row: the new-file field shifts the rows after it.
pub(in crate::project) fn list_index(slot: Option<(usize, usize, EntryKind)>, row: usize) -> usize {
    match slot {
        Some((at, ..)) if row >= at => row + 1,
        _ => row,
    }
}

/// On the UI thread, finds the tree row at a list index; for the new-file field row, `None`.
pub(in crate::project) fn list_row(
    rows: &[Row],
    slot: Option<(usize, usize, EntryKind)>,
    index: usize,
) -> Option<&Row> {
    match slot {
        Some((at, ..)) if index == at => None,
        Some((at, ..)) if index > at => rows.get(index - 1),
        _ => rows.get(index),
    }
}

/// The selected row got hidden inside a collapsed directory: select the nearest visible
/// directory above it on the UI thread.
pub(in crate::project) fn keep_selection_visible(tree: &FileTree, selection: &mut Option<PathBuf>) {
    let Some(selected) = selection.as_ref() else {
        return;
    };
    let rows = tree.rows();
    if rows.iter().any(|row| &row.path == selected) {
        return;
    }
    *selection = selected
        .ancestors()
        .skip(1)
        .find(|dir| rows.iter().any(|row| row.path == *dir))
        .map(Path::to_path_buf);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::file_tree::implementations::file_transfer::tests::tree;

    #[test]
    fn new_entry_shifts_the_rows_below_its_parent() {
        let rows = tree().rows();
        let root = Path::new("/p");
        let slot = new_entry_slot(&rows, root, Path::new("/p/src"), EntryKind::File);
        assert_eq!(slot, Some((1, 1, EntryKind::File)));
        assert_eq!(list_index(slot, 0), 0);
        assert!(list_row(&rows, slot, 1).is_none());
        assert_eq!(
            list_row(&rows, slot, list_index(slot, 1)).unwrap().path,
            rows[1].path
        );
        assert_eq!(
            new_entry_slot(&rows, root, root, EntryKind::Dir),
            Some((0, 0, EntryKind::Dir))
        );
    }

    #[test]
    fn collapse_selects_the_visible_ancestor() {
        let mut tree = tree();
        let mut selection = Some(PathBuf::from("/p/src/main.rs"));
        keep_selection_visible(&tree, &mut selection);
        assert_eq!(selection.as_deref(), Some(Path::new("/p/src/main.rs")));
        tree.collapse_all();
        keep_selection_visible(&tree, &mut selection);
        assert_eq!(selection.as_deref(), Some(Path::new("/p/src")));
    }
}
