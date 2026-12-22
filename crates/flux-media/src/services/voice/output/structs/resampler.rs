/// From 48 kHz to the device's rate: a cubic (Catmull-Rom) interpolation — speech has little
/// above the device's half rate, so no filter is needed.
pub(crate) struct Resampler {
    /// Input samples per output sample.
    pub(in crate::services::voice::output) step: f64,
    /// The last four input samples (the newest last).
    pub(in crate::services::voice::output) history: [f32; 4],
    /// Where the next output sample falls between `history[1]` and `history[2]`.
    pub(in crate::services::voice::output) phase: f64,
}
