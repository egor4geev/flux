use std::sync::atomic::Ordering;

use crate::services::voice::output::{Chunk, Shared};

/// A fade in or out: 5 ms at 48 kHz.
const FADE: f32 = 240.0;

impl Shared {
    pub fn position(&self) -> f64 {
        f64::from_bits(self.position.load(Ordering::Relaxed))
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub fn starved(&self) -> bool {
        self.starved.load(Ordering::Acquire)
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    /// The device's samples queued, not yet played.
    pub fn queued(&self) -> usize {
        self.queue.lock().unwrap().queued
    }

    pub fn push(&self, samples: Vec<f32>, from: f64, to: f64) {
        if samples.is_empty() {
            return;
        }
        let step = (to - from) / samples.len() as f64;
        let mut queue = self.queue.lock().unwrap();
        queue.queued += samples.len();
        queue.chunks.push_back(Chunk {
            samples,
            at: 0,
            from,
            step,
        });
        self.starved.store(false, Ordering::Release);
    }

    /// Drops what is queued (a seek): the sound fades in again from what comes next.
    pub fn clear(&self, position: f64) {
        let mut queue = self.queue.lock().unwrap();
        queue.chunks.clear();
        queue.queued = 0;
        queue.gain = 0.0;
        self.position.store(position.to_bits(), Ordering::Relaxed);
    }

    /// The volume from now on, 0.0–1.0: the sound glides to it.
    pub fn set_volume(&self, volume: f32) {
        self.volume
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    /// Fades out; `stopped` says when it is silent.
    pub fn stop(&self) {
        self.queue.lock().unwrap().stopping = true;
    }

    /// The device's callback: the next `frames` of one channel.
    pub(in crate::services::voice::output) fn fill(&self, mut write: impl FnMut(f32) -> bool) {
        let Ok(mut queue) = self.queue.try_lock() else {
            // The player's thread has the queue for a moment: a few samples of silence.
            return;
        };
        let queue = &mut *queue;
        let volume = f32::from_bits(self.volume.load(Ordering::Relaxed));
        let mut position = None;
        loop {
            let target = if queue.stopping { 0.0 } else { 1.0 };
            let Some(chunk) = queue.chunks.front_mut() else {
                break;
            };
            if queue.stopping && queue.gain <= 0.0 {
                break;
            }
            let sample = chunk.samples[chunk.at];
            position = Some(chunk.from + chunk.at as f64 * chunk.step);
            chunk.at += 1;
            queue.queued -= 1;
            if chunk.at == chunk.samples.len() {
                position = Some(chunk.from + chunk.at as f64 * chunk.step);
                queue.chunks.pop_front();
            }
            queue.gain = if target > queue.gain {
                (queue.gain + 1.0 / FADE).min(1.0)
            } else {
                (queue.gain - 1.0 / FADE).max(0.0)
            };
            queue.level = if volume > queue.level {
                (queue.level + 1.0 / FADE).min(volume)
            } else {
                (queue.level - 1.0 / FADE).max(volume)
            };
            if !write(sample * queue.gain * queue.level) {
                break;
            }
        }
        if let Some(position) = position {
            self.position.store(position.to_bits(), Ordering::Relaxed);
        }
        if queue.stopping && (queue.gain <= 0.0 || queue.chunks.is_empty()) {
            self.stopped.store(true, Ordering::Release);
        } else if queue.chunks.is_empty() {
            self.starved.store(true, Ordering::Release);
        }
    }
}
