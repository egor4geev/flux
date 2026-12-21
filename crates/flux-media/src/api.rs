//! The crate's vocabulary: where a player is and why a file can't be played, how a video starts,
//! what frame extraction hands back, and the sound every player shares.

/// The enums, one per file.
mod enums {
    pub(super) mod media_error;
    pub(super) mod playback;
}
/// The structs, one per file.
mod structs {
    pub(super) mod prepared_image;
    pub(super) mod storyboard;
    pub(super) mod video_options;
}
/// The traits, one per file.
mod traits {
    pub(super) mod sound;
}
/// The trait impls of the types above: one file per type, named as the type's file.
mod implementations {
    mod media_error;
}

pub use enums::media_error::MediaError;
pub use enums::playback::Playback;
pub use structs::prepared_image::PreparedImage;
pub use structs::storyboard::Storyboard;
pub use structs::video_options::VideoOptions;
pub use traits::sound::Sound;
