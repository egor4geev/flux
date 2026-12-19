use std::ops::Range;
use std::path::{Path, PathBuf};

use flux_fs::tree::{FileTree, Row};
use gpui::prelude::*;
use gpui::{ClipboardItem, Context, FileDropEvent, canvas};

use crate::project::ui::file_tree::{Clipboard, FileTreePanel};

/// Files from Finder or Explorer dragged out of the window again end their drag without a drop or
/// a move over the panel: the drop highlight goes with them.
pub(in crate::project::ui::file_tree) fn files_drag_exit(
    cx: &mut Context<FileTreePanel>,
) -> impl IntoElement + use<> {
    let panel = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &FileDropEvent, _, _, cx| {
                if matches!(event, FileDropEvent::Exited) {
                    panel
                        .update(cx, |panel, cx| panel.set_drop_target(None, cx))
                        .ok();
                }
            })
        },
    )
    .absolute()
    .size_0()
}

/// The rows under the expanded directory `dir`: right after its row, as deep as they go (empty
/// while it is being read); `None` when it is collapsed or out of sight.
pub(in crate::project::ui::file_tree) fn children_rows(
    rows: &[Row],
    dir: &Path,
) -> Option<Range<usize>> {
    let index = rows.iter().position(|row| row.path == dir)?;
    let row = &rows[index];
    if !row.expanded {
        return None;
    }
    let end = rows[index + 1..]
        .iter()
        .position(|next| next.depth <= row.depth)
        .map_or(rows.len(), |count| index + 1 + count);
    Some(index + 1..end)
}

/// The directory to drop `dragged` into when the cursor is over the row `over` (`None` is empty
/// space or the title bar: the root): for a directory, itself; for a file, its directory. `None`
/// means nowhere to drop: onto itself, into its own subtree, or where it already is.
pub(in crate::project::ui::file_tree) fn drop_dir(
    tree: &FileTree,
    dragged: &Path,
    over: Option<&Path>,
) -> Option<PathBuf> {
    let dir = tree.target_dir(over);
    can_drop_into(dragged, &dir).then_some(dir)
}

/// `path` can go into `dir`: it isn't there already, and `dir` isn't it or inside it.
pub(in crate::project::ui::file_tree) fn can_drop_into(path: &Path, dir: &Path) -> bool {
    !dir.starts_with(path) && path.parent() != Some(dir)
}

/// [`drop_dir`] for files from Finder or Explorer: the directory, if any of them can go there.
pub(in crate::project::ui::file_tree) fn files_drop_dir(
    tree: &FileTree,
    paths: &[PathBuf],
    over: Option<&Path>,
) -> Option<PathBuf> {
    paths.iter().find_map(|path| drop_dir(tree, path, over))
}

/// What ⌘V pastes, and whether it moves it (a cut) or copies it. Files on the system clipboard
/// come first. Put there by the tree's own ⌘C or ⌘X (`own`, still there), they are its item,
/// followed through renames and moved if it was cut. Put there by Finder or Explorer, they are
/// copied — moved after Explorer's Cut — unless they are a cut pasted already (`spent`). Without
/// files on the system clipboard, the tree's own item, as before it had them.
pub(in crate::project::ui::file_tree) fn paste_source(
    own: Option<&Clipboard>,
    spent: Option<&ClipboardItem>,
    system: Option<&ClipboardItem>,
) -> Option<(Vec<PathBuf>, bool)> {
    let own_item = || own.map(|own| (vec![own.path.clone()], own.cut));
    let Some((system, paths)) = system
        .and_then(|item| Some((item, item.paths()?)))
        .filter(|(_, paths)| !paths.is_empty())
    else {
        return own_item();
    };
    // The tree's own item comes back from the clipboard as it was put there, except for the cut
    // flag, which only Windows keeps.
    let same = |item: &ClipboardItem| item.entries() == system.entries();
    if own.is_some_and(|own| same(&own.item)) {
        return own_item();
    }
    if spent.is_some_and(same) {
        return None;
    }
    Some((paths.to_vec(), system.is_cut()))
}

