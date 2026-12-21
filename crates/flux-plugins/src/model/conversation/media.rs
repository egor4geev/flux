//! Conversation playback state, visible media, frame data, sizes and sound navigation.

/// The enums, one per file.
mod enums {
    pub(super) mod shown;
    pub(super) mod want;
}
/// The structs, one per file.
mod structs {
    pub(super) mod now_playing;
    pub(super) mod playing;
    pub(super) mod sightings;
    pub(super) mod video;
    pub(super) mod voice;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod pictures;
    pub(super) mod playback;
    pub(super) mod playing;
    pub(super) mod sightings;
    mod video;
}
pub(crate) use enums::shown::Shown;
pub(crate) use enums::want::Want;
use implementations::pictures::picture;
pub(crate) use implementations::pictures::{ROUND_SIDE, video_size};
pub(crate) use implementations::playback::{
    VOLUME_KNOB, clock, fraction_at, knob_at, next_speed, resample, short_error, sound_parts,
    step_in, who,
};
pub(crate) use implementations::playing::{CROWD, MIN_TICK};
pub(crate) use implementations::sightings::select_players;
pub(crate) use structs::now_playing::NowPlaying;
pub(crate) use structs::playing::{NextFrame, Playing};
pub(crate) use structs::sightings::Sightings;
pub(crate) use structs::video::Video;
pub(crate) use structs::voice::Voice;
