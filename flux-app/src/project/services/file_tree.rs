//! Background file operations for the project tree.

use std::io;
use std::path::{Path, PathBuf};

use flux_fs::{EntryKind, copy_into, create_dir, create_file, move_into, rename};

use crate::project::model::file_tree::EditTarget;

/// Creates or renames the edited entry in the background.
pub(in crate::project) fn apply_edit(op: EditTarget, name: String) -> io::Result<PathBuf> {
    match op {
        EditTarget::New {
            dir,
            kind: EntryKind::File,
        } => create_file(&dir, &name),
        EditTarget::New {
            dir,
            kind: EntryKind::Dir,
        } => create_dir(&dir, &name),
        EditTarget::Rename { path } => rename(&path, &name),
    }
}

/// Moves or copies a batch in the background, keeping each source and its result in order.
pub(in crate::project) fn paste_paths(
    paths: Vec<PathBuf>,
    dir: PathBuf,
    cut: bool,
) -> io::Result<Vec<(PathBuf, io::Result<PathBuf>)>> {
    let paste = |path: &Path| {
        if cut {
            move_into(path, &dir)
        } else {
            copy_into(path, &dir)
        }
    };
    Ok(paths
        .into_iter()
        .map(|path| {
            let result = paste(&path);
            (path, result)
        })
        .collect::<Vec<_>>())
}
