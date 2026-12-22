use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::{
    MF_MEDIA_ENGINE_EVENT, MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE, MF_MEDIA_ENGINE_EVENT_ENDED,
    MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY,
    MF_MEDIA_ENGINE_EVENT_FORMATCHANGE, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA,
    MF_MEDIA_ENGINE_EVENT_SEEKED,
};

use crate::Playback;
use crate::services::video::windows::{Engine, STILL_WAIT, Shared, describe, frame_rate};
use crate::sound::{self, Sound};

impl Shared {
    pub(in crate::services::video::windows) fn engine(&self) -> Option<Engine> {
        self.engine.lock().unwrap().clone()
    }

    /// Pauses a playing one; `false` if it didn't play.
    pub(in crate::services::video::windows) fn pause(&self) -> bool {
        {
            let mut state = self.state.lock().unwrap();
            if state.playback != Playback::Playing {
                return false;
            }
            state.playback = Playback::Paused;
        }
        if let Some(engine) = self.engine() {
            // SAFETY: a plain call on a live engine.
            let _ = unsafe { engine.0.Pause() };
        }
        true
    }

    pub(in crate::services::video::windows) fn changed(&self) {
        let callback = self.on_change.lock().unwrap().clone();
        if let Some(callback) = callback {
            callback();
        }
    }

    /// The engine's news, on its threads.
    pub(in crate::services::video::windows) fn event(
        self: &Arc<Self>,
        event: MF_MEDIA_ENGINE_EVENT,
        code: usize,
        hresult: u32,
    ) {
        match event {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => self.loaded(true),
            MF_MEDIA_ENGINE_EVENT_FORMATCHANGE | MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE => {
                self.loaded(false)
            }
            // A paused video's frame there is to show: the first one, the one a seek went to.
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY | MF_MEDIA_ENGINE_EVENT_SEEKED => {
                let mut state = self.state.lock().unwrap();
                if state.playback != Playback::Playing {
                    state.still = Some(Instant::now() + STILL_WAIT);
                    state.seeked |= event == MF_MEDIA_ENGINE_EVENT_SEEKED;
                    drop(state);
                    self.wake.notify_all();
                }
            }
            MF_MEDIA_ENGINE_EVENT_ENDED => self.ended(),
            MF_MEDIA_ENGINE_EVENT_ERROR => self.failed(describe(code, hresult)),
            _ => {}
        }
    }

    /// The file's header is read (`metadata`), or the picture's size or the length changed:
    /// the size, the length, the frame rate — or no video in the file.
    fn loaded(self: &Arc<Self>, metadata: bool) {
        let Some(engine) = self.engine() else {
            return;
        };
        let (mut width, mut height) = (0u32, 0u32);
        // SAFETY: plain calls on a live engine.
        let (sized, video, duration) = unsafe {
            let sized = engine
                .0
                .GetNativeVideoSize(Some(&mut width), Some(&mut height))
                .is_ok();
            (sized, engine.0.HasVideo().as_bool(), engine.0.GetDuration())
        };
        if metadata && !video {
            self.failed("no video in the file".into());
            return;
        }
        let rate = metadata.then(|| frame_rate(&engine.0)).flatten();
        {
            let mut state = self.state.lock().unwrap();
            if sized && width > 0 && height > 0 {
                state.size = Some((width, height));
            }
            if duration.is_finite() && duration > 0.0 {
                state.duration = Duration::from_secs_f64(duration);
            }
            if let Some(rate) = rate {
                state.frame_interval = Duration::from_secs_f64(1.0 / rate.min(120.0));
            }
            // A paused one shows its first frame.
            if metadata && state.playback != Playback::Playing {
                state.still = Some(Instant::now() + STILL_WAIT);
            }
        }
        self.wake.notify_all();
        self.changed();
    }

    /// Played to the end — a looped one doesn't end: the engine starts it again.
    fn ended(self: &Arc<Self>) {
        let muted = {
            let mut state = self.state.lock().unwrap();
            if state.playback != Playback::Playing || state.looped {
                return;
            }
            state.playback = Playback::Ended;
            state.muted
        };
        if !muted {
            let sound: Arc<dyn Sound> = self.clone();
            sound::release(&sound);
        }
        self.changed();
    }

    pub(in crate::services::video::windows) fn failed(self: &Arc<Self>, error: String) {
        let was_playing = {
            let mut state = self.state.lock().unwrap();
            state.error = Some(error);
            state.still = None;
            let was_playing = state.playback == Playback::Playing;
            state.playback = Playback::Paused;
            was_playing
        };
        if let Some(engine) = self.engine() {
            // SAFETY: a plain call on a live engine.
            let _ = unsafe { engine.0.Pause() };
        }
        if was_playing {
            let sound: Arc<dyn Sound> = self.clone();
            sound::release(&sound);
        }
        self.changed();
    }
}

impl Sound for Shared {
    fn pause_for_another(&self) {
        if self.pause() {
            self.changed();
        }
    }
}
