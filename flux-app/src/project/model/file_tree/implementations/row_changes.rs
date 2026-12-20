use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use flux_fs::tree::{FileTree, Row};
use flux_fs::{FsChange, remap};

use crate::project::model::file_tree::{Clipboard, row_index};

/// What happened to the rows from `old` to `new` ([`reflow`]).
type Moves = (
    Vec<(usize, usize)>,
    Vec<usize>,
    Vec<(usize, Option<usize>, Option<usize>)>,
);

/// What happened to the rows from `old` to `new` (their paths; `after`: the index of each path in
/// `new`), for the rows in `near` (indices of either — the list keeps its scroll offset): the ones
/// that moved (index in `new`, index in `old`), the ones that came (index in `new`), the ones that
/// went (index in `old`, with the indices in `old` of the rows above and below it that stayed).
pub(in crate::project) fn reflow(
    old: &[&Path],
    new: &[&Path],
    after: &HashMap<&Path, usize>,
    near: &Range<usize>,
) -> Moves {
    let before: HashMap<&Path, usize> = old
        .iter()
        .enumerate()
        .map(|(index, path)| (*path, index))
        .collect();
    let (mut moved, mut came) = (Vec::new(), Vec::new());
    for (index, path) in new.iter().enumerate() {
        match before.get(path) {
            Some(&was) if was != index && near.contains(&index) => moved.push((index, was)),
            Some(_) => {}
            None if near.contains(&index) => came.push(index),
            None => {}
        }
    }
    let stays = |index: usize| after.contains_key(old[index]);
    // The row below each one that stays.
    let mut nexts = vec![None; old.len()];
    let mut next = None;
    for index in (0..old.len()).rev() {
        nexts[index] = next;
        if stays(index) {
            next = Some(index);
        }
    }
    let mut went = Vec::new();
    let mut above = None;
    for (index, next) in nexts.into_iter().enumerate() {
        if stays(index) {
            above = Some(index);
        } else if near.contains(&index) {
            went.push((index, above, next));
        }
    }
    (moved, came, went)
}

/// Where `path` is after `renamed` (each `(from, to)`): moved with the renamed row it is or lies
/// in, or where it was.
pub(in crate::project) fn renamed_to<'a>(
    path: &'a Path,
    renamed: &[(PathBuf, PathBuf)],
) -> Cow<'a, Path> {
    for (from, to) in renamed {
        if let Ok(rest) = path.strip_prefix(from) {
            return Cow::Owned(if rest.as_os_str().is_empty() {
                to.clone()
            } else {
                to.join(rest)
            });
        }
    }
    Cow::Borrowed(path)
}

