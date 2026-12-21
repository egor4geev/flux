//! Audio to 16 kHz mono 16-bit PCM: OGG/Opus decoded here, WAV read here, other containers
//! through the system's decoder; the resampling and the limits.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::MediaError;
use crate::services::extract::audio::DecodedAudio;
#[cfg(target_os = "macos")]
use crate::services::extract::macos as backend;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use crate::services::extract::unsupported as backend;
#[cfg(target_os = "windows")]
use crate::services::extract::windows as backend;
use crate::voice::source::{self, Source};

/// Sample rate returned by [`decode_audio_16k`].
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Maximum audio duration decoded into memory (15 minutes ≈ 28.8 MB of i16 PCM).
pub const MAX_AUDIO_DURATION_SECS: u32 = 900;

/// Maximum PCM samples kept in memory at [`TARGET_SAMPLE_RATE`].
pub(crate) const MAX_AUDIO_SAMPLES: usize =
    TARGET_SAMPLE_RATE as usize * MAX_AUDIO_DURATION_SECS as usize;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::extract::Storyboard;
    use crate::services::extract::storyboard::{StoryboardOptions, video_storyboard};

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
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
