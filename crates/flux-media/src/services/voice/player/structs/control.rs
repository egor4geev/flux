use std::sync::Arc;

use crate::Playback;
use crate::services::voice::output;

pub(in crate::services::voice::player) struct Control {
    pub(in crate::services::voice::player) state: Playback,
    pub(in crate::services::voice::player) speed: f32,
    /// 0.0–1.0, the samples' scale.
    pub(in crate::services::voice::player) volume: f32,
    /// Where it is, in the voice's samples at 48 kHz, while nothing plays it.
    pub(in crate::services::voice::player) position: f64,
    /// The playing thread's number: a newer one (or none playing) tells it to stop.
    pub(in crate::services::voice::player) run: u64,
    /// The device's side of the playing thread: where it plays now.
    pub(in crate::services::voice::player) device: Option<Arc<output::Shared>>,
    /// A seek the playing thread hasn't taken yet.
    pub(in crate::services::voice::player) seek: Option<f64>,
}
