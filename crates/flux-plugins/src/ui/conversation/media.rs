//! The media of a conversation (API 0.5, FluxGram part 4): voice messages, videos (a GIF, a round
//! message, a video), animated stickers, played by `flux-media`.
//!
//! - A voice message: ▶ / ⏸ in an accent circle (a ring of the download around it, × while it
//!   downloads), the waveform from the message's data (the played part in the accent; a click or
//!   a drag seeks, playing or not), where it is and its length; an accent dot while `unheard`.
//!   ▶ on one not downloaded asks the plugin (`part-clicked`) and plays it when the message is
//!   put again with its file. Its first play since it was put goes to the plugin as
//!   `media-played`.
//! - What plays with sound — a voice message or a round one clicked — has the bar over the feed
//!   (part 5), the one place of its controls: ⏮ ⏸/▶ ⏭ (the voice and round messages of the feed
//!   before and after it), who and what it is, where it is of its length and a thin line of
//!   progress along the bar's bottom, the speed (1× → 1.5× → 2×) and the volume (a slider under
//!   its icon) — both kept for the whole app ([`crate::media::now_playing`]) — and × that stops it; a
//!   click on the text reveals the message. It stays while paused; at the end the next voice or
//!   round message below plays, and the bar goes after the last one. The status bar's line
//!   follows the same state. One conversation plays at a time: another one starting takes the
//!   bar.
//! - A GIF and a round message with `autoplay`: play by themselves, looped, without sound, while
//!   on screen in the active window — `MAX_VIDEOS` at a time, the others show their poster. A
//!   round one clicked plays with sound from the start, larger, with a ring of progress; a click
//!   again pauses it; at its end, or when another sound takes over, it is back to the small loop.
//!   A video: its poster with ▶ and the length; a click opens the media viewer
//!   ([`crate::media::image_popup`]) among the feed's pictures and videos.
//! - An animated sticker (`image-spec.animation`, an FXA file): played from its frames, the next
//!   one read and decompressed off the window's thread (the first one as it opens: no frame without
//!   it); only on screen, `MAX_ANIMATIONS` at a time, the others on their picture; frozen on
//!   their frame out of sight (another tab, an inactive window); once or looped as its spec says. The panel's items are drawn the same way by their keys
//!   ([`Media::render_animation`], [`Media::render_gif`]).
//!
//! The players live in [`Media`], by key (`<message>/<part>`, a panel item's key): each media
//! element records, as it is laid out, whether it is on screen (within the area it is clipped
//! to); the next frame starts the players of those in sight and drops the others (a video lets
//! its decoder go). Frames are asked for by one timer at the rate of what plays — a video's,
//! an animation's, a few times a second for a voice message — only while something plays: an
//! idle feed draws nothing.

/// The structs, one per file.
mod structs {
    pub(super) mod media_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod controls;
    mod conversation;
    mod media_state;
    pub(super) mod now_playing;
    mod playing_bar;
    mod video;
    pub(super) mod voice;
}
pub(crate) use crate::model::conversation::media::NowPlaying;
pub(super) use crate::model::conversation::media::ROUND_SIDE;
use implementations::controls::{draw_frame, pause_glyph, play_glyph, ring, speed_pill};
use implementations::now_playing::set_now_playing;
pub(super) use implementations::voice::VOICE_WIDTH;
pub(super) use structs::media_state::Media;
