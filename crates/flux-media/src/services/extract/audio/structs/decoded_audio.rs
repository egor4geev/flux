/// Decoded mono 16 kHz signed 16-bit PCM audio.
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub pcm_i16: Vec<i16>,
    pub sample_rate: u32,
    pub duration_ms: u32,
}
