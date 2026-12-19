use std::collections::VecDeque;

use crate::services::voice::output::Chunk;

#[derive(Default)]
pub(in crate::services::voice::output) struct Queue {
    pub(in crate::services::voice::output) chunks: VecDeque<Chunk>,
    pub(in crate::services::voice::output) queued: usize,
    pub(in crate::services::voice::output) gain: f32,
    /// The volume the samples go out at now: it glides to the player's in a fade's time.
    pub(in crate::services::voice::output) level: f32,
    /// Fading out to a stop.
    pub(in crate::services::voice::output) stopping: bool,
}
