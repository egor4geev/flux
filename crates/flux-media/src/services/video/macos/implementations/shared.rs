use std::sync::Arc;
use std::time::Duration;

use objc2_av_foundation::{AVMediaTypeVideo, AVURLAsset};

use crate::Playback;
use crate::services::video::macos::{Av, Shared, run_on_main, zero};
use crate::sound::{self, Sound};

impl Shared {
    /// Runs `work` with AVFoundation's objects on the main thread: now if this is it, else soon.
    pub(in crate::services::video::macos) fn main(&self, work: impl FnOnce(&Av) + Send + 'static) {
        let Some(av) = self.av.lock().unwrap().clone() else {
            return;
        };
        run_on_main(move || work(&av));
    }

    /// Pauses a playing one; `false` if it didn't play.
    pub(in crate::services::video::macos) fn pause(&self) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.playback != Playback::Playing {
            return false;
        }
        state.playback = Playback::Paused;
        drop(state);
        self.main(|av| unsafe { av.player.pause() });
        true
    }

    fn changed(&self) {
        let callback = self.on_change.lock().unwrap().clone();
        if let Some(callback) = callback {
            callback();
        }
    }

    /// The item played to its end (on the main thread): from the start again if looped.
    pub(in crate::services::video::macos) fn ended(self: &Arc<Self>) {
        let mut state = self.state.lock().unwrap();
        if state.playback != Playback::Playing {
            return;
        }
        if state.looped {
            drop(state);
            self.main(|av| unsafe { av.player.seekToTime(zero()) });
            return;
        }
        state.playback = Playback::Ended;
        let muted = state.muted;
        drop(state);
        if !muted {
            let sound: Arc<dyn Sound> = self.clone();
            sound::release(&sound);
        }
        self.changed();
    }

    pub(in crate::services::video::macos) fn failed(self: &Arc<Self>, error: String) {
        let mut state = self.state.lock().unwrap();
        state.error = Some(error);
        let was_playing = state.playback == Playback::Playing;
        state.playback = Playback::Paused;
        drop(state);
        if was_playing {
            let sound: Arc<dyn Sound> = self.clone();
            sound::release(&sound);
        }
        self.changed();
    }

    /// The tracks are read (on AVFoundation's thread): the picture's size as shown, the length,
    /// the frame rate — or no video in the file.
    pub(in crate::services::video::macos) fn loaded(self: &Arc<Self>, asset: &AVURLAsset) {
        // SAFETY: the asset's values are loaded; reading them doesn't block.
        let found = unsafe {
            let duration = asset.duration().seconds();
            #[allow(deprecated)]
            let tracks = AVMediaTypeVideo.map(|video| asset.tracksWithMediaType(video));
            tracks.and_then(|tracks| tracks.firstObject()).map(|track| {
                let natural = track.naturalSize();
                let transform = track.preferredTransform();
                // The rotation of a phone's video: the size the transform turns it to.
                let width = (natural.width * transform.a + natural.height * transform.c).abs();
                let height = (natural.width * transform.b + natural.height * transform.d).abs();
                let rate = track.nominalFrameRate();
                (width, height, rate, duration)
            })
        };
        match found {
            Some((width, height, rate, duration)) if width >= 1.0 && height >= 1.0 => {
                let mut state = self.state.lock().unwrap();
                state.size = Some((width.round() as u32, height.round() as u32));
                if duration.is_finite() && duration > 0.0 {
                    state.duration = Duration::from_secs_f64(duration);
                }
                if rate.is_finite() && rate >= 1.0 {
                    state.frame_interval =
                        Duration::from_secs_f64(1.0 / f64::from(rate.min(120.0)));
                }
                drop(state);
                self.changed();
            }
            _ => self.failed("no video in the file".into()),
        }
    }
}

impl Sound for Shared {
    fn pause_for_another(&self) {
        if self.pause() {
            self.changed();
        }
    }
}
