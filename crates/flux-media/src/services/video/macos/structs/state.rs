use std::time::Duration;

use crate::Playback;

pub(in crate::services::video::macos) struct State {
    pub(in crate::services::video::macos) playback: Playback,
    pub(in crate::services::video::macos) muted: bool,
    pub(in crate::services::video::macos) looped: bool,
    pub(in crate::services::video::macos) speed: f32,
    pub(in crate::services::video::macos) size: Option<(u32, u32)>,
    pub(in crate::services::video::macos) duration: Duration,
    pub(in crate::services::video::macos) frame_interval: Duration,
    pub(in crate::services::video::macos) error: Option<String>,
}
