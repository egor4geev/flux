//! Offline media extraction for plugins and agent workflows (API 0.10):
//!
//! - [`decode_audio_16k`]: decodes OGG/Opus (via [`crate::voice::source`]) or MP4/AAC/MOV/M4A
//!   (via AVFoundation on macOS, Media Foundation on Windows) into 16 kHz mono signed 16-bit PCM
//!   in memory — ready for local speech recognition without external `ffmpeg` or temp files.
//! - [`video_storyboard`]: extracts evenly-spaced frames from an MP4/MOV video (e.g. a Telegram
//!   video note) via native OS decoders and composites them into one compact JPEG grid with
//!   timestamp badges (`0:00`, `0:03`, …) in memory.
//! - [`prepare_image`]: decodes and scales down a photo into a compact JPEG in memory for vision
//!   agents.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageReader, Limits, Rgb, RgbImage};

use crate::MediaError;
use crate::voice::source::{self, Source};

#[cfg(target_os = "macos")]
use macos as backend;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use unsupported as backend;
#[cfg(target_os = "windows")]
use windows as backend;

/// Sample rate returned by [`decode_audio_16k`].
pub const TARGET_SAMPLE_RATE: u32 = 16_000;
/// Maximum audio duration decoded into memory (15 minutes ≈ 28.8 MB of i16 PCM).
pub const MAX_AUDIO_DURATION_SECS: u32 = 900;
/// Maximum PCM samples kept in memory at [`TARGET_SAMPLE_RATE`].
pub(crate) const MAX_AUDIO_SAMPLES: usize =
    TARGET_SAMPLE_RATE as usize * MAX_AUDIO_DURATION_SECS as usize;
/// Maximum image dimension accepted before rejecting decompression bombs.
const MAX_DECODE_DIMENSION: u32 = 16_384;
/// Maximum decoded memory allowed per image (128 MB).
const MAX_DECODE_BYTES: u64 = 128 << 20;

/// Decoded mono 16 kHz signed 16-bit PCM audio.
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub pcm_i16: Vec<i16>,
    pub sample_rate: u32,
    pub duration_ms: u32,
}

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

/// Options for [`video_storyboard`].
#[derive(Debug, Clone, Copy)]
pub struct StoryboardOptions {
    /// Maximum number of frames included in the collage (clamped to `1..=16`).
    pub max_frames: u32,
    /// Target interval between frames in seconds for short videos (clamped to `0.5..=60.0`).
    pub interval_secs: f32,
    /// Width and height of each square tile in pixels (clamped to `128..=512`).
    pub tile_size: u32,
    /// Output JPEG quality (clamped to `40..=95`).
    pub jpeg_quality: u8,
}

impl Default for StoryboardOptions {
    fn default() -> Self {
        Self {
            max_frames: 9,
            interval_secs: 2.5,
            tile_size: 320,
            jpeg_quality: 82,
        }
    }
}

impl StoryboardOptions {
    fn sanitized(self) -> Self {
        Self {
            max_frames: self.max_frames.clamp(1, 16),
            interval_secs: if self.interval_secs.is_finite() {
                self.interval_secs.clamp(0.5, 60.0)
            } else {
                2.5
            },
            tile_size: self.tile_size.clamp(128, 512),
            jpeg_quality: self.jpeg_quality.clamp(40, 95),
        }
    }
}

/// A compiled JPEG storyboard collage of frames extracted from a video.
#[derive(Debug, Clone)]
pub struct Storyboard {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    pub duration_ms: u32,
    pub timestamps_ms: Vec<u32>,
}

/// A photo prepared (decoded, resized, re-encoded) for vision models.
#[derive(Debug, Clone)]
pub struct PreparedImage {
    pub data: Vec<u8>,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
}

/// One decoded RGB video frame returned by the platform backend.
pub(crate) struct RawFrame {
    pub timestamp_ms: u32,
    pub image: RgbImage,
}

