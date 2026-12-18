use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::services::video::windows::{Player, Shared, State, run};
use crate::services::video::{Frame, VideoOptions};
use crate::sound::{self, Sound};
use crate::{MediaError, Playback};

/// How long a paused video's frame is waited for after it opened or after a seek.
pub(in crate::services::video::windows) const STILL_WAIT: Duration = Duration::from_secs(3);

impl Player {
    pub fn open(path: &Path, options: VideoOptions) -> Result<Self, MediaError> {
        if !path.is_file() {
            return Err(MediaError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{} not found", path.display()),
            )));
        }
        let shared = Arc::new(Shared {
            engine: Mutex::new(None),
            state: Mutex::new(State {
                playback: Playback::Paused,
                muted: options.muted,
                looped: options.looped,
                size: None,
                duration: Duration::ZERO,
                frame_interval: Duration::from_millis(33),
                error: None,
                still: None,
                seeked: false,
                closing: false,
            }),
            wake: Condvar::new(),
            frame: Mutex::new(None),
            on_change: Mutex::new(None),
        });
        // The thread makes the engine in its apartment and says how it went.
        let (ready, made) = mpsc::sync_channel(1);
        let thread_shared = shared.clone();
        let path = path.to_path_buf();
        std::thread::Builder::new()
            .name("flux-video".into())
            .spawn(move || run(thread_shared, path, options, ready))
            .map_err(|error| MediaError::Unsupported(format!("a video's thread: {error}")))?;
        match made.recv() {
            Ok(Ok(())) => Ok(Player { shared }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(MediaError::Unsupported("a video's thread ended".into())),
        }
    }

    pub fn play(&self) -> Result<(), MediaError> {
        let (from_start, muted) = {
            let mut state = self.shared.state.lock().unwrap();
            if let Some(error) = &state.error {
                return Err(MediaError::Format(error.clone()));
            }
            if state.playback == Playback::Playing {
                return Ok(());
            }
            let from_start = state.playback == Playback::Ended;
            state.playback = Playback::Playing;
            state.still = None;
            (from_start, state.muted)
        };
        if let Some(engine) = self.shared.engine() {
            // SAFETY: plain calls on a live engine.
            let played = unsafe {
                if from_start {
                    let _ = engine.0.SetCurrentTime(0.0);
                }
                engine.0.Play()
            };
            if let Err(error) = played {
                self.shared.state.lock().unwrap().playback = Playback::Paused;
                return Err(MediaError::Unsupported(format!(
                    "the video can't play: {error}"
                )));
            }
        }
        self.shared.wake.notify_all();
        if !muted {
            sound::take(&self.sound());
        }
        Ok(())
    }

    pub fn pause(&self) {
        if self.shared.pause() {
            sound::release(&self.sound());
        }
    }

    pub fn seek(&self, to: Duration) {
        let to = {
            let mut state = self.shared.state.lock().unwrap();
            if state.playback == Playback::Ended {
                state.playback = Playback::Paused;
            }
            if state.playback == Playback::Paused {
                state.still = Some(Instant::now() + STILL_WAIT);
            }
            if state.duration.is_zero() {
                to
            } else {
                to.min(state.duration)
            }
        };
        if let Some(engine) = self.shared.engine() {
            // SAFETY: a plain call on a live engine.
            let _ = unsafe { engine.0.SetCurrentTime(to.as_secs_f64()) };
        }
        self.shared.wake.notify_all();
    }

    pub fn set_muted(&self, muted: bool) {
        let playing = {
            let mut state = self.shared.state.lock().unwrap();
            state.muted = muted;
            state.playback == Playback::Playing
        };
        if let Some(engine) = self.shared.engine() {
            // SAFETY: a plain call on a live engine.
            let _ = unsafe { engine.0.SetMuted(muted) };
        }
        if playing {
            if muted {
                sound::release(&self.sound());
            } else {
                sound::take(&self.sound());
            }
        }
    }

    pub fn muted(&self) -> bool {
        self.shared.state.lock().unwrap().muted
    }

    pub fn set_volume(&self, volume: f32) {
        if let Some(engine) = self.shared.engine() {
            // SAFETY: a plain call on a live engine.
            let _ = unsafe { engine.0.SetVolume(f64::from(volume.clamp(0.0, 1.0))) };
        }
    }

    pub fn set_speed(&self, speed: f32) {
        let speed = f64::from(speed.clamp(0.5, 2.0));
        if let Some(engine) = self.shared.engine() {
            // SAFETY: plain calls on a live engine. The default rate is the one a new load
            // starts at; the rate is kept while paused.
            unsafe {
                let _ = engine.0.SetDefaultPlaybackRate(speed);
                let _ = engine.0.SetPlaybackRate(speed);
            }
        }
    }

    pub fn set_looped(&self, looped: bool) {
        self.shared.state.lock().unwrap().looped = looped;
        if let Some(engine) = self.shared.engine() {
            // SAFETY: a plain call on a live engine.
            let _ = unsafe { engine.0.SetLoop(looped) };
        }
    }

    pub fn position(&self) -> Duration {
        let (ended, duration) = {
            let state = self.shared.state.lock().unwrap();
            (state.playback == Playback::Ended, state.duration)
        };
        if ended {
            return duration;
        }
        let seconds = self
            .shared
            .engine()
            // SAFETY: a plain call on a live engine.
            .map_or(0.0, |engine| unsafe { engine.0.GetCurrentTime() });
        let position = if seconds.is_finite() && seconds > 0.0 {
            Duration::from_secs_f64(seconds)
        } else {
            Duration::ZERO
        };
        if duration.is_zero() {
            position
        } else {
            position.min(duration)
        }
    }

    pub fn duration(&self) -> Duration {
        self.shared.state.lock().unwrap().duration
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        self.shared.state.lock().unwrap().size
    }

    pub fn state(&self) -> Playback {
        self.shared.state.lock().unwrap().playback
    }

    pub fn error(&self) -> Option<String> {
        self.shared.state.lock().unwrap().error.clone()
    }

    pub fn frame(&self) -> Option<Frame> {
        self.shared.frame.lock().unwrap().take()
    }

    pub fn frame_interval(&self) -> Duration {
        self.shared.state.lock().unwrap().frame_interval
    }

    pub fn on_change(&self, callback: impl Fn() + Send + Sync + 'static) {
        *self.shared.on_change.lock().unwrap() = Some(Arc::new(callback));
    }

    fn sound(&self) -> Arc<dyn Sound> {
        self.shared.clone()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.pause();
        // The thread shuts the engine down on its way out — not waited for here: the app's
        // thread drops the players of videos scrolled away.
        self.shared.state.lock().unwrap().closing = true;
        self.shared.wake.notify_all();
    }
}
