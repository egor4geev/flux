//! What plays with sound across Flux (FluxGram parts 4–5): the voice message or the round video
//! message of a plugin's conversation, wherever its window is — a line in every window's status
//! bar (an icon, who, where it is; a click pauses it or goes on) — and the speed and the volume
//! of voice and round messages, kept for the whole app. The conversation holds the player and
//! draws its bar over the feed; the app keeps only a weak handle to it, so a closed conversation
//! takes its line with it. One conversation plays at a time: another one starting stops it (its
//! bar goes).

/// The structs, one per file.
mod structs {
    pub(super) mod playing;
}
/// Methods, trait implementations and playback controls.
mod implementations {
    pub(super) mod playback;
    mod playing;
    mod playing_source;
    pub(super) mod status_item;
}

pub(crate) use implementations::playback::{
    clear, gain, refresh, set, set_speed, set_volume, speed, volume,
};
pub(crate) use implementations::status_item::status_item;
use structs::playing::Playing;
