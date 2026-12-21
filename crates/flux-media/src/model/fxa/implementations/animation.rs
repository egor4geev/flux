use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use crate::MediaError;
use crate::model::fxa::Animation;

pub const MAGIC: &[u8; 4] = b"FXA1";

/// The header before the offsets.
pub(in crate::model::fxa) const HEADER: usize = 20;

/// No more frames than this: a 60-second animation at 60 frames a second.
pub(in crate::model::fxa) const MAX_FRAMES: u32 = 3600;

impl Animation {
    /// Reads the header and the offsets, checks them against the file's length.
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut header = [0u8; HEADER];
        file.read_exact(&mut header)
            .map_err(|_| MediaError::Format("FXA: too short".into()))?;
        if &header[0..4] != MAGIC {
            return Err(MediaError::Format("not an FXA file".into()));
        }
        let u16_at = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]) as u32;
        let u32_at = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        let (width, height, count) = (u16_at(4), u16_at(6), u32_at(8));
        let micros = u32_at(12);
        if width == 0 || height == 0 || count == 0 || count > MAX_FRAMES || micros == 0 {
            return Err(MediaError::Format(format!(
                "FXA: {width}×{height}, {count} frames of {micros} µs"
            )));
        }
        let mut table = vec![0u8; 4 * (count as usize + 1)];
        file.read_exact(&mut table)
            .map_err(|_| MediaError::Format("FXA: the offsets are cut".into()))?;
        let offsets: Vec<u32> = table
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| u32::from_le_bytes(*bytes))
            .collect();
        let start = (HEADER + table.len()) as u32;
        let ordered = offsets.windows(2).all(|pair| pair[0] < pair[1]);
        if offsets[0] != start || !ordered || u64::from(*offsets.last().unwrap()) > length {
            return Err(MediaError::Format("FXA: the offsets are broken".into()));
        }
        Ok(Animation {
            file: Mutex::new(file),
            width,
            height,
            frame_duration: Duration::from_micros(micros.into()),
            offsets,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn frame_count(&self) -> u32 {
        self.offsets.len() as u32 - 1
    }

    /// How long a frame stays on screen.
    pub fn frame_duration(&self) -> Duration {
        self.frame_duration
    }

    /// The whole animation's length.
    pub fn duration(&self) -> Duration {
        self.frame_duration * self.frame_count()
    }

    /// The bytes of a frame's pixels: width × height × 4.
    pub fn frame_size(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    /// Frame `index` (wrapping past the last): its pixels — BGRA, straight alpha, rows top to
    /// bottom — into `pixels` (resized to [`Self::frame_size`]). Reads the file: call it off the
    /// window's thread.
    pub fn read_frame(&self, index: u32, pixels: &mut Vec<u8>) -> Result<(), MediaError> {
        let index = (index % self.frame_count()) as usize;
        let (start, end) = (self.offsets[index], self.offsets[index + 1]);
        let mut block = vec![0u8; (end - start) as usize];
        {
            let mut file = self.file.lock().unwrap();
            file.seek(SeekFrom::Start(start.into()))?;
            file.read_exact(&mut block)?;
        }
        pixels.resize(self.frame_size(), 0);
        let written = lz4_flex::block::decompress_into(&block, pixels)
            .map_err(|error| MediaError::Format(format!("FXA frame {index}: {error}")))?;
        if written != pixels.len() {
            return Err(MediaError::Format(format!("FXA frame {index}: cut")));
        }
        Ok(())
    }
}
