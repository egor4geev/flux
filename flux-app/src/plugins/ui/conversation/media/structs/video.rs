use flux_media::video::VideoPlayer;

use crate::plugins::ui::conversation::media::Shown;

/// A video playing in the feed or the panel: a GIF, a round message.
pub(in crate::plugins::ui::conversation::media) struct Video {
    pub(in crate::plugins::ui::conversation::media) player: VideoPlayer,
    /// The last frame, drawn until the next comes.
    pub(in crate::plugins::ui::conversation::media) frame: Option<Shown>,
    pub(in crate::plugins::ui::conversation::media) loud: bool,
}
