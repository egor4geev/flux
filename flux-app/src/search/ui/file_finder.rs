//! Project file search by name (cmd-p): fuzzy search over paths relative to the root.
//!
//! The project is re-walked on every open (`flux_search::walk_files`, in the background): the list
//! is always fresh, and walking an ordinary project takes milliseconds. Paths go straight into
//! `PathMatcher` (nucleo), which matches them against the query on its own threads while the walk
//! is still running. nucleo reports new results from its own threads; the signals are coalesced in
//! a channel, so the Picker redraws at most once per frame.

/// The structs, one per file.
mod structs {
    pub(super) mod file_picker;
    pub(super) mod path_row;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod bindings;
    mod file_picker;
    pub(super) mod footer;
    mod path_row;
}

pub(crate) use implementations::bindings::{Toggle, init, toggle};
use implementations::footer::footer_text;
use structs::file_picker::FileFinder;
use structs::path_row::PathRow;
