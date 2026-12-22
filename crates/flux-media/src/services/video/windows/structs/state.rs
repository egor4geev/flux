use std::time::{Duration, Instant};

use crate::Playback;

pub(in crate::services::video::windows) struct State {
    pub(in crate::services::video::windows) playback: Playback,
    pub(in crate::services::video::windows) muted: bool,
    pub(in crate::services::video::windows) looped: bool,
    pub(in crate::services::video::windows) size: Option<(u32, u32)>,
    pub(in crate::services::video::windows) duration: Duration,
    pub(in crate::services::video::windows) frame_interval: Duration,
    pub(in crate::services::video::windows) error: Option<String>,
    /// A paused video's frame is wanted (it opened, it was moved), until then.
    pub(in crate::services::video::windows) still: Option<Instant>,
    /// A paused video was moved: its frame is taken as it is, without waiting for the engine to
    /// call it new (it may not, until it plays).
    pub(in crate::services::video::windows) seeked: bool,
    /// The player was dropped: its thread shuts the engine down and ends.
    pub(in crate::services::video::windows) closing: bool,
}