/// Decodes an OGG/Opus voice message, WAV file, or native audio/video container (MP4/AAC, M4A,
/// MOV) into 16 kHz mono signed 16-bit PCM in memory.
pub fn decode_audio_16k(path: &Path) -> Result<DecodedAudio, MediaError> {
    if !path.is_file() {
        return Err(MediaError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        )));
    }
    let mut head = [0u8; 12];
    let read = File::open(path)?.read(&mut head)?;
    if read >= 4 && &head[..4] == b"OggS" {
        return decode_ogg_opus_16k(path);
    }
    if read >= 12
        && &head[..4] == b"RIFF"
        && &head[8..12] == b"WAVE"
        && let Ok(decoded) = decode_wav_16k(path)
    {
        return Ok(decoded);
    }
    backend::decode_audio_16k(path)
}

/// Extracts frames from a video and composites them into a single JPEG storyboard grid with
/// timestamp badges (`0:00`, `0:03`, …) in the bottom-left corner of each tile.
pub fn video_storyboard(path: &Path, options: StoryboardOptions) -> Result<Storyboard, MediaError> {
    if !path.is_file() {
        return Err(MediaError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        )));
    }
    let opts = options.sanitized();
    let (duration_ms, frames) =
        backend::extract_video_frames(path, opts.max_frames, opts.interval_secs, opts.tile_size)?;
    if frames.is_empty() {
        return Err(MediaError::Format(
            "the video produced no decodable frames".into(),
        ));
    }
    compose_storyboard(&frames, duration_ms, opts.tile_size, opts.jpeg_quality)
}

/// Decodes an image file, downscales it if either side exceeds `max_dim`, and encodes a compact
/// JPEG in memory for vision agents.
pub fn prepare_image(
    path: &Path,
    max_dim: u32,
    jpeg_quality: u8,
) -> Result<PreparedImage, MediaError> {
    if !path.is_file() {
        return Err(MediaError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        )));
    }
    let max_dim = max_dim.clamp(64, 4096);
    let quality = jpeg_quality.clamp(40, 95);

    let file = File::open(path)?;
    let mut reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|err| MediaError::Format(format!("image format: {err}")))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODE_DIMENSION);
    limits.max_image_height = Some(MAX_DECODE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);

    let decoded = reader
        .decode()
        .map_err(|err| MediaError::Format(format!("image decode: {err}")))?;
    let resized = if decoded.width() > max_dim || decoded.height() > max_dim {
        decoded.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        decoded
    };
    let rgb = resized.to_rgb8();
    let (width, height) = (rgb.width(), rgb.height());
    let data = encode_jpeg(&rgb, quality)?;
    Ok(PreparedImage {
        data,
        media_type: "image/jpeg".to_string(),
        width,
        height,
    })
}

/// Computes target frame timestamps (in ms) for a video of length `duration_ms`.
///
/// Short videos sample roughly every `interval_secs`; longer videos spread `max_frames` evenly
/// across `[0, last]`, leaving a small margin before EOF so the final frame isn't black/empty.
pub fn sample_timestamps_ms(duration_ms: u32, interval_secs: f32, max_frames: u32) -> Vec<u32> {
    let max_frames = max_frames.clamp(1, 16);
    if max_frames == 1 || duration_ms <= 500 {
        return vec![0];
    }
    let interval_ms = (interval_secs.clamp(0.5, 60.0) * 1000.0).round() as u32;
    let last_ms = duration_ms
        .saturating_sub(200)
        .max(duration_ms.saturating_mul(9) / 10);

    // Count how many frames fit at the requested interval; cap at `max_frames`.
    let natural_count = (duration_ms / interval_ms) + 1;
    let count = natural_count.min(max_frames).max(2);

    let mut out = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let ts = if count == 1 {
            0
        } else {
            ((u64::from(last_ms) * u64::from(idx)) / u64::from(count - 1)) as u32
        };
        if out.last().copied() != Some(ts) {
            out.push(ts);
        }
    }
    out
}

/// Computes `(cols, rows)` for laying out `count` storyboard tiles cleanly.
pub fn storyboard_grid(count: usize) -> (u32, u32) {
    match count {
        0 | 1 => (1, 1),
        2 => (2, 1),
        3 => (3, 1),
        4 => (2, 2),
        5..=6 => (3, 2),
        7..=9 => (3, 3),
        10..=12 => (4, 3),
        _ => (4, 4),
    }
}

