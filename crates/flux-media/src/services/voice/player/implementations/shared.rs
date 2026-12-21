use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::model::stretch::Stretch;
use crate::services::voice::output::{Output, Resampler};
use crate::services::voice::player::{Shared, Stop};
use crate::services::voice::source::{RATE, Source};
use crate::sound::{self, Sound};
use crate::{MediaError, Playback};

/// How far ahead of the device the sound is decoded.
const AHEAD: Duration = Duration::from_millis(150);

/// How often the playing thread tops the queue up.
const TOP_UP: Duration = Duration::from_millis(40);

impl Shared {
    /// Pauses a playing one; `false` if it didn't play.
    pub(in crate::services::voice::player) fn pause(&self) -> bool {
        let mut control = self.control.lock().unwrap();
        if control.state != Playback::Playing {
            return false;
        }
        control.position = control.position();
        control.state = Playback::Paused;
        control.device = None;
        control.seek = None;
        control.run += 1;
        drop(control);
        self.wake.notify_all();
        true
    }

    fn changed(&self) {
        let callback = self.on_change.lock().unwrap().clone();
        if let Some(callback) = callback {
            callback();
        }
    }

    /// The playing thread: from `start` until told to stop, the end or a failure.
    pub(in crate::services::voice::player) fn play(self: Arc<Self>, run: u64, start: f64) {
        let stop = self.run(run, start);
        let mut control = self.control.lock().unwrap();
        if control.run != run {
            return;
        }
        // It stopped by itself.
        let position = control.position();
        control.state = match stop {
            Ok(Stop::Ended) => Playback::Ended,
            _ => Playback::Paused,
        };
        control.position = match stop {
            Ok(Stop::Ended) => self.info.length() as f64,
            _ => position,
        };
        control.device = None;
        control.seek = None;
        control.run += 1;
        drop(control);
        if let Err(error) = stop {
            eprintln!("flux-media: a voice message stopped: {error}");
        }
        let sound: Arc<dyn Sound> = self.clone();
        sound::release(&sound);
        self.changed();
    }

    fn run(&self, run: u64, start: f64) -> Result<Stop, MediaError> {
        let mut source = Source::open(&self.path, self.info)?;
        source.seek(start as u64)?;
        let volume = self.control.lock().unwrap().volume;
        let output = Output::open(start, volume)?;
        let mut resampler = Resampler::new(RATE as u32, output.rate);
        let ahead = (AHEAD.as_secs_f64() * f64::from(output.rate)) as usize;
        let mut stretch = Stretch::new(self.control.lock().unwrap().speed);
        // The voice's sample the stretch's input starts at.
        let mut offset = start;
        let mut decoded = Vec::new();
        let mut finished = false;
        let mut started = false;
        {
            let mut control = self.control.lock().unwrap();
            if control.run != run {
                return Ok(Stop::Told);
            }
            // The volume may have changed while the device opened.
            output.shared.set_volume(control.volume);
            control.device = Some(output.shared.clone());
        }
        let stop = loop {
            let (speed, seek) = {
                let mut control = self.control.lock().unwrap();
                if control.run != run {
                    break Stop::Told;
                }
                (control.speed, control.seek.take())
            };
            if let Some(to) = seek {
                source.seek(to as u64)?;
                stretch = Stretch::new(speed);
                offset = to;
                finished = false;
                if let Some(resampler) = &mut resampler {
                    resampler.reset();
                }
                output.shared.clear(to);
            }
            stretch.set_speed(speed);
            if output.shared.failed() {
                return Err(MediaError::Device("the sound output went away".into()));
            }
            let mut all_out = false;
            while output.shared.queued() < ahead {
                if let Some(piece) = stretch.pull() {
                    let samples = match &mut resampler {
                        Some(resampler) => resampler.process(&piece.samples),
                        None => piece.samples,
                    };
                    output
                        .shared
                        .push(samples, offset + piece.from, offset + piece.to);
                } else if finished {
                    all_out = true;
                    break;
                } else {
                    decoded.clear();
                    if source.decode(&mut decoded)? {
                        stretch.push(&decoded);
                    } else {
                        finished = true;
                        stretch.finish();
                    }
                }
            }
            if !started {
                output.start()?;
                started = true;
            }
            if all_out && output.shared.starved() {
                break Stop::Ended;
            }
            let control = self.control.lock().unwrap();
            if control.run != run {
                break Stop::Told;
            }
            let _ = self.wake.wait_timeout(control, TOP_UP).unwrap();
        };
        // Fade out (at most 50 ms), then the device closes.
        output.shared.stop();
        let fading = Instant::now();
        while !output.shared.stopped() && fading.elapsed() < Duration::from_millis(50) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(stop)
    }
}

impl Sound for Shared {
    fn pause_for_another(&self) {
        if self.pause() {
            self.changed();
        }
    }
}
