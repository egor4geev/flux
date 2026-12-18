use std::fs::File;
use std::io::{BufReader, SeekFrom};
use std::path::Path;

use ogg::reading::PacketReader;
use opus::{Channels, Decoder};

use crate::MediaError;
use crate::services::voice::source::{Info, Source};

pub(crate) const RATE: u64 = 48_000;

/// Decoded before a seek's place and dropped: 80 ms.
const PRE_ROLL: u64 = 3_840;

/// The longest Opus packet: 120 ms.
const MAX_PACKET: usize = 5_760;

impl Source {
    pub fn open(path: &Path, info: Info) -> Result<Self, MediaError> {
        let mut decoder = Decoder::new(RATE as u32, Channels::Mono)
            .map_err(|error| MediaError::Format(format!("Opus: {error}")))?;
        if info.gain != 0 {
            let _ = decoder.set_gain(i32::from(info.gain));
        }
        let mut source = Source {
            reader: PacketReader::new(BufReader::new(File::open(path)?)),
            decoder,
            info,
            granule: 0,
            keep_from: 0,
            pending: None,
            buffer: vec![0.0; MAX_PACKET],
        };
        source.seek(0)?;
        Ok(source)
    }

    /// The next sound comes from `sample` (of the sound, the pre-skip not counted).
    pub fn seek(&mut self, sample: u64) -> Result<(), MediaError> {
        self.reader
            .seek_bytes(SeekFrom::Start(0))
            .map_err(|error| MediaError::Format(format!("OGG: {error}")))?;
        // The two headers.
        for _ in 0..2 {
            self.next_packet()?;
        }
        let target = (sample + self.info.pre_skip).min(self.info.end);
        let start = target.saturating_sub(PRE_ROLL);
        self.granule = 0;
        self.keep_from = target;
        self.pending = None;
        let _ = self.decoder.reset_state();
        // Packets that end before the pre-roll aren't decoded.
        while let Some(packet) = self.next_packet()? {
            let samples = opus::packet::get_nb_samples(&packet, RATE as u32).unwrap_or(0) as u64;
            if self.granule + samples > start {
                self.pending = Some(packet);
                break;
            }
            self.granule += samples;
        }
        Ok(())
    }

    fn next_packet(&mut self) -> Result<Option<Vec<u8>>, MediaError> {
        loop {
            match self.reader.read_packet() {
                Ok(Some(packet)) if packet.stream_serial() == self.info.serial => {
                    return Ok(Some(packet.data));
                }
                Ok(Some(_)) => continue,
                Ok(None) => return Ok(None),
                Err(error) => return Err(MediaError::Format(format!("OGG: {error}"))),
            }
        }
    }

    /// Decodes the next packet's sound onto `output`; `false` at the end.
    pub fn decode(&mut self, output: &mut Vec<f32>) -> Result<bool, MediaError> {
        if self.granule >= self.info.end {
            return Ok(false);
        }
        let Some(packet) = self
            .pending
            .take()
            .map_or_else(|| self.next_packet(), |packet| Ok(Some(packet)))?
        else {
            return Ok(false);
        };
        // A broken packet is skipped as a lost one would be: the decoder fills its time.
        let decoded = match self.decoder.decode_float(&packet, &mut self.buffer, false) {
            Ok(samples) => samples,
            Err(_) => {
                let samples = opus::packet::get_nb_samples(&packet, RATE as u32).unwrap_or(960);
                self.decoder
                    .decode_float(&[], &mut self.buffer[..samples.min(MAX_PACKET)], false)
                    .unwrap_or(0)
            }
        };
        let start = self.granule;
        self.granule += decoded as u64;
        let from = self.keep_from.saturating_sub(start).min(decoded as u64) as usize;
        let to = (self.info.end.saturating_sub(start)).min(decoded as u64) as usize;
        if from < to {
            output.extend_from_slice(&self.buffer[from..to]);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::voice::source::probe;

    fn fixture() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/voice.ogg")
    }

    fn decode_all(source: &mut Source) -> Vec<f32> {
        let mut samples = Vec::new();
        while source.decode(&mut samples).unwrap() {}
        samples
    }

    #[test]
    fn decodes_to_the_last_granule() {
        let info = probe(&fixture()).unwrap();
        // 1.77 s of speech (`make_voice`): the encoder's look-ahead is skipped.
        assert_eq!(info.pre_skip, 312);
        assert_eq!(info.length(), 85_141);
        let mut source = Source::open(&fixture(), info).unwrap();
        let samples = decode_all(&mut source);
        assert_eq!(samples.len() as u64, info.length());
        let peak = samples
            .iter()
            .map(|sample| sample.abs())
            .fold(0.0, f32::max);
        assert!(peak > 0.1, "speech, not silence: {peak}");
    }

    /// A seek lands on the very sample, and the pre-roll settles the decoder: what follows is
    /// what a decoding from the start gives there.
    #[test]
    fn seeks_to_the_sample() {
        let info = probe(&fixture()).unwrap();
        let mut source = Source::open(&fixture(), info).unwrap();
        let whole = decode_all(&mut source);
        for at in [0, 960, 30_000, 48_000, 85_000] {
            source.seek(at).unwrap();
            let rest = decode_all(&mut source);
            assert_eq!(rest.len(), whole.len() - at as usize, "from {at}");
            let difference = rest
                .iter()
                .zip(&whole[at as usize..])
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(difference < 0.02, "from {at}: off by {difference}");
        }
    }
}
