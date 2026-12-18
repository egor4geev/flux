use crate::services::extract::audio::DecodedAudio;

impl DecodedAudio {
    /// Little-endian 16-bit signed PCM bytes (2 bytes per sample).
    pub fn pcm_le_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.pcm_i16.len() * 2);
        for &sample in &self.pcm_i16 {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }
}
