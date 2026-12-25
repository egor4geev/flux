//! The picture popup: Claude's pictures — a thumbnail clicked in the chat or in the message box —
//! in a window over the app. [`ImageView`] draws the picture, bare
//! ([`crate::image_view::Place::Popup`]): up to the window's edges (a small one keeps its size), with
//! the zoom and the panning of the image tab. The head shows the name, the zoom, the way
//! to the message's other pictures (← / →) with the count, Open in Tab, Save As… and ×; the foot —
//! the size and the format, and for a chat's picture who showed it, when and with what words. Esc or
//! a click beside the window closes it.
//!
//! It is an overlay window of its own kind (`ModalKind::Viewer`), which opens over a dialog too: a
//! plugin's gallery in it.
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
//! [`ImageView`]: crate::image_view::ImageView
//! [`VideoView`]: crate::video_view::VideoView

/// The structs, one per file.
mod structs {
    pub(super) mod viewer;
    pub(super) mod viewer_host;
}
/// Methods, trait implementations and viewer controls and opening the popup.
mod implementations {
    pub(super) mod bindings;
    mod frame;
    pub(super) mod opening;
    pub(super) mod overlay;
    mod viewer;
    mod viewer_host;
}

pub use crate::api::{MediaAbout, MediaItem, MediaShown, VideoItem};
#[cfg(feature = "scenario")]
pub use implementations::bindings::scenario;
pub use implementations::bindings::{
    CONTEXT, Dismiss, NextPicture, PreviousPicture, TogglePlay, init,
};
use implementations::opening::open_in_tab;
pub use implementations::opening::{conversation_picture, set_host, show, show_media};
use implementations::overlay::{loading_pill, separator};
pub use structs::viewer::ImagePopup;
pub use structs::viewer_host::ViewerHost;
