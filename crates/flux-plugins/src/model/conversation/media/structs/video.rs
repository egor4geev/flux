use flux_media::video::VideoPlayer;

use crate::model::conversation::media::Shown;

/// A video playing in the feed or the panel: a GIF, a round message.
pub(crate) struct Video {
    pub(crate) player: VideoPlayer,
    /// The last frame, drawn until the next comes.
    pub(crate) frame: Option<Shown>,
    pub(crate) loud: bool,
}
