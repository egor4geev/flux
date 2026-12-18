//! State of the project's file tree: which directories have been read and expanded, and the visible
//! rows. It never reads from disk itself: the caller brings the directory listings
//! ([`crate::list_dir`], in the background). [`FileTree::pending_loads`] says what is still to be
//! read, and [`FileTree::refresh_plan`] what to re-read after changes on disk.
//!
//! Directories are identified by absolute paths. A directory that has been read remembers its
//! listing even when collapsed: expanding it again needs no read, and disk watching keeps the
//! listing fresh. The expansion of nested directories is preserved while their parent is collapsed.

/// The structs, one per file.
mod structs {
    pub(super) mod dir;
    pub(super) mod file_tree;
    pub(super) mod row;
}
/// Tree operations and directory ordering.
mod implementations {
    pub(super) mod directory_order;
    mod file_tree;
}

use implementations::directory_order::sort_parents_first;
use structs::dir::Dir;
pub use structs::file_tree::FileTree;
pub use structs::row::Row;