/// Composites `frames` into a JPEG grid with timestamp badges.
pub(crate) fn compose_storyboard(
    frames: &[RawFrame],
    duration_ms: u32,
    tile_size: u32,
    jpeg_quality: u8,
) -> Result<Storyboard, MediaError> {
    let tile = tile_size.clamp(128, 512);
    let gutter: u32 = 4;
    let (cols, rows) = storyboard_grid(frames.len());
    let canvas_w = cols * tile + (cols + 1) * gutter;
    let canvas_h = rows * tile + (rows + 1) * gutter;

    let bg = Rgb([20u8, 22u8, 26u8]);
    let mut canvas = RgbImage::from_pixel(canvas_w, canvas_h, bg);
    let mut timestamps_ms = Vec::with_capacity(frames.len());

    for (idx, frame) in frames.iter().take((cols * rows) as usize).enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let cell_x = gutter + col * (tile + gutter);
        let cell_y = gutter + row * (tile + gutter);

        // Scale the frame to fit inside `tile × tile` while preserving aspect ratio.
        let (fw, fh) = (frame.image.width().max(1), frame.image.height().max(1));
        let (dst_w, dst_h) = fit_dimensions(fw, fh, tile, tile);
        let scaled = if dst_w == fw && dst_h == fh {
            frame.image.clone()
        } else {
            image::imageops::resize(&frame.image, dst_w, dst_h, FilterType::Triangle)
        };
        let off_x = cell_x + (tile - dst_w) / 2;
        let off_y = cell_y + (tile - dst_h) / 2;
        image::imageops::overlay(&mut canvas, &scaled, i64::from(off_x), i64::from(off_y));

        // Draw crisp timestamp pill (`0:00`, `1:05`) in the bottom-left corner of the tile.
        let label = format_timestamp(frame.timestamp_ms);
        draw_timestamp_badge(&mut canvas, cell_x + 6, cell_y + tile - 24, &label);
        timestamps_ms.push(frame.timestamp_ms);
    }

    let jpeg = encode_jpeg(&canvas, jpeg_quality)?;
    Ok(Storyboard {
        jpeg,
        width: canvas_w,
        height: canvas_h,
        frame_count: timestamps_ms.len() as u32,
        duration_ms,
        timestamps_ms,
    })
}

fn fit_dimensions(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    let scale = (max_w as f32 / src_w as f32).min(max_h as f32 / src_h as f32);
    let w = ((src_w as f32 * scale).round() as u32).clamp(1, max_w);
    let h = ((src_h as f32 * scale).round() as u32).clamp(1, max_h);
    (w, h)
}

fn encode_jpeg(img: &RgbImage, quality: u8) -> Result<Vec<u8>, MediaError> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut out), quality);
    encoder
        .encode(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|err| MediaError::Format(format!("JPEG encode: {err}")))?;
    Ok(out)
}

fn format_timestamp(ms: u32) -> String {
    let total_secs = (ms + 500) / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

/// 5×7 bitmap glyphs for digits `0`–`9` and `:` (rendered at 2× scale = 10×14 px).
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        ':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        _ => [0; 7],
    }
}

/// Draws a translucent dark pill with crisp white timestamp digits onto `canvas`.
fn draw_timestamp_badge(canvas: &mut RgbImage, x0: u32, y0: u32, text: &str) {
    let scale: u32 = 2;
    let char_w = 5 * scale;
    let char_h = 7 * scale;
    let spacing = 2;
    let pad_x = 5;
    let pad_y = 3;
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }
    let text_w = chars.len() as u32 * char_w + (chars.len().saturating_sub(1) as u32) * spacing;
    let pill_w = text_w + pad_x * 2;
    let pill_h = char_h + pad_y * 2;

    let max_x = (x0 + pill_w).min(canvas.width());
    let max_y = (y0 + pill_h).min(canvas.height());

    // Blend a dark semi-opaque rectangle (alpha ≈ 0.72) with 1px rounded corners.
    for y in y0..max_y {
        for x in x0..max_x {
            let corner = (x == x0 || x + 1 == max_x) && (y == y0 || y + 1 == max_y);
            if corner {
                continue;
            }
            let px = canvas.get_pixel_mut(x, y);
            px[0] = ((u16::from(px[0]) * 72) / 256) as u8;
            px[1] = ((u16::from(px[1]) * 72) / 256) as u8;
            px[2] = ((u16::from(px[2]) * 72) / 256) as u8;
        }
    }

    let mut cx = x0 + pad_x;
    let cy = y0 + pad_y;
    for ch in chars {
        let rows = glyph_5x7(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits & (1 << (4 - rx))) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + rx * scale + sx;
                            let py = cy + ry as u32 * scale + sy;
                            if px < canvas.width() && py < canvas.height() {
                                canvas.put_pixel(px, py, Rgb([250, 250, 252]));
                            }
                        }
                    }
                }
            }
        }
        cx += char_w + spacing;
    }
}

