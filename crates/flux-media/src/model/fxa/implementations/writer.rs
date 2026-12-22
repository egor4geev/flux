use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use crate::MediaError;
use crate::model::fxa::{HEADER, MAGIC, MAX_FRAMES, Writer};

impl Writer {
    /// An animation of `width` × `height` pixels (each up to 65 535), a frame every
    /// `frame_duration`.
    pub fn new(path: &Path, width: u32, height: u32, frame_duration: Duration) -> Self {
        Writer {
            path: path.to_path_buf(),
            width,
            height,
            frame_duration,
            blocks: Vec::new(),
        }
    }

    /// The next frame: width × height × 4 bytes, BGRA, straight alpha.
    pub fn push(&mut self, bgra: &[u8]) -> Result<(), MediaError> {
        let size = self.width as usize * self.height as usize * 4;
        if bgra.len() != size {
            return Err(MediaError::Format(format!(
                "FXA: a frame of {} bytes, {size} expected",
                bgra.len()
            )));
        }
        self.blocks.push(lz4_flex::block::compress(bgra));
        Ok(())
    }

    /// Writes the file (to `<name>.tmp`, then renamed over the path).
    pub fn finish(self) -> Result<(), MediaError> {
        let count = self.blocks.len();
        if count == 0 || count > MAX_FRAMES as usize {
            return Err(MediaError::Format(format!("FXA: {count} frames")));
        }
        let (Ok(width), Ok(height)) = (u16::try_from(self.width), u16::try_from(self.height))
        else {
            return Err(MediaError::Format("FXA: too large".into()));
        };
        let micros = u32::try_from(self.frame_duration.as_micros())
            .ok()
            .filter(|micros| *micros > 0)
            .ok_or_else(|| MediaError::Format("FXA: a frame's length".into()))?;
        let mut out = Vec::with_capacity(
            HEADER + 4 * (count + 1) + self.blocks.iter().map(Vec::len).sum::<usize>(),
        );
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&(count as u32).to_le_bytes());
        out.extend_from_slice(&micros.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        let mut offset = (HEADER + 4 * (count + 1)) as u64;
        for block in self.blocks.iter() {
            out.extend_from_slice(&(offset as u32).to_le_bytes());
            offset += block.len() as u64;
        }
        if offset > u64::from(u32::MAX) {
            return Err(MediaError::Format("FXA: over 4 GB".into()));
        }
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        for block in &self.blocks {
            out.extend_from_slice(block);
        }
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".tmp");
        let temp = self.path.with_file_name(name);
        let mut file = File::create(&temp)?;
        file.write_all(&out)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fxa::Animation;

    #[test]
    fn writes_and_reads_frames_back() {
        let dir = std::env::temp_dir().join(format!("flux-fxa-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.fxa");
        let mut writer = Writer::new(&path, 3, 2, Duration::from_micros(33_333));
        let frames: Vec<Vec<u8>> = (0..4u8)
            .map(|frame| (0..24).map(|byte| byte * frame).collect())
            .collect();
        for frame in &frames {
            writer.push(frame).unwrap();
        }
        assert!(writer.push(&[0; 5]).is_err());
        writer.finish().unwrap();

        let animation = Animation::open(&path).unwrap();
        assert_eq!((animation.width(), animation.height()), (3, 2));
        assert_eq!(animation.frame_count(), 4);
        assert_eq!(animation.frame_duration(), Duration::from_micros(33_333));
        let mut pixels = Vec::new();
        for (index, frame) in frames.iter().enumerate() {
            animation.read_frame(index as u32, &mut pixels).unwrap();
            assert_eq!(&pixels, frame);
        }
        animation.read_frame(5, &mut pixels).unwrap();
        assert_eq!(pixels, frames[1], "past the last frame it wraps");

        std::fs::write(&path, b"FXA1 broken").unwrap();
        assert!(Animation::open(&path).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
