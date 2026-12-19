use std::path::PathBuf;

use flux_fs::EntryKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::project::ui::file_tree) enum EditTarget {
    /// A new file or directory in `dir`: the field row goes first among its children.
    New {
        dir: PathBuf,
        kind: EntryKind,
    },
    Rename {
        path: PathBuf,
    },
}
