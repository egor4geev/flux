//! The editor view's state without a window: how to scroll to the cursor, a jump's glide, the find
//! bar's matches, the status bar's document status, where a position goes when the file is read
//! again from disk.

/// The enums, one per file.
mod enums {
    pub(super) mod autoscroll;
}
/// The structs, one per file.
mod structs {
    pub(super) mod glide;
    pub(super) mod search_highlights;
    pub(super) mod status_info;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod file_reload;
    pub(super) mod glide;
    pub(super) mod search_highlights;
}

pub use enums::autoscroll::Autoscroll;
pub(in crate::editor) use implementations::file_reload::reloaded_position;
pub(crate) use structs::glide::Glide;
pub use structs::search_highlights::SearchHighlights;
pub(crate) use structs::status_info::StatusInfo;