/// Decodes OGG/Opus (48 kHz mono `f32`) and decimates cleanly 3:1 to 16 kHz mono `i16`.
fn decode_ogg_opus_16k(path: &Path) -> Result<DecodedAudio, MediaError> {
    let info = source::probe(path)?;
    let max_48k = MAX_AUDIO_SAMPLES * 3;
    let expected = (info.length() as usize).min(max_48k);
    let mut source = Source::open(path, info)?;
    let mut pcm_48k = Vec::with_capacity(expected);
    while pcm_48k.len() < max_48k && source.decode(&mut pcm_48k)? {}
    if pcm_48k.len() > max_48k {
        pcm_48k.truncate(max_48k);
    }
    let pcm_i16 = decimate_48k_to_16k(&pcm_48k);
    let duration_ms = ((pcm_i16.len() as u64 * 1000) / u64::from(TARGET_SAMPLE_RATE)) as u32;
    Ok(DecodedAudio {
        pcm_i16,
        sample_rate: TARGET_SAMPLE_RATE,
        duration_ms,
    })
}

/// Decimates 48 kHz mono `f32` audio by an exact factor of 3 using a 9-tap windowed-sinc
/// low-pass filter (cutoff ~7.2 kHz) before downsampling to 16 kHz `i16`.
fn decimate_48k_to_16k(samples: &[f32]) -> Vec<i16> {
    // Symmetric 9-tap low-pass FIR normalized to unit DC gain (cutoff ≈ 0.30 * Fs/2 = 7.2 kHz).
    const TAPS: [f32; 9] = [
        -0.015_565, 0.000_000, 0.092_416, 0.256_482, 0.333_334, 0.256_482, 0.092_416, 0.000_000,
        -0.015_565,
    ];
    let n = samples.len();
    let out_len = n / 3;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let center = (i * 3) as isize;
        let mut acc = 0.0f32;
        for (k, &w) in TAPS.iter().enumerate() {
            if w == 0.0 {
                continue;
            }
            let idx = (center + k as isize - 4).clamp(0, (n - 1) as isize) as usize;
            acc += samples[idx] * w;
        }
        out.push(f32_to_i16(acc));
    }
    out
}

