use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::services::voice::output;
use crate::services::voice::player::{Control, Shared, VoicePlayer};
use crate::services::voice::source::{self, RATE};
use crate::sound::{self, Sound};
use crate::{MediaError, Playback};

/// The speeds the speed button goes round.
pub const SPEEDS: [f32; 3] = [1.0, 1.5, 2.0];

impl VoicePlayer {
    /// Opens an OGG/Opus file: reads its headers and its length; nothing plays yet.
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        let info = source::probe(path)?;
        Ok(VoicePlayer {
            shared: Arc::new(Shared {
                path: path.to_path_buf(),
                info,
                control: Mutex::new(Control {
                    state: Playback::Paused,
                    speed: 1.0,
                    volume: 1.0,
                    position: 0.0,
                    run: 0,
                    device: None,
                    seek: None,
                }),
                wake: Condvar::new(),
                on_change: Mutex::new(None),
            }),
        })
    }

    /// Plays from where it is (from the start once it ended): opens the sound device and takes
    /// the sound — whatever else played with sound pauses.
    pub fn play(&self) -> Result<(), MediaError> {
        output::available()?;
        {
            let mut control = self.shared.control.lock().unwrap();
            if control.state == Playback::Playing {
                return Ok(());
            }
            if control.state == Playback::Ended {
                control.position = 0.0;
            }
            control.state = Playback::Playing;
            control.run += 1;
            control.seek = None;
            let (run, start) = (control.run, control.position);
            let shared = self.shared.clone();
            std::thread::Builder::new()
                .name("voice".into())
                .spawn(move || shared.play(run, start))?;
        }
        sound::take(&self.sound());
        Ok(())
    }

    /// Pauses where it is; the sound device closes.
    pub fn pause(&self) {
        if self.shared.pause() {
            sound::release(&self.sound());
        }
    }

    /// Goes to `to` (clamped to the length), playing or not.
    pub fn seek(&self, to: Duration) {
        let to = (to.as_secs_f64() * RATE as f64).min(self.shared.info.length() as f64);
        let mut control = self.shared.control.lock().unwrap();
        match control.state {
            Playback::Playing => {
                control.seek = Some(to);
                drop(control);
                self.shared.wake.notify_all();
            }
            Playback::Paused | Playback::Ended => {
                control.state = Playback::Paused;
                control.position = to;
            }
        }
    }

    /// 1.0 — as recorded; 1.5, 2.0 — faster at the same pitch (0.5–3.0 work).
    pub fn set_speed(&self, speed: f32) {
        self.shared.control.lock().unwrap().speed = speed.clamp(0.5, 3.0);
        self.shared.wake.notify_all();
    }

    pub fn speed(&self) -> f32 {
        self.shared.control.lock().unwrap().speed
    }

    /// 0.0 (silent) – 1.0 (as recorded), the samples' scale: playing, the sound glides to it.
    pub fn set_volume(&self, volume: f32) {
        let mut control = self.shared.control.lock().unwrap();
        control.volume = volume.clamp(0.0, 1.0);
        if let Some(device) = &control.device {
            device.set_volume(control.volume);
        }
    }

    pub fn volume(&self) -> f32 {
        self.shared.control.lock().unwrap().volume
    }

    /// Where it is, at the speed's scale: 0:12 of 0:42 whatever the speed.
    pub fn position(&self) -> Duration {
        let samples = self.shared.control.lock().unwrap().position();
        Duration::from_secs_f64(samples.max(0.0) / RATE as f64).min(self.duration())
    }

    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.shared.info.length() as f64 / RATE as f64)
    }

    pub fn state(&self) -> Playback {
        self.shared.control.lock().unwrap().state
    }

    /// Called on another thread when the state changes by itself: the end, another sound took
    /// over (on the thread that started the other sound), the device went away. The app repaints
    /// and plays the next voice message.
    pub fn on_change(&self, callback: impl Fn() + Send + Sync + 'static) {
        *self.shared.on_change.lock().unwrap() = Some(Arc::new(callback));
    }

    fn sound(&self) -> Arc<dyn Sound> {
        self.shared.clone()
    }
}

impl Drop for VoicePlayer {
    fn drop(&mut self) {
        self.pause();
    }
}
