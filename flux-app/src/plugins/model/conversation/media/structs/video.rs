use flux_media::video::VideoPlayer;

use crate::plugins::model::conversation::media::Shown;

/// A video playing in the feed or the panel: a GIF, a round message.
pub(in crate::plugins) struct Video {
    pub(in crate::plugins) player: VideoPlayer,
    /// The last frame, drawn until the next comes.
    pub(in crate::plugins) frame: Option<Shown>,
    pub(in crate::plugins) loud: bool,
}
