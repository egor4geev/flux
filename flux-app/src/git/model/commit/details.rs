//! The commit pane's logic without a window: what was read for a selection, the changed files
//! merged across the commits and the sides of a file's diff, the files as a tree, a commit's date,
//! what names the commits shown.

/// The enums, one per file.
mod enums {
    pub(super) mod loaded;
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod changed_file;
    pub(super) mod node;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod changed_files;
    pub(super) mod content_key;
    pub(super) mod dates;
    pub(super) mod file_tree;
}

pub(in crate::git) use enums::loaded::Loaded;
pub(in crate::git) use enums::row::Row;
pub(in crate::git) use implementations::changed_files::Details;
pub(in crate::git) use implementations::changed_files::diff_sides;
pub(in crate::git) use implementations::changed_files::merge_files;
pub(in crate::git) use implementations::content_key::content_key;
pub(in crate::git) use implementations::dates::format_time;
pub(in crate::git) use implementations::file_tree::children_rows;
pub(in crate::git) use implementations::file_tree::row_depth;
pub(in crate::git) use implementations::file_tree::tree_rows;
pub(in crate::git) use structs::changed_file::ChangedFile;
pub(in crate::git) use structs::node::Node;
