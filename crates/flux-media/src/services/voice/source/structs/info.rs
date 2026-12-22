/// What the headers say.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Info {
    pub(in crate::services::voice::source) serial: u32,
    pub(in crate::services::voice::source) pre_skip: u64,
    /// The output gain, Q7.8 dB.
    pub(in crate::services::voice::source) gain: i16,
    /// The granule position of the sound's end: `pre_skip` plus its samples.
    pub(in crate::services::voice::source) end: u64,
}
