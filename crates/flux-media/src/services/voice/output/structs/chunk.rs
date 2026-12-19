/// Samples at the device's rate (one channel) and the stretch of the voice they stand for, in its
/// samples at 48 kHz.
pub(in crate::services::voice::output) struct Chunk {
    pub(in crate::services::voice::output) samples: Vec<f32>,
    pub(in crate::services::voice::output) at: usize,
    pub(in crate::services::voice::output) from: f64,
    pub(in crate::services::voice::output) step: f64,
}
