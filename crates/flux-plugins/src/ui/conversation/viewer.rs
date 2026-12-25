//! The media viewer opened from a conversation ([`crate::media::image_popup`]): the feed's pictures
//! and videos in one row, on the one clicked. What isn't downloaded yet opens at once on what is
//! there, with a spinner; the plugin downloads it, and the message put again swaps the viewer to it.

/// The structs, one per file.
mod structs {
    pub(super) mod viewer;
    pub(super) mod waiting_viewer;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod conversation;
}

pub(super) use structs::viewer::Viewer;
pub(super) use structs::waiting_viewer::WaitingViewer;