/// Rows another program renamed (Claude, a checkout), as far as the rows tell: in a directory
/// where exactly one row went and one came, of a kind, it is the same row under a new name.
pub(in crate::project) fn renamed_on_disk(old: &[Row], new: &[Row]) -> Vec<(PathBuf, PathBuf)> {
    let before: HashSet<&Path> = old.iter().map(|row| row.path.as_path()).collect();
    let after: HashSet<&Path> = new.iter().map(|row| row.path.as_path()).collect();
    // By directory: the rows that went, the rows that came.
    let mut changes: HashMap<&Path, (Vec<&Row>, Vec<&Row>)> = HashMap::new();
    for row in old.iter().filter(|row| !after.contains(row.path.as_path())) {
        if let Some(dir) = row.path.parent() {
            changes.entry(dir).or_default().0.push(row);
        }
    }
    for row in new
        .iter()
        .filter(|row| !before.contains(row.path.as_path()))
    {
        if let Some(dir) = row.path.parent() {
            changes.entry(dir).or_default().1.push(row);
        }
    }
    changes
        .into_values()
        .filter_map(|(went, came)| match (went.as_slice(), came.as_slice()) {
            ([went], [came]) if went.kind == came.kind => {
                Some((went.path.clone(), came.path.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Collects paths on the UI thread after a watcher batch, unless a full rescan is needed.
pub(in crate::project) fn changed_paths(batch: &[FsChange]) -> Option<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut rescan = false;
    for change in batch {
        match change {
            FsChange::Paths(changed) => paths.extend(changed.iter().cloned()),
            FsChange::Rescan => rescan = true,
        }
    }
    (!rescan).then_some(paths)
}

/// Updates the tree and clipboard on the UI thread and returns the directories to reread.
pub(in crate::project) fn moved(
    tree: &mut FileTree,
    renamed: &mut Vec<(PathBuf, PathBuf)>,
    clipboard: &mut Option<Clipboard>,
    from: &Path,
    to: &Path,
) -> BTreeSet<PathBuf> {
    tree.rename(from, to);
    renamed.push((from.to_path_buf(), to.to_path_buf()));
    if let Some(clipboard) = clipboard
        && let Some(path) = remap(&clipboard.path, from, to)
    {
        clipboard.path = path;
    }
    [from.parent(), to.parent()]
        .into_iter()
        .flatten()
        .map(Path::to_path_buf)
        .collect()
}

/// Updates the tree, selection and clipboard on the UI thread after a successful deletion.
pub(in crate::project) fn removed(
    tree: &mut FileTree,
    rows: &[Row],
    selected: &mut Option<PathBuf>,
    clipboard: &mut Option<Clipboard>,
    path: &Path,
) {
    // The selection moves to a neighbor: the next row, or the previous one for the last row.
    let index = row_index(rows, path);
    tree.remove(path);
    if selected
        .as_ref()
        .is_some_and(|selected| selected.starts_with(path))
    {
        let rows = tree.rows();
        *selected = index
            .and_then(|index| rows.get(index.min(rows.len().saturating_sub(1))))
            .map(|row| row.path.clone());
    }
    if clipboard.as_ref().is_some_and(|c| c.path.starts_with(path)) {
        *clipboard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::file_tree::implementations::file_transfer::tests::tree;
    use flux_fs::EntryKind;

    #[test]
    fn rescan_overrides_paths_in_a_batch() {
        let paths = vec![PathBuf::from("/p/a.rs")];
        let changes = [FsChange::Paths(paths.clone()), FsChange::Rescan];
        assert_eq!(changed_paths(&changes[..1]), Some(paths));
        assert_eq!(changed_paths(&changes), None);
    }

    #[test]
    fn moves_follow_the_clipboard_and_removal_selects_a_neighbor() {
        let mut tree = tree();
        let from = Path::new("/p/src");
        let to = Path::new("/p/lib");
        let path = from.join("main.rs");
        let mut clipboard = Some(Clipboard {
            item: gpui::ClipboardItem::new_paths([path.clone()]),
            path,
            cut: true,
        });
        let mut renamed = Vec::new();
        let dirs = moved(&mut tree, &mut renamed, &mut clipboard, from, to);
        assert_eq!(dirs, BTreeSet::from([PathBuf::from("/p")]));
        assert_eq!(renamed, [(from.to_path_buf(), to.to_path_buf())]);
        assert_eq!(clipboard.as_ref().unwrap().path, to.join("main.rs"));
        let mut selected = Some(to.join("main.rs"));
        let rows = tree.rows();
        removed(&mut tree, &rows, &mut selected, &mut clipboard, to);
        assert!(clipboard.is_none());
        assert_eq!(selected, Some(PathBuf::from("/p/a.rs")));
    }

    #[test]
    fn a_renamed_row_is_the_same_row_under_its_new_path() {
        let renamed = [(PathBuf::from("/p/src"), PathBuf::from("/p/lib"))];
        let to = |path: &str| renamed_to(Path::new(path), &renamed).into_owned();
        assert_eq!(to("/p/src"), Path::new("/p/lib"));
        assert_eq!(to("/p/src/main.rs"), Path::new("/p/lib/main.rs"));
        assert_eq!(to("/p/a.rs"), Path::new("/p/a.rs"));
        // On disk: one row went and one came in a directory — a rename; more came — new files.
        let rows = |paths: &[&str]| -> Vec<Row> {
            paths
                .iter()
                .map(|path| Row {
                    path: PathBuf::from(path),
                    name: String::new(),
                    depth: 0,
                    kind: EntryKind::File,
                    ignored: false,
                    expanded: false,
                })
                .collect()
        };
        let old = rows(&["/p/a.rs", "/p/b.rs"]);
        assert_eq!(
            renamed_on_disk(&old, &rows(&["/p/b.rs", "/p/z.rs"])),
            [(PathBuf::from("/p/a.rs"), PathBuf::from("/p/z.rs"))]
        );
        assert!(renamed_on_disk(&old, &rows(&["/p/b.rs", "/p/y.rs", "/p/z.rs"])).is_empty());
    }

    #[test]
    fn rows_that_stay_move_new_ones_come_gone_ones_go() {
        // /p/src, /p/src/app, /p/src/main.rs, /p/a.rs
        let mut tree = tree();
        let open = tree.rows();
        tree.collapse(Path::new("/p/src"));
        // /p/src, /p/a.rs
        let closed = tree.rows();
        let index = |rows: &[Row]| -> HashMap<PathBuf, usize> {
            let paths = rows.iter().map(|row| row.path.clone());
            paths
                .enumerate()
                .map(|(index, path)| (path, index))
                .collect()
        };
        let moves = |old: &[Row], new: &[Row], near: Range<usize>| {
            let after = index(new);
            let after = after
                .iter()
                .map(|(path, index)| (path.as_path(), *index))
                .collect();
            let paths = |rows: &[Row]| rows.iter().map(|row| row.path.clone()).collect::<Vec<_>>();
            let (old, new) = (paths(old), paths(new));
            let old: Vec<&Path> = old.iter().map(PathBuf::as_path).collect();
            let new: Vec<&Path> = new.iter().map(PathBuf::as_path).collect();
            reflow(&old, &new, &after, &near)
        };
        // Closing: a.rs comes up from row 3 to row 1; app and main.rs go, between src and a.rs.
        let (moved, came, went) = moves(&open, &closed, 0..10);
        assert_eq!(moved, vec![(1, 3)]);
        assert!(came.is_empty());
        assert_eq!(went, vec![(1, Some(0), Some(3)), (2, Some(0), Some(3))]);
        // Opening: the other way round.
        let (moved, came, went) = moves(&closed, &open, 0..10);
        assert_eq!(moved, vec![(3, 1)]);
        assert_eq!(came, vec![1, 2]);
        assert!(went.is_empty());
        // Out of sight, nothing moves.
        let (moved, came, went) = moves(&closed, &open, 5..10);
        assert!(moved.is_empty() && came.is_empty() && went.is_empty());
    }
}
