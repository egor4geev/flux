use std::path::Path;
use std::time::Duration;

use crate::api::VideoOptions;
#[cfg(target_os = "macos")]
use crate::services::video::macos as backend;
use crate::services::video::player::{Frame, VideoPlayer};
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use crate::services::video::unsupported as backend;
#[cfg(target_os = "windows")]
use crate::services::video::windows as backend;
use crate::{MediaError, Playback};

impl VideoPlayer {
    /// Opens an MP4 (H.264, HEVC): nothing plays yet; the first frame comes soon after. The size
    /// and the length come a moment later (`on_change`).
    pub fn open(path: &Path, options: VideoOptions) -> Result<Self, MediaError> {
        backend::Player::open(path, options).map(|inner| VideoPlayer { inner })
    }

    /// Plays from where it is (from the start once it ended); unmuted, it takes the sound.
    pub fn play(&self) -> Result<(), MediaError> {
        self.inner.play()
    }

    pub fn pause(&self) {
        self.inner.pause()
    }

    /// Goes to `to` (clamped to the length), playing or not; the frame there comes next.
    pub fn seek(&self, to: Duration) {
        self.inner.seek(to)
    }

    /// Unmuting a playing video takes the sound.
    pub fn set_muted(&self, muted: bool) {
        self.inner.set_muted(muted)
    }

    pub fn muted(&self) -> bool {
        self.inner.muted()
    }

    /// 0.0–1.0.
    pub fn set_volume(&self, volume: f32) {
        self.inner.set_volume(volume)
    }

    /// 0.5–2.0; the system keeps the pitch.
    pub fn set_speed(&self, speed: f32) {
        self.inner.set_speed(speed)
    }

    pub fn set_looped(&self, looped: bool) {
        self.inner.set_looped(looped)
    }

    pub fn position(&self) -> Duration {
        self.inner.position()
    }

    /// The length; zero until the file's header is read.
    pub fn duration(&self) -> Duration {
        self.inner.duration()
    }

    /// The picture's size in pixels as shown (its rotation applied), once known.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.inner.size()
    }

    pub fn state(&self) -> Playback {
        self.inner.state()
    }

    /// Why it can't be played, once that is known (a broken file, no video in it, a failure
    /// while playing): `on_change` tells of it, the state is `Paused`, `play` fails.
    pub fn error(&self) -> Option<String> {
        self.inner.error()
    }

    /// The frame to show now: a new one since the last call, else `None` — the last one stays on
    /// screen. Cheap: the app calls it at the video's rate ([`Self::frame_interval`]) while the
    /// video is on screen. A paused video gives the frame where it stands once, after `open`
    /// and after a `seek`.
    pub fn frame(&self) -> Option<Frame> {
        self.inner.frame()
    }

    /// How often a new frame comes (the video's frame rate, once known; 33 ms before): the app
    /// asks for frames at this rate while it plays.
    pub fn frame_interval(&self) -> Duration {
        self.inner.frame_interval()
    }

    /// Called on another thread (macOS: the main queue or AVFoundation's thread) when the state
    /// changes by itself: the size and the length are known, the end, another sound took over, a
    /// failure.
    pub fn on_change(&self, callback: impl Fn() + Send + Sync + 'static) {
        self.inner.on_change(callback)
    }
}