/// Minimal pure-Rust RIFF/WAVE PCM reader (8/16/32-bit PCM or 32-bit float, mono/stereo, any
/// sample rate linearly resampled to 16 kHz).
fn decode_wav_16k(path: &Path) -> Result<DecodedAudio, MediaError> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(MediaError::Format("not a WAV file".into()));
    }
    let mut pos = 12usize;
    let mut fmt_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if id == b"fmt " && body.len() >= 16 {
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            data_slice = Some(body);
        }
        pos = body_end + (size & 1);
    }
    let data = data_slice.ok_or_else(|| MediaError::Format("WAV missing data chunk".into()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(MediaError::Format("WAV missing fmt chunk".into()));
    }
    let ch = usize::from(channels);
    let mut mono = Vec::new();
    match (fmt_tag, bits_per_sample) {
        (1, 16) => {
            let frame_bytes = ch * 2;
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0f32;
                for c in 0..ch {
                    let s = i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]);
                    sum += f32::from(s) / 32768.0;
                }
                mono.push(sum / ch as f32);
            }
        }
        (3, 32) => {
            let frame_bytes = ch * 4;
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0f32;
                for c in 0..ch {
                    let s = f32::from_le_bytes([
                        frame[c * 4],
                        frame[c * 4 + 1],
                        frame[c * 4 + 2],
                        frame[c * 4 + 3],
                    ]);
                    sum += s;
                }
                mono.push(sum / ch as f32);
            }
        }
        _ => {
            return Err(MediaError::Format(format!(
                "unsupported WAV format tag={fmt_tag} bits={bits_per_sample}"
            )));
        }
    }
    let pcm_i16 = if sample_rate == TARGET_SAMPLE_RATE {
        mono.into_iter()
            .take(MAX_AUDIO_SAMPLES)
            .map(f32_to_i16)
            .collect()
    } else if sample_rate == 48_000 {
        let mut out = decimate_48k_to_16k(&mono);
        out.truncate(MAX_AUDIO_SAMPLES);
        out
    } else {
        resample_linear_to_16k(&mono, sample_rate)
    };
    let duration_ms = ((pcm_i16.len() as u64 * 1000) / u64::from(TARGET_SAMPLE_RATE)) as u32;
    Ok(DecodedAudio {
        pcm_i16,
        sample_rate: TARGET_SAMPLE_RATE,
        duration_ms,
    })
}

pub(crate) fn resample_linear_to_16k(samples: &[f32], src_rate: u32) -> Vec<i16> {
    if samples.is_empty() || src_rate == 0 {
        return Vec::new();
    }
    let out_len = (((samples.len() as u64) * u64::from(TARGET_SAMPLE_RATE)) / u64::from(src_rate))
        .min(MAX_AUDIO_SAMPLES as u64) as usize;
    let ratio = src_rate as f64 / f64::from(TARGET_SAMPLE_RATE);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = (pos.floor() as usize).min(samples.len() - 1);
        let next = (idx + 1).min(samples.len() - 1);
        let frac = (pos - idx as f64) as f32;
        let val = samples[idx] * (1.0 - frac) + samples[next] * frac;
        out.push(f32_to_i16(val));
    }
    out
}