/// Row `index` inside the directory `target` where the dragged item will be dropped: the highlight
/// runs as a single band from the directory's row to its last visible descendant. `(top, bottom)`
/// means the row starts or ends the band (the corners are rounded there); `None` means the row is
/// outside the band.
pub(in crate::project::ui::file_tree) fn drop_band(
    rows: &[Row],
    target: &Path,
    index: usize,
) -> Option<(bool, bool)> {
    let row = rows.get(index)?;
    if !row.path.starts_with(target) {
        return None;
    }
    let top = row.path == target;
    let bottom = !rows
        .get(index + 1)
        .is_some_and(|next| next.path.starts_with(target));
    Some((top, bottom))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use flux_fs::{DirEntry, EntryKind};

    pub(in crate::project::ui::file_tree::implementations) fn tree() -> FileTree {
        let entry = |name: &str, kind| DirEntry {
            name: name.into(),
            kind,
            ignored: false,
        };
        let mut tree = FileTree::new(PathBuf::from("/p"));
        tree.set_listing(
            Path::new("/p"),
            vec![entry("src", EntryKind::Dir), entry("a.rs", EntryKind::File)],
        );
        tree.expand(Path::new("/p/src"));
        tree.set_listing(
            Path::new("/p/src"),
            vec![
                entry("app", EntryKind::Dir),
                entry("main.rs", EntryKind::File),
            ],
        );
        tree
    }

    #[test]
    fn drop_goes_into_dirs_and_next_to_files() {
        let tree = tree();
        let p = |path: &str| PathBuf::from(path);
        // A file from the root: into a directory, and onto a file inside it.
        assert_eq!(
            drop_dir(&tree, &p("/p/a.rs"), Some(&p("/p/src"))),
            Some(p("/p/src"))
        );
        assert_eq!(
            drop_dir(&tree, &p("/p/a.rs"), Some(&p("/p/src/main.rs"))),
            Some(p("/p/src"))
        );
        // Where it already lives, there is nowhere to drop; on empty space, the root.
        assert_eq!(drop_dir(&tree, &p("/p/a.rs"), None), None);
        assert_eq!(drop_dir(&tree, &p("/p/src/main.rs"), None), Some(p("/p")));
        // A directory can't go into itself or into its own subtree.
        assert_eq!(drop_dir(&tree, &p("/p/src"), Some(&p("/p/src"))), None);
        assert_eq!(drop_dir(&tree, &p("/p/src"), Some(&p("/p/src/app"))), None);
        assert_eq!(
            drop_dir(&tree, &p("/p/src/app"), Some(&p("/p/src/main.rs"))),
            None
        );
    }

    #[test]
    fn files_from_finder_drop_into_the_folder_under_the_pointer() {
        let tree = tree();
        let p = |path: &str| PathBuf::from(path);
        let outside = [p("/Users/me/a.txt"), p("/Users/me/pics")];
        // A folder row: the folder; a file row: its folder; empty space: the root.
        assert_eq!(
            files_drop_dir(&tree, &outside, Some(&p("/p/src/app"))),
            Some(p("/p/src/app"))
        );
        assert_eq!(
            files_drop_dir(&tree, &outside, Some(&p("/p/src/main.rs"))),
            Some(p("/p/src"))
        );
        assert_eq!(files_drop_dir(&tree, &outside, None), Some(p("/p")));
        // Files already in the folder go nowhere; one that isn't is enough for a target.
        assert_eq!(files_drop_dir(&tree, &[p("/p/a.rs")], None), None);
        assert_eq!(
            files_drop_dir(&tree, &[p("/p/a.rs"), p("/Users/me/a.txt")], None),
            Some(p("/p"))
        );
        // A folder doesn't go into itself.
        assert_eq!(
            files_drop_dir(&tree, &[p("/p/src")], Some(&p("/p/src/app"))),
            None
        );
        assert!(can_drop_into(&p("/Users/me/a.txt"), &p("/p")));
        assert!(!can_drop_into(&p("/p/src/main.rs"), &p("/p/src")));
    }

    #[test]
    fn paste_moves_what_was_cut_and_copies_the_rest() {
        let p = |path: &str| PathBuf::from(path);
        let own = |path: &str, cut: bool| Clipboard {
            path: p(path),
            cut,
            item: ClipboardItem::new_paths([p(path)]).with_cut(cut),
        };
        let files = |paths: &[&str]| ClipboardItem::new_paths(paths.iter().map(|path| p(path)));
        let text = ClipboardItem::new_string("text".into());
        // The tree's own ⌘X and ⌘C, while the system clipboard still holds them — on macOS it
        // comes back without the cut flag.
        let cut = own("/p/a.rs", true);
        assert_eq!(
            paste_source(Some(&cut), None, Some(&files(&["/p/a.rs"]))),
            Some((vec![p("/p/a.rs")], true))
        );
        let copied = own("/p/a.rs", false);
        assert_eq!(
            paste_source(Some(&copied), None, Some(&copied.item)),
            Some((vec![p("/p/a.rs")], false))
        );
        // Renamed since: the tree's item follows it.
        let renamed = Clipboard {
            path: p("/p/b.rs"),
            ..cut.clone()
        };
        assert_eq!(
            paste_source(Some(&renamed), None, Some(&cut.item)),
            Some((vec![p("/p/b.rs")], true))
        );
        // Finder's or Explorer's Copy since: their files, copied.
        let finder = files(&["/Users/me/x.png", "/Users/me/docs"]);
        assert_eq!(
            paste_source(Some(&cut), None, Some(&finder)),
            Some((vec![p("/Users/me/x.png"), p("/Users/me/docs")], false))
        );
        // Explorer's Cut: moved, once.
        let explorer_cut = files(&["C:/x.txt"]).with_cut(true);
        assert_eq!(
            paste_source(None, None, Some(&explorer_cut)),
            Some((vec![p("C:/x.txt")], true))
        );
        assert_eq!(
            paste_source(None, Some(&explorer_cut), Some(&explorer_cut)),
            None
        );
        // The tree's cut pasted (or undone with Esc) is spent too.
        assert_eq!(paste_source(None, Some(&cut.item), Some(&cut.item)), None);
        // No files on the system clipboard: the tree's own item, as before.
        assert_eq!(
            paste_source(Some(&copied), None, Some(&text)),
            Some((vec![p("/p/a.rs")], false))
        );
        assert_eq!(
            paste_source(Some(&cut), None, None),
            Some((vec![p("/p/a.rs")], true))
        );
        assert_eq!(paste_source(None, None, Some(&text)), None);
        assert_eq!(paste_source(None, None, Some(&files(&[]))), None);
    }

    /// Files on Windows' clipboard (CF_HDROP): what Flux writes for Explorer reads back.
    #[cfg(windows)]
    #[test]
    fn dropfiles_carry_the_paths_both_ways() {
        let paths = [
            PathBuf::from(r"C:\Users\me\a.txt"),
            PathBuf::from(r"D:\проект\папка с пробелом"),
            PathBuf::from(r"\\server\share\😀.md"),
        ];
        let bytes = gpui::encode_dropfiles(&paths);
        // DROPFILES: the list starts after its 20 bytes, in UTF-16; it ends in two NULs.
        assert_eq!(u32::from_ne_bytes(bytes[0..4].try_into().unwrap()), 20);
        assert_eq!(i32::from_ne_bytes(bytes[16..20].try_into().unwrap()), 1);
        assert_eq!(&bytes[bytes.len() - 4..], &[0; 4]);
        assert_eq!(gpui::decode_dropfiles(&bytes), Some(paths.to_vec()));
        // The allocation may be larger than the list.
        let mut padded = bytes.clone();
        padded.extend([0xAB; 6]);
        assert_eq!(gpui::decode_dropfiles(&padded), Some(paths.to_vec()));
        // No paths, an ANSI list (the shell reads it) and a short buffer.
        assert_eq!(
            gpui::decode_dropfiles(&gpui::encode_dropfiles(&[])),
            Some(Vec::new())
        );
        let mut ansi = bytes.clone();
        ansi[16..20].copy_from_slice(&0i32.to_ne_bytes());
        assert_eq!(gpui::decode_dropfiles(&ansi), None);
        assert_eq!(gpui::decode_dropfiles(&bytes[..10]), None);
    }

    #[test]
    fn an_opened_dir_unfolds_the_rows_under_it() {
        // /p/src, /p/src/app, /p/src/main.rs, /p/a.rs
        let mut tree = tree();
        let rows = tree.rows();
        assert_eq!(children_rows(&rows, Path::new("/p/src")), Some(1..3));
        // Expanded but not read yet: no rows so far.
        tree.expand(Path::new("/p/src/app"));
        let rows = tree.rows();
        assert_eq!(children_rows(&rows, Path::new("/p/src/app")), Some(2..2));
        // Collapsed, or not in sight.
        tree.collapse(Path::new("/p/src"));
        let rows = tree.rows();
        assert_eq!(children_rows(&rows, Path::new("/p/src")), None);
        assert_eq!(children_rows(&rows, Path::new("/p/src/app")), None);
    }

    #[test]
    fn drop_band_spans_the_dir_and_its_visible_children() {
        let rows = tree().rows();
        let paths: Vec<_> = rows.iter().map(|row| row.path.clone()).collect();
        assert_eq!(
            paths,
            [
                PathBuf::from("/p/src"),
                PathBuf::from("/p/src/app"),
                PathBuf::from("/p/src/main.rs"),
                PathBuf::from("/p/a.rs"),
            ]
        );
        let band = |target: &str, index| drop_band(&rows, Path::new(target), index);
        // A directory with children: the top is the directory itself, the bottom is the last child,
        // and a neighbor is outside the band.
        assert_eq!(band("/p/src", 0), Some((true, false)));
        assert_eq!(band("/p/src", 1), Some((false, false)));
        assert_eq!(band("/p/src", 2), Some((false, true)));
        assert_eq!(band("/p/src", 3), None);
        // A collapsed (or empty) directory is a band of a single row.
        assert_eq!(band("/p/src/app", 1), Some((true, true)));
        // A similar name is not a descendant: `/p/src2` doesn't start with `/p/src` when compared
        // by components.
        assert_eq!(drop_band(&rows, Path::new("/p/sr"), 0), None);
        assert_eq!(band("/p/src", 9), None);
    }
}
