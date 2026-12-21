//! The picture popup: Claude's pictures — a thumbnail clicked in the chat or in the message box —
//! over the window, as a photo viewer shows them. The window dims under a veil; the picture fits it
//! with a margin (a small one keeps its size), rounded and lifted by a shadow, and zooms and pans
//! as in the image tab: [`ImageView`] draws it, bare ([`crate::media::image_view::Place::Popup`]). ← / → and the
//! arrows at the sides go through the pictures of the message (or of the message box), the counter
//! says which one is in sight. The toolbar shows the name and the size, the zoom, Open in Tab (the
//! image tab, what a click did before) and ×; Esc or a click beside the picture closes the popup.
//!
//! It is an overlay window of its own kind (`ModalKind::Viewer`): over the whole
//! window under the title bar, growing in and leaving as a dialog does.
//!
//! The media viewer (FluxGram part 4): a plugin's conversation and gallery open it with their
//! pictures and videos in one row ([`show_media`]). A video plays in its place with sound
//! ([`VideoView`]: space or a click plays and pauses, the seek bar, the volume, the speed, full
//! screen); one not downloaded yet shows its poster with the spinner until its file comes
//! ([`ImagePopup::set_video_path`]). Only the video in sight has a player: going to another item
//! lets its decoder go. A strip of thumbnails under the picture goes to any of them; the toolbar
//! saves the item in sight (Save As…), shows it in Finder (Explorer), opens it in the system's app.
//! The item coming into sight goes out as [`MediaShown`]: a gallery asks its plugin for the full
//! size of a picture the user arrows to (FluxGram part 5).
//!
//! [`ImageView`]: crate::media::image_view::ImageView
//! [`VideoView`]: crate::media::video_view::VideoView

/// The structs, one per file.
mod structs {
    pub(super) mod viewer;
    pub(super) mod viewer_host;
}
/// Methods, trait implementations and viewer controls and opening the popup.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod opening;
    pub(super) mod overlay;
    mod viewer;
    mod viewer_host;
}

pub(crate) use crate::media::api::{MediaItem, MediaShown, VideoItem};
#[cfg(feature = "scenario")]
pub(crate) use implementations::bindings::scenario;
pub(crate) use implementations::bindings::{
    CONTEXT, Dismiss, NextPicture, PreviousPicture, TogglePlay, init,
};
use implementations::opening::open_in_tab;
pub(crate) use implementations::opening::{conversation_picture, set_host, show, show_media};
pub(crate) use implementations::overlay::veil;
use implementations::overlay::{loading_pill, separator};
pub(crate) use structs::viewer::ImagePopup;
pub(crate) use structs::viewer_host::ViewerHost;
