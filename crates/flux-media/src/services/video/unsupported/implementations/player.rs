use std::path::Path;
use std::time::Duration;

use crate::services::video::unsupported::Player;
use crate::services::video::{Frame, VideoOptions};
use crate::{MediaError, Playback};

impl Player {
    pub fn open(path: &Path, options: VideoOptions) -> Result<Self, MediaError> {
        let _ = (path, options);
        Err(MediaError::Unsupported(
            "videos: not on this system yet".into(),
        ))
    }
    pub fn play(&self) -> Result<(), MediaError> {
        match *self {}
    }
    pub fn pause(&self) {
        match *self {}
    }
    pub fn seek(&self, _: Duration) {
        match *self {}
    }
    pub fn set_muted(&self, _: bool) {
        match *self {}
    }
    pub fn muted(&self) -> bool {
        match *self {}
    }
    pub fn set_volume(&self, _: f32) {
        match *self {}
    }
    pub fn set_speed(&self, _: f32) {
        match *self {}
    }
    pub fn set_looped(&self, _: bool) {
        match *self {}
    }
    pub fn position(&self) -> Duration {
        match *self {}
    }
    pub fn duration(&self) -> Duration {
        match *self {}
    }
    pub fn size(&self) -> Option<(u32, u32)> {
        match *self {}
    }
    pub fn state(&self) -> Playback {
        match *self {}
    }
    pub fn error(&self) -> Option<String> {
        match *self {}
    }
    pub fn frame(&self) -> Option<Frame> {
        match *self {}
    }
    pub fn frame_interval(&self) -> Duration {
        match *self {}
    }
    pub fn on_change(&self, _: impl Fn() + Send + Sync + 'static) {
        match *self {}
    }
}