#[inline]
pub(crate) fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod unsupported {
    use super::*;

    pub(super) fn decode_audio_16k(_path: &Path) -> Result<DecodedAudio, MediaError> {
        Err(MediaError::Unsupported(
            "native audio container decoding isn't available on this OS".into(),
        ))
    }

    pub(super) fn extract_video_frames(
        _path: &Path,
        _max_frames: u32,
        _interval_secs: f32,
        _tile_size: u32,
    ) -> Result<(u32, Vec<RawFrame>), MediaError> {
        Err(MediaError::Unsupported(
            "native video frame extraction isn't available on this OS".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn sample_timestamps_adapt_to_duration() {
        assert_eq!(sample_timestamps_ms(300, 2.5, 9), vec![0]);
        assert_eq!(sample_timestamps_ms(5_000, 2.5, 9), vec![0, 2_400, 4_800]);
        let long = sample_timestamps_ms(60_000, 2.5, 9);
        assert_eq!(long.len(), 9);
        assert_eq!(long[0], 0);
        assert!(long[8] >= 54_000 && long[8] < 60_000);
        assert!(long.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn storyboard_grid_layouts() {
        assert_eq!(storyboard_grid(1), (1, 1));
        assert_eq!(storyboard_grid(2), (2, 1));
        assert_eq!(storyboard_grid(3), (3, 1));
        assert_eq!(storyboard_grid(4), (2, 2));
        assert_eq!(storyboard_grid(6), (3, 2));
        assert_eq!(storyboard_grid(9), (3, 3));
        assert_eq!(storyboard_grid(12), (4, 3));
        assert_eq!(storyboard_grid(16), (4, 4));
    }

    #[test]
    fn decodes_ogg_opus_voice_fixture_to_16k_pcm() {
        let decoded = decode_audio_16k(&fixture("voice.ogg")).expect("decode voice.ogg");
        assert_eq!(decoded.sample_rate, 16_000);
        // voice.ogg is ~1.77 s -> ~28,380 samples at 16 kHz.
        assert!(
            (25_000..=32_000).contains(&decoded.pcm_i16.len()),
            "unexpected sample count: {}",
            decoded.pcm_i16.len()
        );
        assert!((1500..=2000).contains(&decoded.duration_ms));
        let peak = decoded
            .pcm_i16
            .iter()
            .map(|&s| i32::from(s).abs())
            .max()
            .unwrap_or(0);
        assert!(peak > 2000, "expected audible signal, peak={peak}");
        assert_eq!(decoded.pcm_le_bytes().len(), decoded.pcm_i16.len() * 2);
    }

    #[test]
    fn composes_storyboard_with_timestamps_and_decodes_back() {
        let frames: Vec<RawFrame> = (0..4)
            .map(|i| {
                let color = Rgb([(i * 60) as u8, (200 - i * 40) as u8, (80 + i * 35) as u8]);
                RawFrame {
                    timestamp_ms: i * 3000,
                    image: RgbImage::from_pixel(240, 240, color),
                }
            })
            .collect();
        let board = compose_storyboard(&frames, 12_000, 160, 82).expect("compose");
        assert_eq!(board.frame_count, 4);
        assert_eq!(board.timestamps_ms, vec![0, 3000, 6000, 9000]);
        assert_eq!(board.width, 2 * 160 + 3 * 4);
        assert_eq!(board.height, 2 * 160 + 3 * 4);
        let decoded = image::load_from_memory(&board.jpeg).expect("valid jpeg");
        assert_eq!(decoded.width(), board.width);
        assert_eq!(decoded.height(), board.height);
    }

    #[test]
    fn prepare_image_downscales_and_encodes_jpeg() {
        let dir = std::env::temp_dir().join(format!("flux-media-img-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("big.png");
        let img = RgbImage::from_pixel(2000, 1000, Rgb([40, 120, 200]));
        img.save(&src).expect("save png");

        let prepared = prepare_image(&src, 640, 80).expect("prepare_image");
        assert_eq!(prepared.media_type, "image/jpeg");
        assert_eq!(prepared.width, 640);
        assert_eq!(prepared.height, 320);
        let roundtrip = image::load_from_memory(&prepared.data).expect("valid jpeg");
        assert_eq!((roundtrip.width(), roundtrip.height()), (640, 320));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn extracts_storyboard_from_mp4_fixtures() {
        let check_board = |name: &str, board: Storyboard| {
            assert!(board.frame_count >= 1, "{name} should yield >=1 frame");
            assert!(board.width >= 128 && board.height >= 128);
            let decoded = image::load_from_memory(&board.jpeg).expect("valid jpeg");
            assert_eq!(
                (decoded.width(), decoded.height()),
                (board.width, board.height)
            );
        };

        for name in ["tiny.mp4", "gif.mp4"] {
            let board = video_storyboard(&fixture(name), StoryboardOptions::default())
                .unwrap_or_else(|err| panic!("storyboard failed for {name}: {err}"));
            check_board(name, board);
        }

        // HEVC: decodes wherever the system ships an HEVC codec (always on macOS; on Windows only
        // when Microsoft's HEVC Video Extensions are installed — CI Server runners lack them and
        // Media Foundation returns MF_E_TOPO_CODEC_NOT_FOUND, mapped to MediaError::Format).
        match video_storyboard(&fixture("hevc.mp4"), StoryboardOptions::default()) {
            Ok(board) => check_board("hevc.mp4", board),
            #[cfg(target_os = "windows")]
            Err(MediaError::Format(_)) => {}
            Err(err) => panic!("storyboard failed for hevc.mp4: {err}"),
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn decodes_mp4_audio_track_if_present_or_reports_format_error() {
        // `tiny.mp4` may or may not have an audio track; verify clean result without panic.
        let res = decode_audio_16k(&fixture("tiny.mp4"));
        match res {
            Ok(audio) => {
                assert_eq!(audio.sample_rate, 16_000);
                assert!(!audio.pcm_i16.is_empty());
            }
            Err(MediaError::Format(_)) => {}
            Err(other) => panic!("unexpected error for tiny.mp4 audio: {other}"),
        }
    }
}
