//! A video in the media viewer (FluxGram part 4, [`crate::media::image_popup`]): played with sound by
//! the system's decoder (`flux-media`), fit into the viewer; under it a player's bar — ▶ / ⏸
//! (space, a click on the picture), where it is and its length, the seek bar (a click or a drag),
//! the volume, the speed, the window's full screen. A GIF plays looped. Frames are asked for at
//! the video's rate only while it plays; dropping the view lets the decoder go.

/// The enums, one per file.
mod enums {
    pub(super) mod shown;
}
/// The structs, one per file.
mod structs {
    pub(super) mod player;
}
/// Methods, trait implementations and playback bar calculations.
mod implementations {
    pub(super) mod playback_bar;
    mod player;
}

use enums::shown::Shown;
use implementations::playback_bar::{clock, share_at};
pub(crate) use structs::player::VideoView;
