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

/// Whether a list hit-test landed outside the visible rows (in padding or below the last item).
pub(in crate::project) fn is_empty_list_hit(
    index: Option<usize>,
    row_count: usize,
    has_new_slot: bool,
) -> bool {
    index.is_none_or(|i| i >= row_count + usize::from(has_new_slot))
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

    #[test]
    fn empty_list_hit_distinguishes_rows_and_empty_space() {
        // Empty project: every hit (padding or list area) is empty space.
        assert!(is_empty_list_hit(None, 0, false));
        assert!(is_empty_list_hit(Some(0), 0, false));
        assert!(is_empty_list_hit(Some(3), 0, false));

        // Single folder `a` at index 0: clicking row 0 hits the row; below it is empty space.
        assert!(!is_empty_list_hit(Some(0), 1, false));
        assert!(is_empty_list_hit(Some(1), 1, false));
        assert!(is_empty_list_hit(Some(5), 1, false));
        assert!(is_empty_list_hit(None, 1, false));

        // Inline new-entry slot counts as an active item so clicking inside the field is not empty.
        assert!(!is_empty_list_hit(Some(0), 0, true));
        assert!(is_empty_list_hit(Some(1), 0, true));
        assert!(!is_empty_list_hit(Some(1), 1, true));
        assert!(is_empty_list_hit(Some(2), 1, true));
    }
}
