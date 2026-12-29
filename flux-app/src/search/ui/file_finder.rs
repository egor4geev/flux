//! Quick search (cmd-p): saved boards and fuzzy project paths.
//!
//! The project is re-walked on every open (`flux_search::walk_files`, in the background): the list
//! is always fresh, and walking an ordinary project takes milliseconds. Paths go straight into
//! `PathMatcher` (nucleo), which matches them against the query on its own threads while the walk
//! is still running. nucleo reports new results from its own threads; the signals are coalesced in
//! a channel, so the Picker redraws at most once per frame.
//!
//! An empty query offers recent files, recent boards and the project's files by path. Typing
//! also searches boards from other projects. Places like `main.rs:12:5` are for files alone.

/// The structs, one per file.
mod structs {
    pub(super) mod file_picker;
    pub(super) mod path_row;
    pub(super) mod project_files;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod bindings;
    mod file_picker;
    pub(super) mod footer;
    mod path_row;
    mod project_files;
    pub(super) mod row_views;
}

pub(crate) use implementations::bindings::{Toggle, init, toggle};
use implementations::footer::footer_text;
use implementations::row_views::{board_row, file_row};
use structs::file_picker::FileFinder;
use structs::path_row::PathRow;
use structs::project_files::ProjectFiles;
